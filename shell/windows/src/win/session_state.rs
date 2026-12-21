//! Whether the user can see the desktop: the session's lock and the display's power. Windows tells
//! the message window of each change (`taskbar::Broadcast`); what is asked here covers a change
//! that was not heard.
#![allow(unsafe_code)]

use std::ffi::c_void;
use std::marker::PhantomData;
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM};
use windows::Win32::System::Power::{
    HPOWERNOTIFY, POWERBROADCAST_SETTING, RegisterPowerSettingNotification,
    UnregisterPowerSettingNotification,
};
use windows::Win32::System::RemoteDesktop::{
    NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification, WTSUnRegisterSessionNotification,
};
use windows::Win32::System::StationsAndDesktops::{
    CloseDesktop, DESKTOP_CONTROL_FLAGS, DESKTOP_READOBJECTS, OpenInputDesktop,
};
use windows::Win32::UI::WindowsAndMessaging::DEVICE_NOTIFY_WINDOW_HANDLE;
use windows::core::GUID;

/// GUID_SESSION_DISPLAY_STATUS: the display of this session, also over a remote connection.
const SESSION_DISPLAY: GUID = GUID::from_u128(0x2b84c20e_ad23_4ddf_93db_05ffbd7efca5);

/// Asks Windows to tell a window of the session's lock and the display's power, until dropped.
/// Not Send: it belongs to the window's thread.
pub struct SessionNotices {
    window: isize,
    display: Option<HPOWERNOTIFY>,
    _thread: PhantomData<*const ()>,
}

impl SessionNotices {
    /// A notice Windows refuses is let go: the pill is then followed as if always seen.
    pub fn new(window: isize) -> SessionNotices {
        // SAFETY: names a window of ours; undone in `drop`.
        let _ = unsafe { WTSRegisterSessionNotification(hwnd(window), NOTIFY_FOR_THIS_SESSION) };
        let mut notices = SessionNotices {
            window,
            display: None,
            _thread: PhantomData,
        };
        notices.ask_display();
        notices
    }

    /// Has Windows tell the display's state again: it does so each time the notice is asked for.
    /// False when it refuses.
    pub fn ask_display(&mut self) -> bool {
        self.forget_display();
        let recipient = HANDLE(self.window as *mut c_void);
        // SAFETY: names a window of ours and a constant; undone in `forget_display`.
        self.display = unsafe {
            RegisterPowerSettingNotification(
                recipient,
                &SESSION_DISPLAY,
                DEVICE_NOTIFY_WINDOW_HANDLE,
            )
        }
        .ok();
        self.display.is_some()
    }

    fn forget_display(&mut self) {
        if let Some(display) = self.display.take() {
            // SAFETY: the handle is the one the registration gave, given back once.
            let _ = unsafe { UnregisterPowerSettingNotification(display) };
        }
    }
}

impl Drop for SessionNotices {
    fn drop(&mut self) {
        self.forget_display();
        // SAFETY: undoes the registration made in `new`, for the same window.
        let _ = unsafe { WTSUnRegisterSessionNotification(hwnd(self.window)) };
    }
}

fn hwnd(window: isize) -> HWND {
    HWND(window as *mut c_void)
}

/// Whether the session is locked now: the desktop that takes the input cannot be opened then. Also
/// true while a secure prompt is up.
pub fn is_locked() -> bool {
    // SAFETY: opens the input desktop with the least right, and closes it once, here.
    match unsafe { OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS) } {
        Ok(desktop) => {
            // SAFETY: as above.
            let _ = unsafe { CloseDesktop(desktop) };
            false
        }
        Err(_) => true,
    }
}

/// Whether a PBT_POWERSETTINGCHANGE message says the display is off; None when it speaks of
/// another setting. A dimmed display is on.
///
/// # Safety
/// `lparam` must be that message's own, read while it is handled.
pub unsafe fn display_off(lparam: LPARAM) -> Option<bool> {
    // SAFETY: for this message `lparam` points to a POWERBROADCAST_SETTING, as the caller
    // promises.
    let setting = unsafe { (lparam.0 as *const POWERBROADCAST_SETTING).as_ref() }?;
    (setting.PowerSetting == SESSION_DISPLAY && setting.DataLength > 0)
        .then_some(setting.Data[0] == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_display_that_is_off_reads_as_off() {
        let read = |guid, value| {
            let setting = POWERBROADCAST_SETTING {
                PowerSetting: guid,
                DataLength: 4,
                Data: [value],
            };
            // SAFETY: the setting is alive for the call.
            unsafe { display_off(LPARAM(&raw const setting as isize)) }
        };
        assert_eq!(read(SESSION_DISPLAY, 0), Some(true));
        assert_eq!(read(SESSION_DISPLAY, 1), Some(false));
        assert_eq!(read(SESSION_DISPLAY, 2), Some(false));
        assert_eq!(read(GUID::zeroed(), 0), None);
    }
}
