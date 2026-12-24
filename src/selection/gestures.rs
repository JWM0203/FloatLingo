//! Mouse up/down only. The hook never reads text, waits for the UI thread,
//! or swallows a button event. Its thread pumps Windows messages independently.
use super::*;
use std::{
    cell::RefCell,
    collections::VecDeque,
    ptr::{null, null_mut},
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;

#[derive(Clone, Copy)]
struct Button {
    down: bool,
    at: Position,
}
thread_local! {
    static BUTTONS:RefCell<VecDeque<Button>>=const{RefCell::new(VecDeque::new())};
}
unsafe extern "system" fn observe(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && matches!(wp as u32, WM_LBUTTONDOWN | WM_LBUTTONUP) && lp != 0 {
        let p = (*(lp as *const MSLLHOOKSTRUCT)).pt;
        BUTTONS.with_borrow_mut(|queue| {
            if queue.len() >= 32 {
                queue.pop_front();
            }
            queue.push_back(Button {
                down: wp as u32 == WM_LBUTTONDOWN,
                at: (p.x, p.y),
            });
        });
    }
    CallNextHookEx(null_mut(), code, wp, lp)
}
struct Press {
    at: Position,
    id: u64,
    on_text: bool,
    origin: isize,
}
#[derive(Default)]
struct Motion {
    down: bool,
    held: Option<Press>,
    last: Option<(Position, Instant)>,
    transition: Option<Instant>,
}
// Sample at the press. Users frequently move the pointer off the text
// before the UI Automation worker has finished reading the selection.
fn text_cursor() -> bool {
    unsafe {
        let mut cursor = CURSORINFO {
            cbSize: std::mem::size_of::<CURSORINFO>() as u32,
            ..std::mem::zeroed()
        };
        GetCursorInfo(&mut cursor) != 0
            && !cursor.hCursor.is_null()
            && cursor.hCursor == LoadCursorW(null_mut(), IDC_IBEAM)
    }
}
impl Motion {
    fn button(&mut self, event: Button, opts: &Options, inbox: &Inbox, notify: &dyn Fn(Signal)) {
        self.transition = None;
        if event.down == self.down {
            return;
        }
        self.down = event.down;
        if opts.busy.load(Ordering::Acquire) || opts.tray_open.load(Ordering::Acquire) {
            self.held = None;
            self.last = None;
            return;
        }
        let at = event.at;
        if event.down {
            let id = opts.invalidate();
            let origin = unsafe { WindowFromPoint(POINT { x: at.0, y: at.1 }) };
            if unsafe { pid(origin) } != std::process::id() {
                notify(Signal::Outside);
                self.held = Some(Press {
                    at,
                    id,
                    on_text: text_cursor(),
                    origin: origin as isize,
                });
            } else {
                self.held = None;
                self.last = None;
            }
        } else if let Some(Press {
            at: first,
            id,
            on_text,
            origin,
        }) = self.held.take()
        {
            if !opts.enabled.load(Ordering::Acquire) || !opts.current(id) {
                self.last = None;
                return;
            }
            let double = self.last.is_some_and(|(p, t)| {
                !gesture(p, at, 5)
                    && t.elapsed()
                        < Duration::from_millis(u64::from(unsafe { GetDoubleClickTime() }))
            });
            let dragged = gesture(first, at, 4);
            // Keep a double-click as the start of the next click pair. Some
            // readers select the whole paragraph with a third click.
            self.last = (!dragged).then(|| (at, Instant::now()));
            if double || dragged {
                inbox.submit(Query {
                    window: unsafe { GetForegroundWindow() } as isize,
                    origin,
                    start: first,
                    point: at,
                    explicit: false,
                    on_text,
                    id,
                    when: Instant::now(),
                });
            }
        }
    }
}
#[cfg(test)]
mod writer_test;

pub(super) fn start(
    opts: Arc<Options>,
    inbox: Arc<Inbox>,
    notify: Arc<dyn Fn(Signal) + Send + Sync>,
) {
    thread::spawn(move || unsafe {
        for (i, c) in ['T', 'Q', 'L', 'H'].into_iter().enumerate() {
            if RegisterHotKey(
                null_mut(),
                (i + 1) as i32,
                MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                c as u32,
            ) == 0
            {
                notify(Signal::Conflict(c))
            }
        }
        let hook = SetWindowsHookExW(WH_MOUSE_LL, Some(observe), GetModuleHandleW(null()), 0);
        let mut motion = Motion::default();
        let mut escape = false;
        let mut msg: MSG = std::mem::zeroed();
        loop {
            // Handle sent hook callbacks promptly without polling the pointer on every move.
            MsgWaitForMultipleObjectsEx(0, null(), 18, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT {
                    if !hook.is_null() {
                        UnhookWindowsHookEx(hook);
                    }
                    return;
                }
                if msg.message != WM_HOTKEY || opts.tray_open.load(Ordering::Acquire) {
                    continue;
                }
                if opts.busy.load(Ordering::Acquire) {
                    if msg.wParam == 3 {
                        notify(Signal::Mic)
                    }
                    continue;
                }
                let id = opts.invalidate();
                match msg.wParam {
                    1 => {
                        let point = crate::desktop::pointer();
                        inbox.submit(Query {
                            window: GetForegroundWindow() as isize,
                            origin: 0,
                            start: point,
                            point,
                            explicit: true,
                            on_text: false,
                            id,
                            when: Instant::now(),
                        })
                    }
                    2 => notify(Signal::Shot),
                    3 => notify(Signal::Mic),
                    4 => notify(Signal::Toggle),
                    _ => (),
                }
            }
            while let Some(button) = BUTTONS.with_borrow_mut(|q| q.pop_front()) {
                motion.button(button, &opts, &inbox, &*notify)
            }
            // Keep a polling fallback if the hook is unavailable or removed by Windows.
            // Wait for a persistent mismatch because the callback precedes the OS state change.
            let down = GetAsyncKeyState(VK_LBUTTON as i32) < 0;
            if motion.down != down {
                let since = *motion.transition.get_or_insert_with(Instant::now);
                if hook.is_null() || since.elapsed() >= Duration::from_millis(22) {
                    motion.button(
                        Button {
                            down,
                            at: crate::desktop::pointer(),
                        },
                        &opts,
                        &inbox,
                        &*notify,
                    );
                }
            } else {
                motion.transition = None;
            }
            let esc = GetAsyncKeyState(VK_ESCAPE as i32) < 0;
            if !esc {
                opts.tray_esc.store(false, Ordering::Release);
            }
            if esc
                && !escape
                && !opts.tray_open.load(Ordering::Acquire)
                && !opts.tray_esc.load(Ordering::Acquire)
            {
                opts.invalidate();
                notify(Signal::Escape)
            }
            escape = esc;
        }
    });
}
