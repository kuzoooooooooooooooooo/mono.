// Iced assigns a preferred theme to its native window, which suppresses
// Winit's OS theme notifications. Watch the user's app preference directly.
use std::ptr::{null, null_mut};

use iced::Subscription;
use iced::futures::{SinkExt, channel::mpsc, executor};
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE, WAIT_OBJECT_0},
    System::{
        Registry::{
            HKEY, HKEY_CURRENT_USER, KEY_NOTIFY, KEY_QUERY_VALUE, REG_NOTIFY_CHANGE_LAST_SET,
            REG_SAM_FLAGS, RRF_RT_REG_DWORD, RegCloseKey, RegGetValueW, RegNotifyChangeKeyValue,
            RegOpenKeyExW,
        },
        Threading::{CreateEventW, INFINITE, WaitForSingleObject},
    },
};

const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const APPS_USE_LIGHT_THEME: &str = "AppsUseLightTheme";

struct Key(HKEY);
struct Event(HANDLE);

impl Key {
    fn open(access: REG_SAM_FLAGS) -> Option<Self> {
        let path = wide(PERSONALIZE);
        let mut handle = null_mut();
        // The subkey is NUL-terminated and the output handle slot is writable.
        if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, access, &mut handle) }
            == ERROR_SUCCESS
        {
            Some(Self(handle))
        } else {
            None
        }
    }

    fn light(&self, name: &[u16]) -> bool {
        let mut value = 0_u32;
        let mut len = size_of::<u32>() as u32;
        // The key is open, name is NUL-terminated, and the buffer holds one DWORD.
        let status = unsafe {
            RegGetValueW(
                self.0,
                null(),
                name.as_ptr(),
                RRF_RT_REG_DWORD,
                null_mut(),
                (&mut value as *mut u32).cast(),
                &mut len,
            )
        };
        status == ERROR_SUCCESS && value != 0
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        // This owned handle was returned by RegOpenKeyExW.
        unsafe { RegCloseKey(self.0) };
    }
}

impl Drop for Event {
    fn drop(&mut self) {
        // This owned handle was returned by CreateEventW.
        unsafe { CloseHandle(self.0) };
    }
}

pub fn system_is_light() -> bool {
    Key::open(KEY_QUERY_VALUE).is_some_and(|key| key.light(&wide(APPS_USE_LIGHT_THEME)))
}

pub fn appearance_changes() -> Subscription<bool> {
    Subscription::run(changes)
}

fn changes() -> mpsc::Receiver<bool> {
    let (sender, receiver) = mpsc::channel(1);
    let _ = std::thread::Builder::new()
        .name("system-appearance".into())
        .spawn(move || watch(sender));
    receiver
}

fn watch(mut sender: mpsc::Sender<bool>) {
    // The event and key are owned by this watcher for the app's lifetime.
    // The event is auto-reset, unnamed, and initially nonsignaled.
    let handle = unsafe { CreateEventW(null(), 0, 0, null()) };
    if handle.is_null() {
        return;
    }
    let event = Event(handle);
    let Some(key) = Key::open(KEY_QUERY_VALUE | KEY_NOTIFY) else {
        return;
    };
    let name = wide(APPS_USE_LIGHT_THEME);
    let mut previous = None;
    loop {
        // Arm the one-shot notification before reading, so a change during the
        // read is picked up on the next pass. Both handles remain open.
        if unsafe { RegNotifyChangeKeyValue(key.0, 0, REG_NOTIFY_CHANGE_LAST_SET, event.0, 1) }
            != ERROR_SUCCESS
        {
            return;
        }
        let light = key.light(&name);
        if previous != Some(light) && executor::block_on(sender.send(light)).is_err() {
            return;
        }
        previous = Some(light);
        // No polling and no CPU wakeups until Windows signals a change.
        if unsafe { WaitForSingleObject(event.0, INFINITE) } != WAIT_OBJECT_0 {
            return;
        }
    }
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain([0]).collect()
}
