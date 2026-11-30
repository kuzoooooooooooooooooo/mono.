use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub fn pick_file(window: &dyn iced::window::Window) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_parent(window)
        .set_title("Open text file")
        .add_filter("Text files", &["txt"])
        .add_filter("All files", &["*"])
        .pick_file()
}

pub fn pick_save_path(
    window: &dyn iced::window::Window,
    current: Option<&Path>,
) -> Option<PathBuf> {
    let mut dialog = rfd::FileDialog::new()
        .set_parent(window)
        .set_title("Save text file")
        .add_filter("Text files", &["txt"])
        .add_filter("All files", &["*"]);

    if let Some(path) = current {
        if let Some(name) = path.file_name() {
            dialog = dialog.set_file_name(name.to_string_lossy());
        }
        if let Some(directory) = path.parent() {
            dialog = dialog.set_directory(directory);
        }
    } else {
        dialog = dialog.set_file_name("Untitled.txt");
    }

    dialog.save_file()
}

pub fn open_path(path: &Path) -> io::Result<PathBuf> {
    let path = path.canonicalize()?;
    if !path.is_file() {
        return Err(io::Error::other("Choose a regular file."));
    }
    Ok(path)
}

pub fn save_path(path: &Path) -> io::Result<PathBuf> {
    if path.try_exists()? {
        return open_path(path);
    }

    let directory = path
        .parent()
        .ok_or_else(|| io::Error::other("The file needs a parent directory."))?
        .canonicalize()?;
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::other("The file needs a name."))?;
    Ok(directory.join(name))
}

pub fn save(path: &Path, bytes: &[u8], original: Option<&[u8]>) -> io::Result<()> {
    let directory = path
        .parent()
        .ok_or_else(|| io::Error::other("The file needs a parent directory."))?;
    let mut temp = tempfile::NamedTempFile::new_in(directory)?;
    temp.write_all(bytes)?;

    if let Some(original) = original {
        let current = read(path).map_err(|error| {
            if error.kind() == io::ErrorKind::NotFound {
                io::Error::other("The file was removed or renamed on disk. Use Save As.")
            } else {
                error
            }
        })?;
        if current != original {
            return Err(io::Error::other(
                "The file changed on disk. Use Save As to keep both versions.",
            ));
        }
        let permissions = fs::metadata(path)?.permissions();
        if permissions.readonly() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "The destination file is read-only.",
            ));
        }
        temp.as_file().set_permissions(permissions)?;
        temp.as_file().sync_all()?;
        temp.persist(path).map_err(|error| error.error)?;
    } else {
        temp.as_file().sync_all()?;
        temp.persist_noclobber(path).map_err(|error| error.error)?;
    }

    Ok(())
}

pub fn read(path: &Path) -> io::Result<Vec<u8>> {
    if !fs::metadata(path)?.is_file() {
        return Err(io::Error::other("Choose a regular file."));
    }
    fs::read(path)
}

#[cfg(windows)]
pub fn friendly_path(path: &Path) -> PathBuf {
    let Some(path_str) = path.to_str() else {
        return path.to_owned();
    };
    if let Some(unc) = path_str.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{unc}"));
    }
    if let Some(drive) = path_str.strip_prefix(r"\\?\")
        && drive.as_bytes().get(1) == Some(&b':')
    {
        return PathBuf::from(drive);
    }
    path.to_owned()
}

#[cfg(not(windows))]
pub fn friendly_path(path: &Path) -> PathBuf {
    path.to_owned()
}

#[cfg(windows)]
pub fn reveal(path: &Path) -> io::Result<()> {
    use std::os::windows::process::CommandExt;

    // Explorer expects the comma and the quoted filename in one verb argument.
    let mut argument = std::ffi::OsString::from("/select,\"");
    argument.push(friendly_path(path));
    argument.push("\"");
    std::process::Command::new("explorer.exe")
        .raw_arg(argument)
        .spawn()?;
    Ok(())
}

#[cfg(not(windows))]
pub fn reveal(path: &Path) -> io::Result<()> {
    let directory = path
        .parent()
        .ok_or_else(|| io::Error::other("The file needs a parent directory."))?;
    // Reap the desktop opener without blocking the editor.
    let mut child = std::process::Command::new("xdg-open")
        .arg(directory)
        .spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

pub fn preferences_path() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        absolute_env("LOCALAPPDATA").or_else(|| absolute_env("APPDATA"))
    } else {
        absolute_env("XDG_CONFIG_HOME")
            .or_else(|| absolute_env("HOME").map(|home| home.join(".config")))
    }?;
    let directory = if cfg!(windows) {
        "mono.notepad"
    } else {
        "mono-notepad"
    };
    Some(base.join(directory).join("preferences.conf"))
}

pub(crate) fn recovery_path(preferences: &Path) -> Option<PathBuf> {
    if cfg!(windows) {
        absolute_env("LOCALAPPDATA")
            .map(|base| base.join("mono.notepad").join("recovery"))
            .or_else(|| preferences.parent().map(|folder| folder.join("recovery")))
    } else {
        absolute_env("XDG_STATE_HOME")
            .or_else(|| absolute_env("HOME").map(|home| home.join(".local/state")))
            .map(|base| base.join("mono-notepad").join("recovery"))
            .or_else(|| preferences.parent().map(|folder| folder.join("recovery")))
    }
}

#[cfg(windows)]
pub(crate) fn path_bytes(path: &Path) -> Vec<u8> {
    use std::os::windows::ffi::OsStrExt;
    path.as_os_str()
        .encode_wide()
        .flat_map(u16::to_le_bytes)
        .collect()
}

#[cfg(windows)]
pub(crate) fn path_from_bytes(bytes: Vec<u8>) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    if !bytes.len().is_multiple_of(2) {
        return None;
    }
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .copied()
        .map(u16::from_le_bytes)
        .collect();
    (!units.contains(&0)).then(|| PathBuf::from(std::ffi::OsString::from_wide(&units)))
}

#[cfg(unix)]
pub(crate) fn path_bytes(path: &Path) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    path.as_os_str().as_bytes().to_vec()
}

#[cfg(unix)]
pub(crate) fn path_from_bytes(bytes: Vec<u8>) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    (!bytes.contains(&0)).then(|| PathBuf::from(std::ffi::OsString::from_vec(bytes)))
}

fn absolute_env(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

#[cfg(windows)]
mod windows_appearance;
#[cfg(windows)]
pub use windows_appearance::{appearance_changes, system_is_light};

#[cfg(not(windows))]
pub fn system_is_light() -> bool {
    false
}

#[cfg(not(windows))]
pub fn appearance_changes() -> iced::Subscription<bool> {
    iced::Subscription::none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_new_file_and_updates_existing_file() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("memo.txt");
        save(&path, b"first", None).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"first");
        save(&path, b"second", Some(b"first")).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"second");
    }

    #[test]
    fn refuses_to_replace_externally_modified_file() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("memo.txt");
        fs::write(&path, b"external change").unwrap();
        assert!(save(&path, b"editor version", Some(b"original")).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"external change");
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
    }

    #[test]
    fn refuses_to_clobber_an_unexpected_destination() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("memo.txt");
        fs::write(&path, b"new external file").unwrap();
        assert!(save(&path, b"editor version", None).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"new external file");
    }

    #[test]
    fn refuses_to_recreate_file_removed_after_open() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("memo.txt");
        assert!(save(&path, b"editor version", Some(b"original")).is_err());
        assert!(!path.exists());
    }
}
