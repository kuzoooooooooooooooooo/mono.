use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

use iced::widget::text_editor::{Cursor, Position};
use iced_graphics::text::cosmic_text::Scroll;

use crate::{
    editor::{Document, DraftFormat, Ending, RecoveryText},
    platform,
};

const HEADER: &str = "mono.notepad recovery 1";
const MANIFEST: &str = "session.tsv";
const MAX_MANIFEST: u64 = 16 * 1024 * 1024;

#[derive(Debug)]
pub(crate) struct Store {
    root: PathBuf,
    _owner: File,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Blob {
    name: String,
    bytes: u64,
    integrity: u64,
}

#[derive(Clone, Debug, Default)]
struct Files {
    draft: Option<Blob>,
    baseline: Option<Blob>,
}

impl Files {
    fn blobs(&self) -> impl Iterator<Item = &Blob> {
        self.draft.iter().chain(self.baseline.iter())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct View {
    pub cursor: Cursor,
    pub scroll: Scroll,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct SessionView {
    pub active: Option<u64>,
    pub wrap: bool,
    pub zoom: u16,
}

struct Record {
    id: u64,
    path: Option<PathBuf>,
    files: Files,
    format: Option<DraftFormat>,
    view: View,
}

pub(crate) struct TabSnapshot {
    id: u64,
    path: Option<PathBuf>,
    revision: u64,
    baseline_epoch: u64,
    view: View,
    draft: Option<RecoveryText>,
    baseline: Option<RecoveryText>,
    format: Option<DraftFormat>,
}

impl TabSnapshot {
    pub(crate) fn new(id: u64, document: &Document) -> Self {
        let dirty = document.is_dirty();
        Self {
            id,
            path: document.path().map(Path::to_owned),
            revision: document.revision(),
            baseline_epoch: document.baseline_epoch(),
            view: view_of(document),
            draft: dirty.then(|| document.recovery_text()),
            baseline: dirty.then(|| document.recovery_baseline()).flatten(),
            format: dirty.then(|| document.draft_format()),
        }
    }
}

pub(crate) fn view_of(document: &Document) -> View {
    View {
        cursor: document.content().cursor(),
        scroll: document.bookmark(),
    }
}

#[derive(Clone, Debug)]
struct Cached {
    revision: u64,
    baseline_epoch: u64,
    files: Files,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Cache(BTreeMap<u64, Cached>);

impl Cache {
    fn blobs(&self) -> impl Iterator<Item = &Blob> {
        self.0.values().flat_map(|value| value.files.blobs())
    }
}

pub(crate) struct Restored {
    pub view: Option<SessionView>,
    pub tabs: Vec<(u64, Document)>,
    pub cache: Cache,
    pub warning: Option<String>,
    pub writable: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct Commit {
    pub cache: Cache,
    pub warning: Option<String>,
    pub durable: bool,
}

impl Store {
    pub(crate) fn acquire(root: PathBuf) -> io::Result<Self> {
        private_directory(&root)?;
        let lock_path = root.join("owner.lock");
        if fs::symlink_metadata(&lock_path).is_ok_and(|meta| !meta.file_type().is_file()) {
            return Err(invalid("The recovery lock is not a regular file."));
        }
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(lock_path)?;
        file.try_lock().map_err(io::Error::from)?;
        Ok(Self { root, _owner: file })
    }

    fn current(&self) -> PathBuf {
        self.root.join("current")
    }

    // Move the whole set aside so even an unreadable row or interrupted draft
    // remains available outside normal session cleanup.
    fn preserve(&self) -> io::Result<PathBuf> {
        let archive = tempfile::Builder::new()
            .prefix("preserved-")
            .tempdir_in(&self.root)?;
        let destination = archive.path().join("session");
        fs::rename(self.current(), &destination)?;
        let _ = archive.keep();
        Ok(destination)
    }

    pub(crate) fn start(&self, restore: bool) -> Restored {
        let mut result = Restored {
            view: None,
            tabs: Vec::new(),
            cache: Cache::default(),
            warning: None,
            writable: true,
        };
        let current = self.current();
        match fs::symlink_metadata(&current) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return result,
            Ok(meta) if meta.file_type().is_dir() => {}
            _ => {
                result.writable = false;
                result.warning = Some(format!(
                    "Recovery data is inaccessible at {}.",
                    current.display()
                ));
                return result;
            }
        }

        let mut notes = Vec::new();
        let mut preserve = !restore;
        if restore {
            match load_manifest(&current) {
                Ok((view, records, invalid_rows)) => {
                    result.view = Some(view);
                    if invalid_rows != 0 {
                        notes.push(format!("{invalid_rows} recovery records were unreadable."));
                        preserve = true;
                    }
                    let names: BTreeSet<_> = records
                        .iter()
                        .flat_map(|rec| rec.files.blobs())
                        .map(|blob| blob.name.as_str())
                        .collect();
                    let unexpected = fs::read_dir(&current).and_then(|entries| {
                        for entry in entries {
                            let entry = entry?;
                            let name = entry.file_name();
                            if name != MANIFEST
                                && !name.to_str().is_some_and(|name| names.contains(name))
                            {
                                return Ok(true);
                            }
                        }
                        Ok(false)
                    });
                    if !matches!(unexpected, Ok(false)) {
                        notes.push("Additional files from an interrupted or incomplete session were found.".into());
                        preserve = true;
                    }
                    for record in records {
                        match restore_document(&current, &record) {
                            Ok((document, issue)) => {
                                if let Some((message, incomplete)) = issue {
                                    notes.push(message);
                                    preserve |= incomplete;
                                }
                                result.cache.0.insert(
                                    record.id,
                                    Cached {
                                        revision: 0,
                                        baseline_epoch: 0,
                                        files: record.files,
                                    },
                                );
                                result.tabs.push((record.id, document));
                            }
                            Err(error) => {
                                notes.push(format!(
                                    "{} could not be reopened. {error}",
                                    label(record.path.as_deref())
                                ));
                                preserve = true;
                            }
                        }
                    }
                }
                Err(error) => {
                    notes.push(format!("The session manifest could not be read. {error}"));
                    preserve = true;
                }
            }
        }
        if preserve {
            match self.preserve() {
                Ok(path) => {
                    result.cache = Cache::default();
                    notes.insert(0, format!("Previous recovery copies are preserved in {}. Copy draft files out of that folder before opening them manually.", path.display()));
                }
                Err(error) => {
                    result.writable = false;
                    notes.insert(
                        0,
                        format!(
                            "Recovery writes are paused. Existing files were left in {}. {error}",
                            current.display()
                        ),
                    );
                }
            }
        }
        if !notes.is_empty() {
            if notes.len() > 12 {
                let extra = notes.len() - 12;
                notes.truncate(12);
                notes.push(format!("{extra} additional recovery notices."));
            }
            result.warning = Some(notes.join("\n\n"));
        }
        result
    }

    pub(crate) fn save(
        &self,
        view: SessionView,
        tabs: Vec<TabSnapshot>,
        old: &Cache,
        verify_blobs: bool,
    ) -> io::Result<Commit> {
        let current = self.current();
        private_directory(&current)?;
        let mut staged = Vec::new();
        let result = (|| {
            let mut cache = Cache::default();
            let mut manifest = tempfile::Builder::new()
                .prefix(".manifest-")
                .tempfile_in(&current)?;
            let mut output = BufWriter::new(manifest.as_file_mut());
            writeln!(output, "{HEADER}")?;
            writeln!(
                output,
                "{}\t{}\t{}",
                view.active.map_or_else(|| "-".into(), |id| id.to_string()),
                u8::from(view.wrap),
                view.zoom
            )?;
            for tab in tabs {
                let mut files = Files::default();
                if let Some(text) = &tab.draft {
                    let prior = old.0.get(&tab.id);
                    files.draft = match prior
                        .filter(|prior| prior.revision == tab.revision)
                        .and_then(|prior| prior.files.draft.as_ref())
                        .filter(|blob| reusable_blob(&current, blob, verify_blobs))
                    {
                        Some(blob) => Some(blob.clone()),
                        None => Some(stage_blob(&current, "draft-", text, &mut staged)?),
                    };
                    if let Some(text) = &tab.baseline {
                        files.baseline = match prior
                            .filter(|prior| prior.baseline_epoch == tab.baseline_epoch)
                            .and_then(|prior| prior.files.baseline.as_ref())
                            .filter(|blob| reusable_blob(&current, blob, verify_blobs))
                        {
                            Some(blob) => Some(blob.clone()),
                            None => Some(stage_blob(&current, "baseline-", text, &mut staged)?),
                        };
                    }
                }
                write_record(&mut output, &tab, &files)?;
                cache.0.insert(
                    tab.id,
                    Cached {
                        revision: tab.revision,
                        baseline_epoch: tab.baseline_epoch,
                        files,
                    },
                );
            }
            output.flush()?;
            drop(output);
            if manifest.as_file().metadata()?.len() > MAX_MANIFEST {
                return Err(invalid("The session contains too much metadata."));
            }
            manifest.as_file().sync_all()?;
            sync_directory(&current)?;
            manifest
                .persist(current.join(MANIFEST))
                .map_err(|error| error.error)?;
            Ok(cache)
        })();
        let cache = match result {
            Ok(cache) => cache,
            Err(error) => {
                for new in staged {
                    let _ = fs::remove_file(current.join(new.name));
                }
                return Err(error);
            }
        };
        // The manifest has committed. Leave both generations intact if the
        // directory cannot confirm its durability.
        let mut warning = sync_directory(&current).err().map(|error| {
            format!("The session was replaced, but its directory could not be synced. {error}")
        });
        let durable = warning.is_none();
        if durable {
            let keep: BTreeSet<_> = cache.blobs().map(|blob| &blob.name).collect();
            for blob in old.blobs().filter(|blob| !keep.contains(&blob.name)) {
                if let Err(error) = fs::remove_file(current.join(&blob.name))
                    && error.kind() != io::ErrorKind::NotFound
                {
                    warning = Some(format!(
                        "An obsolete recovery copy could not be removed from {}. {error}",
                        current.display()
                    ));
                }
            }
        }
        Ok(Commit {
            cache,
            warning,
            durable,
        })
    }

    pub(crate) fn clean(&self, cache: &Cache) -> io::Result<Option<String>> {
        let current = self.current();
        match fs::symlink_metadata(&current) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Ok(meta) if meta.file_type().is_dir() => {}
            Ok(_) => return Err(invalid("The recovery folder is not a directory.")),
            Err(error) => return Err(error),
        }
        let known: BTreeSet<_> = cache.blobs().map(|blob| blob.name.as_str()).collect();
        for item in fs::read_dir(&current)? {
            let name = item?.file_name();
            if name != MANIFEST && !name.to_str().is_some_and(|name| known.contains(name)) {
                let preserved = self.preserve()?;
                return Ok(Some(format!(
                    "Unresolved recovery copies were preserved in {}. Copy draft files out before opening them manually.",
                    preserved.display()
                )));
            }
        }
        fs::remove_dir_all(current)?;
        Ok(None)
    }
}

fn private_directory(path: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(path)?;
    if !fs::symlink_metadata(path)?.file_type().is_dir() {
        return Err(invalid("The recovery folder is not a directory."));
    }
    Ok(())
}

#[cfg(unix)]
fn sync_directory(path: &Path) -> io::Result<()> {
    File::open(path)?.sync_all()
}

#[cfg(not(unix))]
fn sync_directory(_: &Path) -> io::Result<()> {
    Ok(())
}

// An integrity check catches accidental damage to recovery blobs. Saving
// an original still compares the saved and on-disk bytes exactly.
const INTEGRITY_SEED: u64 = 0xcbf2_9ce4_8422_2325;

fn fingerprint(seed: u64, bytes: &[u8]) -> u64 {
    bytes.iter().fold(seed, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

struct IntegrityWriter<W> {
    output: W,
    value: u64,
}

impl<W: Write> Write for IntegrityWriter<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let written = self.output.write(bytes)?;
        self.value = fingerprint(self.value, &bytes[..written]);
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.output.flush()
    }
}

fn stage_blob(
    current: &Path,
    prefix: &str,
    text: &RecoveryText,
    staged: &mut Vec<Blob>,
) -> io::Result<Blob> {
    let mut file = tempfile::Builder::new()
        .prefix(prefix)
        .suffix(".txt")
        .tempfile_in(current)?;
    let mut output = BufWriter::new(file.as_file_mut());
    let mut checked = IntegrityWriter {
        output: &mut output,
        value: INTEGRITY_SEED,
    };
    text.write_to(&mut checked)?;
    let integrity = checked.value;
    output.flush()?;
    drop(output);
    file.as_file().sync_all()?;
    let bytes = file.as_file().metadata()?.len();
    let (_, path) = file.keep().map_err(|error| error.error)?;
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .expect("ASCII recovery name")
        .to_owned();
    let blob = Blob {
        name,
        bytes,
        integrity,
    };
    staged.push(blob.clone());
    Ok(blob)
}

fn write_record(output: &mut impl Write, tab: &TabSnapshot, files: &Files) -> io::Result<()> {
    let path = tab.path.as_deref().map_or_else(
        || "-".into(),
        |path| {
            use std::fmt::Write as _;
            let bytes = platform::path_bytes(path);
            let mut encoded = String::with_capacity(bytes.len() * 2);
            for byte in bytes {
                write!(encoded, "{byte:02x}").expect("writing to a String");
            }
            encoded
        },
    );
    let cursor = tab.view.cursor;
    let anchor = cursor.selection.map_or_else(
        || "-\t-".into(),
        |point| format!("{}\t{}", point.line, point.column),
    );
    let scroll = tab.view.scroll;
    let blob = |value: &Option<Blob>| {
        value.as_ref().map_or_else(
            || "-".to_string(),
            |blob| format!("{}:{}:{:016x}", blob.name, blob.bytes, blob.integrity),
        )
    };
    let (bom, ending) = tab.format.map_or(("-", "-"), |format| {
        (
            if format.bom { "1" } else { "0" },
            match format.preferred_ending {
                Ending::Lf => "lf",
                Ending::CrLf => "crlf",
                Ending::Cr => "cr",
            },
        )
    });
    writeln!(
        output,
        "tab\t{}\t{path}\t{}\t{}\t{bom}\t{ending}\t{}\t{}\t{anchor}\t{}\t{}\t{}",
        tab.id,
        blob(&files.draft),
        blob(&files.baseline),
        cursor.position.line,
        cursor.position.column,
        scroll.line,
        scroll.vertical,
        scroll.horizontal
    )
}

fn load_manifest(current: &Path) -> io::Result<(SessionView, Vec<Record>, usize)> {
    let path = current.join(MANIFEST);
    regular_file(&path)?;
    let mut reader = BufReader::new(File::open(path)?.take(MAX_MANIFEST + 1));
    let mut raw = Vec::new();
    reader.read_to_end(&mut raw)?;
    if raw.len() as u64 > MAX_MANIFEST {
        return Err(invalid("Session metadata exceeded its size limit."));
    }
    if raw.last() == Some(&b'\n') {
        raw.pop();
    }
    let mut lines = raw.split(|&byte| byte == b'\n');
    if lines.next() != Some(HEADER.as_bytes()) {
        return Err(invalid("The session version is unsupported or damaged."));
    }
    let mut invalid_rows = 0;
    let view = lines
        .next()
        .and_then(|line| std::str::from_utf8(line).ok())
        .and_then(parse_view)
        .unwrap_or_else(|| {
            invalid_rows += 1;
            SessionView {
                active: None,
                wrap: true,
                zoom: 100,
            }
        });
    let mut records = Vec::new();
    let mut ids = BTreeSet::new();
    for line in lines {
        match std::str::from_utf8(line).ok().and_then(parse_record) {
            Some(record) if ids.insert(record.id) => records.push(record),
            _ => invalid_rows += 1,
        }
    }
    Ok((view, records, invalid_rows))
}

fn parse_view(line: &str) -> Option<SessionView> {
    let [active, wrap, zoom] = fields::<3>(line)?;
    Some(SessionView {
        active: optional(active, |id| id.parse().ok())?,
        wrap: match wrap {
            "0" => false,
            "1" => true,
            _ => return None,
        },
        zoom: zoom.parse::<u16>().ok()?.clamp(50, 200),
    })
}

fn parse_record(line: &str) -> Option<Record> {
    let [
        "tab",
        id,
        path,
        draft,
        baseline,
        bom,
        ending,
        line,
        col,
        a_line,
        a_col,
        top,
        within,
        horizontal,
    ] = fields::<14>(line)?
    else {
        return None;
    };
    let id = id.parse::<u64>().ok().filter(|id| *id < u64::MAX / 2)?;
    let path = optional(path, |text| {
        if !text.len().is_multiple_of(2) || !text.is_ascii() {
            return None;
        }
        let bytes: Vec<u8> = text
            .as_bytes()
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok())
            .collect::<Option<_>>()?;
        platform::path_from_bytes(bytes).filter(|path| path.is_absolute())
    })?;
    let draft = optional(draft, |blob| parse_blob(blob, "draft-"))?;
    let baseline = optional(baseline, |blob| parse_blob(blob, "baseline-"))?;
    let format = match (draft.is_some(), bom, ending) {
        (false, "-", "-") => None,
        (true, "0" | "1", ending) => Some(DraftFormat {
            bom: bom == "1",
            preferred_ending: match ending {
                "lf" => Ending::Lf,
                "crlf" => Ending::CrLf,
                "cr" => Ending::Cr,
                _ => return None,
            },
        }),
        _ => return None,
    };
    if baseline.is_some() && (draft.is_none() || path.is_none()) {
        return None;
    }
    let positive = |value: &str| {
        value
            .parse::<f32>()
            .ok()
            .filter(|number| number.is_finite() && *number >= 0.0)
    };
    Some(Record {
        id,
        path,
        files: Files { draft, baseline },
        format,
        view: View {
            cursor: Cursor {
                position: Position {
                    line: line.parse().ok()?,
                    column: col.parse().ok()?,
                },
                selection: match (a_line, a_col) {
                    ("-", "-") => None,
                    _ => Some(Position {
                        line: a_line.parse().ok()?,
                        column: a_col.parse().ok()?,
                    }),
                },
            },
            scroll: Scroll {
                line: top.parse().ok()?,
                vertical: positive(within)?,
                horizontal: positive(horizontal)?,
            },
        },
    })
}

fn fields<const N: usize>(line: &str) -> Option<[&str; N]> {
    let mut parts = line.split('\t');
    let mut fields = [""; N];
    for field in &mut fields {
        *field = parts.next()?;
    }
    parts.next().is_none().then_some(fields)
}

fn optional<T>(text: &str, decode: impl FnOnce(&str) -> Option<T>) -> Option<Option<T>> {
    if text == "-" {
        Some(None)
    } else {
        decode(text).map(Some)
    }
}

fn parse_blob(value: &str, prefix: &str) -> Option<Blob> {
    let (name, tail) = value.split_once(':')?;
    let (bytes, integrity) = tail.split_once(':')?;
    let key = name.strip_prefix(prefix)?.strip_suffix(".txt")?;
    if key.is_empty() || !key.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return None;
    }
    Some(Blob {
        name: name.into(),
        bytes: bytes.parse().ok()?,
        integrity: u64::from_str_radix(integrity, 16).ok()?,
    })
}

fn regular_file(path: &Path) -> io::Result<fs::Metadata> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.file_type().is_file() {
        return Err(invalid("A recovery file was not a regular file."));
    }
    Ok(metadata)
}

fn read_blob(current: &Path, blob: &Blob) -> io::Result<Vec<u8>> {
    let path = current.join(&blob.name);
    if regular_file(&path)?.len() != blob.bytes {
        return Err(invalid("A recovery copy is incomplete."));
    }
    let bytes = fs::read(path)?;
    if bytes.len() as u64 != blob.bytes || fingerprint(INTEGRITY_SEED, &bytes) != blob.integrity {
        return Err(invalid(
            "A recovery copy is damaged or changed during reading.",
        ));
    }
    Ok(bytes)
}

fn reusable_blob(current: &Path, blob: &Blob, verify: bool) -> bool {
    let path = current.join(&blob.name);
    if !regular_file(&path).is_ok_and(|metadata| metadata.len() == blob.bytes) {
        return false;
    }
    if !verify {
        return true;
    }
    let verify = || -> io::Result<bool> {
        let mut file = File::open(path)?;
        let mut buffer = [0; 32 * 1024];
        let mut integrity = INTEGRITY_SEED;
        let mut remaining = blob.bytes;
        while remaining > 0 {
            let count = remaining.min(buffer.len() as u64) as usize;
            file.read_exact(&mut buffer[..count])?;
            integrity = fingerprint(integrity, &buffer[..count]);
            remaining -= count as u64;
        }
        Ok(integrity == blob.integrity && file.read(&mut buffer[..1])? == 0)
    };
    verify().unwrap_or(false)
}

fn label(path: Option<&Path>) -> String {
    path.map_or_else(
        || "An untitled draft".into(),
        |path| path.display().to_string(),
    )
}

fn restore_document(
    current: &Path,
    record: &Record,
) -> io::Result<(Document, Option<(String, bool)>)> {
    let mut issue = None;
    let mut document = if let (Some(draft), Some(format)) = (&record.files.draft, record.format) {
        let bytes = read_blob(current, draft)?;
        let baseline = record
            .files
            .baseline
            .as_ref()
            .and_then(|blob| read_blob(current, blob).ok());
        let conflict = record.path.as_ref().is_some_and(|path| {
            baseline
                .as_ref()
                .is_none_or(|baseline| !same_file_contents(path, baseline))
        });
        let document =
            Document::recover_draft(record.path.clone(), bytes, baseline, conflict, format)
                .map_err(invalid)?;
        if !document.baseline_valid() {
            issue = Some((
                format!(
                    "The save baseline for {} is unavailable. Its draft was recovered. Use Save As to a different path.",
                    label(record.path.as_deref())
                ),
                true,
            ));
        } else if conflict {
            issue = Some((
                format!(
                    "{} changed or is unavailable. Its draft was recovered. Use Save As to keep it.",
                    label(record.path.as_deref())
                ),
                false,
            ));
        }
        document
    } else if let Some(path) = &record.path {
        let original = platform::open_path(path)?;
        let bytes = platform::read(&original)?;
        Document::from_owned_bytes(original, bytes).map_err(invalid)?
    } else {
        Document::default()
    };
    document.restore_view(record.view.cursor, record.view.scroll);
    Ok((document, issue))
}

fn same_file_contents(path: &Path, baseline: &[u8]) -> bool {
    let matches = || -> io::Result<bool> {
        if platform::open_path(path)? != path {
            return Ok(false);
        }
        let mut file = File::open(path)?;
        if file.metadata()?.len() != baseline.len() as u64 {
            return Ok(false);
        }
        let mut buf = [0; 32 * 1024];
        for expected in baseline.chunks(buf.len()) {
            let actual = &mut buf[..expected.len()];
            file.read_exact(actual)?;
            if actual != expected {
                return Ok(false);
            }
        }
        Ok(file.read(&mut buf[..1])? == 0)
    };
    matches().unwrap_or(false)
}

fn invalid(error: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::widget::text_editor::{Action, Edit};

    fn fixture() -> (tempfile::TempDir, Store) {
        let root = tempfile::tempdir().unwrap();
        let store = Store::acquire(root.path().join("recovery")).unwrap();
        (root, store)
    }

    fn settings() -> SessionView {
        SessionView {
            active: Some(8),
            wrap: false,
            zoom: 135,
        }
    }

    fn draft(text: &str) -> Document {
        let mut document = Document::default();
        document
            .perform(Action::Edit(Edit::Paste(std::sync::Arc::new(text.into()))))
            .unwrap();
        document
    }

    #[test]
    fn round_trips_tabs_views_and_reuses_files_for_view_only_updates() {
        let (root, store) = fixture();
        let folder = root.path().canonicalize().unwrap();
        let path = folder.join("Київ 📝.txt");
        fs::write(&path, "Київ\nold").unwrap();
        let mut untitled = draft("draft 📄\nsecond line");
        let cursor = Cursor {
            position: Position { line: 1, column: 2 },
            selection: Some(Position { line: 0, column: 1 }),
        };
        let scroll = Scroll {
            line: 1,
            vertical: 3.25,
            horizontal: 15.0,
        };
        untitled.restore_view(cursor, scroll);
        let clean = Document::from_bytes(path.clone(), "Київ\nold".as_bytes()).unwrap();
        let save = |cache: &Cache| {
            store
                .save(
                    settings(),
                    vec![TabSnapshot::new(8, &untitled), TabSnapshot::new(3, &clean)],
                    cache,
                    false,
                )
                .unwrap()
        };
        let first = save(&Cache::default());
        let second = save(&first.cache);
        assert_eq!(
            first.cache.blobs().collect::<Vec<_>>(),
            second.cache.blobs().collect::<Vec<_>>()
        );
        assert_eq!(second.cache.blobs().count(), 1);
        fs::write(&path, "updated on disk").unwrap();
        let restored = store.start(true);
        assert!(restored.warning.is_none());
        let view = restored.view.unwrap();
        assert_eq!((view.active, view.wrap, view.zoom), (Some(8), false, 135));
        assert_eq!(
            restored.tabs.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
            [8, 3]
        );
        assert_eq!(restored.tabs[0].1.content().cursor(), cursor);
        assert_eq!(restored.tabs[0].1.bookmark(), scroll);
        assert!(restored.tabs[0].1.is_dirty());
        assert!(!restored.tabs[0].1.can_undo());
        assert_eq!(restored.tabs[0].1.text(), "draft 📄\nsecond line");
        assert_eq!(restored.tabs[1].1.path(), Some(path.as_path()));
        assert_eq!(restored.tabs[1].1.text(), "updated on disk");
        assert!(!restored.tabs[1].1.is_dirty());
    }

    #[test]
    fn dirty_path_preserves_bom_mixed_endings_and_the_original_conflict_baseline() {
        let (root, store) = fixture();
        let path = root.path().canonicalize().unwrap().join("Нотатки.txt");
        let original = "\u{feff}а\r\nб\rв\n";
        fs::write(&path, original).unwrap();
        let mut document = Document::from_bytes(path.clone(), original.as_bytes()).unwrap();
        document.perform(Action::Edit(Edit::Insert('X'))).unwrap();
        let expected = document.bytes();
        store
            .save(
                settings(),
                vec![TabSnapshot::new(8, &document)],
                &Cache::default(),
                false,
            )
            .unwrap();
        fs::write(&path, b"external").unwrap();
        let restore = store.start(true);
        assert!(restore.warning.as_ref().unwrap().contains("Save As"));
        let file = &restore.tabs[0].1;
        assert!(file.recovered_conflict());
        assert_eq!(file.saved_bytes(), original.as_bytes());
        assert_eq!(file.bytes(), expected);
        assert_eq!(fs::read(&path).unwrap(), b"external");
        fs::remove_file(&path).unwrap();
        let restore = store.start(true);
        assert_eq!(restore.tabs[0].1.bytes(), expected);
        assert!(!path.exists());
    }

    #[test]
    fn draft_distinguishes_a_leading_unicode_character_from_a_file_bom() {
        let (_root, store) = fixture();
        let untitled = draft("\u{feff}draft\nnext");
        store
            .save(
                settings(),
                vec![TabSnapshot::new(8, &untitled)],
                &Cache::default(),
                false,
            )
            .unwrap();
        let restored = store.start(true);
        let document = &restored.tabs[0].1;
        assert!(!document.has_bom());
        assert_eq!(document.text(), untitled.text());
        assert_eq!(document.bytes(), untitled.bytes());
    }

    #[test]
    fn final_commit_repairs_a_cached_draft_damaged_while_the_editor_is_open() {
        let (_root, store) = fixture();
        let document = draft("only copy");
        let save = |cache: &Cache, verify| {
            store
                .save(
                    settings(),
                    vec![TabSnapshot::new(8, &document)],
                    cache,
                    verify,
                )
                .unwrap()
        };
        let initial = save(&Cache::default(), false);
        let damaged = store
            .current()
            .join(&initial.cache.blobs().next().unwrap().name);
        fs::write(&damaged, b"corrupted").unwrap();
        let final_commit = save(&initial.cache, true);
        assert!(final_commit.durable && !damaged.exists());
        assert_eq!(store.start(true).tabs[0].1.text(), "only copy");
    }

    #[test]
    fn corrupt_drafts_are_preserved_and_unaffected_tabs_still_restore() {
        let (_root, store) = fixture();
        let commit = store
            .save(
                settings(),
                vec![
                    TabSnapshot::new(8, &draft("first")),
                    TabSnapshot::new(9, &draft("second")),
                ],
                &Cache::default(),
                false,
            )
            .unwrap();
        let corrupt = store
            .current()
            .join(&commit.cache.0[&8].files.draft.as_ref().unwrap().name);
        fs::write(&corrupt, b"bogus").unwrap(); // same length, different bytes
        fs::write(
            store.current().join("draft-interrupted.txt"),
            b"only surviving copy",
        )
        .unwrap();
        let restored = store.start(true);
        assert_eq!(restored.tabs.len(), 1);
        assert_eq!(restored.tabs[0].1.text(), "second");
        assert!(restored.warning.unwrap().contains("preserved"));
        let archive = fs::read_dir(&store.root)
            .unwrap()
            .flatten()
            .find(|item| item.file_name().to_string_lossy().starts_with("preserved-"))
            .unwrap();
        let rescued = archive.path().join("session/draft-interrupted.txt");
        assert_eq!(fs::read(&rescued).unwrap(), b"only surviving copy");
        assert!(store.clean(&Cache::default()).unwrap().is_none());
        assert!(rescued.exists());
    }

    #[test]
    fn interrupted_or_unsupported_manifest_never_replaces_the_last_good_commit() {
        let (_root, store) = fixture();
        let original = store
            .save(
                settings(),
                vec![TabSnapshot::new(8, &draft("known good"))],
                &Cache::default(),
                false,
            )
            .unwrap();
        let mut oversized = TabSnapshot::new(8, &draft("new"));
        oversized.path = Some(PathBuf::from("a".repeat(9 * 1024 * 1024)));
        oversized.revision += 1;
        assert!(
            store
                .save(settings(), vec![oversized], &original.cache, false)
                .is_err()
        );
        assert_eq!(store.start(true).tabs[0].1.text(), "known good");

        fs::write(
            store.current().join(MANIFEST),
            "mono.notepad recovery 999\n",
        )
        .unwrap();
        let restored = store.start(true);
        assert!(restored.tabs.is_empty());
        assert!(restored.warning.unwrap().contains("unsupported"));
        assert!(!store.current().exists());
    }

    #[test]
    fn lease_prevents_a_second_instance_from_saving_or_cleaning() {
        let (_root, store) = fixture();
        assert_eq!(
            Store::acquire(store.root.clone()).unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
        let commit = store
            .save(
                settings(),
                vec![TabSnapshot::new(8, &draft("owned"))],
                &Cache::default(),
                false,
            )
            .unwrap();
        assert!(store.current().exists());
        assert!(store.clean(&commit.cache).unwrap().is_none());
        let root = store.root.clone();
        drop(store);
        assert!(Store::acquire(root).is_ok());
    }

    #[test]
    fn cleanup_preserves_a_new_unreferenced_draft() {
        let (_root, store) = fixture();
        let commit = store
            .save(
                settings(),
                vec![TabSnapshot::new(8, &draft("regular"))],
                &Cache::default(),
                false,
            )
            .unwrap();
        fs::write(store.current().join("draft-unknown.txt"), b"keep").unwrap();
        let note = store.clean(&commit.cache).unwrap().unwrap();
        assert!(note.contains("preserved"));
        assert!(!store.current().exists());
    }
}
