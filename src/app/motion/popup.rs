use std::time::Instant;

use super::Fade;
use crate::app::{Category, Popup, PopupKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    Main,
    Submenu(Category),
    Context(u64),
}

#[derive(Clone, Copy)]
struct Surface {
    panel: Panel,
    popup: Popup,
}

#[derive(Clone, Copy)]
struct Departure {
    surface: Surface,
    fade: Fade,
}

#[derive(Default)]
struct Lane {
    opening: Option<Fade>,
    departing: Option<Departure>,
}

#[derive(Default)]
pub struct PopupMotion {
    lanes: [Lane; 3],
}

impl Panel {
    fn lane(self) -> usize {
        match self {
            Self::Main => 0,
            Self::Submenu(_) => 1,
            Self::Context(_) => 2,
        }
    }

    fn opening_ms(self) -> u64 {
        match self {
            Self::Submenu(_) => 80,
            _ => 100,
        }
    }
}

fn surfaces(popup: Option<Popup>) -> [Option<Surface>; 3] {
    let Some(popup) = popup else {
        return [None; 3];
    };
    let surface = |panel| Some(Surface { popup, panel });
    match popup.kind {
        PopupKind::Main { category } => [
            surface(Panel::Main),
            category.and_then(|category| surface(Panel::Submenu(category))),
            None,
        ],
        PopupKind::Tab { id, .. } => [None, None, surface(Panel::Context(id))],
    }
}

impl PopupMotion {
    pub fn reconcile(&mut self, before: Option<Popup>, after: Option<Popup>, now: Instant) {
        for ((lane, before), after) in self
            .lanes
            .iter_mut()
            .zip(surfaces(before))
            .zip(surfaces(after))
        {
            if before.map(|item| item.panel) == after.map(|item| item.panel) {
                continue;
            }

            let from = if let (Some(after), Some(departing)) = (after, lane.departing)
                && after.panel == departing.surface.panel
            {
                lane.departing = None;
                departing.fade.value(now)
            } else {
                0.0
            };

            if let Some(before) = before {
                let current = lane.opening.map_or(1.0, |fade| fade.value(now));
                if current > 0.0 {
                    lane.departing = Some(Departure {
                        surface: before,
                        fade: Fade::new(current, 0.0, now, 60),
                    });
                }
            }
            lane.opening = after.map(|after| Fade::new(from, 1.0, now, after.panel.opening_ms()));
        }
    }

    pub fn opacity(&self, panel: Panel, now: Instant) -> f32 {
        self.lanes[panel.lane()]
            .opening
            .map_or(1.0, |fade| fade.value(now))
    }

    pub fn departures(&self, now: Instant) -> impl Iterator<Item = (Panel, Popup, f32)> + '_ {
        self.lanes.iter().filter_map(move |lane| {
            let departure = lane.departing?;
            let opacity = departure.fade.value(now);
            (opacity > 0.0).then_some((departure.surface.panel, departure.surface.popup, opacity))
        })
    }

    pub fn is_active(&self) -> bool {
        self.lanes
            .iter()
            .any(|lane| lane.opening.is_some() || lane.departing.is_some())
    }

    pub fn advance(&mut self, now: Instant) {
        for lane in &mut self.lanes {
            if lane.opening.is_some_and(|fade| fade.finished(now)) {
                lane.opening = None;
            }
            if lane
                .departing
                .is_some_and(|departure| departure.fade.finished(now))
            {
                lane.departing = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn main(category: Option<Category>) -> Popup {
        Popup {
            kind: PopupKind::Main { category },
            selected: None,
            keyboard_focus: false,
        }
    }

    #[test]
    fn reverses_an_in_flight_dismissal_without_jumping_to_transparent() {
        let start = Instant::now();
        let previous = Some(main(None));
        let mut motion = PopupMotion::default();
        motion.reconcile(None, previous, start);
        let close = start + Duration::from_millis(40);
        assert!((motion.opacity(Panel::Main, close) - 0.4).abs() < 0.01);
        motion.reconcile(previous, None, close);
        let reopen = close + Duration::from_millis(30);
        assert!((motion.departures(reopen).next().unwrap().2 - 0.2).abs() < 0.01);
        motion.reconcile(None, previous, reopen);
        assert!(motion.departures(reopen).next().is_none());
        assert!((motion.opacity(Panel::Main, reopen) - 0.2).abs() < 0.01);
        motion.advance(reopen + Duration::from_millis(100));
        assert!(!motion.is_active());
    }

    #[test]
    fn switching_categories_keeps_the_root_settled_and_only_fades_the_submenus() {
        let start = Instant::now();
        let file = Some(main(Some(Category::File)));
        let view = Some(main(Some(Category::View)));
        let mut motion = PopupMotion::default();
        motion.reconcile(None, file, start);
        let switch = start + Duration::from_millis(100);
        motion.advance(switch);
        motion.reconcile(file, view, switch);
        let frame = switch + Duration::from_millis(40);
        assert_eq!(motion.opacity(Panel::Main, frame), 1.0);
        assert!((motion.opacity(Panel::Submenu(Category::View), frame) - 0.5).abs() < 0.01);
        assert_eq!(
            motion.departures(frame).next().unwrap().0,
            Panel::Submenu(Category::File)
        );
        motion.advance(switch + Duration::from_millis(80));
        assert!(!motion.is_active());
    }
}
