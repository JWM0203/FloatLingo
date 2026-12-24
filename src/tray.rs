//! Explorer callbacks and the menu's modal loop never run on the egui thread.
//! This worker only reads a snapshot and sends commands to the single UI owner.
use crate::{
    app::{Bus, Message},
    selection::Options,
};
use std::{
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering},
        mpsc, Arc,
    },
    thread,
    time::Duration,
};
use windows_sys::{
    w,
    Win32::{
        Foundation::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE},
            Shell::*,
            WindowsAndMessaging::*,
        },
    },
};

const CALLBACK: u32 = WM_APP + 110;
const MENU: u32 = WM_APP + 111;
const RESTORE: u32 = WM_APP + 112;
const REFRESH: u32 = WM_APP + 113;
const RETRY: usize = 1;
const AUTO: u32 = 1;
const HIDDEN: u32 = 2;
const CAPTURE: u32 = 4;
const EDIT: u32 = 8;
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Settings,
    SetAuto(bool),
    Show,
    Hide,
    Exit,
}

struct State {
    hwnd: AtomicIsize,
    flags: AtomicU32,
    stopping: AtomicBool,
    ready: AtomicBool,
}

pub struct Tray {
    state: Arc<State>,
    stopped: mpsc::Receiver<()>,
}
impl Tray {
    pub fn start(tx: Bus, options: Arc<Options>) -> Option<Self> {
        let state = Arc::new(State {
            hwnd: AtomicIsize::new(0),
            flags: AtomicU32::new(0),
            stopping: AtomicBool::new(false),
            ready: AtomicBool::new(false),
        });
        let worker = state.clone();
        let (done, stopped) = mpsc::channel();
        thread::Builder::new()
            .name("notification-area".into())
            .spawn(move || {
                unsafe { run(&worker, &options, &tx) }
                let _ = done.send(());
            })
            .ok()?;
        Some(Self { state, stopped })
    }
    pub fn ready(&self) -> bool {
        self.state.ready.load(Ordering::Acquire)
    }
    pub fn sync(&self, auto: bool, hidden: bool, capture: bool, edit: bool) {
        let flags = (AUTO * auto as u32)
            | (HIDDEN * hidden as u32)
            | (CAPTURE * capture as u32)
            | (EDIT * edit as u32);
        if self.state.flags.swap(flags, Ordering::AcqRel) != flags {
            self.post(REFRESH);
        }
    }
    fn post(&self, msg: u32) {
        let hwnd = self.state.hwnd.load(Ordering::Acquire) as HWND;
        if !hwnd.is_null() {
            unsafe {
                PostMessageW(hwnd, msg, 0, 0);
            }
        }
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        self.state.stopping.store(true, Ordering::Release);
        self.post(WM_CLOSE);
        // Give the worker a chance to delete the icon even on a tray-initiated exit.
        let _ = self.stopped.recv_timeout(Duration::from_millis(300));
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        CALLBACK => {
            let code = lp as u32 & 0xffff;
            let legacy = (lp as u32 >> 16) == 0;
            let event = match code {
                WM_CONTEXTMENU => MENU,
                WM_RBUTTONUP if legacy => MENU,
                WM_LBUTTONUP if legacy => RESTORE,
                NIN_SELECT | 0x401 => RESTORE, // NIN_KEYSELECT
                _ => return 0,
            };
            // Defer activation until Explorer has finished handling the release.
            PostMessageW(hwnd, event, wp, legacy as isize);
        }
        WM_CLOSE => {
            EndMenu();
            PostQuitMessage(0);
        }
        REFRESH => {
            EndMenu();
        }
        _ if msg != 0 && msg == TASKBAR_CREATED.load(Ordering::Acquire) => {
            SetTimer(hwnd, RETRY, 300, None);
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}

unsafe fn add(data: &mut NOTIFYICONDATAW, state: &State) {
    let ok = Shell_NotifyIconW(NIM_ADD, data) != 0 || Shell_NotifyIconW(NIM_MODIFY, data) != 0;
    SetWindowTextW(
        data.hWnd,
        if ok {
            w!("FloatLingo.Tray.Registered")
        } else {
            w!("FloatLingo.Tray")
        },
    );
    state.ready.store(ok, Ordering::Release);
    if ok {
        data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        Shell_NotifyIconW(NIM_SETVERSION, data);
        KillTimer(data.hWnd, RETRY);
    } else {
        SetTimer(data.hWnd, RETRY, 3000, None);
    }
}

unsafe fn run(state: &State, options: &Options, tx: &Bus) {
    let instance = GetModuleHandleW(null());
    let class = WNDCLASSW {
        hInstance: instance,
        lpfnWndProc: Some(window_proc),
        lpszClassName: w!("FloatLingo.Tray"),
        ..zeroed()
    };
    if RegisterClassW(&class) == 0 {
        return;
    }
    TASKBAR_CREATED.store(
        RegisterWindowMessageW(w!("TaskbarCreated")),
        Ordering::Release,
    );
    // A hidden top-level tool window can receive Explorer's restart broadcast.
    let hwnd = CreateWindowExW(
        WS_EX_TOOLWINDOW,
        class.lpszClassName,
        w!("FloatLingo.Tray"),
        WS_POPUP,
        0,
        0,
        0,
        0,
        null_mut(),
        null_mut(),
        instance,
        null(),
    );
    if hwnd.is_null() {
        return;
    }
    state.hwnd.store(hwnd as isize, Ordering::Release);
    let icon = LoadImageW(
        instance,
        std::ptr::without_provenance::<u16>(1),
        IMAGE_ICON,
        0,
        0,
        LR_DEFAULTSIZE | LR_SHARED,
    );
    let mut data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP,
        uCallbackMessage: CALLBACK,
        hIcon: icon,
        ..zeroed()
    };
    for (slot, ch) in data
        .szTip
        .iter_mut()
        .zip("浮译 · FloatLingo\n左键显示，右键打开菜单".encode_utf16())
    {
        *slot = ch;
    }
    let mut msg: MSG = zeroed();
    if !icon.is_null() {
        add(&mut data, state);
        while !state.stopping.load(Ordering::Acquire) && GetMessageW(&mut msg, null_mut(), 0, 0) > 0
        {
            match msg.message {
                WM_TIMER if msg.hwnd == hwnd && msg.wParam == RETRY => add(&mut data, state),
                RESTORE if msg.hwnd == hwnd => tx.send(Message::Command(Action::Show)),
                MENU if msg.hwnd == hwnd => {
                    let mut p = POINT {
                        x: msg.wParam as i16 as i32,
                        y: (msg.wParam >> 16) as i16 as i32,
                    };
                    if msg.lParam != 0 || (p.x == -1 && p.y == -1) {
                        GetCursorPos(&mut p);
                    }
                    options.tray_open.store(true, Ordering::Release);
                    options.invalidate();
                    tx.send(Message::TrayOpened);
                    let action = popup(hwnd, p, state.flags.load(Ordering::Acquire));
                    if GetAsyncKeyState(VK_ESCAPE as i32) < 0 {
                        options.tray_esc.store(true, Ordering::Release);
                    }
                    options.tray_open.store(false, Ordering::Release);
                    if let Some(a) = action {
                        tx.send(Message::Command(a))
                    }
                }
                _ => {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
        KillTimer(hwnd, RETRY);
        Shell_NotifyIconW(NIM_DELETE, &data);
    }
    state.ready.store(false, Ordering::Release);
    state.hwnd.store(0, Ordering::Release);
    DestroyWindow(hwnd);
    UnregisterClassW(class.lpszClassName, instance);
}

unsafe fn popup(hwnd: HWND, p: POINT, flags: u32) -> Option<Action> {
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return None;
    }
    let auto = flags & AUTO != 0;
    let hidden = flags & HIDDEN != 0;
    let blocked = flags & CAPTURE != 0;
    let can_hide = !blocked && flags & EDIT == 0;
    let row = |enabled| if enabled { MF_STRING } else { MF_GRAYED };
    AppendMenuW(menu, row(!blocked), 1, w!("设置与快捷键"));
    AppendMenuW(
        menu,
        MF_STRING,
        2,
        if auto {
            w!("暂停自动划词")
        } else {
            w!("恢复自动划词")
        },
    );
    AppendMenuW(
        menu,
        row(can_hide),
        3,
        if hidden {
            w!("显示浮译")
        } else {
            w!("隐藏浮译")
        },
    );
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    AppendMenuW(menu, MF_STRING, 4, w!("退出浮译"));
    SetForegroundWindow(hwnd);
    let id = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_WORKAREA,
        p.x,
        p.y,
        0,
        hwnd,
        null(),
    );
    PostMessageW(hwnd, WM_NULL, 0, 0);
    DestroyMenu(menu);
    match id {
        1 if !blocked => Some(Action::Settings),
        2 => Some(Action::SetAuto(!auto)),
        3 if can_hide => Some(if hidden { Action::Show } else { Action::Hide }),
        4 => Some(Action::Exit),
        _ => None,
    }
}
