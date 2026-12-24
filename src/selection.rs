//! Gesture detection and UIA reads never touch the clipboard or network.
//! A compatible app can offer a deferred action without reading any text.
mod compat;
pub(crate) use compat::{CopyResult, Source};
mod gestures;
use std::{
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Condvar, Mutex, RwLock,
    },
    thread,
    time::{Duration, Instant},
};
use windows::{
    core::Interface,
    Win32::{Foundation::POINT as UPoint, System::Com::*, UI::Accessibility::*},
};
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
    Show(String, Position, bool, u64),
    Offer(Source, Position, bool, u64),
    NoSelection(u64),
    Conflict(char),
}
pub struct Options {
    pub enabled: AtomicBool,
    pub compat: AtomicBool,
    pub blocked: RwLock<String>,
    pub busy: AtomicBool,
    pub tray_open: AtomicBool,
    pub tray_esc: AtomicBool,
    revision: AtomicU64,
}
impl Options {
    pub fn create(enabled: bool, blocked: String) -> Arc<Self> {
        Arc::new(Self {
            enabled: AtomicBool::new(enabled),
            compat: AtomicBool::new(true),
            busy: AtomicBool::new(false),
            tray_open: AtomicBool::new(false),
            tray_esc: AtomicBool::new(false),
            blocked: RwLock::new(blocked),
            revision: AtomicU64::new(0),
        })
    }
    // Advance at pointer-down, not just after a successful read. A simple
    // click or Escape must also prevent an old request reopening the bar.
    pub(crate) fn invalidate(&self) -> u64 {
        self.revision.fetch_add(1, Ordering::AcqRel).wrapping_add(1)
    }
    pub fn current(&self, id: u64) -> bool {
        self.revision.load(Ordering::Acquire) == id
    }
    fn accepts(&self, q: Query) -> bool {
        self.current(q.id)
            && !self.tray_open.load(Ordering::Acquire)
            && !self.busy.load(Ordering::Acquire)
            && (q.explicit || self.enabled.load(Ordering::Acquire))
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
    allowed_process(pid(w), list)
}
unsafe fn allowed_process(id: u32, list: &str) -> bool {
    executable(id).is_some_and(|exe| !exclude(&exe, list))
}
unsafe fn executable(id: u32) -> Option<String> {
    if id == 0 || id == std::process::id() {
        return None;
    }
    let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id);
    if handle.is_null() {
        return None;
    }
    let mut path = [0u16; 1024];
    let mut n = path.len() as u32;
    let ok = QueryFullProcessImageNameW(handle, 0, path.as_mut_ptr(), &mut n);
    CloseHandle(handle);
    if ok == 0 || n as usize > path.len() {
        return None;
    }
    let path = String::from_utf16_lossy(&path[..n as usize]);
    Some(path.rsplit('\\').next()?.to_owned())
}

#[derive(Clone, Copy, Debug)]
struct Query {
    window: isize,
    // The control under the initial press can be covered by a popup after
    // button-up. Only the validated Writer pane uses this hint.
    origin: isize,
    start: Position,
    point: Position,
    explicit: bool,
    on_text: bool,
    id: u64,
    when: Instant,
}
// Overwrite pending work instead of dropping the most recent mouse-up
// while a provider in another process is busy.
#[derive(Default)]
struct Inbox {
    next: Mutex<Option<Query>>,
    available: Condvar,
}
impl Inbox {
    fn submit(&self, q: Query) {
        *self.next.lock().unwrap() = Some(q);
        self.available.notify_one();
    }
    fn take(&self) -> Query {
        let lock = self.next.lock().unwrap();
        self.available
            .wait_while(lock, |q| q.is_none())
            .unwrap()
            .take()
            .unwrap()
    }
}

const ATTEMPTS: [u64; 5] = [22, 60, 118, 205, 345];
const LIMIT: Duration = Duration::from_millis(1050);
enum Read {
    Found(String),
    Empty,
    Protected,
}
fn retry(
    mut valid: impl FnMut() -> bool,
    mut pause: impl FnMut(u64),
    mut attempt: impl FnMut(usize) -> Read,
) -> Option<Read> {
    for (index, delay) in ATTEMPTS.into_iter().enumerate() {
        if !valid() {
            return None;
        }
        pause(delay);
        if !valid() {
            return None;
        }
        let result = attempt(index);
        if !valid() {
            return None;
        }
        if !matches!(result, Read::Empty) {
            return Some(result);
        }
    }
    Some(Read::Empty)
}

unsafe fn automation() -> Option<IUIAutomation> {
    let api: windows::core::Result<IUIAutomation> =
        CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER);
    let api = api
        .or_else(|_| CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER))
        .ok()?;
    if let Ok(config) = api.cast::<IUIAutomation2>() {
        let _ = config.SetConnectionTimeout(450);
        let _ = config.SetTransactionTimeout(400);
    }
    Some(api)
}

unsafe fn target_at(win: HWND, pt: Position) -> bool {
    let hit = WindowFromPoint(POINT { x: pt.0, y: pt.1 });
    !hit.is_null() && (win == hit || GetAncestor(hit, GA_ROOT) == GetAncestor(win, GA_ROOT))
}

unsafe fn read(
    api: &IUIAutomation,
    q: Query,
    opts: &Options,
    index: usize,
    standard_selection: &mut bool,
) -> Read {
    let mut position = q.point;
    if !q.explicit {
        // If the drag ended over a gutter or overlay, retry the original
        // endpoint inside the same foreground window. Never use unrelated focus.
        if index == 2 || index == 4 || !target_at(q.window as HWND, position) {
            position = q.start;
        }
        if !target_at(q.window as HWND, position) {
            return Read::Empty;
        }
    }
    let target = if q.explicit {
        api.GetFocusedElement()
    } else {
        api.ElementFromPoint(UPoint {
            x: position.0,
            y: position.1,
        })
    };
    let Ok(mut node) = target else {
        return Read::Empty;
    };
    // Embedded documents can have a different owner from the outer HWND.
    // Apply the exclusion list to both before requesting a text pattern.
    if let Ok(owner) = node.CurrentProcessId() {
        let owner = owner as u32;
        if owner != pid(q.window as HWND) && !allowed_process(owner, &opts.blocked.read().unwrap())
        {
            return Read::Protected;
        }
    }
    let Ok(walker) = api.RawViewWalker() else {
        return Read::Empty;
    };
    // A Chromium document can sit many levels above a span in a web page.
    for _ in 0..32 {
        if !opts.accepts(q) || q.when.elapsed() > LIMIT || GetForegroundWindow() != q.window as HWND
        {
            return Read::Empty;
        }
        match node.CurrentIsPassword() {
            Ok(b) if b.as_bool() => return Read::Protected,
            Err(_) => return Read::Empty,
            _ => (),
        }
        if let Ok(pat) = node.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId) {
            if let Some(s) = selected_text(&pat, standard_selection) {
                return Read::Found(s);
            }
        }
        if node.CurrentControlType().ok() == Some(UIA_WindowControlTypeId) {
            break;
        }
        let Ok(parent) = walker.GetParentElement(&node) else {
            break;
        };
        node = parent;
    }
    Read::Empty
}
unsafe fn selected_text(
    pat: &IUIAutomationTextPattern,
    standard_selection: &mut bool,
) -> Option<String> {
    let ranges = pat.GetSelection().ok()?;
    let count = ranges.Length().ok()?;
    *standard_selection = true;
    if !(1..=20).contains(&count) {
        return None;
    }
    let mut sections = Vec::new();
    let mut remaining = 6000usize;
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
        let s = span.GetText((2 * remaining + 2) as i32).ok()?.to_string();
        let text = s.trim();
        if text.is_empty() {
            continue;
        }
        remaining =
            remaining.checked_sub(text.chars().count() + usize::from(!sections.is_empty()))?;
        sections.push(text.to_owned());
    }
    (!sections.is_empty()).then(|| sections.join("\n"))
}
fn worker(opts: Arc<Options>, inbox: Arc<Inbox>, notify: Arc<dyn Fn(Signal) + Sync + Send>) {
    thread::spawn(move || unsafe {
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
            return;
        }
        let mut api = None;
        loop {
            let q = inbox.take();
            let win = q.window as HWND;
            let valid = || opts.accepts(q) && win == GetForegroundWindow();
            if !valid() || !allowed(win, &opts.blocked.read().unwrap()) {
                continue;
            }
            let mut standard_selection = false;
            let result = retry(
                || valid() && q.when.elapsed() < LIMIT,
                |ms| {
                    let until = q.when + Duration::from_millis(ms);
                    while opts.current(q.id) && Instant::now() < until {
                        thread::sleep(
                            until
                                .saturating_duration_since(Instant::now())
                                .min(Duration::from_millis(10)),
                        );
                    }
                },
                |n| {
                    if api.is_none() {
                        api = automation()
                    }
                    let result = api.as_ref().map_or(Read::Empty, |reader| {
                        read(reader, q, &opts, n, &mut standard_selection)
                    });
                    if matches!(result, Read::Empty)
                        && n < 2
                        && valid()
                        && opts.compat.load(Ordering::Acquire)
                    {
                        if let Some(text) = Source::dragged_writer(q, &opts) {
                            return Read::Found(text);
                        }
                    }
                    result
                },
            );
            let late = q.when.elapsed() >= LIMIT;
            if late {
                api = None
            }
            if !valid() || GetAsyncKeyState(VK_LBUTTON as i32) < 0 {
                continue;
            }
            match result {
                Some(Read::Found(s)) if !late => notify(Signal::Show(s, q.point, q.explicit, q.id)),
                Some(Read::Protected) => (),
                // Keep the original retry schedule for the fallback toolbar.
                // Never issue Copy on behalf of a gesture.
                Some(Read::Empty) if !late && opts.compat.load(Ordering::Acquire) => {
                    if let Some(source) = Source::detect(q, &opts, standard_selection) {
                        let text = source.writer_text(&opts);
                        if !valid()
                            || !opts.compat.load(Ordering::Acquire)
                            || GetAsyncKeyState(VK_LBUTTON as i32) < 0
                            || !source.active(&opts)
                        {
                            continue;
                        }
                        if let Some(text) = text.filter(|_| q.when.elapsed() < LIMIT) {
                            notify(Signal::Show(text, q.point, q.explicit, q.id))
                        } else {
                            notify(Signal::Offer(source, q.point, q.explicit, q.id))
                        }
                    } else if q.explicit {
                        notify(Signal::NoSelection(q.id))
                    }
                }
                _ if q.explicit => notify(Signal::NoSelection(q.id)),
                _ => (),
            }
        }
    });
}
pub fn listen(opts: Arc<Options>, notify: impl Fn(Signal) + Sync + Send + 'static) {
    let inbox = Arc::new(Inbox::default());
    let notify = Arc::new(notify);
    for _ in 0..2 {
        worker(opts.clone(), inbox.clone(), notify.clone());
    }
    gestures::start(opts, inbox, notify);
}
fn gesture(a: Position, b: Position, threshold: i32) -> bool {
    (a.0 - b.0).abs() >= threshold || (a.1 - b.1).abs() >= threshold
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

    fn sample(id: u64) -> Query {
        Query {
            window: 0,
            origin: 0,
            id,
            when: Instant::now(),
            explicit: false,
            on_text: true,
            start: (100, 65),
            point: (160, 65),
        }
    }
    #[test]
    fn newest_request_replaces_old_pending_work() {
        let inbox = Inbox::default();
        let opts = Options::create(true, String::new());
        let first = sample(opts.invalidate());
        inbox.submit(first);
        let in_flight = inbox.take();
        for _ in 0..2000 {
            inbox.submit(sample(opts.invalidate()));
        }
        assert!(!opts.accepts(in_flight));
        let last = inbox.take();
        assert_eq!(last.id, 2001);
        assert!(opts.accepts(last));
        assert!(inbox.next.lock().unwrap().is_none());
    }
    #[test]
    fn slow_provider_only_publishes_the_current_selection() {
        let mut times = vec![];
        let result = retry(
            || true,
            |t| times.push(t),
            |index| {
                if index < 3 {
                    Read::Empty
                } else {
                    Read::Found("latest".into())
                }
            },
        );
        assert!(matches!(result,Some(Read::Found(s)) if s=="latest"));
        assert_eq!(times, &ATTEMPTS[..4]);
        let opts = Options::create(true, String::new());
        let q = sample(opts.invalidate());
        let stale = retry(
            || opts.accepts(q),
            |_| {},
            |_| {
                opts.invalidate();
                Read::Found("previous gesture".into())
            },
        );
        assert!(stale.is_none());
    }
    #[test]
    fn cancelled_or_protected_selections_do_not_retry() {
        let mut tries = 0;
        assert!(matches!(
            retry(
                || true,
                |_| {},
                |_| {
                    tries += 1;
                    Read::Protected
                }
            ),
            Some(Read::Protected)
        ));
        assert_eq!(tries, 1);
        let opts = Options::create(true, String::new());
        let q = sample(opts.invalidate());
        let result = retry(
            || opts.accepts(q),
            |_| {
                opts.invalidate();
            },
            |_| panic!("unexpected read"),
        );
        assert!(result.is_none());
        let q = sample(opts.invalidate());
        opts.enabled.store(false, Ordering::Release);
        assert!(!opts.accepts(q));
        assert!(opts.accepts(Query {
            explicit: true,
            ..q
        }));
        opts.tray_open.store(true, Ordering::Release);
        assert!(!opts.accepts(Query {
            explicit: true,
            ..q
        }));
        opts.tray_open.store(false, Ordering::Release);
        opts.busy.store(true, Ordering::Release);
        assert!(!opts.accepts(Query {
            explicit: true,
            ..q
        }));
    }
    #[test]
    fn empty_result_stops_after_a_finite_number_of_attempts() {
        let mut tries = 0;
        assert!(matches!(
            retry(
                || true,
                |_| {},
                |_| {
                    tries += 1;
                    Read::Empty
                }
            ),
            Some(Read::Empty)
        ));
        assert_eq!(tries, ATTEMPTS.len());
    }
}
