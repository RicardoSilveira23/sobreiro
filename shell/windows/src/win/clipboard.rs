//! Puts text on the clipboard, for Copy diagnostics. Nothing is read from it.
#![allow(unsafe_code)]

use std::ffi::c_void;
use std::time::Duration;
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};

/// The clipboard's format for Unicode text.
const UNICODE_TEXT: u32 = 13;
/// How many times a clipboard that another program holds open is tried.
const OPEN_TRIES: u32 = 5;
/// The wait between two of those tries.
const OPEN_WAIT: Duration = Duration::from_millis(30);

/// `text` with every line ending as CRLF, as the clipboard's text has it, as UTF-16 with its end.
fn wide(text: &str) -> Vec<u16> {
    let mut crlf = String::with_capacity(text.len() + text.len() / 16);
    for (at, line) in text.split('\n').enumerate() {
        if at > 0 {
            crlf.push_str("\r\n");
        }
        crlf.push_str(line.strip_suffix('\r').unwrap_or(line));
    }
    crlf.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Replaces the clipboard's content with `text`, owned by the window `owner`. The text is put in
/// memory first, so a failure there leaves the clipboard as it was. False when any step failed.
pub fn set_text(owner: isize, text: &str) -> bool {
    let Some(block) = make_block(&wide(text)) else {
        return false;
    };
    let owner = HWND(owner as *mut c_void);
    let mut opened = false;
    for attempt in 0..OPEN_TRIES {
        // SAFETY: `owner` is a window handle or null; Windows checks it.
        if unsafe { OpenClipboard(Some(owner)) }.is_ok() {
            opened = true;
            break;
        }
        if attempt + 1 < OPEN_TRIES {
            std::thread::sleep(OPEN_WAIT);
        }
    }
    if !opened {
        free(block);
        return false;
    }
    // SAFETY: the clipboard is open on this thread.
    let mut done = unsafe { EmptyClipboard() }.is_ok();
    // SAFETY: the clipboard is open, and `block` holds a null-ended UTF-16 text; Windows owns the
    // block once it takes it.
    done = done && unsafe { SetClipboardData(UNICODE_TEXT, Some(HANDLE(block.0))) }.is_ok();
    if !done {
        free(block);
    }
    // SAFETY: this thread opened the clipboard above.
    let closed = unsafe { CloseClipboard() }.is_ok();
    done && closed
}

/// A movable block of memory holding `units`, or none.
fn make_block(units: &[u16]) -> Option<HGLOBAL> {
    let bytes = size_of_val(units);
    // SAFETY: a movable block of `bytes` bytes.
    let block = unsafe { GlobalAlloc(GMEM_MOVEABLE, bytes) }.ok()?;
    // SAFETY: `block` was just made and is not locked.
    let target = unsafe { GlobalLock(block) };
    if target.is_null() {
        free(block);
        return None;
    }
    // SAFETY: `target` points at `bytes` bytes, which is the size of `units`, and they do not
    // overlap.
    unsafe { std::ptr::copy_nonoverlapping(units.as_ptr(), target.cast::<u16>(), units.len()) };
    // SAFETY: `block` is locked once, above. It reports an error when the count reaches zero,
    // which is what is wanted here.
    let _ = unsafe { GlobalUnlock(block) };
    Some(block)
}

/// Gives back a block that the clipboard did not take.
fn free(block: HGLOBAL) {
    // SAFETY: the block is ours: the clipboard did not take it.
    let _ = unsafe { GlobalFree(Some(block)) };
}

#[cfg(test)]
mod tests {
    use super::wide;

    #[test]
    fn the_text_has_crlf_line_ends_and_a_null_end() {
        let text = |units: Vec<u16>| String::from_utf16_lossy(&units);
        assert_eq!(text(wide("a\nb\n")), "a\r\nb\r\n\0");
        assert_eq!(text(wide("a\r\nb")), "a\r\nb\0");
        assert_eq!(wide(""), [0]);
    }
}
