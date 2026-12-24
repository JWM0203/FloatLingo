//! Read a WPS Writer selection from the exact document pane. No global
//! application lookup, document activation, simulated keys or clipboard access.
use super::*;
use windows::{
    core::{w, BSTR, GUID, PCWSTR, VARIANT},
    Win32::Foundation::HWND as WinHandle,
};

// The worker has already entered COM. Hold all interfaces on this thread
// and release them before returning the owned text to the UI.
unsafe fn property(obj: &IDispatch, name: PCWSTR) -> Option<VARIANT> {
    let iid = GUID::zeroed();
    let mut id = 0;
    let mut result = VARIANT::default();
    obj.GetIDsOfNames(&iid, &name, 1, 0x400, &mut id).ok()?;
    obj.Invoke(
        id,
        &iid,
        0x400,
        DISPATCH_PROPERTYGET,
        &DISPPARAMS::default(),
        Some(&mut result),
        None,
        None,
    )
    .ok()?;
    Some(result)
}
unsafe fn object(obj: &IDispatch, name: PCWSTR) -> Option<IDispatch> {
    IDispatch::try_from(&property(obj, name)?).ok()
}
unsafe fn number(obj: &IDispatch, name: PCWSTR) -> Option<i32> {
    i32::try_from(&property(obj, name)?).ok()
}

unsafe fn class_is(hwnd: HWND, name: &str) -> bool {
    let mut buf = [0u16; 32];
    let n = GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
    n > 0 && buf[..n as usize].iter().copied().eq(name.encode_utf16())
}

unsafe fn related(a: HWND, b: HWND) -> bool {
    a == b || IsChild(a, b) != 0 || IsChild(b, a) != 0
}

// Two WPS tabs can share an OpusApp root and still have different
// _WwB document windows. Never search through other tabs for any selection.
pub(super) unsafe fn pane(root: HWND, focus: HWND, hit: HWND) -> Option<HWND> {
    if root.is_null() || focus.is_null() || hit.is_null() || !related(focus, hit) {
        return None;
    }
    let view = if class_is(hit, "_WwG") {
        hit
    } else if class_is(focus, "_WwG") {
        focus
    } else if class_is(hit, "_WwB") {
        // The hotkey can target the document window rather than its
        // editing child. Only accept a single, unambiguous editing view.
        let cls = windows_sys::w!("_WwG");
        let first = FindWindowExW(hit, std::ptr::null_mut(), cls, std::ptr::null());
        if first.is_null() || !FindWindowExW(hit, first, cls, std::ptr::null()).is_null() {
            return None;
        }
        first
    } else {
        return None;
    };
    if GetAncestor(view, GA_ROOT) != root
        || !class_is(GetParent(view), "_WwB")
        || IsHungAppWindow(view) != 0
    {
        return None;
    }
    Some(view)
}

unsafe fn window_id(window: &IDispatch) -> Option<HWND> {
    // WPS exposes HWND as a signed 32-bit automation property.
    Some(number(window, w!("Hwnd"))? as u32 as usize as HWND)
}

fn clean(s: &str) -> Option<String> {
    let text = s
        .replace("\r\u{7}", "\t")
        .replace("\r\n", "\n")
        .replace(['\r', '\u{b}'], "\n");
    let text = text.trim();
    if text.is_empty() || text.chars().count() > 6000 || text.contains('\0') {
        return None;
    }
    Some(text.to_owned())
}

unsafe fn selected(view: HWND) -> Option<String> {
    let mut raw = std::ptr::null_mut();
    AccessibleObjectFromWindow(
        WinHandle(view as isize),
        OBJID_NATIVEOM as u32,
        &IDispatch::IID,
        &mut raw,
    )
    .ok()?;
    if raw.is_null() {
        return None;
    }
    let window = IDispatch::from_raw(raw);
    let document = GetParent(view);
    if window_id(&window)? != document {
        return None;
    }
    let app = object(&window, w!("Application"))?;
    let active = || window_id(&object(&app, w!("ActiveWindow"))?);
    if active()? != document {
        return None;
    }
    let selection = object(&window, w!("Selection"))?;
    let start = number(&selection, w!("Start"))?;
    let end = number(&selection, w!("End"))?;
    // Selection.Text can be a single adjacent character at an empty caret.
    if start < 0 || !(1..=12000).contains(&end.checked_sub(start)?) {
        return None;
    }
    let text = BSTR::try_from(&property(&selection, w!("Text"))?).ok()?;
    if text.len() > 12000
        || start != number(&selection, w!("Start"))?
        || end != number(&selection, w!("End"))?
        || active()? != document
        || GetParent(view) != document
    {
        return None;
    }
    clean(&String::try_from(&text).ok()?)
}

impl Source {
    // Try after the first empty standard read, while the release is still
    // fresh. The OS can place WPS selection actions over the original point.
    pub(in crate::selection) unsafe fn dragged_writer(q: Query, opts: &Options) -> Option<String> {
        let view = q.origin as HWND;
        if q.explicit || view.is_null() || !class_is(view, "_WwG") {
            return None;
        }
        let root = q.window as HWND;
        let focus = focused(root)?;
        if pane(root, focus, view)? != view {
            return None;
        }
        let mut bounds: RECT = std::mem::zeroed();
        if GetWindowRect(view, &mut bounds) == 0
            || !(bounds.left..bounds.right).contains(&q.start.0)
            || !(bounds.top..bounds.bottom).contains(&q.start.1)
        {
            return None;
        }
        let source = Self {
            root: q.window,
            process: pid(root),
            focus: focus as isize,
            focus_process: pid(focus),
            host: Host::Wps,
            writer_view: q.origin,
        };
        // writer_text checks both owners against the WPS executable list and
        // user exclusions, as well as focus, visibility and the active tab.
        let text = source.writer_text(opts)?;
        (opts.accepts(q) && opts.compat.load(Ordering::Acquire)).then_some(text)
    }

    pub(super) unsafe fn same_pane(self) -> bool {
        let view = self.writer_view as HWND;
        view.is_null()
            || (pane(self.root as HWND, self.focus as HWND, view) == Some(view)
                && IsWindowVisible(view) != 0
                && [self.process, self.focus_process].contains(&pid(view)))
    }

    pub(in crate::selection) unsafe fn writer_text(self, opts: &Options) -> Option<String> {
        if self.writer_view == 0 || !self.active(opts) {
            return None;
        }
        let text = selected(self.writer_view as HWND)?;
        self.active(opts).then_some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn normalize_writer_paragraphs_and_cells() {
        assert_eq!(
            clean(" 中文\r\u{7}English\r\u{7}").as_deref(),
            Some("中文\tEnglish")
        );
        assert_eq!(clean("a\u{b}b\r\nc\r").as_deref(), Some("a\nb\nc"));
        assert!(clean("\r\u{7}").is_none());
        assert!(clean(&"字".repeat(6001)).is_none());
    }
    #[test]
    #[ignore = "requires the synthetic WPS Writer documents from tools/test-wps.ps1"]
    fn writer_fixture() {
        let arg = std::env::var("FLOATLINGO_WRITER_TEST")
            .expect("run this fixture with tools/test-wps.ps1");
        let mut ids = arg.split(',').map(|x| x.parse::<isize>().unwrap() as HWND);
        let root = ids.next().unwrap();
        let view = ids.next().unwrap();
        let other = ids.next().unwrap();
        let mode = std::env::var("FLOATLINGO_WRITER_CASE").unwrap();
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).unwrap();
            assert_eq!(pane(root, view, view), Some(view));
            assert_eq!(pane(root, GetParent(view), view), Some(view));
            assert_eq!(pane(root, GetParent(view), GetParent(view)), Some(view));
            assert!(pane(root, other, view).is_none());
            assert!(pane(GetParent(view), view, view).is_none());
            let actual = selected(view);
            let expected = match mode.as_str() {
                "selected" => Some("FloatLingo test 云计算"),
                "changed" => Some("第二次划词"),
                "other" | "caret" => None,
                _ => panic!("unknown fixture case"),
            };
            assert!(
                actual.as_deref() == expected,
                "unexpected native selection for {mode}"
            );
            if mode == "other" {
                assert!(selected(other).as_deref() == Some("Other document"));
            }
            CoUninitialize();
        }
    }
}
