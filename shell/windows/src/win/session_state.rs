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
    NOTIFY_FOR_THIS_SESSION, WTS_CURRENT_SESSION, WTS_SESSIONSTATE_LOCK, WTS_SESSIONSTATE_UNLOCK,
    WTSFreeMemory, WTSINFOEXW, WTSQuerySessionInformationW, WTSRegisterSessionNotification,
    WTSSessionInfoEx, WTSUnRegisterSessionNotification,
};
use windows::Win32::UI::WindowsAndMessaging::DEVICE_NOTIFY_WINDOW_HANDLE;
use windows::core::{GUID, PWSTR};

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

/// Whether the session is locked now; None when Windows cannot say. The input desktop is no sign
/// of it: the lock screen's curtain is on the user's own desktop.
pub fn is_locked() -> Option<bool> {
    let mut buffer = PWSTR::null();
    let mut size = 0u32;
    // SAFETY: `buffer` and `size` are alive for the call; the buffer Windows makes is freed below.
    unsafe {
        WTSQuerySessionInformationW(
            None,
            WTS_CURRENT_SESSION,
            WTSSessionInfoEx,
            &raw mut buffer,
            &raw mut size,
        )
    }
    .ok()?;
    if buffer.is_null() {
        return None;
    }
    let whole = size as usize >= size_of::<WTSINFOEXW>();
    // SAFETY: the buffer holds a WTSINFOEXW when it has its size; read unaligned, as a copy.
    let info = whole.then(|| unsafe { buffer.0.cast::<WTSINFOEXW>().read_unaligned() });
    // SAFETY: the buffer is the one the call gave, freed once and not used after.
    unsafe { WTSFreeMemory(buffer.0.cast::<c_void>()) };
    let info = info.filter(|info| info.Level == 1)?;
    // SAFETY: level 1 says which part of the union is filled.
    locked_from(unsafe { info.Data.WTSInfoExLevel1.SessionFlags } as u32)
}

fn locked_from(flags: u32) -> Option<bool> {
    match flags {
        WTS_SESSIONSTATE_LOCK => Some(true),
        WTS_SESSIONSTATE_UNLOCK => Some(false),
        _ => None,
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
    fn the_flags_read_as_locked_unlocked_or_unknown() {
        assert_eq!(locked_from(0), Some(true));
        assert_eq!(locked_from(1), Some(false));
        assert_eq!(locked_from(u32::MAX), None);
    }

    /// Read only. A session with no lock state, as a build machine's may be, gives None.
    #[test]
    fn windows_answer_is_read() {
        println!("locked: {:?}", is_locked());
    }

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
