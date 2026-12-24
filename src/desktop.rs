//! Change the real HWND size. Avoid blank, mouse-blocking space around collapsed controls.
use egui::Vec2;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*};

fn anchor(
    left: i32,
    top: i32,
    right: i32,
    width: i32,
    height: i32,
    work: RECT,
    initial: bool,
) -> (i32, i32) {
    let x = if initial {
        work.right - 22 - width
    } else if (left + right) / 2 < (work.left + work.right) / 2 {
        left
    } else {
        right - width
    };
    let y = if initial {
        work.top + (work.bottom - work.top) * 33 / 100
    } else {
        top
    };
    (
        x.clamp(work.left, (work.right - width).max(work.left)),
        y.clamp(work.top, (work.bottom - height).max(work.top)),
    )
}
pub type Position = (i32, i32);
#[derive(Clone, Copy)]
pub enum Place {
    Initial,
    At(Position),
    Near(Position),
    Toolbar(Position),
    Keep,
}

// Keep the next line available for another selection. At the top edge,
// move to the side as well as below, away from the next drag's origin.
fn toolbar_origin((x, y): Position, w: i32, h: i32, scale: f32, work: RECT) -> Position {
    let gap = (14. * scale).round() as i32;
    let above = y - h - gap;
    if above >= work.top {
        (x - (30. * scale) as i32, above)
    } else if x + gap + w <= work.right {
        (x + gap, y + gap)
    } else {
        (x - gap - w, y + gap)
    }
}
pub fn location(frame: &winit::window::Window) -> Option<Position> {
    let RawWindowHandle::Win32(native) = frame.window_handle().ok()?.as_raw() else {
        return None;
    };
    unsafe {
        let mut r: RECT = std::mem::zeroed();
        (GetWindowRect(native.hwnd.get() as HWND, &mut r) != 0).then_some((r.left, r.top))
    }
}
pub fn raise(frame: &winit::window::Window) {
    if let Ok(handle) = frame.window_handle() {
        if let RawWindowHandle::Win32(native) = handle.as_raw() {
            unsafe {
                SetForegroundWindow(native.hwnd.get() as HWND);
            }
        }
    }
}
pub fn pointer() -> Position {
    unsafe {
        let mut p: POINT = std::mem::zeroed();
        GetCursorPos(&mut p);
        (p.x, p.y)
    }
}
pub fn fit(
    frame: &winit::window::Window,
    size: Vec2,
    scale: f32,
    _rad: f32,
    place: Place,
    input: bool,
    cloak: bool,
) -> bool {
    let Ok(handle) = frame.window_handle() else {
        return false;
    };
    let RawWindowHandle::Win32(native) = handle.as_raw() else {
        return false;
    };
    let hwnd = native.hwnd.get() as HWND;
    let w = (size.x * scale).round() as i32;
    let h = (size.y * scale).round() as i32;

    unsafe {
        let mut rect: RECT = std::mem::zeroed();
        let mut mon: MONITORINFO = std::mem::zeroed();
        mon.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetWindowRect(hwnd, &mut rect) == 0
            || GetMonitorInfoW(
                match place {
                    Place::At((x, y)) | Place::Near((x, y)) | Place::Toolbar((x, y)) => {
                        MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST)
                    }
                    _ => MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST),
                },
                &mut mon,
            ) == 0
        {
            return false;
        }
        let work = mon.rcWork;
        let (x, y) = match place {
            Place::Near((cx, cy)) | Place::At((cx, cy)) | Place::Toolbar((cx, cy)) => {
                let (x, y) = if matches!(place, Place::Toolbar(_)) {
                    toolbar_origin((cx, cy), w, h, scale, work)
                } else if matches!(place, Place::Near(_)) {
                    let space = (14. * scale) as i32;
                    (
                        cx - (30. * scale) as i32,
                        if cy + h + space > work.bottom {
                            cy - h - space
                        } else {
                            cy + space
                        },
                    )
                } else {
                    (cx, cy)
                };
                (
                    x.clamp(work.left, (work.right - w).max(work.left)),
                    y.clamp(work.top, (work.bottom - h).max(work.top)),
                )
            }
            _ => anchor(
                rect.left,
                rect.top,
                rect.right,
                w,
                h,
                work,
                matches!(place, Place::Initial),
            ),
        };
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let flag = WS_EX_NOACTIVATE as isize;
        let style = (if input { ex & !flag } else { ex | flag }) | WS_EX_LAYERED as isize;
        if ex != style {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style);
        }
        let value = cloak as i32;
        use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CLOAK};
        DwmSetWindowAttribute(hwnd, DWMWA_CLOAK as _, (&value as *const i32).cast(), 4);
        if input && ex != style {
            SetForegroundWindow(hwnd);
        }
        if SetWindowPos(hwnd, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE) == 0 {
            return false;
        }
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn toolbar_leaves_the_next_line_free_even_at_the_top_edge() {
        let work = RECT {
            left: -1600,
            top: 25,
            right: 0,
            bottom: 860,
        };
        for scale in [1.0, 1.25, 2.0] {
            let (w, h) = (
                (202.0_f32 * scale).round() as i32,
                (38.0_f32 * scale).round() as i32,
            );
            for (cx, cy) in [(-800, 360), (-1200, 34), (-45, 40)] {
                let (x, y) = toolbar_origin((cx, cy), w, h, scale, work);
                assert!(y >= work.top);
                assert!(y + h < cy || x > cx || x + w < cx);
                if cy == 360 {
                    assert!(y + h < cy);
                }
            }
        }
    }
    #[test]
    fn keeps_near_edge_and_clamps_to_the_work_area() {
        let work = RECT {
            left: -1600,
            top: 0,
            right: 0,
            bottom: 860,
        };
        assert_eq!(anchor(-60, 733, -20, 350, 196, work, false), (-370, 664));
        assert_eq!(anchor(-1580, 34, -1540, 350, 196, work, false), (-1580, 34));
        assert_eq!(anchor(-380, 140, -30, 40, 40, work, false), (-70, 140));
    }
}
