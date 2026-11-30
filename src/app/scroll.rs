use iced::{Point, Vector};
use iced_graphics::text::editor::Viewport;
use std::time::{Duration, Instant};

const DURATION: Duration = Duration::from_millis(120);

pub(super) struct Transition {
    tab: u64,
    from: Point,
    target: Point,
    started: Instant,
}

impl Transition {
    pub(super) fn retarget(
        prior: Option<Self>,
        tab: u64,
        view: Viewport,
        delta: Vector,
        at: Instant,
    ) -> Option<Self> {
        let prior = prior
            .filter(|motion| motion.tab == tab)
            .map_or(view.offset, |motion| motion.target);
        let axis = |actual: f32, target: f32, delta: f32| {
            if (target - actual) * delta < 0.0 {
                actual + delta
            } else {
                target + delta
            }
        };
        let target = clamp(
            view,
            Point::new(
                axis(view.offset.x, prior.x, delta.x),
                axis(view.offset.y, prior.y, delta.y),
            ),
        );
        (target != view.offset).then_some(Self {
            tab,
            from: view.offset,
            target,
            started: at,
        })
    }

    pub(super) fn frame(&self, tab: u64, view: Viewport, at: Instant) -> Option<(Point, bool)> {
        if self.tab != tab {
            return None;
        }
        let progress = (at.saturating_duration_since(self.started).as_secs_f32()
            / DURATION.as_secs_f32())
        .min(1.0);
        let target = clamp(view, self.target);
        let from = clamp(view, self.from);
        let eased = 1.0 - (1.0 - progress).powi(3);
        let position = if progress >= 1.0 {
            target
        } else {
            clamp(
                view,
                Point::new(
                    from.x + (target.x - from.x) * eased,
                    from.y + (target.y - from.y) * eased,
                ),
            )
        };
        Some((position, progress >= 1.0 || from == target))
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
    use std::path::PathBuf;

    fn view(x: f32, y: f32) -> Viewport {
        Viewport {
            size: Size::new(100.0, 100.0),
            content: Size::new(500.0, 1000.0),
            offset: Point::new(x, y),
            line_height: 20.0,
        }
    }

    #[test]
    fn repeated_wheel_input_accumulates_on_both_axes_and_stops_at_bounds() {
        let at = Instant::now();
        let first = Transition::retarget(None, 1, view(0.0, 800.0), Vector::new(300.0, 55.0), at);
        let second =
            Transition::retarget(first, 1, view(200.0, 825.0), Vector::new(220.0, 100.0), at)
                .unwrap();
        let (middle, done) = second
            .frame(1, view(200.0, 825.0), at + DURATION / 2)
            .unwrap();
        assert!(
            middle.x > 300.0 && middle.x < 400.0 && middle.y > 862.5 && middle.y < 900.0 && !done
        );
        assert_eq!(
            second.frame(1, view(200.0, 825.0), at + DURATION),
            Some((Point::new(400.0, 900.0), true))
        );
    }

    #[test]
    fn reversal_starts_from_displayed_offset_and_switching_tabs_invalidates_motion() {
        let at = Instant::now();
        let first = Transition::retarget(None, 1, view(10.0, 90.0), Vector::new(0.0, 120.0), at);
        let reverse =
            Transition::retarget(first, 1, view(10.0, 130.0), Vector::new(0.0, -30.0), at).unwrap();
        assert_eq!(
            reverse.frame(1, view(10.0, 130.0), at),
            Some((Point::new(10.0, 130.0), false))
        );
        assert_eq!(
            reverse.frame(1, view(10.0, 130.0), at + DURATION),
            Some((Point::new(10.0, 100.0), true))
        );
        assert!(reverse.frame(2, view(0.0, 0.0), at).is_none());
    }

    #[test]
    fn frames_drive_the_native_viewport_and_settings_cancel_at_the_displayed_offset() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = App::with_preferences(
            Preferences::default(),
            Some(folder.path().join("preferences.conf")),
        );
        let text = ("a long line ".repeat(50) + "\n").repeat(60);
        let mut document =
            Document::from_bytes(PathBuf::from("scroll.txt"), text.as_bytes()).unwrap();
        document.layout_for_test(100.0, 100.0, 15.0, Wrapping::None);
        app.add_document(document);
        let delta = Vector::new(100.0, 150.0);
        let _ = app.update(Message::EditorScrollBy(delta, true));
        let started = app.scroll.as_ref().unwrap().started;
        assert_eq!(app.document().viewport().offset, Point::ORIGIN);
        let _ = app.update(Message::AnimationFrame(started + DURATION / 2));
        let displayed = app.document().viewport().offset;
        assert!(displayed.x > 0.0 && displayed.x < delta.x);
        assert!(displayed.y > 0.0 && displayed.y < delta.y);

        let _ = app.update(Message::Command(Command::Settings));
        let _ = app.update(Message::Preference(PreferenceChange::Animations(false)));
        let _ = app.update(Message::Command(Command::Dismiss));
        let _ = app.update(Message::AnimationFrame(started + DURATION));
        assert!(app.scroll.is_none());
        assert_eq!(app.document().viewport().offset, displayed);
        let _ = app.update(Message::EditorScrollBy(delta, true));
        let immediate = app.document().viewport().offset;
        assert!((immediate.x - displayed.x - delta.x).abs() < 0.02);
        assert!((immediate.y - displayed.y - delta.y).abs() < 0.02);
        assert!(app.scroll.is_none());
    }
}
