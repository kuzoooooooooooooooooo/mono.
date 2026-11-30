use cosmic_text::{Buffer, FontSystem, Scroll, Wrap};

#[derive(Clone, Copy, Default)]
struct Extent {
    rows: usize,
    width: f32,
}

impl Extent {
    fn join(self, other: Self) -> Self {
        Self {
            rows: self.rows + other.rows,
            width: self.width.max(other.width),
        }
    }
}

/// An index of visual row counts and laid-out widths. Only Cosmic Text owns
/// the current scroll position. Unshaped lines contribute provisional sizes.
#[derive(Default)]
pub(super) struct Extents {
    tree: Vec<Extent>,
    leaves: usize,
    wrap: bool,
}

impl Extents {
    pub(super) fn is_empty(&self) -> bool {
        self.tree.is_empty()
    }

    pub(super) fn reset(
        &mut self,
        buffer: &mut Buffer,
        fonts: &mut FontSystem,
    ) {
        let leaves = buffer.lines.len().max(1).next_power_of_two();
        self.tree.clear();
        self.tree.resize(leaves * 2, Extent::default());
        self.leaves = leaves;
        self.wrap = buffer.wrap() != Wrap::None;
        let total_bytes: usize =
            buffer.lines.iter().map(|line| line.text().len()).sum();
        // Bound eager shaping. Large documents shape visited lines as usual.
        let exact = total_bytes <= 32 * 1024 && buffer.lines.len() <= 512;
        let (width, _) = buffer.size();
        let advance = buffer.metrics().font_size * 0.57;

        for index in 0..buffer.lines.len() {
            if exact {
                let _ = buffer.line_layout(fonts, index);
            }
            let line = &buffer.lines[index];
            self.tree[leaves + index] = line
                .layout_opt()
                .map(|layout| extent(layout))
                .unwrap_or_else(|| {
                    let estimated =
                        line.text().chars().count() as f32 * advance;
                    Extent {
                        rows: if self.wrap {
                            (estimated
                                / width.unwrap_or(f32::INFINITY).max(1.0))
                            .ceil()
                            .max(1.0) as usize
                        } else {
                            1
                        },
                        width: estimated,
                    }
                });
        }
        for index in (1..leaves).rev() {
            self.tree[index] =
                self.tree[index * 2].join(self.tree[index * 2 + 1]);
        }
    }

    pub(super) fn observe_visible(&mut self, buffer: &Buffer) {
        let mut previous = None;
        for run in buffer.layout_runs() {
            if previous == Some(run.line_i) {
                continue;
            }
            previous = Some(run.line_i);
            let Some(layout) = buffer.lines[run.line_i].layout_opt() else {
                continue;
            };
            let measured = extent(layout);
            let mut node = self.leaves + run.line_i;
            let prior = self.tree[node];
            if measured.rows == prior.rows && measured.width == prior.width {
                continue;
            }
            self.tree[node] = measured;
            while node > 1 {
                node /= 2;
                self.tree[node] =
                    self.tree[node * 2].join(self.tree[node * 2 + 1]);
            }
        }
    }

    pub(super) fn size(&self, line_height: f32) -> (f32, f32) {
        self.tree.get(1).map_or((0.0, 0.0), |root| {
            let width = if self.wrap { 0.0 } else { root.width };
            (width, root.rows as f32 * line_height)
        })
    }

    pub(super) fn offset(&self, scroll: Scroll, line_height: f32) -> f32 {
        if self.tree.is_empty() {
            return 0.0;
        }
        let mut node = self.leaves + scroll.line.min(self.leaves - 1);
        let mut rows = 0;
        while node > 1 {
            if node % 2 == 1 {
                rows += self.tree[node - 1].rows;
            }
            node /= 2;
        }
        rows as f32 * line_height + scroll.vertical
    }

    pub(super) fn locate(&self, offset: f32, line_height: f32) -> (usize, f32) {
        if self.tree.is_empty() {
            return (0, 0.0);
        }
        let mut rows = (offset / line_height).floor() as usize;
        rows = rows.min(self.tree[1].rows.saturating_sub(1));
        let mut node = 1;
        while node < self.leaves {
            node *= 2;
            let left = self.tree[node].rows;
            if rows >= left {
                rows -= left;
                node += 1;
            }
        }
        let residual = offset % line_height;
        (node - self.leaves, rows as f32 * line_height + residual)
    }
}

fn extent(layout: &[cosmic_text::LayoutLine]) -> Extent {
    Extent {
        rows: layout.len().max(1),
        width: layout.iter().map(|line| line.w).fold(0.0, f32::max),
    }
}
