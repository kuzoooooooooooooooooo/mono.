use iced::{Point, Vector};
use iced_graphics::text::editor::Viewport;
use std::time::{Duration, Instant};

const DURATION: Duration = Duration::from_millis(100);
const FRAME: Duration = Duration::from_micros(16_667);
const RESPONSE: f32 = 0.024;

pub(super) struct Transition {
    tab: u64,
    target: Point,
    last_frame: Instant,
    latest_input: Instant,
}

impl Transition {
    pub(super) fn retarget(
        prior: Option<Self>,
        tab: u64,
        view: Viewport,
        delta: Vector,
        at: Instant,
    ) -> (Option<Self>, Point) {
        let prior = prior.filter(|motion| motion.tab == tab);
        let previous = prior.as_ref().map_or(view.offset, |motion| motion.target);
        let base = |actual: f32, target: f32, delta: f32| {
            if (target - actual) * delta < 0.0 {
                actual
            } else {
                target
            }
        };
        let base = Point::new(
            base(view.offset.x, previous.x, delta.x),
            base(view.offset.y, previous.y, delta.y),
        );
        let target = clamp(view, base + delta);

        // Respond to a new or reversed direction on the input frame. Keep
        // an existing same-direction transition on its current frame clock.
        let initial = |actual: f32, base: f32, target: f32, delta: f32| {
            if delta != 0.0 && base == actual {
                let limit = view.line_height * 0.65;
                actual + ((target - actual) * 0.25).clamp(-limit, limit)
            } else {
                actual
            }
        };
        let first = Point::new(
            initial(view.offset.x, base.x, target.x, delta.x),
            initial(view.offset.y, base.y, target.y, delta.y),
        );
        let motion = (target != first).then_some(Self {
            tab,
            target,
            last_frame: prior.map_or(at, |motion| motion.last_frame),
            latest_input: at,
        });
        (motion, first)
    }

    pub(super) fn next_frame(&self) -> Instant {
        (self.last_frame + FRAME).min(self.latest_input + DURATION)
    }

    pub(super) fn advance(
        &mut self,
        tab: u64,
        view: Viewport,
        at: Instant,
    ) -> Option<(Point, bool)> {
        if self.tab != tab {
            return None;
        }
        let target = clamp(view, self.target);
        if target == view.offset || at >= self.latest_input + DURATION {
            return Some((target, true));
        }
        let elapsed = at.saturating_duration_since(self.last_frame).as_secs_f32();
        let blend = 1.0 - (-elapsed / RESPONSE).exp();
        self.last_frame = at;
        Some((
            Point::new(
                view.offset.x + (target.x - view.offset.x) * blend,
                view.offset.y + (target.y - view.offset.y) * blend,
            ),
            false,
        ))
    }
}

pub(super) fn clamp(view: Viewport, point: Point) -> Point {
    Point::new(
        point
            .x
            .clamp(0.0, (view.content.width - view.size.width).max(0.0)),
        point
            .y
            .clamp(0.0, (view.content.height - view.size.height).max(0.0)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app::{App, Command, Message},
        editor::Document,
        preferences::{PreferenceChange, Preferences},
    };
    use iced::{Size, advanced::text::Wrapping};

    fn view(x: f32, y: f32) -> Viewport {
        Viewport {
            size: Size::new(100.0, 100.0),
            content: Size::new(500.0, 1000.0),
            offset: Point::new(x, y),
            line_height: 20.0,
        }
    }

    #[test]
    fn repeated_input_keeps_the_frame_clock_and_accumulates_clamped_targets() {
        let at = Instant::now();
        let (first, start) =
            Transition::retarget(None, 1, view(0.0, 800.0), Vector::new(300.0, 55.0), at);
        assert!(start.x > 0.0 && start.y > 800.0);
        let (second, displayed) = Transition::retarget(
            first,
            1,
            view(start.x, start.y),
            Vector::new(220.0, 100.0),
            at + FRAME / 2,
        );
        assert_eq!(displayed, start);
        let mut second = second.unwrap();
        assert_eq!(second.next_frame(), at + FRAME);
        let (middle, done) = second
            .advance(1, view(start.x, start.y), at + FRAME)
            .unwrap();
        assert!(middle.x > start.x && middle.x < 400.0 && middle.y > start.y && middle.y < 900.0);
        assert!(!done);
        assert_eq!(
            second.advance(1, view(middle.x, middle.y), at + FRAME / 2 + DURATION),
            Some((Point::new(400.0, 900.0), true))
        );
    }

    #[test]
    fn reversal_responds_on_input_and_another_tab_invalidates_motion() {
        let at = Instant::now();
        let (first, _) =
            Transition::retarget(None, 1, view(10.0, 90.0), Vector::new(0.0, 120.0), at);
        let (reverse, start) =
            Transition::retarget(first, 1, view(10.0, 130.0), Vector::new(0.0, -30.0), at);
        assert!(start.y < 130.0 && start.y > 100.0);
        let mut reverse = reverse.unwrap();
        assert_eq!(
            reverse.advance(1, view(start.x, start.y), at + DURATION),
            Some((Point::new(10.0, 100.0), true))
        );
        assert!(reverse.advance(2, view(0.0, 0.0), at).is_none());
    }

    fn app_with_document() -> (tempfile::TempDir, App) {
        let folder = tempfile::tempdir().unwrap();
        let mut app = App::with_preferences(
            Preferences::default(),
            Some(folder.path().join("preferences.conf")),
        );
        let text = ("a long line ".repeat(50) + "\n").repeat(60);
        let mut document = Document::from_bytes("scroll.txt".into(), text.as_bytes()).unwrap();
        document.layout_for_test(100.0, 100.0, 15.0, Wrapping::None);
        app.add_document(document);
        (folder, app)
    }

    #[test]
    fn native_view_progress_and_idle_deadline_follow_the_displayed_offset() {
        let (_folder, mut app) = app_with_document();
        let delta = Vector::new(100.0, 150.0);
        let _ = app.update(Message::EditorScrollBy(delta, true));
        let first = app.document().viewport().offset;
        assert!(first.x > 0.0 && first.y > 0.0);
        let at = app.scroll_frame_at().unwrap();
        let _ = app.update(Message::ScrollFrame(at));
        let middle = app.document().viewport().offset;
        assert!(middle.x > first.x && middle.y > first.y);
        let _ = app.update(Message::ScrollFrame(at + DURATION));
        assert_eq!(
            app.document().viewport().offset,
            Point::new(delta.x, delta.y)
        );
        assert!(app.scroll_frame_at().is_none());
        assert_eq!(app.document().revision(), 0);
        assert!(!app.document().can_undo() && !app.document().is_dirty());
    }

    #[test]
    fn animation_preference_and_selection_interrupt_pending_frames() {
        let (_folder, mut app) = app_with_document();
        let delta = Vector::new(100.0, 150.0);
        let _ = app.update(Message::EditorScrollBy(delta, true));
        let queued = app.scroll_frame_at().unwrap();
        let displayed = app.document().viewport().offset;
        let _ = app.update(Message::EditorSelectionChanged);
        assert!(app.scroll_frame_at().is_none());
        let _ = app.update(Message::ScrollFrame(queued));
        assert_eq!(app.document().viewport().offset, displayed);
        let _ = app.update(Message::EditorScrollBy(delta, true));
        let displayed = app.document().viewport().offset;

        let _ = app.update(Message::Command(Command::Settings));
        let _ = app.update(Message::Preference(PreferenceChange::Animations(false)));
        let _ = app.update(Message::Command(Command::Dismiss));
        let _ = app.update(Message::ScrollFrame(queued + DURATION));
        assert!(app.scroll_frame_at().is_none());
        assert_eq!(app.document().viewport().offset, displayed);
        let _ = app.update(Message::EditorScrollBy(delta, true));
        let immediate = app.document().viewport().offset;
        assert!((immediate.x - displayed.x - delta.x).abs() < 0.02);
        assert!((immediate.y - displayed.y - delta.y).abs() < 0.02);
        assert!(app.scroll_frame_at().is_none());
    }
}
