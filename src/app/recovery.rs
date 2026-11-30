use std::{
    fmt,
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

use iced::{Task, futures::channel::oneshot, window};

use super::{App, CloseTarget, Message, Prompt, Tab};
use crate::{
    preferences::{PreferenceChange, Preferences},
    session::{self, Cache, Commit, Restored, Store},
};

const QUIET: Duration = Duration::from_millis(750);
const MAXIMUM: Duration = Duration::from_secs(2);

#[derive(Clone, Debug)]
pub enum RecoveryEvent {
    Opened(Outcome<Opened>),
    Deadline(u64),
    Written(Result<Commit, String>),
    Cleaned(Result<Option<String>, String>),
}

pub struct Outcome<T>(Arc<Mutex<Option<T>>>);

impl<T> Clone for Outcome<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T> fmt::Debug for Outcome<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Recovery result")
    }
}

impl<T> Outcome<T> {
    fn new(value: T) -> Self {
        Self(Arc::new(Mutex::new(Some(value))))
    }
    fn take(self) -> Option<T> {
        self.0.lock().expect("recovery result").take()
    }
}

pub enum Opened {
    Ready(Arc<Store>, Restored),
    Unavailable { occupied: bool, message: String },
}

#[derive(Default)]
pub(super) struct Recovery {
    store: Option<Arc<Store>>,
    cache: Cache,
    opening: bool,
    writable: bool,
    occupied: bool,
    writing: Option<bool>,
    cleaning: bool,
    clean_pending: bool,
    dirty: Option<Pending>,
    timer: Option<u64>,
    next_timer: u64,
    finish: Option<Finish>,
    pub(super) warning: Option<String>,
    write_error: Option<String>,
}

enum Finish {
    Window(window::Id),
    Tabs { ids: Vec<u64>, original: u64 },
    ClassicWindow(window::Id),
}

struct Pending {
    first: Instant,
    changed: Instant,
}

impl Pending {
    fn deadline(&self) -> Instant {
        (self.changed + QUIET).min(self.first + MAXIMUM)
    }
}

#[derive(PartialEq)]
pub(super) struct Signature {
    tab: u64,
    revision: u64,
    baseline_epoch: u64,
    view: session::View,
    count: usize,
    wrap: bool,
    zoom: u16,
}

impl Recovery {
    pub(super) fn progress(&self) -> Option<&'static str> {
        if self.opening {
            Some("Restoring session…")
        } else if self.finish.is_some() {
            Some("Saving session…")
        } else {
            None
        }
    }

    fn ready(&self) -> bool {
        self.writable && self.store.is_some()
    }

    fn cleaning(&self) -> bool {
        self.cleaning || self.clean_pending
    }

    pub(super) fn mark(&mut self, at: Instant) {
        if let Some(pending) = &mut self.dirty {
            pending.changed = at;
        } else {
            self.dirty = Some(Pending {
                first: at,
                changed: at,
            });
        }
    }
}

impl App {
    pub(super) fn recovery_signature(&self) -> Option<Signature> {
        (self.preferences.restore_session && self.recovery.ready()).then(|| {
            let tab = &self.tabs[self.active];
            Signature {
                tab: tab.id,
                revision: tab.document.revision(),
                baseline_epoch: tab.document.baseline_epoch(),
                view: session::view_of(&tab.document),
                count: self.tabs.len(),
                wrap: self.wrap,
                zoom: self.zoom,
            }
        })
    }

    pub(super) fn open_recovery(&mut self, restore: bool) -> Task<Message> {
        let Some(root) = self.recovery_path.clone() else {
            self.recovery.warning = Some("The per-user recovery folder is unavailable.".into());
            return Task::none();
        };
        self.recovery.opening = true;
        self.recovery.warning = None;
        Task::perform(
            async move {
                let opened = match Store::acquire(root.clone()) {
                    Ok(store) => {
                        let restored = store.start(restore);
                        Opened::Ready(Arc::new(store), restored)
                    }
                    Err(error) => {
                        let occupied = error.kind() == std::io::ErrorKind::WouldBlock;
                        let message = if occupied {
                            "Another mono.notepad window owns session recovery. This window uses save prompts. Restart it after the owner closes to restore the session.".into()
                        } else {
                            format!(
                                "Session storage is unavailable at {}. {error}",
                                root.display()
                            )
                        };
                        Opened::Unavailable { occupied, message }
                    }
                };
                Outcome::new(opened)
            },
            |outcome| Message::Recovery(RecoveryEvent::Opened(outcome)),
        )
    }

    pub(super) fn recovery_preference(&mut self, enabled: bool) -> Task<Message> {
        if enabled == self.preferences.restore_session {
            return Task::none();
        }
        if self.recovery.opening || self.recovery.cleaning() {
            self.preferences_error =
                Some("Wait for the current recovery operation to finish.".into());
            return Task::none();
        }
        if self.recovery.occupied && !enabled {
            self.preferences_error =
                Some("Change this setting in the window that owns session recovery.".into());
            return Task::none();
        }
        let proposed = Preferences {
            restore_session: enabled,
            ..self.preferences
        };
        let locked_before_change = if !enabled && self.recovery.store.is_none() {
            self.recovery_path
                .clone()
                .filter(|path| path.exists())
                .map(Store::acquire)
                .transpose()
        } else {
            Ok(None)
        };
        let inspection = match locked_before_change {
            Ok(value) => value,
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                self.preferences_error =
                    Some("Change this setting in the window that owns session recovery.".into());
                return Task::none();
            }
            Err(_) => None,
        };
        if let Err(error) = self.store_preferences(proposed) {
            self.preferences_error = Some(error.to_string());
            return Task::none();
        }
        self.apply_preference(PreferenceChange::RestoreSession(enabled));
        self.preferences_error = None;
        if enabled {
            self.open_recovery(false)
        } else {
            drop(inspection);
            self.recovery.dirty = None;
            self.recovery.timer = None;
            if self.recovery.ready() {
                self.recovery.clean_pending = true;
            } else if let Some(path) = self
                .recovery_path
                .as_ref()
                .filter(|path| path.join("current").exists())
            {
                self.recovery.warning = Some(format!(
                    "Unresolved recovery files were left in {}. Copy available draft files out before opening them manually.",
                    path.join("current").display()
                ));
            }
            Task::none()
        }
    }

    pub fn recovery_warning(&self) -> Option<&str> {
        self.recovery
            .write_error
            .as_deref()
            .or(self.recovery.warning.as_deref())
    }

    pub(super) fn request_window_close(&mut self, id: window::Id) -> Task<Message> {
        if self.preferences.restore_session && self.recovery.ready() {
            self.recovery.finish = Some(Finish::Window(id));
            Task::none()
        } else {
            self.begin_close(CloseTarget::Window(id))
        }
    }

    pub(super) fn finish_classic_window(&mut self, id: window::Id) -> Task<Message> {
        if self.recovery.cleaning() {
            self.recovery.finish = Some(Finish::ClassicWindow(id));
            Task::none()
        } else {
            window::close(id)
        }
    }

    pub(super) fn finish_tabs(&mut self, ids: Vec<u64>, original: u64) -> Task<Message> {
        if self.preferences.restore_session && self.recovery.ready() {
            self.recovery.finish = Some(Finish::Tabs { ids, original });
            Task::none()
        } else {
            self.complete_tabs(&ids, original)
        }
    }

    pub(super) fn pump_recovery(&mut self) -> Task<Message> {
        if self.recovery.opening || self.recovery.writing.is_some() || self.recovery.cleaning {
            return Task::none();
        }
        if self.recovery.clean_pending {
            self.recovery.clean_pending = false;
            if let Some(store) = self.recovery.store.clone() {
                self.recovery.cleaning = true;
                let cache = self.recovery.cache.clone();
                return Task::perform(
                    async move { store.clean(&cache).map_err(|error| error.to_string()) },
                    |result| Message::Recovery(RecoveryEvent::Cleaned(result)),
                );
            }
        }
        if let Some(Finish::ClassicWindow(id)) = self.recovery.finish {
            self.recovery.finish = None;
            return window::close(id);
        }
        if !self.preferences.restore_session || !self.recovery.ready() {
            return Task::none();
        }
        let final_write = self.recovery.finish.is_some();
        if !final_write {
            let Some(pending) = self.recovery.dirty.as_ref() else {
                return Task::none();
            };
            if self.recovery.timer.is_some() {
                return Task::none();
            }
            let delay = pending.deadline().saturating_duration_since(Instant::now());
            if !delay.is_zero() {
                let token = self.recovery.next_timer;
                self.recovery.next_timer = token.wrapping_add(1);
                self.recovery.timer = Some(token);
                let (send, receive) = oneshot::channel();
                thread::spawn(move || {
                    thread::sleep(delay);
                    let _ = send.send(());
                });
                return Task::perform(receive, move |_| {
                    Message::Recovery(RecoveryEvent::Deadline(token))
                });
            }
        }

        let excluded = match &self.recovery.finish {
            Some(Finish::Tabs { ids, .. }) => ids.as_slice(),
            _ => &[],
        };
        let tabs: Vec<_> = self
            .tabs
            .iter()
            .filter(|tab| !excluded.contains(&tab.id))
            .collect();
        let original = match self.recovery.finish.as_ref() {
            Some(Finish::Tabs { original, .. }) => self.tab_index(*original).unwrap_or(self.active),
            _ => self.active,
        };
        let surviving_index = self.tabs[..original]
            .iter()
            .filter(|tab| !excluded.contains(&tab.id))
            .count();
        let active = tabs
            .get(surviving_index.min(tabs.len().saturating_sub(1)))
            .map(|tab| tab.id);
        let view = session::SessionView {
            active,
            wrap: self.wrap,
            zoom: self.zoom,
        };
        let snapshot = tabs
            .into_iter()
            .map(|tab| session::TabSnapshot::new(tab.id, &tab.document))
            .collect();
        self.recovery.dirty = None;
        self.recovery.timer = None;
        self.recovery.writing = Some(final_write);
        let store = self.recovery.store.clone().expect("recovery is ready");
        let cache = self.recovery.cache.clone();
        Task::perform(
            async move {
                store
                    .save(view, snapshot, &cache, final_write)
                    .map_err(|error| error.to_string())
            },
            |result| Message::Recovery(RecoveryEvent::Written(result)),
        )
    }

    pub(super) fn recovery_event(&mut self, event: RecoveryEvent) -> Task<Message> {
        match event {
            RecoveryEvent::Opened(result) => {
                self.recovery.opening = false;
                match result.take() {
                    Some(Opened::Ready(store, restored)) => {
                        self.recovery.store = Some(store);
                        self.recovery.writable = restored.writable;
                        self.recovery.occupied = false;
                        self.recovery.cache = restored.cache;
                        if let Some(view) = restored.view {
                            self.wrap = view.wrap;
                            self.zoom = view.zoom;
                            if !restored.tabs.is_empty() {
                                self.tabs = restored
                                    .tabs
                                    .into_iter()
                                    .map(|(id, document)| Tab { id, document })
                                    .collect();
                                self.next_id =
                                    self.tabs.iter().map(|tab| tab.id).max().unwrap_or(0) + 1;
                                self.active =
                                    view.active.and_then(|id| self.tab_index(id)).unwrap_or(0);
                            }
                        }
                        if let Some(message) = restored.warning {
                            self.recovery.warning = Some(message.clone());
                            self.prompt = Some(Prompt::RecoveryNotice(message));
                        }
                        if self.recovery.ready() {
                            self.recovery.mark(Instant::now());
                        }
                        self.restore_focus()
                    }
                    Some(Opened::Unavailable { occupied, message }) => {
                        self.recovery.occupied = occupied;
                        self.recovery.warning = Some(message.clone());
                        self.prompt = Some(Prompt::RecoveryNotice(message));
                        Task::none()
                    }
                    None => Task::none(),
                }
            }
            RecoveryEvent::Deadline(token) => {
                if self.recovery.timer == Some(token) {
                    self.recovery.timer = None;
                }
                Task::none()
            }
            RecoveryEvent::Written(result) => {
                let Some(final_write) = self.recovery.writing.take() else {
                    return Task::none();
                };
                let failure = match result {
                    Ok(commit) => {
                        self.recovery.cache = commit.cache;
                        self.recovery.write_error = None;
                        if let Some(warning) = commit.warning {
                            self.recovery.warning = Some(warning);
                        }
                        (!commit.durable)
                            .then(|| "Recovery storage could not confirm the final write.".into())
                    }
                    Err(error) => {
                        self.recovery.write_error = Some(format!(
                            "The latest changes could not be stored for session recovery. {error}"
                        ));
                        Some(error)
                    }
                };
                if !final_write {
                    return Task::none();
                }
                match (self.recovery.finish.take(), failure) {
                    (Some(Finish::Window(id)), None) => window::close(id),
                    (Some(Finish::Tabs { ids, original }), None) => {
                        self.complete_tabs(&ids, original)
                    }
                    (Some(Finish::Window(id)), Some(error)) => {
                        self.prompt = Some(Prompt::RecoveryCloseFailed(
                            id,
                            format!(
                                "{error}\n\nThe last valid recovery copy was retained where available. Review changes to use the normal save, discard and cancel prompts."
                            ),
                        ));
                        Task::none()
                    }
                    (Some(Finish::Tabs { .. }), Some(error)) => {
                        self.prompt = Some(Prompt::RecoveryNotice(format!(
                            "The tab closure could not be recorded. The tabs remain open. {error}"
                        )));
                        Task::none()
                    }
                    _ => Task::none(),
                }
            }
            RecoveryEvent::Cleaned(result) => {
                self.recovery.cleaning = false;
                self.recovery.writable = false;
                self.recovery.store = None;
                self.recovery.cache = Cache::default();
                self.recovery.write_error = None;
                self.recovery.warning = match result {
                    Ok(warning) => warning,
                    Err(error) => Some(format!("Could not remove recovery copies. {error}")),
                };
                if let Some(warning) = &self.recovery.warning {
                    // Keep the window open so cleanup problems remain visible.
                    self.recovery.finish = None;
                    self.prompt = Some(Prompt::RecoveryNotice(warning.clone()));
                }
                Task::none()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{Choice, Notice};
    use iced::widget::text_editor::{Action, Edit};

    fn attached() -> (tempfile::TempDir, App, Arc<Store>) {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("state");
        let store = Arc::new(Store::acquire(path.clone()).unwrap());
        let mut app = App::with_preferences(
            Preferences {
                restore_session: true,
                ..Preferences::default()
            },
            Some(root.path().join("preferences.conf")),
        );
        app.preferences
            .save(app.preferences_path.as_ref().unwrap())
            .unwrap();
        app.recovery_path = Some(path);
        let _ = app.recovery_event(RecoveryEvent::Opened(Outcome::new(Opened::Ready(
            store.clone(),
            store.start(true),
        ))));
        (root, app, store)
    }

    fn edit(app: &mut App, character: char) {
        let _ = app.update(Message::Editor(Action::Edit(Edit::Insert(character))));
    }

    #[test]
    fn debounce_limits_sustained_editing_and_reuses_one_deadline() {
        let first = Instant::now();
        let mut recovery = Recovery::default();
        recovery.mark(first);
        assert_eq!(recovery.dirty.as_ref().unwrap().deadline(), first + QUIET);
        recovery.mark(first + Duration::from_millis(1900));
        assert_eq!(recovery.dirty.unwrap().deadline(), first + MAXIMUM);
    }

    #[test]
    fn viewport_changes_share_the_pending_recovery_deadline_and_keep_the_draft_revision() {
        let (_root, mut app, _) = attached();
        let text = "Київ sample line\n".repeat(400);
        let mut document =
            crate::editor::Document::from_bytes("notes.txt".into(), text.as_bytes()).unwrap();
        document.layout_for_test(200.0, 90.0, 15.0, iced::advanced::text::Wrapping::Word);
        app.add_document(document);
        edit(&mut app, 'x');
        let before = app.recovery_signature().unwrap();
        let timer = app.recovery.timer.unwrap();
        let initial = app.recovery.dirty.as_ref().unwrap().first;
        for _ in 0..10 {
            let _ = app.update(Message::EditorScrollBy(iced::Vector::new(0.0, 54.0), false));
        }
        let after = app.recovery_signature().unwrap();
        assert_ne!(before.view.scroll, after.view.scroll);
        assert_eq!(before.revision, after.revision);
        assert_eq!(before.baseline_epoch, after.baseline_epoch);
        assert_eq!(app.recovery.timer, Some(timer));
        assert_eq!(app.recovery.dirty.as_ref().unwrap().first, initial);
        assert!(app.recovery.writing.is_none());
    }

    #[test]
    fn normal_shutdown_waits_for_commit_and_uses_classic_prompts_on_failure() {
        let (_root, mut app, _) = attached();
        edit(&mut app, 'x');
        let id = window::Id::unique();
        let _ = app.update(Message::CloseWindow(id));
        assert!(matches!(app.notice(), Some(Notice::RecoveryProgress(_))));
        assert_eq!(app.recovery.writing, Some(true));
        let _ = app.update(Message::Recovery(RecoveryEvent::Written(Err(
            "disk full".into()
        ))));
        assert!(matches!(app.notice(), Some(Notice::RecoveryCloseFailed(_))));
        let _ = app.update(Message::Confirm(Choice::Discard)); // Review changes
        assert!(matches!(app.notice(), Some(Notice::Unsaved)));
        let _ = app.update(Message::Confirm(Choice::Cancel));
        assert_eq!(app.document().text(), "x");
        assert!(app.document().is_dirty());
        let _ = app.update(Message::CloseWindow(id));
        let _ = app.update(Message::Recovery(RecoveryEvent::Written(Ok(Commit {
            cache: Cache::default(),
            warning: None,
            durable: true,
        }))));
        assert!(app.notice().is_none());
        assert!(app.recovery.finish.is_none());
        assert!(app.document().is_dirty());
    }

    #[test]
    fn explicit_tab_discard_keeps_tab_until_exclusion_commits() {
        let (_root, mut app, _) = attached();
        edit(&mut app, 'y');
        let id = app.tabs[0].id;
        let _ = app.update(Message::CloseTab(id));
        assert!(matches!(app.notice(), Some(Notice::Unsaved)));
        let _ = app.update(Message::Confirm(Choice::Discard));
        assert!(matches!(app.notice(), Some(Notice::RecoveryProgress(_))));
        assert_eq!(app.tabs[0].id, id);
        let _ = app.update(Message::Recovery(RecoveryEvent::Written(Ok(Commit {
            cache: Cache::default(),
            warning: None,
            durable: true,
        }))));
        assert_ne!(app.tabs[0].id, id);
        assert!(app.document().text().is_empty());
    }

    #[test]
    fn turning_recovery_off_preserves_the_in_memory_draft_and_reports_cleanup_failure() {
        let (_root, mut app, _) = attached();
        edit(&mut app, 'z');
        let _ = app.recovery_preference(false);
        assert!(!app.preferences.restore_session);
        assert!(!Preferences::load(app.preferences_path.as_ref().unwrap()).restore_session);
        assert_eq!(app.document().text(), "z");
        assert!(app.recovery.clean_pending);
        let _ = app.pump_recovery();
        let _ = app.update(Message::Recovery(RecoveryEvent::Cleaned(Err(
            "read only".into()
        ))));
        assert!(app.recovery_warning().unwrap().contains("read only"));
        let _ = app.update(Message::Confirm(Choice::Cancel));
        let _ = app.update(Message::CloseWindow(window::Id::unique()));
        assert!(matches!(app.notice(), Some(Notice::Unsaved)));
    }
}
