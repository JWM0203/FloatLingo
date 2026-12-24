//! Deferred Copy for custom-rendered text and explicitly requested selections.
//! Only a press of the separate copy-for-review button may request Copy.
mod clipboard;
mod writer;
use super::*;
use std::mem::size_of;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Host {
    Meeting,
    Wps,
    General,
}
impl Host {
    fn offer(self, explicit: bool, on_text: bool, standard_selection: bool) -> bool {
        self != Self::General || (!standard_selection && (on_text || explicit))
    }
    fn parse(exe: &str) -> Option<Self> {
        match exe.to_ascii_lowercase().as_str() {
            "meetingcopilot.exe" | "meeting-copilot-native.exe" => Some(Self::Meeting),
            "wps.exe" | "wpspdf.exe" | "wpsoffice.exe" | "kwps.exe" => Some(Self::Wps),
            // In terminals Ctrl+C may interrupt the active job.
            "windowsterminal.exe"
            | "openconsole.exe"
            | "conhost.exe"
            | "cmd.exe"
            | "powershell.exe"
            | "pwsh.exe"
            | "wezterm-gui.exe"
            | "alacritty.exe"
            | "mintty.exe"
            | "putty.exe"
            | "xshell.exe"
            | "tabby.exe"
            | "wt.exe"
            | "mobaxterm.exe"
            | "explorer.exe"
            | "logonui.exe"
            | "credentialuibroker.exe"
            | "mstsc.exe"
            | "msrdc.exe"
            | "sunloginclient.exe"
            | "todesk.exe" => None,
            _ => Some(Self::General),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Source {
    root: isize,
    process: u32,
    focus: isize,
    focus_process: u32,
    host: Host,
    // Keep the originating pane for a button retry even when focus belongs
    // to the containing frame. Do not re-target a different WPS tab.
    writer_view: isize,
}

pub(crate) enum CopyResult {
    Review(String),
    Failed(&'static str),
    Cancelled,
}

const UNAVAILABLE: &str = "未复制到选中文字。请重新划词，或手动输入原文。";
const OCCUPIED: &str = "无法安全暂存剪贴板，已取消复制。请手动输入原文。";

unsafe fn focused(root: HWND) -> Option<HWND> {
    let mut info = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..std::mem::zeroed()
    };
    if GetGUIThreadInfo(0, &mut info) == 0
        || info.hwndActive != root
        || info.flags & (GUI_INMENUMODE | GUI_INMOVESIZE | GUI_POPUPMENUMODE) != 0
    {
        return None;
    }
    let h = if info.hwndFocus.is_null() {
        root
    } else {
        info.hwndFocus
    };
    if GetAncestor(h, GA_ROOT) != root {
        return None;
    }
    let mut buf = [0u16; 96];
    let n = GetClassNameW(h, buf.as_mut_ptr(), buf.len() as i32);
    let name = String::from_utf16_lossy(&buf[..n.max(0) as usize]).to_ascii_lowercase();
    if name.contains("consolewindowclass")
        || name.contains("cascadia_hosting_window")
        || name.contains("termcontrol")
        || name.contains("virtualconsole")
    {
        return None;
    }
    if (name == "edit" || name.starts_with("richedit"))
        && GetWindowLongW(h, GWL_STYLE) & ES_PASSWORD != 0
    {
        return None;
    }
    Some(h)
}

fn in_content(start: Position, end: Position, size: Position, scale: f32, host: Host) -> bool {
    // Exclude caption dragging, scrollbars, window borders and vertical drags.
    // Tiny same-position double clicks are valid gestures too.
    let border = (6. * scale) as i32;
    let top = (match host {
        Host::Meeting => 40.,
        Host::Wps => 68.,
        Host::General => 6.,
    } * scale) as i32;
    let dx = start.0.abs_diff(end.0);
    let dy = start.1.abs_diff(end.1);
    start.0 > border
        && start.0 < size.0 - border
        && start.1 >= top
        && start.1 < size.1 - border
        && (dx >= 4 || dy <= 5)
}

impl Source {
    #[cfg(test)]
    pub(crate) fn fixture() -> Self {
        Self {
            root: 0,
            process: 1,
            focus: 0,
            focus_process: 1,
            host: Host::Meeting,
            writer_view: 0,
        }
    }

    pub(crate) fn can_capture(self) -> bool {
        let mut affinity = 0;
        unsafe {
            if GetWindowDisplayAffinity(self.root as HWND, &mut affinity) != 0 {
                affinity == WDA_NONE
            } else {
                // MeetingCopilot can hide itself from screen capture. Do not
                // offer OCR of whatever is behind a protected meeting.
                self.host != Host::Meeting
            }
        }
    }

    pub(super) unsafe fn detect(
        q: Query,
        opts: &Options,
        standard_selection: bool,
    ) -> Option<Self> {
        let win = q.window as HWND;
        let process = pid(win);
        let host = Host::parse(&executable(process)?)?;
        if !host.offer(q.explicit, q.on_text, standard_selection) {
            return None;
        }
        let focus = focused(win)?;
        let focus_process = pid(focus);
        let mut hit = focus;
        if !q.explicit {
            if !target_at(win, q.start) {
                return None;
            }
            hit = WindowFromPoint(POINT {
                x: q.start.0,
                y: q.start.1,
            });
            if pid(hit) != process && pid(hit) != focus_process {
                return None;
            }
            let mut r: RECT = std::mem::zeroed();
            if GetClientRect(win, &mut r) == 0 {
                return None;
            }
            let mut pt = POINT {
                x: q.start.0,
                y: q.start.1,
            };
            if windows_sys::Win32::Graphics::Gdi::ScreenToClient(win, &mut pt) == 0 {
                return None;
            }
            let scale = windows_sys::Win32::UI::HiDpi::GetDpiForWindow(win) as f32 / 96.;
            if !in_content(
                (pt.x, pt.y),
                (pt.x + q.point.0 - q.start.0, pt.y + q.point.1 - q.start.1),
                (r.right, r.bottom),
                scale,
                host,
            ) {
                return None;
            }
        }
        let mut source = Self {
            root: q.window,
            process,
            focus: focus as isize,
            focus_process,
            host,
            writer_view: 0,
        };
        if host == Host::Wps {
            // A non-editing surface must retain the original compatibility
            // actions even if it exposes an inactive Writer child window.
            if let Some(view) = writer::pane(win, focus, hit) {
                let writer = Self {
                    writer_view: view as isize,
                    ..source
                };
                if writer.same_pane() {
                    source = writer;
                }
            }
        }
        source.active(opts).then_some(source)
    }

    unsafe fn same_window(self) -> bool {
        let win = self.root as HWND;
        GetForegroundWindow() == win
            && pid(win) == self.process
            && focused(win) == Some(self.focus as HWND)
            && pid(self.focus as HWND) == self.focus_process
            && self.same_pane()
    }

    pub(super) unsafe fn active(self, opts: &Options) -> bool {
        if !self.same_window() {
            return false;
        }
        let blocked = opts.blocked.read().unwrap();
        [self.process, self.focus_process].into_iter().all(|id| {
            executable(id)
                .is_some_and(|exe| Host::parse(&exe) == Some(self.host) && !exclude(&exe, &blocked))
        })
    }

    // Recheck the *current* focus before sending Copy, even if the drag
    // originally started on a label in the same application.
    unsafe fn protected(self, opts: &Options) -> bool {
        let Some(api) = automation() else {
            return true;
        };
        let focus = match api.GetFocusedElement() {
            Ok(node) => node,
            // A custom surface may have only a Win32 focus window.
            // Never fall back from an actual password element.
            Err(_) if self.host != Host::General => {
                let handle = windows::Win32::Foundation::HWND(self.focus);
                let Ok(node) = api.ElementFromHandle(handle) else {
                    return true;
                };
                node
            }
            Err(_) => return true,
        };
        let Ok(id) = focus.CurrentProcessId() else {
            return true;
        };
        ![self.process, self.focus_process].contains(&(id as u32))
            || !allowed_process(id as u32, &opts.blocked.read().unwrap())
            || focus.CurrentIsPassword().map_or(true, |v| v.as_bool())
            || focus.CurrentClassName().is_ok_and(|name| {
                let name = name.to_string().to_ascii_lowercase();
                ["terminal", "xterm", "consolewindowclass"]
                    .iter()
                    .any(|s| name.contains(s))
            })
    }

    pub(crate) fn copy_for_review(self, opts: &Options, id: u64) -> CopyResult {
        static TRANSACTION: Mutex<()> = Mutex::new(());
        let Ok(_guard) = TRANSACTION.try_lock() else {
            return CopyResult::Cancelled;
        };
        unsafe {
            if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
                return CopyResult::Failed(UNAVAILABLE);
            }
            let result = self.run(opts, id);
            CoUninitialize();
            result
        }
    }
    unsafe fn run(self, opts: &Options, id: u64) -> CopyResult {
        let valid = || {
            opts.current(id)
                && opts.compat.load(Ordering::Acquire)
                && !opts.tray_open.load(Ordering::Acquire)
                && self.same_window()
        };
        if !valid() || !self.active(opts) {
            return CopyResult::Cancelled;
        }
        if self.protected(opts) {
            return if valid() {
                CopyResult::Failed("当前区域不支持安全取词，请手动粘贴可复制的文字。")
            } else {
                CopyResult::Cancelled
            };
        }
        // If the document was busy during the gesture, try its native
        // selection again before touching any clipboard data.
        if let Some(text) = self.writer_text(opts) {
            return if valid() {
                CopyResult::Review(text)
            } else {
                CopyResult::Cancelled
            };
        }
        // Never release physical modifiers or disturb an ongoing drag.
        let start = Instant::now();
        while !keys_up() {
            if !valid() {
                return CopyResult::Cancelled;
            }
            if start.elapsed() > Duration::from_millis(700) {
                return CopyResult::Failed("请先松开快捷键，再重试取词。");
            }
            thread::sleep(Duration::from_millis(10));
        }
        let Some(before) = clipboard::Backup::prepare() else {
            return if valid() {
                CopyResult::Failed(OCCUPIED)
            } else {
                CopyResult::Cancelled
            };
        };
        if !self.active(opts) || !valid() || !keys_up() || !before.unchanged() {
            return CopyResult::Cancelled;
        }
        if start.elapsed() > Duration::from_secs(1) || !send_copy() {
            return CopyResult::Failed(UNAVAILABLE);
        }
        // A copy already in flight must finish restoring the old data even
        // after the user dismisses the bar. Never publish a cancelled result.
        let result = before.receive(self, valid);
        if valid() {
            result
        } else {
            CopyResult::Cancelled
        }
    }
}

unsafe fn keys_up() -> bool {
    [
        VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN, VK_C, VK_T, VK_LBUTTON, VK_RBUTTON,
        VK_MBUTTON,
    ]
    .iter()
    .all(|&k| GetAsyncKeyState(k as i32) >= 0)
}

fn key(vk: u16, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: if up { KEYEVENTF_KEYUP } else { 0 },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}
unsafe fn send_copy() -> bool {
    let events = [
        key(VK_CONTROL, false),
        key(VK_C, false),
        key(VK_C, true),
        key(VK_CONTROL, true),
    ];
    let n = SendInput(4, events.as_ptr(), size_of::<INPUT>() as i32);
    if (1..4).contains(&n) {
        let release = &events[if n == 2 { 2 } else { 3 }..];
        SendInput(
            release.len() as u32,
            release.as_ptr(),
            size_of::<INPUT>() as i32,
        );
    }
    n == 4
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn generic_hosts_require_stronger_evidence_and_consoles_are_excluded() {
        for exe in ["WPS.EXE", "wpspdf.exe", "wpsoffice.exe"] {
            assert_eq!(Host::parse(exe), Some(Host::Wps));
        }
        assert_eq!(Host::parse("MeetingCopilot.exe"), Some(Host::Meeting));
        for exe in ["winword.exe", "mywps.exe", "chrome.exe", "CustomReader.exe"] {
            assert_eq!(Host::parse(exe), Some(Host::General));
        }
        for exe in [
            "conhost.exe",
            "WindowsTerminal.exe",
            "pwsh.exe",
            "mstsc.exe",
        ] {
            assert_eq!(Host::parse(exe), None);
        }
        assert!(Host::Meeting.offer(false, false, false));
        assert!(Host::Wps.offer(false, false, true));
        assert!(!Host::General.offer(false, false, false));
        assert!(Host::General.offer(false, true, false));
        assert!(Host::General.offer(true, false, false));
        assert!(!Host::General.offer(false, true, true));
        assert!(!Host::General.offer(true, false, true));
    }
    #[test]
    fn offer_only_on_plausible_text_gestures() {
        let offer = |a, b| in_content(a, b, (1150, 850), 1.25, Host::Wps);
        assert!(offer((820, 444), (460, 472)));
        assert!(offer((810, 426), (810, 426)));
        assert!(!offer((111, 21), (230, 39)));
        assert!(!offer((900, 220), (900, 390)));
        assert!(!offer((1148, 140), (1122, 195)));
    }
}
