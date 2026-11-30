use std::ops::Range;

use caseless::Caseless;
use memchr::memmem::Finder;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    pub case_sensitive: bool,
    pub whole_word: bool,
}

#[derive(Default)]
pub struct Results {
    pub ranges: Vec<Range<usize>>,
    pub current: Option<usize>,
    folded: Option<Folded>,
}

impl Results {
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn update(&mut self, text: &str, query: &str, options: Options, caret: usize) {
        self.ranges.clear();
        self.current = None;
        if query.is_empty() {
            return;
        }

        if options.case_sensitive {
            collect(text, text, query, options, Some, &mut self.ranges);
        } else {
            let query = caseless::default_case_fold_str(query);
            let folded = self.folded.get_or_insert_with(|| Folded::new(text));
            collect(
                text,
                &folded.text,
                &query,
                options,
                |offset| folded.original(offset),
                &mut self.ranges,
            );
        }
        if !self.ranges.is_empty() {
            let first = self.ranges.partition_point(|range| range.end <= caret);
            self.current = Some(first % self.ranges.len());
        }
    }

    pub fn step(&mut self, backward: bool) {
        if let Some(index) = self.current {
            let count = self.ranges.len();
            self.current = Some((index + if backward { count - 1 } else { 1 }) % count);
        }
    }

    pub fn active(&self) -> Option<&Range<usize>> {
        self.current.and_then(|index| self.ranges.get(index))
    }
}

fn collect(
    original: &str,
    haystack: &str,
    needle: &str,
    options: Options,
    offset: impl Fn(usize) -> Option<usize>,
    matches: &mut Vec<Range<usize>>,
) {
    let finder = Finder::new(needle);
    let mut from = 0;
    while let Some(found) = finder.find(&haystack.as_bytes()[from..]) {
        let start = from + found;
        let end = start + needle.len();
        if let (Some(original_start), Some(original_end)) = (offset(start), offset(end))
            && (!options.whole_word || word_boundaries(original, original_start..original_end))
        {
            matches.push(original_start..original_end);
            from = end;
        } else {
            // An invalid partial fold or a non-word match can overlap a valid match.
            from = start
                + haystack[start..]
                    .chars()
                    .next()
                    .expect("nonempty match")
                    .len_utf8();
        }
    }
}

fn word_boundaries(text: &str, range: Range<usize>) -> bool {
    !text[..range.start]
        .chars()
        .next_back()
        .is_some_and(unicode_ident::is_xid_continue)
        && !text[range.end..]
            .chars()
            .next()
            .is_some_and(unicode_ident::is_xid_continue)
}

struct Folded {
    text: String,
    changes: Vec<FoldChange>,
}

struct FoldChange {
    folded: Range<usize>,
    original: Range<usize>,
}

impl Folded {
    fn new(text: &str) -> Self {
        if text.is_ascii() {
            return Self {
                text: text.to_ascii_lowercase(),
                changes: Vec::new(),
            };
        }
        let mut folded = String::with_capacity(text.len());
        let mut changes = Vec::new();
        for (start, ch) in text.char_indices() {
            if ch.is_ascii() {
                folded.push(ch.to_ascii_lowercase());
                continue;
            }
            let folded_start = folded.len();
            let mut scalars = std::iter::once(ch).default_case_fold();
            if let Some(first) = scalars.next() {
                folded.push(first);
            }
            let first_end = folded.len();
            folded.extend(scalars);
            if folded.len() - folded_start != ch.len_utf8() || first_end != folded.len() {
                changes.push(FoldChange {
                    folded: folded_start..folded.len(),
                    original: start..start + ch.len_utf8(),
                });
            }
        }
        Self {
            text: folded,
            changes,
        }
    }

    fn original(&self, offset: usize) -> Option<usize> {
        if !self.text.is_char_boundary(offset) {
            return None;
        }
        let i = self
            .changes
            .partition_point(|change| change.folded.start <= offset);
        let Some(change) = self.changes[..i].last() else {
            return Some(offset);
        };
        if offset == change.folded.start {
            Some(change.original.start)
        } else if offset >= change.folded.end {
            Some(change.original.end + offset - change.folded.end)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slices<'a>(source: &'a str, query: &str, options: Options) -> Vec<&'a str> {
        let mut results = Results::default();
        results.update(source, query, options, 0);
        results
            .ranges
            .into_iter()
            .map(|range| &source[range])
            .collect()
    }

    #[test]
    fn sensitive_and_insensitive_matching_preserve_utf8_offsets() {
        let text = "🙂 Київ, КИЇВ. Київе";
        assert_eq!(
            slices(
                text,
                "Київ",
                Options {
                    case_sensitive: true,
                    whole_word: false
                }
            ),
            ["Київ", "Київ"]
        );
        assert_eq!(
            slices(text, "київ", Options::default()),
            ["Київ", "КИЇВ", "Київ"]
        );
    }

    #[test]
    fn full_case_folding_maps_expansions_and_rejects_partial_scalars() {
        assert_eq!(
            slices("🙂 Straße STRASSE", "strasse", Options::default()),
            ["Straße", "STRASSE"]
        );
        assert_eq!(slices("sß ßs", "ss", Options::default()), ["ß", "ß"]);
        assert_eq!(slices("ß", "s", Options::default()), Vec::<&str>::new());
        assert_eq!(slices("İ I ς σ Σ", "i\u{307}", Options::default()), ["İ"]);
        assert_eq!(
            slices("İ I ς σ Σ", "σ", Options::default()),
            ["ς", "σ", "Σ"]
        );
    }

    #[test]
    fn recognizes_word_continuations_including_marks_and_underscores() {
        let word = Options {
            whole_word: true,
            ..Options::default()
        };
        assert_eq!(
            slices("кіт кіт_2 (КІТ) кіт\u{301} дикийкіт", "кіт", word),
            ["кіт", "КІТ"]
        );
    }

    #[test]
    fn matches_are_nonoverlapping_and_navigation_wraps_both_ways() {
        let mut results = Results::default();
        results.update("aaaaa", "aa", Options::default(), 0);
        assert_eq!(results.ranges, [0..2, 2..4]);
        results.step(true);
        assert_eq!(results.active(), Some(&(2..4)));
        results.step(false);
        assert_eq!(results.active(), Some(&(0..2)));
        for query in ["", "no match"] {
            results.update("aaaaa", query, Options::default(), 0);
            results.step(false);
            assert!(results.ranges.is_empty());
            assert_eq!(results.active(), None);
        }
    }
}
