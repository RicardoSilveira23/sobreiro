//! Where the taskbar's tray icons and task buttons are, read from UI Automation. The question is
//! slow, so it is asked on a worker thread of its own, which keeps COM (multithreaded) and one
//! UI Automation client for its whole life. Questions are answered in the order they are asked.
//!
//! Most of a question's cost is listing the taskbar element's children, which UI Automation puts
//! together from the windows inside and owned by the taskbar. Those children are kept between
//! questions for as long as these windows are the same, and everything below them (the tray icons
//! and the buttons) is read afresh each time.
#![allow(unsafe_code)]

use crate::win::taskbar::{self, WindowSeen};
use sobreiro_core::display::flyout_placement::PixelRect;
use sobreiro_core::taskbar::taskbar_layout::{
    self, Element, FRAME_CLASS, MissingPart, TaskbarAnchors,
};
use std::ffi::c_void;
use std::sync::mpsc::{self, Receiver, SendError, Sender};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationCacheRequest, IUIAutomationElement, TreeScope,
    TreeScope_Children, TreeScope_Element, UIA_BoundingRectanglePropertyId,
    UIA_ClassNamePropertyId, UIA_ProcessIdPropertyId,
};

/// What the probe found: the anchors, or the part of the taskbar that was not found. No part when
/// UI Automation failed before the tree was read.
pub type Found = Result<TaskbarAnchors, Option<MissingPart>>;

/// What is done with an answer, on the worker thread.
pub type Reply = Box<dyn FnOnce(Found) + Send>;

struct Question {
    taskbar: isize,
    reply: Reply,
}

/// How many questions in a row use the kept children before they are listed again anyway.
const KEPT_FOR: u32 = 20;

/// The worker that asks UI Automation. It starts at the first question, and again if it ended.
#[derive(Default)]
pub struct Prober {
    questions: Option<Sender<Question>>,
}

impl Prober {
    /// Asks where the parts of `taskbar` are; `reply` gets the anchors, or None when the taskbar
    /// cannot be read (auto-hidden, restarting, no tray items) or anything fails. False when the
    /// question could not be sent, and `reply` will never be called.
    pub fn ask(&mut self, taskbar: isize, reply: Reply) -> bool {
        let mut question = Question { taskbar, reply };
        if let Some(questions) = &self.questions {
            match questions.send(question) {
                Ok(()) => return true,
                Err(SendError(back)) => question = back,
            }
        }
        self.questions = None;
        let (questions, answers_to) = mpsc::channel();
        let started = std::thread::Builder::new()
            .name("taskbar-probe".into())
            .spawn(move || work(answers_to));
        if started.is_err() {
            return false;
        }
        let sent = questions.send(question).is_ok();
        self.questions = Some(questions);
        sent
    }

    /// Lets go of a worker that does not answer: the next question starts another. The old one
    /// ends if its question ever returns.
    pub fn let_go(&mut self) {
        self.questions = None;
    }
}

fn work(questions: Receiver<Question>) {
    // SAFETY: starts COM on this thread, which is the worker's own; undone below, after the last
    // interface is dropped.
    let started = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
    {
        let mut reader: Option<Reader> = None;
        for question in questions.iter() {
            if reader.is_none() {
                reader = Reader::new();
            }
            let answer = match reader.as_mut() {
                Some(reader) => reader.query(question.taskbar),
                None => Err(None),
            };
            (question.reply)(answer);
        }
    }
    if started {
        // SAFETY: matches the CoInitializeEx above, on the same thread.
        unsafe { CoUninitialize() };
    }
}

fn client() -> Option<IUIAutomation> {
    // SAFETY: makes the system's UI Automation client, in this process, on a thread where COM
    // has been started.
    unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.ok()
}

/// The client, the one cache request every read uses, and the taskbar's children as last listed.
struct Reader {
    automation: IUIAutomation,
    cache: IUIAutomationCacheRequest,
    kept: Option<Kept>,
}

/// The children of a taskbar's element, and the windows they were listed from.
struct Kept {
    windows: Vec<WindowSeen>,
    parents: Vec<IUIAutomationElement>,
    uses: u32,
}

impl Reader {
    fn new() -> Option<Reader> {
        let automation = client()?;
        // SAFETY: COM calls on interfaces this thread made.
        let cache = unsafe {
            let cache = automation.CreateCacheRequest().ok()?;
            cache
                .SetTreeScope(TreeScope(TreeScope_Element.0 | TreeScope_Children.0))
                .ok()?;
            cache.AddProperty(UIA_ClassNamePropertyId).ok()?;
            cache.AddProperty(UIA_BoundingRectanglePropertyId).ok()?;
            cache.AddProperty(UIA_ProcessIdPropertyId).ok()?;
            cache
        };
        Some(Reader {
            automation,
            cache,
            kept: None,
        })
    }

    /// The taskbar's tree, as far as [`taskbar_layout::anchors_from_tree`] reads it: each child of
    /// the taskbar's element with its own children, and the frame's children among those.
    /// Err(None) on any failure.
    fn query(&mut self, taskbar: isize) -> Found {
        let (bounds, level1) = self.read_tree(taskbar).ok_or(None)?;
        let found = taskbar_layout::anchors_from_tree(bounds, &level1, std::process::id());
        if found.is_err() {
            self.kept = None;
        }
        found.map_err(Some)
    }

    /// The taskbar's rectangle and the tree `query` reads, or None when UI Automation fails.
    fn read_tree(&mut self, taskbar: isize) -> Option<(PixelRect, Vec<Element>)> {
        let bounds = taskbar::window_rect(taskbar)?;
        // Before the children are listed: a window that comes meanwhile then differs next time.
        let windows = taskbar::windows_with(taskbar);
        if let Some(mut kept) = self.kept.take()
            && kept.windows == windows
            && kept.uses < KEPT_FOR
            && let Some(level1) = self.read_parents(&kept.parents, bounds)
        {
            kept.uses += 1;
            self.kept = Some(kept);
            return Some((bounds, level1));
        }
        // SAFETY: a COM call on interfaces this thread made; the handle is only read by UI
        // Automation, which fails on one that is no window.
        let root = unsafe {
            self.automation
                .ElementFromHandleBuildCache(HWND(taskbar as *mut c_void), &self.cache)
        }
        .ok()?;
        let parents = cached_children(&root)?;
        let level1 = self.read_parents(&parents, bounds)?;
        self.kept = Some(Kept {
            windows,
            parents,
            uses: 0,
        });
        Some((bounds, level1))
    }

    /// The children of each parent, read now, and the frame's children among those.
    fn read_parents(
        &self,
        parents: &[IUIAutomationElement],
        bounds: PixelRect,
    ) -> Option<Vec<Element>> {
        let mut level1: Vec<Element> = Vec::new();
        // SAFETY: COM calls on interfaces this thread made, with arguments that live across each
        // call.
        unsafe {
            for parent in parents {
                let parent = parent.BuildUpdatedCache(&self.cache).ok()?;
                let mut children = Vec::new();
                for child in cached_children(&parent)? {
                    let mut element = read(&child)?;
                    if element.class_name == FRAME_CLASS {
                        let frame = child.BuildUpdatedCache(&self.cache).ok()?;
                        for button in cached_children(&frame)? {
                            // Only the rectangle is a must, as before the tray moved into the
                            // frame: a child whose class or process cannot be read is a task
                            // button.
                            let inner = match read(&button) {
                                Some(inner) => inner,
                                None => Element {
                                    class_name: String::new(),
                                    rect: to_pixels(button.CachedBoundingRectangle().ok()?),
                                    process_id: 0,
                                    children: Vec::new(),
                                },
                            };
                            element.children.push(inner);
                        }
                    }
                    children.push(element);
                }
                // Only its children are read: the parent itself is never an item.
                level1.push(Element {
                    class_name: String::new(),
                    rect: bounds,
                    process_id: 0,
                    children,
                });
            }
        }
        Some(level1)
    }
}

/// An element's cached class name, rectangle and process id, without its children. None when
/// UI Automation fails.
///
/// # Safety
/// The element must be one this thread holds, read with a cache that has those properties.
unsafe fn read(element: &IUIAutomationElement) -> Option<Element> {
    // SAFETY: COM calls on an interface this thread holds, as the caller promises.
    unsafe {
        Some(Element {
            class_name: element.CachedClassName().ok()?.to_string(),
            rect: to_pixels(element.CachedBoundingRectangle().ok()?),
            process_id: element.CachedProcessId().ok()? as u32,
            children: Vec::new(),
        })
    }
}

/// The cached children of an element, or None when UI Automation fails, as 1.1's query throws
/// then. An element without children gives no array (a success with nothing in it), not an
/// empty one; that alone reads as no children.
fn cached_children(element: &IUIAutomationElement) -> Option<Vec<IUIAutomationElement>> {
    // SAFETY: COM calls on an interface this thread holds; the index stays below the length.
    unsafe {
        let array = match element.GetCachedChildren() {
            Ok(array) => array,
            Err(error) if error.code().is_ok() => return Some(Vec::new()),
            Err(_) => return None,
        };
        let length = array.Length().ok()?;
        (0..length)
            .map(|index| array.GetElement(index).ok())
            .collect()
    }
}

fn to_pixels(rect: RECT) -> PixelRect {
    PixelRect {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use std::time::Instant;
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::Threading::{GetCurrentThread, GetThreadTimes};

    const QUESTIONS: u32 = 200;

    /// The processor time this thread has used, in milliseconds.
    fn cpu_ms() -> f64 {
        let mut times = [FILETIME::default(); 4];
        let [created, ended, kernel, user] = &mut times;
        // SAFETY: reads this thread's own times into four values of ours.
        unsafe { GetThreadTimes(GetCurrentThread(), created, ended, kernel, user) }.unwrap();
        let ms = |time: &FILETIME| {
            (f64::from(time.dwHighDateTime) * 4_294_967_296.0 + f64::from(time.dwLowDateTime))
                / 10_000.0
        };
        ms(kernel) + ms(user)
    }

    #[test]
    #[ignore = "reads the real taskbar, and prints what a question costs: run with --nocapture"]
    fn a_question_with_kept_children_answers_as_a_fresh_one() {
        taskbar::become_dpi_aware();
        // SAFETY: COM on this test's own thread, for its whole life.
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.unwrap();
        let taskbar = taskbar::find_taskbar();
        let mut reader = Reader::new().unwrap();
        for fresh in [true, false, true, false] {
            let (cpu, wall) = (cpu_ms(), Instant::now());
            for _ in 0..QUESTIONS {
                if fresh {
                    reader.kept = None;
                }
                reader.read_tree(taskbar).unwrap();
            }
            println!(
                "fresh {fresh}: {:.2} ms of processor time and {:.2} ms a question",
                (cpu_ms() - cpu) / f64::from(QUESTIONS),
                wall.elapsed().as_secs_f64() * 1000.0 / f64::from(QUESTIONS)
            );
        }
        // The taskbar may change between two reads, so a difference counts only when it stays.
        let same = (0..5).any(|_| {
            let kept = reader.read_tree(taskbar).unwrap();
            assert!(reader.kept.is_some());
            reader.kept = None;
            kept == reader.read_tree(taskbar).unwrap()
        });
        assert!(same);
    }
}
