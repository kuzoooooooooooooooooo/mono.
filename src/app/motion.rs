mod popup;

pub use popup::Panel;
use popup::PopupMotion;

use std::time::{Duration, Instant};

use super::MenuAction;
use crate::preferences::SettingsField;

const EMPHASIS_MS: u64 = 80;
const SCRIM_MS: u64 = 120;

#[derive(Default)]
pub struct Motion {
    tab: Option<TabFade>,
    hover: Option<(MenuAction, Instant)>,
    scrim: Option<Instant>,
    pub popup: PopupMotion,
    dropdown: Option<(SettingsField, bool, Fade)>,
    toggle: Option<Fade>,
}

#[derive(Clone, Copy)]
struct Fade {
    from: f32,
    to: f32,
    started: Instant,
    duration_ms: u64,
}

impl Fade {
    fn new(from: f32, to: f32, started: Instant, duration_ms: u64) -> Self {
        Self {
            from,
            to,
            started,
            duration_ms,
        }
    }

    fn value(self, now: Instant) -> f32 {
        self.from + (self.to - self.from) * progress(self.started, now, self.duration_ms)
    }

    fn finished(self, now: Instant) -> bool {
        progress(self.started, now, self.duration_ms) >= 1.0
    }
}

struct TabFade {
    from: u64,
    to: u64,
    from_start: f32,
    to_start: f32,
    started: Instant,
}

impl Motion {
    pub fn is_active(&self) -> bool {
        self.tab.is_some()
            || self.hover.is_some()
            || self.scrim.is_some()
            || self.popup.is_active()
            || self.dropdown.is_some()
            || self.toggle.is_some()
    }

    pub fn switch_tab(&mut self, from: u64, to: u64, at: Instant) {
        let from_start = self.tab_weight(from, true, at);
        let to_start = self.tab_weight(to, false, at);
        self.tab = Some(TabFade {
            from,
            to,
            from_start,
            to_start,
            started: at,
        });
    }

    pub fn tab_weight(&self, id: u64, active: bool, at: Instant) -> f32 {
        let Some(fade) = &self.tab else {
            return u8::from(active).into();
        };
        let amount = progress(fade.started, at, EMPHASIS_MS);
        if id == fade.from {
            fade.from_start * (1.0 - amount)
        } else if id == fade.to {
            fade.to_start + (1.0 - fade.to_start) * amount
        } else {
            u8::from(active).into()
        }
    }

    pub fn hover_menu(&mut self, action: MenuAction, at: Instant) {
        self.hover = Some((action, at));
    }

    pub fn menu_weight(&self, action: MenuAction, at: Instant) -> f32 {
        match self.hover {
            Some((hovered, started)) if hovered == action => progress(started, at, EMPHASIS_MS),
            _ => 1.0,
        }
    }

    pub fn clear_hover(&mut self) {
        self.hover = None;
    }

    pub fn open_dialog(&mut self, at: Instant) {
        self.scrim = Some(at);
    }

    pub fn clear_dialog(&mut self) {
        self.scrim = None;
        self.dropdown = None;
        self.toggle = None;
    }

    pub fn dropdown(&mut self, field: SettingsField, open: bool, now: Instant) {
        let from = self
            .dropdown
            .filter(|(active, _, _)| *active == field)
            .map_or(if open { 0.0 } else { 1.0 }, |(_, _, fade)| fade.value(now));
        let target = f32::from(u8::from(open));
        if from != target {
            self.dropdown = Some((
                field,
                open,
                Fade::new(from, target, now, if open { 80 } else { 60 }),
            ));
        } else {
            self.dropdown = None;
        }
    }

    pub fn dropdown_opacity(&self, field: SettingsField, now: Instant) -> f32 {
        match self.dropdown {
            Some((active, true, fade)) if active == field => fade.value(now),
            _ => 1.0,
        }
    }

    pub fn dropdown_closing_weight(&self, field: SettingsField, now: Instant) -> f32 {
        match self.dropdown {
            Some((active, false, fade)) if active == field => fade.value(now),
            _ => 0.0,
        }
    }

    pub fn enable_toggle(&mut self, now: Instant) {
        self.toggle = Some(Fade::new(0.0, 1.0, now, 100));
    }

    pub fn toggle_weight(&self, now: Instant) -> f32 {
        self.toggle.map_or(1.0, |fade| fade.value(now))
    }

    pub fn scrim_weight(&self, at: Instant) -> f32 {
        self.scrim
            .map_or(1.0, |started| progress(started, at, SCRIM_MS))
    }

    pub fn advance(&mut self, at: Instant) {
        self.popup.advance(at);
        if self.dropdown.is_some_and(|(_, _, fade)| fade.finished(at)) {
            self.dropdown = None;
        }
        if self.toggle.is_some_and(|fade| fade.finished(at)) {
            self.toggle = None;
        }
        let finished = |started, duration| progress(started, at, duration) >= 1.0;
        if self
            .tab
            .as_ref()
            .is_some_and(|fade| finished(fade.started, EMPHASIS_MS))
        {
            self.tab = None;
        }
        if self
            .hover
            .is_some_and(|(_, started)| finished(started, EMPHASIS_MS))
        {
            self.hover = None;
        }
        if self
            .scrim
            .is_some_and(|started| finished(started, SCRIM_MS))
        {
            self.scrim = None;
        }
    }
}

fn progress(started: Instant, at: Instant, millis: u64) -> f32 {
    (at.saturating_duration_since(started).as_secs_f32()
        / Duration::from_millis(millis).as_secs_f32())
    .min(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Category;

    #[test]
    fn motion_finishes_and_stops_requesting_frames() {
        let at = Instant::now();
        let action = MenuAction::Category(Category::File);
        let mut motion = Motion::default();
        assert!(!motion.is_active());
        motion.switch_tab(1, 2, at);
        motion.hover_menu(action, at);
        motion.open_dialog(at);
        let halfway = at + Duration::from_millis(40);
        assert!((motion.tab_weight(2, true, halfway) - 0.5).abs() < 0.01);
        assert!((motion.menu_weight(action, halfway) - 0.5).abs() < 0.01);
        motion.advance(at + Duration::from_millis(80));
        assert!(motion.is_active());
        motion.advance(at + Duration::from_millis(120));
        assert!(!motion.is_active());
        assert_eq!(motion.tab_weight(2, true, at), 1.0);
        assert_eq!(motion.scrim_weight(at), 1.0);
    }

    #[test]
    fn reversing_tab_switch_keeps_current_colors() {
        let at = Instant::now();
        let halfway = at + Duration::from_millis(40);
        let mut motion = Motion::default();
        motion.switch_tab(1, 2, at);
        let before = motion.tab_weight(1, false, halfway);
        motion.switch_tab(2, 1, halfway);
        assert_eq!(motion.tab_weight(1, true, halfway), before);
    }
}
