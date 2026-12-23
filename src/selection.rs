//! UIA runs on a separate MTA. A gesture never sends a request, presses Ctrl+C or changes the clipboard.
use std::{
    ptr::null_mut,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, RwLock,
    },
    thread,
    time::{Duration, Instant},
};
use windows::Win32::{Foundation::POINT as UPoint, System::Com::*, UI::Accessibility::*};
use windows_sys::Win32::{
    Foundation::*,
    System::Threading::*,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
pub type Position = (i32, i32);
pub enum Signal {
    Escape,
    Outside,
    Shot,
    Mic,
    Toggle,
    Show(String, Position, bool),
    NoSelection,
    Conflict(char),
}
pub struct Options {
    pub enabled: AtomicBool,
    pub blocked: RwLock<String>,
    pub busy: AtomicBool,
}
impl Options {
    pub fn create(enabled: bool, blocked: String) -> Arc<Self> {
        Arc::new(Self {
            enabled: AtomicBool::new(enabled),
            busy: AtomicBool::new(false),
            blocked: RwLock::new(blocked),
        })
    }
}
fn exclude(exe: &str, list: &str) -> bool {
    list.split([',', '，', ';', '；', '\n'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .any(|s| s.eq_ignore_ascii_case(exe))
}
unsafe fn pid(hwnd: HWND) -> u32 {
    let mut id = 0;
    GetWindowThreadProcessId(hwnd, &mut id);
    id
}
unsafe fn allowed(w: HWND, list: &str) -> bool {
    let id = pid(w);
    if id == 0 || id == std::process::id() {
        return false;
    }
    let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id);
    if handle.is_null() {
        return false;
    }
    let mut path = [0u16; 1024];
    let mut n = path.len() as u32;
    let ok = QueryFullProcessImageNameW(handle, 0, path.as_mut_ptr(), &mut n);
    CloseHandle(handle);
    let path = String::from_utf16_lossy(&path[..n as usize]);
    ok != 0 && !exclude(path.rsplit('\\').next().unwrap_or(""), list)
}
unsafe fn read(uia: &IUIAutomation, point: Position, explicit: bool) -> Option<String> {
    let target = if explicit {
        uia.GetFocusedElement().ok()
    } else {
        uia.ElementFromPoint(UPoint {
            x: point.0,
            y: point.1,
        })
        .ok()
    };
    let walker = uia.RawViewWalker().ok()?;
    if let Some(mut node) = target {
        for _ in 0..9 {
            if node
                .CurrentIsPassword()
                .map(|v| v.as_bool())
                .unwrap_or(true)
            {
                return None;
            }
            if let Ok(pat) = node.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId)
            {
                if let Ok(ranges) = pat.GetSelection() {
                    let mut sections = Vec::new();
                    let count = ranges.Length().ok()?;
                    if count > 20 {
                        return None;
                    }
                    let mut available = 6001;
                    for i in 0..count {
                        let span = ranges.GetElement(i).ok()?;
                        if span
                            .CompareEndpoints(
                                TextPatternRangeEndpoint_Start,
                                &span,
                                TextPatternRangeEndpoint_End,
                            )
                            .ok()?
                            == 0
                        {
                            continue;
                        }
                        let s = span.GetText(available * 2).ok()?.to_string();
                        let s = s.trim();
                        if s.is_empty() {
                            continue;
                        }
                        available -= s.chars().count() as i32;
                        if available <= 0 {
                            return None;
                        }
                        sections.push(s.to_owned());
                    }
                    if !sections.is_empty() {
                        return Some(sections.join("\n"));
                    }
                }
            }
            let Ok(parent) = walker.GetParentElement(&node) else {
                break;
            };
            node = parent;
        }
    }
    None
}
#[derive(Clone, Copy)]
struct Query {
    window: isize,
    point: Position,
    explicit: bool,
    when: Instant,
}
fn gesture(a: Position, b: Position, threshold: i32) -> bool {
    (a.0 - b.0).abs() >= threshold || (a.1 - b.1).abs() >= threshold
}
pub fn listen(opts: Arc<Options>, notify: impl Fn(Signal) + Sync + Send + 'static) {
    let notify = Arc::new(notify);
    let deliver = notify.clone();
    let flags = opts.clone();
    let (tx, rx) = mpsc::sync_channel::<Query>(1);
    thread::spawn(move || unsafe {
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
            return;
        }
        let api: windows::core::Result<IUIAutomation> =
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER);
        while let Ok(q) = rx.recv() {
            if flags.busy.load(Ordering::Acquire) {
                continue;
            }
            if !q.explicit && !flags.enabled.load(Ordering::Acquire) {
                continue;
            }
            let win = q.window as HWND;
            if win != GetForegroundWindow() || !allowed(win, &flags.blocked.read().unwrap()) {
                continue;
            }
            thread::sleep(Duration::from_millis(48));
            if win != GetForegroundWindow()
                || (!q.explicit
                    && pid(WindowFromPoint(POINT {
                        x: q.point.0,
                        y: q.point.1,
                    })) != pid(win))
            {
                continue;
            }
            let selected = api.as_ref().ok().and_then(|a| read(a, q.point, q.explicit));
            if q.when.elapsed() > Duration::from_secs(2)
                || win != GetForegroundWindow()
                || GetAsyncKeyState(VK_LBUTTON as i32) < 0
            {
                continue;
            }
            if let Some(s) = selected {
                deliver(Signal::Show(s, q.point, q.explicit));
            } else if q.explicit {
                deliver(Signal::NoSelection);
            }
        }
        drop(api);
        CoUninitialize();
    });
    thread::spawn(move || unsafe {
        let keys = ['T', 'Q', 'L', 'H'];
        for (i, c) in keys.iter().enumerate() {
            if RegisterHotKey(
                null_mut(),
                (i + 1) as i32,
                MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                *c as u32,
            ) == 0
            {
                notify(Signal::Conflict(*c))
            }
        }
        let mut held = None;
        let mut last: Option<(Position, Instant)> = None;
        let mut escape = false;
        let mut msg: MSG = std::mem::zeroed();
        loop {
            let mut pt: POINT = std::mem::zeroed();
            if GetCursorPos(&mut pt) == 0 {
                thread::sleep(Duration::from_millis(180));
                continue;
            }
            let point = (pt.x, pt.y);
            let query = |explicit| {
                let _ = tx.try_send(Query {
                    window: GetForegroundWindow() as isize,
                    point,
                    explicit,
                    when: Instant::now(),
                });
            };
            while PeekMessageW(&mut msg, null_mut(), WM_HOTKEY, WM_HOTKEY, PM_REMOVE) != 0 {
                if opts.busy.load(Ordering::Acquire) && msg.wParam == 3 {
                    notify(Signal::Mic);
                }
                if !opts.busy.load(Ordering::Acquire) {
                    match msg.wParam {
                        1 => query(true),
                        2 => notify(Signal::Shot),
                        3 => notify(Signal::Mic),
                        4 => notify(Signal::Toggle),
                        _ => (),
                    }
                }
            }
            let down = GetAsyncKeyState(VK_LBUTTON as i32) < 0;
            let esc = GetAsyncKeyState(VK_ESCAPE as i32) < 0;
            if esc && !escape {
                notify(Signal::Escape);
            }
            if !opts.busy.load(Ordering::Acquire) {
                if down && held.is_none() {
                    let outside = pid(WindowFromPoint(pt)) != std::process::id();
                    if outside {
                        notify(Signal::Outside);
                    }
                    held = Some((point, outside))
                } else if !down {
                    if let Some((first, true)) = held.take() {
                        if opts.enabled.load(Ordering::Acquire) {
                            let double = last.is_some_and(|(p, t)| {
                                !gesture(p, point, 5)
                                    && t.elapsed()
                                        < Duration::from_millis(u64::from(GetDoubleClickTime()))
                            });
                            if double || gesture(first, point, 4) {
                                query(false);
                                last = None
                            } else {
                                last = Some((point, Instant::now()));
                            }
                        }
                    }
                }
            } else {
                held = None;
            }
            escape = esc;
            thread::sleep(Duration::from_millis(18));
        }
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn input_rules() {
        assert!(exclude("test.EXE", "a.exe， test.exe"));
        assert!(!exclude("a.exe", "aa.exe"));
        assert!(gesture((50, 20), (39, 20), 4));
        assert!(!gesture((4, 5), (5, 5), 4));
    }
}
