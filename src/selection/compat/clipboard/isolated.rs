//! Run only on a separate, non-interactive window station with a private
//! clipboard. There is no SendInput, mouse automation or service request.
use super::*;
use windows_sys::Win32::System::StationsAndDesktops::*;

#[test]
#[ignore = "requires permission to create an isolated Windows station"]
fn clipboard_round_trip() {
    const CHILD: &str = "FLOATLINGO_PRIVATE_CLIPBOARD_TEST";
    if std::env::var_os(CHILD).is_none() {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .env(CHILD, "1")
            .args([
                "--ignored",
                "--exact",
                "selection::compat::clipboard::isolated::clipboard_round_trip",
                "--test-threads=1",
                "--nocapture",
            ])
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }
    unsafe {
        let name = format!("FloatLingoTest-{}", uuid::Uuid::new_v4());
        let wide: Vec<_> = name.encode_utf16().chain([0]).collect();
        let original = GetProcessWindowStation();
        let station = CreateWindowStationW(wide.as_ptr(), 0, GENERIC_ALL, null());
        assert!(!station.is_null() && station != original);
        assert_ne!(SetProcessWindowStation(station), 0);
        let desktop = CreateDesktopW(w!("Private"), null(), null(), 0, GENERIC_ALL, null());
        assert!(!desktop.is_null());
        assert_ne!(SetThreadDesktop(desktop), 0);
        let mut actual = [0u16; 96];
        let mut len = 0;
        assert_ne!(
            GetUserObjectInformationW(
                GetProcessWindowStation(),
                UOI_NAME,
                actual.as_mut_ptr().cast(),
                192,
                &mut len
            ),
            0
        );
        assert_eq!(actual[..wide.len()], wide);
        let mut flags: USEROBJECTFLAGS = std::mem::zeroed();
        assert_ne!(
            GetUserObjectInformationW(
                GetProcessWindowStation(),
                UOI_FLAGS,
                (&mut flags as *mut USEROBJECTFLAGS).cast(),
                size_of::<USEROBJECTFLAGS>() as u32,
                &mut len
            ),
            0
        );
        assert_eq!(flags.dwFlags & 1, 0, "interactive station");
        assert_eq!(CountClipboardFormats(), 0);
        // The new station and desktop are private to this short-lived child.
        exercise(desktop);
    }
}

unsafe fn put(format: u32, bytes: &[u8]) {
    let h = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
    assert!(!h.is_null());
    let ptr = GlobalLock(h).cast::<u8>();
    assert!(!ptr.is_null());
    std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
    GlobalUnlock(h);
    assert!(!SetClipboardData(format, h).is_null());
}
unsafe fn exercise(desktop: HDESK) {
    let app = Window::new().unwrap();
    let html = RegisterClipboardFormatW(w!("HTML Format"));
    let process = std::process::id();
    let src = Source {
        root: 1,
        focus: 1,
        process,
        focus_process: process,
        host: Host::Wps,
        writer_view: 0,
    };
    let set = |text: &str, rich: bool, owner: HWND| {
        assert_ne!(OpenClipboard(owner), 0);
        assert_ne!(EmptyClipboard(), 0);
        if rich {
            put(html, b"<b>keep</b>\0");
        }
        let bytes: Vec<u8> = text
            .encode_utf16()
            .chain([0])
            .flat_map(u16::to_le_bytes)
            .collect();
        put(CF_UNICODETEXT as u32, &bytes);
        assert_ne!(CloseClipboard(), 0);
    };
    let check = |expected: &str, rich: bool| {
        let open = app.open().unwrap();
        assert_eq!(open.text().as_deref(), Some(expected));
        assert_eq!(IsClipboardFormatAvailable(html) != 0, rich);
        if rich {
            let h = GetClipboardData(html);
            assert!(!h.is_null() && GlobalSize(h) >= 12);
            let p = GlobalLock(h);
            assert!(!p.is_null());
            assert_eq!(
                std::slice::from_raw_parts(p.cast::<u8>(), 12),
                b"<b>keep</b>\0"
            );
            GlobalUnlock(h);
        }
    };
    // Many screenshots are DIB data only. Check that the previous
    // bitmap survives a temporary text copy.
    let dib: [u32; 11] = [40, 1, 1, 1 | (32 << 16), 0, 4, 0, 0, 0, 0, 0x102030];
    let pixels: Vec<_> = dib.into_iter().flat_map(u32::to_le_bytes).collect();
    {
        let _open = app.open().unwrap();
        assert_ne!(EmptyClipboard(), 0);
        put(CF_DIB as u32, &pixels);
    }
    let backup = Backup::prepare().unwrap();
    assert!(backup.unchanged());
    set("copy when previous data is an image", false, app.0);
    assert!(matches!(
        backup.receive(src, || true),
        CopyResult::Review(_)
    ));
    {
        let _open = app.open().unwrap();
        let handle = GetClipboardData(CF_DIB as u32);
        assert!(!handle.is_null() && GlobalSize(handle) >= pixels.len());
        let ptr = GlobalLock(handle);
        assert!(!ptr.is_null());
        assert_eq!(
            std::slice::from_raw_parts(ptr.cast::<u8>(), pixels.len()),
            pixels
        );
        GlobalUnlock(handle);
    }
    set("保留旧内容", true, app.0);
    let backup = Backup::prepare().unwrap();
    assert!(backup.unchanged());
    set(" 汉字 and English ", false, app.0);
    assert!(matches!(backup.receive(src,||true),CopyResult::Review(t) if t=="汉字 and English"));
    check("保留旧内容", true);
    // First announce an intermediate format, then publish Unicode text
    // after the original 550 ms deadline. This uses the private station.
    let backup = Backup::prepare().unwrap();
    let private_desktop = desktop as isize;
    let publisher = thread::spawn(move || {
        assert_ne!(SetThreadDesktop(private_desktop as HDESK), 0);
        let owner = Window::new().unwrap();
        {
            let _open = owner.open().unwrap();
            assert_ne!(EmptyClipboard(), 0);
            put(html, b"<b>partial</b>\0");
        }
        thread::sleep(Duration::from_millis(680));
        let deadline = Instant::now() + Duration::from_millis(450);
        loop {
            if let Some(_open) = owner.open() {
                put(CF_UNICODETEXT as u32, b"W\0P\0S\0\0\0");
                break;
            }
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(3));
        }
        // Keep the publishing window alive until the reader restores the snapshot.
        while GetClipboardOwner() == owner.0 && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(5));
        }
    });
    let result = backup.receive(src, || true);
    publisher.join().unwrap();
    assert!(matches!(result, CopyResult::Review(t) if t == "WPS"));
    check("保留旧内容", true);

    let backup = Backup::prepare().unwrap();
    set("anonymous", false, null_mut());
    assert!(matches!(backup.receive(src,||true),CopyResult::Review(t) if t=="anonymous"));
    check("保留旧内容", true);
    let backup = Backup::prepare().unwrap();
    set("other application", false, app.0);
    let different = Source {
        process: process + 4,
        focus_process: process + 4,
        ..src
    };
    assert!(matches!(
        backup.receive(different, || true),
        CopyResult::Cancelled
    ));
    check("other application", false);

    let backup = Backup::prepare().unwrap();
    assert!(matches!(
        backup.receive(src, || true),
        CopyResult::Failed(_)
    ));
    check("other application", false);
}
