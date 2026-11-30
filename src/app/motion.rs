use std::time::{Duration, Instant};

use super::MenuAction;

const EMPHASIS_MS: u64 = 80;
const SCRIM_MS: u64 = 120;

#[derive(Default)]
pub struct Motion {
    tab: Option<TabFade>,
    hover: Option<(MenuAction, Instant)>,
    scrim: Option<Instant>,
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
        self.tab.is_some() || self.hover.is_some() || self.scrim.is_some()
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
    }

    pub fn scrim_weight(&self, at: Instant) -> f32 {
        self.scrim
            .map_or(1.0, |started| progress(started, at, SCRIM_MS))
    }

    pub fn advance(&mut self, at: Instant) {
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
