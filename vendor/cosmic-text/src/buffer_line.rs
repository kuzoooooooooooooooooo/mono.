#[cfg(not(feature = "std"))]
use alloc::{boxed::Box, string::String, sync::Arc, vec::Vec};
use core::{mem, ops::Range};
#[cfg(feature = "std")]
use std::sync::Arc;

use crate::{
    Align, Attrs, AttrsList, Cached, FontSystem, LayoutLine, LineEnding, ShapeLine, Shaping, Wrap,
};

#[derive(Clone)]
enum LineText {
    Owned(String),
    Shared {
        source: Arc<String>,
        start: usize,
        end: usize,
    },
}

impl core::fmt::Debug for LineText {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.as_str().fmt(f)
    }
}

impl LineText {
    fn shared(source: Arc<String>, range: Range<usize>) -> Self {
        // Validate bounds here so later reads can use the range directly.
        assert!(source.get(range.clone()).is_some(), "invalid line range");
        if range.is_empty() {
            Self::Owned(String::new())
        } else {
            Self::Shared {
                source,
                start: range.start,
                end: range.end,
            }
        }
    }

    fn as_str(&self) -> &str {
        match self {
            Self::Owned(text) => text.as_str(),
            Self::Shared { source, start, end } => &source[*start..*end],
        }
    }

    fn into_string(self) -> String {
        match self {
            Self::Owned(text) => text,
            Self::Shared { source, start, end } => String::from(&source[start..end]),
        }
    }

    fn push_str(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        if let Self::Owned(own) = self {
            own.push_str(text);
        } else {
            let mut own = String::with_capacity(self.as_str().len() + text.len());
            own.push_str(self.as_str());
            own.push_str(text);
            *self = Self::Owned(own);
        }
    }

    fn split_off(&mut self, index: usize) -> Self {
        match self {
            Self::Owned(text) => Self::Owned(text.split_off(index)),
            Self::Shared { source, start, end } => {
                let split = *start + index;
                assert!(
                    split <= *end && source.is_char_boundary(split),
                    "invalid split"
                );
                let tail = Self::shared(source.clone(), split..*end);
                if index == 0 {
                    *self = Self::Owned(String::new());
                } else {
                    *end = split;
                }
                tail
            }
        }
    }
}

#[derive(Clone, Debug)]
struct LineCache {
    shape: Cached<ShapeLine>,
    layout: Cached<Vec<LayoutLine>>,
    metadata: Option<usize>,
}

impl Default for LineCache {
    fn default() -> Self {
        Self {
            shape: Cached::Empty,
            layout: Cached::Empty,
            metadata: None,
        }
    }
}

/// A line (or paragraph) of text that is shaped and laid out
#[derive(Clone, Debug)]
pub struct BufferLine {
    text: LineText,
    ending: LineEnding,
    attrs_list: Arc<AttrsList>,
    align: Option<Align>,
    cache: Option<Box<LineCache>>,
    shaping: Shaping,
}

impl BufferLine {
    /// Create a new line with the given text and attributes list
    /// Cached shaping and layout can be done using the [`Self::shape`] and
    /// [`Self::layout`] functions
    pub fn new<T: Into<String>>(
        text: T,
        ending: LineEnding,
        attrs_list: AttrsList,
        shaping: Shaping,
    ) -> Self {
        Self::with_storage(
            LineText::Owned(text.into()),
            ending,
            Arc::new(attrs_list),
            shaping,
        )
    }

    /// Create a line backed by an immutable document slice and shared attributes.
    #[allow(clippy::missing_panics_doc)]
    pub fn from_shared(
        source: Arc<String>,
        range: Range<usize>,
        ending: LineEnding,
        attrs: Arc<AttrsList>,
        shaping: Shaping,
    ) -> Self {
        Self::with_storage(LineText::shared(source, range), ending, attrs, shaping)
    }

    fn with_storage(
        text: LineText,
        ending: LineEnding,
        attrs_list: Arc<AttrsList>,
        shaping: Shaping,
    ) -> Self {
        Self {
            text,
            ending,
            attrs_list,
            align: None,
            cache: None,
            shaping,
        }
    }

    fn cache_mut(&mut self) -> &mut LineCache {
        self.cache.get_or_insert_with(Box::default)
    }

    /// Resets the current line with new internal values.
    ///
    /// Avoids deallocating internal caches so they can be reused.
    pub fn reset_new<T: Into<String>>(
        &mut self,
        text: T,
        ending: LineEnding,
        attrs_list: AttrsList,
        shaping: Shaping,
    ) {
        self.text = LineText::Owned(text.into());
        self.ending = ending;
        self.attrs_list = Arc::new(attrs_list);
        self.align = None;
        self.shaping = shaping;
        self.reset();
    }

    /// Get current text
    pub fn text(&self) -> &str {
        self.text.as_str()
    }

    /// Set text and attributes list
    ///
    /// Will reset shape and layout if it differs from current text and attributes list.
    /// Returns true if the line was reset
    pub fn set_text<T: AsRef<str>>(
        &mut self,
        text: T,
        ending: LineEnding,
        attrs_list: AttrsList,
    ) -> bool {
        let text = text.as_ref();
        if text != self.text() || ending != self.ending || attrs_list != *self.attrs_list {
            if let LineText::Owned(own) = &mut self.text {
                own.clear();
                own.push_str(text);
            } else {
                self.text = LineText::Owned(String::from(text));
            }
            self.ending = ending;
            self.attrs_list = Arc::new(attrs_list);
            self.reset();
            true
        } else {
            false
        }
    }

    /// Consume this line, returning only its text contents as a String.
    pub fn into_text(self) -> String {
        self.text.into_string()
    }

    /// Get line ending
    pub const fn ending(&self) -> LineEnding {
        self.ending
    }

    /// Set line ending
    ///
    /// Will reset shape and layout if it differs from current line ending.
    /// Returns true if the line was reset
    pub fn set_ending(&mut self, ending: LineEnding) -> bool {
        if ending != self.ending {
            self.ending = ending;
            self.reset_shaping();
            true
        } else {
            false
        }
    }

    /// Get attributes list
    pub fn attrs_list(&self) -> &AttrsList {
        &self.attrs_list
    }

    /// Set attributes list
    ///
    /// Will reset shape and layout if it differs from current attributes list.
    /// Returns true if the line was reset
    pub fn set_attrs_list(&mut self, attrs_list: AttrsList) -> bool {
        if attrs_list == *self.attrs_list {
            return false;
        }
        self.set_shared_attrs(Arc::new(attrs_list))
    }

    /// Use a shared attributes list, retaining existing shaping when equivalent.
    pub fn set_shared_attrs(&mut self, attrs: Arc<AttrsList>) -> bool {
        let changed = *attrs != *self.attrs_list;
        self.attrs_list = attrs;
        if changed {
            self.reset_shaping();
        }
        changed
    }

    /// Get the Text alignment
    pub const fn align(&self) -> Option<Align> {
        self.align
    }

    /// Set the text alignment
    ///
    /// Will reset layout if it differs from current alignment.
    /// Setting to None will use `Align::Right` for RTL lines, and `Align::Left` for LTR lines.
    /// Returns true if the line was reset
    pub fn set_align(&mut self, align: Option<Align>) -> bool {
        if align != self.align {
            self.align = align;
            self.reset_layout();
            true
        } else {
            false
        }
    }

    /// Append line at end of this line
    ///
    /// The wrap setting of the appended line will be lost
    pub fn append(&mut self, other: &Self) {
        let len = self.text().len();
        self.text.push_str(other.text());

        // To preserve line endings, we use the one from the other line
        self.ending = other.ending();

        if other.attrs_list.defaults() != self.attrs_list.defaults() {
            // If default formatting does not match, make a new span for it
            Arc::make_mut(&mut self.attrs_list)
                .add_span(len..len + other.text().len(), &other.attrs_list.defaults());
        }

        for (other_range, attrs) in other.attrs_list.spans_iter() {
            // Add previous attrs spans
            let range = other_range.start + len..other_range.end + len;
            Arc::make_mut(&mut self.attrs_list).add_span(range, &attrs.as_attrs());
        }

        self.reset();
    }

    /// Split off new line at index
    pub fn split_off(&mut self, index: usize) -> Self {
        let text = self.text.split_off(index);
        let attrs_list = if self.attrs_list.spans_iter().next().is_none() {
            self.attrs_list.clone()
        } else {
            Arc::new(Arc::make_mut(&mut self.attrs_list).split_off(index))
        };
        self.reset();

        let mut new = Self::with_storage(text, self.ending, attrs_list, self.shaping);
        // To preserve line endings, it moves to the new line
        self.ending = LineEnding::None;
        new.align = self.align;
        new
    }

    /// Reset shaping, layout, and metadata caches
    pub fn reset(&mut self) {
        if let Some(cache) = &mut self.cache {
            cache.metadata = None;
        }
        self.reset_shaping();
    }

    /// Reset shaping and layout caches
    pub fn reset_shaping(&mut self) {
        if let Some(cache) = &mut self.cache {
            cache.shape.set_unused();
            cache.layout.set_unused();
        }
    }

    /// Reset only layout cache
    pub fn reset_layout(&mut self) {
        if let Some(cache) = &mut self.cache {
            cache.layout.set_unused();
        }
    }

    /// Release owned shaping and glyph storage when a line leaves the editor working set.
    pub(crate) fn release_layout(&mut self) {
        match &mut self.cache {
            Some(cache) if cache.metadata.is_some() => {
                cache.shape = Cached::Empty;
                cache.layout = Cached::Empty;
            }
            _ => self.cache = None,
        }
    }

    /// Estimate the live allocation size of the editor line caches.
    pub(crate) fn cache_bytes(&self) -> usize {
        let Some(cache) = self.cache.as_deref() else {
            return 0;
        };
        let shape_bytes = match &cache.shape {
            Cached::Used(shape) | Cached::Unused(shape) => {
                shape.spans.capacity() * mem::size_of::<crate::ShapeSpan>()
                    + shape
                        .spans
                        .iter()
                        .map(|span| {
                            span.words.capacity() * mem::size_of::<crate::ShapeWord>()
                                + span
                                    .words
                                    .iter()
                                    .map(|word| {
                                        word.glyphs.capacity() * mem::size_of::<crate::ShapeGlyph>()
                                    })
                                    .sum::<usize>()
                        })
                        .sum::<usize>()
            }
            Cached::Empty => 0,
        };
        let layout_bytes = match &cache.layout {
            Cached::Used(layout) | Cached::Unused(layout) => {
                layout.capacity() * mem::size_of::<LayoutLine>()
                    + layout
                        .iter()
                        .map(|row| row.glyphs.capacity() * mem::size_of::<crate::LayoutGlyph>())
                        .sum::<usize>()
            }
            Cached::Empty => 0,
        };
        mem::size_of::<LineCache>() + shape_bytes + layout_bytes
    }

    /// Shape line, will cache results
    #[allow(clippy::missing_panics_doc)]
    pub fn shape(&mut self, font_system: &mut FontSystem, tab_width: u16) -> &ShapeLine {
        if self.shape_opt().is_none() {
            let mut line = self
                .cache_mut()
                .shape
                .take_unused()
                .unwrap_or_else(ShapeLine::empty);
            line.build(
                font_system,
                self.text(),
                &self.attrs_list,
                self.shaping,
                tab_width,
            );
            let cache = self.cache_mut();
            cache.shape.set_used(line);
            cache.layout.set_unused();
        }
        self.shape_opt().expect("shape not found")
    }

    /// Get line shaping cache
    pub fn shape_opt(&self) -> Option<&ShapeLine> {
        self.cache.as_ref()?.shape.get()
    }

    /// Layout line, will cache results
    #[allow(clippy::missing_panics_doc)]
    pub fn layout(
        &mut self,
        font_system: &mut FontSystem,
        font_size: f32,
        width_opt: Option<f32>,
        wrap: Wrap,
        match_mono_width: Option<f32>,
        tab_width: u16,
    ) -> &[LayoutLine] {
        if self.layout_opt().is_none() {
            let align = self.align;
            let mut layout = self
                .cache_mut()
                .layout
                .take_unused()
                .unwrap_or_else(|| Vec::with_capacity(1));
            let shape = self.shape(font_system, tab_width);
            shape.layout_to_buffer(
                &mut font_system.shape_buffer,
                font_size,
                width_opt,
                wrap,
                align,
                &mut layout,
                match_mono_width,
            );
            self.cache_mut().layout.set_used(layout);
        }
        self.layout_opt().expect("layout not found")
    }

    /// Get line layout cache
    pub fn layout_opt(&self) -> Option<&Vec<LayoutLine>> {
        self.cache.as_ref()?.layout.get()
    }

    /// Get line metadata. This will be None if [`BufferLine::set_metadata`] has not been called
    /// after the last reset of shaping and layout caches
    pub fn metadata(&self) -> Option<usize> {
        self.cache.as_ref()?.metadata
    }

    /// Set line metadata. This is stored until the next line reset
    pub fn set_metadata(&mut self, metadata: usize) {
        self.cache_mut().metadata = Some(metadata);
    }

    /// Makes an empty buffer line.
    ///
    /// The buffer line is in an invalid state after this is called. See [`Self::reset_new`].
    pub(crate) fn empty() -> Self {
        Self::new(
            String::new(),
            LineEnding::None,
            AttrsList::new(&Attrs::new()),
            Shaping::Advanced,
        )
    }

    /// Reclaim attributes list memory that isn't needed any longer.
    ///
    /// The buffer line is in an invalid state after this is called. See [`Self::reset_new`].
    pub(crate) fn reclaim_attrs(&mut self) -> AttrsList {
        Arc::unwrap_or_clone(mem::replace(
            &mut self.attrs_list,
            Arc::new(AttrsList::new(&Attrs::new())),
        ))
    }

    /// Reclaim text memory that isn't needed any longer.
    ///
    /// The buffer line is in an invalid state after this is called. See [`Self::reset_new`].
    pub(crate) fn reclaim_text(&mut self) -> String {
        let mut text = mem::replace(&mut self.text, LineText::Owned(String::new())).into_string();
        text.clear();
        text
    }
}
