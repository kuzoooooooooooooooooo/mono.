use cosmic_text::{Buffer, FontSystem, Scroll, Wrap};

const BLOCK: usize = 64;

// Most documents need one or two visual rows per logical line. The block
// summaries use usize for aggregate row counts across the entire document.
#[derive(Clone, Copy, PartialEq)]
struct LineExtent {
    rows: u32,
    width: f32,
}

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

/// Compact per-line measurements with a tree over blocks. The native buffer
/// owns the actual scroll position and measures previously unseen lines.
#[derive(Default)]
pub(super) struct Extents {
    lines: Vec<LineExtent>,
    blocks: Vec<Extent>,
    leaves: usize,
    wrap: bool,
}

impl Extents {
    pub(super) fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    pub(super) fn reset(
        &mut self,
        buffer: &mut Buffer,
        fonts: &mut FontSystem,
    ) {
        let count = buffer.lines.len();
        self.lines.clear();
        self.lines.reserve_exact(count);
        self.leaves = count.div_ceil(BLOCK).max(1).next_power_of_two();
        self.blocks.clear();
        self.blocks.resize(self.leaves * 2, Extent::default());
        self.wrap = buffer.wrap() != Wrap::None;

        let exact = count <= 512
            && buffer
                .lines
                .iter()
                .map(|line| line.text().len())
                .sum::<usize>()
                <= 32 * 1024;
        let (width, _) = buffer.size();
        let advance = buffer.metrics().font_size * 0.57;
        for index in 0..count {
            if exact {
                let _ = buffer.line_layout(fonts, index);
            }
            let line = &buffer.lines[index];
            self.lines.push(line.layout_opt().map_or_else(
                || {
                    let estimated =
                        line.text().chars().count() as f32 * advance;
                    LineExtent {
                        rows: if self.wrap {
                            (estimated
                                / width.unwrap_or(f32::INFINITY).max(1.0))
                            .ceil()
                            .max(1.0) as u32
                        } else {
                            1
                        },
                        width: estimated,
                    }
                },
                |layout| extent(layout),
            ));
        }
        for (index, block) in self.lines.chunks(BLOCK).enumerate() {
            self.blocks[self.leaves + index] = summarize(block);
        }
        for index in (1..self.leaves).rev() {
            self.blocks[index] =
                self.blocks[index * 2].join(self.blocks[index * 2 + 1]);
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
            if self.lines[run.line_i] == measured {
                continue;
            }
            self.lines[run.line_i] = measured;
            let block = run.line_i / BLOCK;
            let first = block * BLOCK;
            let mut node = self.leaves + block;
            self.blocks[node] = summarize(
                &self.lines[first..(first + BLOCK).min(self.lines.len())],
            );
            while node > 1 {
                node /= 2;
                self.blocks[node] =
                    self.blocks[node * 2].join(self.blocks[node * 2 + 1]);
            }
        }
    }

    pub(super) fn size(&self, line_height: f32) -> (f32, f32) {
        self.blocks.get(1).map_or((0.0, 0.0), |root| {
            let width = if self.wrap { 0.0 } else { root.width };
            (width, root.rows as f32 * line_height)
        })
    }

    pub(super) fn offset(&self, scroll: Scroll, line_height: f32) -> f32 {
        if self.is_empty() {
            return 0.0;
        }
        let line = scroll.line.min(self.lines.len() - 1);
        let block = line / BLOCK;
        let mut node = self.leaves + block;
        let mut rows: usize = self.lines[block * BLOCK..line]
            .iter()
            .map(|line| line.rows as usize)
            .sum();
        while node > 1 {
            if node % 2 == 1 {
                rows += self.blocks[node - 1].rows;
            }
            node /= 2;
        }
        rows as f32 * line_height + scroll.vertical
    }

    pub(super) fn locate(&self, offset: f32, line_height: f32) -> (usize, f32) {
        if self.is_empty() {
            return (0, 0.0);
        }
        let mut rows = ((offset / line_height).floor() as usize)
            .min(self.blocks[1].rows.saturating_sub(1));
        let mut node = 1;
        while node < self.leaves {
            node *= 2;
            let left = self.blocks[node].rows;
            if rows >= left {
                rows -= left;
                node += 1;
            }
        }
        let first = (node - self.leaves) * BLOCK;
        for (relative, line) in
            self.lines[first..].iter().take(BLOCK).enumerate()
        {
            if rows < line.rows as usize {
                return (
                    first + relative,
                    rows as f32 * line_height + offset % line_height,
                );
            }
            rows -= line.rows as usize;
        }
        unreachable!("block row count matches its lines")
    }
}

fn summarize(lines: &[LineExtent]) -> Extent {
    lines.iter().fold(Extent::default(), |total, line| {
        total.join(Extent {
            rows: line.rows as usize,
            width: line.width,
        })
    })
}

fn extent(layout: &[cosmic_text::LayoutLine]) -> LineExtent {
    LineExtent {
        rows: u32::try_from(layout.len().max(1)).unwrap_or(u32::MAX),
        width: layout.iter().map(|line| line.w).fold(0.0, f32::max),
    }
}
