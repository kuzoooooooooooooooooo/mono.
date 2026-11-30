use std::{
    fmt,
    io::{self, Write},
    ops::Range,
    sync::Arc,
};

const BOM: &[u8] = b"\xef\xbb\xbf";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncodingError {
    InvalidUtf8,
    NullCharacter,
}

impl fmt::Display for EncodingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidUtf8 => "This file is not valid UTF-8.",
            Self::NullCharacter => "Text containing NUL characters is unsupported.",
        })
    }
}

impl std::error::Error for EncodingError {}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ending {
    Lf,
    CrLf,
    Cr,
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Buffer {
    pub(super) text: Arc<String>,
    pub(super) endings: Endings,
}

#[derive(Clone, PartialEq, Eq)]
pub(super) enum Endings {
    Uniform(Ending, usize),
    Mixed(Arc<Vec<Ending>>),
}

impl Endings {
    fn uniform(ending: Ending, count: usize) -> Self {
        Self::Uniform(if count == 0 { Ending::Lf } else { ending }, count)
    }

    fn new(endings: Vec<Ending>) -> Self {
        let first = endings.first().copied().unwrap_or(Ending::Lf);
        if endings.iter().all(|ending| *ending == first) {
            Self::Uniform(first, endings.len())
        } else {
            Self::Mixed(Arc::new(endings))
        }
    }

    pub(super) fn len(&self) -> usize {
        match self {
            Self::Uniform(_, count) => *count,
            Self::Mixed(values) => values.len(),
        }
    }

    pub(super) fn iter(
        &self,
        range: Range<usize>,
    ) -> impl DoubleEndedIterator<Item = Ending> + ExactSizeIterator + '_ {
        range.map(|index| match self {
            Self::Uniform(ending, _) => *ending,
            Self::Mixed(values) => values[index],
        })
    }

    pub(super) fn splice(&self, at: usize, removed: usize, inserted: &[Ending]) -> Self {
        if let Self::Uniform(ending, count) = self
            && inserted.iter().all(|item| item == ending)
        {
            return Self::uniform(*ending, count - removed + inserted.len());
        }
        let mut values = Vec::with_capacity(self.len() - removed + inserted.len());
        values.extend(self.iter(0..at));
        values.extend_from_slice(inserted);
        values.extend(self.iter(at + removed..self.len()));
        Self::new(values)
    }
}

impl Buffer {
    pub(super) fn parse(text: &str) -> Self {
        if !text.contains('\r') {
            return Self::from_lf(text.to_owned());
        }
        let mut normalized = String::with_capacity(text.len());
        let mut endings = Vec::new();
        let mut start = 0;

        while let Some(relative) = text[start..].find(['\r', '\n']) {
            let end = start + relative;
            normalized.push_str(&text[start..end]);
            normalized.push('\n');

            let (ending, width) = match &text[end..] {
                rest if rest.starts_with("\r\n") => (Ending::CrLf, 2),
                rest if rest.starts_with('\r') => (Ending::Cr, 1),
                _ => (Ending::Lf, 1),
            };
            endings.push(ending);
            start = end + width;
        }

        normalized.push_str(&text[start..]);
        Self {
            text: Arc::new(normalized),
            endings: Endings::new(endings),
        }
    }

    fn from_lf(text: String) -> Self {
        let count = newline_count(text.as_bytes());
        Self {
            text: Arc::new(text),
            endings: Endings::Uniform(Ending::Lf, count),
        }
    }

    pub(super) fn decode(bytes: Vec<u8>) -> Result<(Self, bool), EncodingError> {
        let has_bom = bytes.starts_with(BOM);
        Self::decode_with_bom(bytes, has_bom).map(|buffer| (buffer, has_bom))
    }

    pub(super) fn decode_with_bom(
        mut bytes: Vec<u8>,
        has_bom: bool,
    ) -> Result<Self, EncodingError> {
        if has_bom {
            if !bytes.starts_with(BOM) {
                return Err(EncodingError::InvalidUtf8);
            }
            bytes.drain(..BOM.len());
        }
        let text = String::from_utf8(bytes).map_err(|_| EncodingError::InvalidUtf8)?;
        if text.contains('\0') {
            return Err(EncodingError::NullCharacter);
        }
        let buffer = if text.contains('\r') {
            Self::parse(&text)
        } else {
            Self::from_lf(text)
        };
        Ok(buffer)
    }

    pub(super) fn encode(&self, has_bom: bool) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(self.text.len() + usize::from(has_bom) * BOM.len());
        self.write_encoded(has_bom, &mut bytes)
            .expect("writing to a Vec");
        bytes
    }

    pub(super) fn write_encoded(&self, has_bom: bool, output: &mut impl Write) -> io::Result<()> {
        if has_bom {
            output.write_all(BOM)?;
        }
        if matches!(self.endings, Endings::Uniform(Ending::Lf, _)) {
            return output.write_all(self.text.as_bytes());
        }
        let mut lines = self.text.split('\n');
        output.write_all(lines.next().unwrap_or_default().as_bytes())?;
        for (ending, line) in self.endings.iter(0..self.endings.len()).zip(lines) {
            output.write_all(match ending {
                Ending::Lf => b"\n",
                Ending::CrLf => b"\r\n",
                Ending::Cr => b"\r",
            })?;
            output.write_all(line.as_bytes())?;
        }
        Ok(())
    }

    pub(super) fn preferred_ending(&self) -> Ending {
        self.endings
            .iter(0..self.endings.len())
            .next()
            .unwrap_or(Ending::CrLf)
    }

    pub(super) fn lines(&self) -> usize {
        self.endings.len() + 1
    }

    pub(super) fn byte_size(&self) -> usize {
        self.text.len() + self.endings.len()
    }

    pub(super) fn replaced(
        &self,
        ranges: impl Iterator<Item = Range<usize>>,
        replacement: &str,
        preferred: Ending,
    ) -> Self {
        let mut text = String::with_capacity(self.text.len());
        let mut endings = Vec::with_capacity(self.endings.len());
        let replacement_lines = newline_count(replacement.as_bytes());
        let mut byte = 0;
        let mut ending_index = 0;
        for range in ranges {
            let before = &self.text[byte..range.start];
            let unchanged_end = ending_index + newline_count(before.as_bytes());
            text.push_str(before);
            endings.extend(self.endings.iter(ending_index..unchanged_end));

            let matched = &self.text[range.clone()];
            text.push_str(replacement);
            let replaced_lines = newline_count(matched.as_bytes());
            if matched == replacement {
                endings.extend(
                    self.endings
                        .iter(unchanged_end..unchanged_end + replaced_lines),
                );
            } else {
                endings.extend(std::iter::repeat_n(preferred, replacement_lines));
            }
            ending_index = unchanged_end + replaced_lines;
            byte = range.end;
        }
        text.push_str(&self.text[byte..]);
        endings.extend(self.endings.iter(ending_index..self.endings.len()));
        prevent_joined_endings(&text, &mut endings);
        Self {
            text: Arc::new(text),
            endings: Endings::new(endings),
        }
    }

    pub(super) fn edited(&self, text: String, caret_byte: usize, preferred: Ending) -> Self {
        // Iced edits a contiguous range and leaves the caret at the end of the
        // replacement. Use that boundary to keep the suffix's existing line endings.
        // This distinguishes inserting a newline before a blank line from inserting
        // it after that line, even when both changes produce identical strings.
        let old = self.text.as_bytes();
        let new = text.as_bytes();
        let tail = &new[caret_byte..];
        let suffix = if old.ends_with(tail) {
            tail.len()
        } else {
            old.iter()
                .rev()
                .zip(new.iter().rev())
                .take_while(|(a, b)| a == b)
                .count()
        };
        let prefix = old[..old.len() - suffix]
            .iter()
            .zip(&new[..new.len() - suffix])
            .take_while(|(a, b)| a == b)
            .count();

        let leading = newline_count(&old[..prefix]);
        let trailing = newline_count(&new[new.len() - suffix..]);
        let inserted = newline_count(&new[prefix..new.len() - suffix]);
        if let Endings::Uniform(ending, _) = self.endings
            && (inserted == 0 || preferred == ending)
        {
            return Self {
                text: Arc::new(text),
                endings: Endings::uniform(ending, leading + inserted + trailing),
            };
        }
        let mut endings = Vec::with_capacity(leading + inserted + trailing);
        endings.extend(self.endings.iter(0..leading));
        endings.extend(std::iter::repeat_n(preferred, inserted));
        endings.extend(
            self.endings
                .iter(self.endings.len() - trailing..self.endings.len()),
        );

        prevent_joined_endings(&text, &mut endings);

        Self {
            text: Arc::new(text),
            endings: Endings::new(endings),
        }
    }
}

fn prevent_joined_endings(text: &str, endings: &mut [Ending]) {
    let mut previous = None;
    for (line, ending) in text.split('\n').zip(endings) {
        // Joining a lone CR to a lone LF would encode one CRLF and
        // collapse the intervening blank line when the file is reopened.
        if line.is_empty() && previous == Some(Ending::Cr) && *ending == Ending::Lf {
            *ending = Ending::CrLf;
        }
        previous = Some(*ending);
    }
}

fn newline_count(bytes: &[u8]) -> usize {
    bytes.iter().filter(|&&byte| byte == b'\n').count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_a_blank_line_that_would_otherwise_encode_as_one_crlf() {
        let original = Buffer::parse("a\rb\nc");
        let edited = original.edited("a\n\nc".into(), 2, Ending::Cr);
        assert_eq!(edited.encode(false), b"a\r\r\nc");
        assert_eq!(Buffer::parse("a\r\r\nc").text, edited.text);
    }
}
