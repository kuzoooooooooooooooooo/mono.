use std::{fmt, ops::Range};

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
pub(super) enum Ending {
    Lf,
    CrLf,
    Cr,
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Buffer {
    pub(super) text: String,
    endings: Vec<Ending>,
}

impl Buffer {
    pub(super) fn parse(text: &str) -> Self {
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
            text: normalized,
            endings,
        }
    }

    pub(super) fn decode(bytes: &[u8]) -> Result<(Self, bool), EncodingError> {
        let (body, has_bom) = bytes
            .strip_prefix(BOM)
            .map_or((bytes, false), |body| (body, true));
        let text = std::str::from_utf8(body).map_err(|_| EncodingError::InvalidUtf8)?;
        if text.contains('\0') {
            return Err(EncodingError::NullCharacter);
        }
        Ok((Self::parse(text), has_bom))
    }

    pub(super) fn encode(&self, has_bom: bool) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(self.text.len() + usize::from(has_bom) * BOM.len());
        if has_bom {
            bytes.extend_from_slice(BOM);
        }

        let mut lines = self.text.split('\n');
        bytes.extend_from_slice(lines.next().unwrap_or_default().as_bytes());
        for (ending, line) in self.endings.iter().zip(lines) {
            bytes.extend_from_slice(match ending {
                Ending::Lf => b"\n",
                Ending::CrLf => b"\r\n",
                Ending::Cr => b"\r",
            });
            bytes.extend_from_slice(line.as_bytes());
        }
        bytes
    }

    pub(super) fn preferred_ending(&self) -> Ending {
        self.endings.first().copied().unwrap_or(Ending::CrLf)
    }

    pub(super) fn lines(&self) -> usize {
        self.endings.len() + 1
    }

    pub(super) fn byte_size(&self) -> usize {
        self.text.len() + self.endings.len()
    }

    pub(super) fn replaced(
        &self,
        ranges: &[Range<usize>],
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
            endings.extend_from_slice(&self.endings[ending_index..unchanged_end]);

            let matched = &self.text[range.clone()];
            text.push_str(replacement);
            let replaced_lines = newline_count(matched.as_bytes());
            if matched == replacement {
                endings.extend_from_slice(
                    &self.endings[unchanged_end..unchanged_end + replaced_lines],
                );
            } else {
                endings.extend(std::iter::repeat_n(preferred, replacement_lines));
            }
            ending_index = unchanged_end + replaced_lines;
            byte = range.end;
        }
        text.push_str(&self.text[byte..]);
        endings.extend_from_slice(&self.endings[ending_index..]);
        prevent_joined_endings(&text, &mut endings);
        Self { text, endings }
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
        let mut endings = Vec::with_capacity(leading + inserted + trailing);
        endings.extend_from_slice(&self.endings[..leading]);
        endings.extend(std::iter::repeat_n(preferred, inserted));
        endings.extend_from_slice(&self.endings[self.endings.len() - trailing..]);

        prevent_joined_endings(&text, &mut endings);

        Self { text, endings }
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
