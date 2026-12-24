//! Opt-in live Writer regression. Replay two internal button events without
//! moving the pointer, injecting OS input or asking WPS to copy anything.
use super::*;
use windows_sys::Win32::UI::HiDpi::{
    SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};

struct Cover(HWND);
impl Drop for Cover {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.0);
        }
    }
}

#[test]
#[ignore = "requires a foreground WPS Writer test selection and physical screen coordinates"]
fn covered_selection() {
    let spec = std::env::var("FLOATLINGO_TEST_DRAG").expect("expected HWND,x1,y1,x2,y2");
    let mut fields = spec.split(',');
    let view = fields.next().unwrap().parse::<isize>().unwrap() as HWND;
    let mut coords = fields.map(|v| v.parse::<i32>().unwrap());
    let start = (coords.next().unwrap(), coords.next().unwrap());
    let end = (coords.next().unwrap(), coords.next().unwrap());
    assert!(start.1 == end.1 && (4..=500).contains(&(end.0 - start.0)));

    let opts = Options::create(true, String::new());
    let inbox = Arc::new(Inbox::default());
    let mut motion = Motion::default();
    let outside = |msg| assert!(matches!(msg, Signal::Outside));
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let hit = |at: Position| WindowFromPoint(POINT { x: at.0, y: at.1 });
        assert!(!view.is_null() && hit(start) == view && hit(end) == view);
        assert_eq!(GetAncestor(view, GA_ROOT), GetForegroundWindow());
        motion.button(
            Button {
                down: true,
                at: start,
            },
            &opts,
            &inbox,
            &outside,
        );
        // Mimic a floating action bar over both endpoints after mouse-down.
        let cover = Cover(CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            windows_sys::w!("BUTTON"),
            null(),
            WS_POPUP,
            start.0 - 5,
            start.1 - 6,
            end.0 - start.0 + 10,
            12,
            null_mut(),
            null_mut(),
            null_mut(),
            null(),
        ));
        assert!(!cover.0.is_null());
        SetWindowPos(
            cover.0,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
        );
        assert!(hit(start) == cover.0 && hit(end) == cover.0);
        motion.button(
            Button {
                down: false,
                at: end,
            },
            &opts,
            &inbox,
            &outside,
        );
        let q = inbox.next.lock().unwrap().expect("missing gesture");
        assert_eq!(q.origin, view as isize);
        assert!(!target_at(q.window as HWND, q.start));
        assert!(Source::detect(q, &opts, false).is_none());
        let (tx, rx) = std::sync::mpsc::channel();
        worker(
            opts,
            inbox,
            Arc::new(move |signal| {
                let _ = tx.send(signal);
            }),
        );
        let reply = rx.recv_timeout(Duration::from_secs(2)).expect("no toolbar");
        assert!(
            matches!(reply,Signal::Show(s,at,false,id) if !s.is_empty() && at==end && id==q.id)
        );
        assert_eq!(GetForegroundWindow(), q.window as HWND);
        eprintln!("Writer selection available after {:?}", q.when.elapsed());
    }
}
