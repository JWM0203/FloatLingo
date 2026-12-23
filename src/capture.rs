//! A short-lived native region picker. No pixels are read unless the user completes a drag.
use image::RgbaImage;
use std::{
    cell::RefCell,
    mem::zeroed,
    ptr::{null, null_mut},
};
use windows_sys::{
    w,
    Win32::{
        Foundation::*,
        Graphics::{Dwm::DwmFlush, Gdi::*},
        System::LibraryLoader::GetModuleHandleW,
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};
const CLASS: *const u16 = w!("FloatLingo.SelectArea");
const ERR: &str = "无法读取这块屏幕，请换一个区域重试。";
#[derive(Default)]
struct Pick {
    start: Option<(i32, i32)>,
    end: (i32, i32),
    confirmed: bool,
    finished: bool,
}
thread_local! {static STATE: RefCell<Pick>=RefCell::new(Pick::default());}
fn bounds(a: (i32, i32), b: (i32, i32)) -> (i32, i32, i32, i32) {
    (
        a.0.min(b.0),
        a.1.min(b.1),
        a.0.abs_diff(b.0) as i32,
        a.1.abs_diff(b.1) as i32,
    )
}
unsafe extern "system" fn picker(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let pos = (lp as i16 as i32, (lp >> 16) as i16 as i32);
    match msg {
        WM_LBUTTONDOWN => {
            SetCapture(h);
            STATE.with_borrow_mut(|p| {
                p.start = Some(pos);
                p.end = pos;
            });
        }
        WM_MOUSEMOVE => {
            STATE.with_borrow_mut(|p| p.end = pos);
            InvalidateRect(h, null(), 0);
        }
        WM_LBUTTONUP => {
            STATE.with_borrow_mut(|p| {
                p.end = pos;
                p.confirmed = true;
                p.finished = true
            });
            ReleaseCapture();
        }
        WM_CLOSE | WM_KILLFOCUS | WM_RBUTTONDOWN | WM_TIMER => {
            STATE.with_borrow_mut(|p| p.finished = true)
        }
        WM_KEYDOWN if wp == VK_ESCAPE as usize => STATE.with_borrow_mut(|p| p.finished = true),
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let dc = BeginPaint(h, &mut ps);
            FillRect(dc, &ps.rcPaint, GetStockObject(BLACK_BRUSH) as HBRUSH);
            STATE.with_borrow(|p| {
                if let Some(a) = p.start {
                    let (x, y, w, h) = bounds(a, p.end);
                    let rect = RECT {
                        left: x,
                        top: y,
                        right: x + w,
                        bottom: y + h,
                    };
                    let key = CreateSolidBrush(0x00010101);
                    FillRect(dc, &rect, key);
                    DeleteObject(key);
                    let mint = CreateSolidBrush(0x00b9ff72);
                    FrameRect(dc, &rect, mint);
                    DeleteObject(mint);
                }
            });
            EndPaint(h, &ps);
        }
        _ => return DefWindowProcW(h, msg, wp, lp),
    }
    0
}
pub fn pick() -> Result<Option<RgbaImage>, String> {
    unsafe {
        let left = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let top = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let width = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let height = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        let inst = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(picker),
            hInstance: inst,
            hCursor: LoadCursorW(null_mut(), IDC_CROSS),
            lpszClassName: CLASS,
            ..zeroed()
        };
        RegisterClassW(&wc);
        STATE.with_borrow_mut(|p| *p = Pick::default());
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_LAYERED,
            CLASS,
            w!("FloatLingo OCR"),
            WS_POPUP,
            left,
            top,
            width,
            height,
            null_mut(),
            null_mut(),
            inst,
            null(),
        );
        if hwnd.is_null() {
            return Err(ERR.into());
        }
        SetLayeredWindowAttributes(hwnd, 0x00010101, 92, LWA_ALPHA | LWA_COLORKEY);
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        SetFocus(hwnd);
        SetTimer(hwnd, 1, 60000, None);
        let mut msg: MSG = zeroed();
        while !STATE.with_borrow(|p| p.finished) && GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        DestroyWindow(hwnd);
        DwmFlush();
        let clip = |(x, y): (i32, i32)| (x.clamp(0, width), y.clamp(0, height));
        let selected = STATE.with_borrow(|p| {
            p.start
                .filter(|_| p.confirmed)
                .map(|a| bounds(clip(a), clip(p.end)))
        });
        match selected {
            Some((x, y, w, h)) if w >= 5 && h >= 5 => screen(left + x, top + y, w, h).map(Some),
            _ => Ok(None),
        }
    }
}
fn screen(x: i32, y: i32, w: i32, h: i32) -> Result<RgbaImage, String> {
    if w <= 0 || h <= 0 || i64::from(w) * i64::from(h) > 16_000_000 {
        return Err("选区过大，请缩小到所需段落。".into());
    }
    unsafe {
        let dc = GetDC(null_mut());
        if dc.is_null() {
            return Err(ERR.into());
        }
        let mem = CreateCompatibleDC(dc);
        let mut info: BITMAPINFO = zeroed();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as _,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..zeroed()
        };
        let mut ptr = null_mut();
        let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut ptr, null_mut(), 0);
        let mut result = None;
        if !bmp.is_null() && !mem.is_null() && !ptr.is_null() {
            let prev = SelectObject(mem, bmp);
            if !prev.is_null()
                && BitBlt(mem, 0, 0, w, h, dc, x, y, SRCCOPY | CAPTUREBLT) != 0
                && GdiFlush() != 0
            {
                let mut data =
                    std::slice::from_raw_parts(ptr.cast::<u8>(), (w * h * 4) as usize).to_vec();
                for b in data.chunks_exact_mut(4) {
                    b.swap(0, 2);
                    b[3] = 255
                }
                result = RgbaImage::from_raw(w as _, h as _, data);
            }
            SelectObject(mem, prev);
        }
        if !bmp.is_null() {
            DeleteObject(bmp);
        }
        if !mem.is_null() {
            DeleteDC(mem);
        }
        ReleaseDC(null_mut(), dc);
        result.ok_or_else(|| ERR.into())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drag() {
        assert_eq!(bounds((50, -50), (-75, -200)), (-75, -200, 125, 150));
        assert!(screen(0, 0, 5000, 4000).is_err());
    }
}
