//! One native layered window. No rendering context, swapchain or frame timer when idle.
use crate::{
    app::{Float, Message},
    raster::Canvas,
    style,
};
use egui::{Context, ViewportCommand, ViewportId};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    mem::zeroed,
    ptr::{null, null_mut},
    thread,
    time::Instant,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::Threading::{WaitForSingleObject, INFINITE},
    UI::WindowsAndMessaging::*,
};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    platform::windows::WindowAttributesExtWindows,
    window::{Window, WindowId, WindowLevel},
};
struct Host {
    window: Window,
    input: egui_winit::State,
    ctx: Context,
    ui: Float,
    canvas: Canvas,
    visible: bool,
}
impl Host {
    fn new(loop_: &ActiveEventLoop, ctx: Context, wake: isize) -> Self {
        let icon = image::load_from_memory(include_bytes!("../assets/icon.png"))
            .unwrap()
            .to_rgba8();
        let attrs = Window::default_attributes()
            .with_title("浮译 · FloatLingo")
            .with_window_icon(winit::window::Icon::from_rgba(icon.into_raw(), 256, 256).ok())
            .with_inner_size(LogicalSize::new(40., 40.))
            .with_resizable(false)
            .with_active(false)
            .with_visible(false)
            .with_decorations(false)
            .with_skip_taskbar(true)
            .with_drag_and_drop(false)
            .with_window_level(WindowLevel::AlwaysOnTop);
        let window = loop_.create_window(attrs).expect("window");
        let input = egui_winit::State::new(
            ctx.clone(),
            ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            None,
            Some(4096),
        );
        style::setup(&ctx);
        let ui = Float::new(&ctx);
        if wake != 0 {
            let tx = ui.tx.clone();
            thread::spawn(move || unsafe {
                while WaitForSingleObject(wake as _, INFINITE) == 0 {
                    tx.send(Message::Wake);
                }
            });
        }
        Self {
            window,
            input,
            ctx,
            ui,
            canvas: Canvas::default(),
            visible: false,
        }
    }
    fn frame(&mut self, loop_: &ActiveEventLoop) {
        let w = &self.window;
        let mut raw = self.input.take_egui_input(w);
        egui_winit::update_viewport_info(
            raw.viewports.get_mut(&ViewportId::ROOT).unwrap(),
            &self.ctx,
            w,
            !self.visible,
        );
        let out = self.ctx.run(raw, |c| self.ui.update(c, w));
        self.input.handle_platform_output(w, out.platform_output);
        let sz = w.inner_size();
        let size = [sz.width as usize, sz.height as usize];
        if sz.width == 0 || sz.height == 0 || sz.width as u64 * sz.height as u64 > 8_000_000 {
            return;
        }
        let shapes = self.ctx.tessellate(out.shapes, out.pixels_per_point);
        self.canvas
            .render(size, out.pixels_per_point, out.textures_delta, shapes);
        if let Ok(handle) = w.window_handle() {
            if let RawWindowHandle::Win32(hwnd) = handle.as_raw() {
                unsafe {
                    let h = hwnd.hwnd.get() as HWND;
                    present(h, size, &self.canvas.rgba);
                    if !self.visible {
                        ShowWindow(h, SW_SHOWNOACTIVATE);
                        self.visible = true;
                    }
                }
            }
        }
        for cmd in out.viewport_output.into_values().flat_map(|x| x.commands) {
            match cmd {
                ViewportCommand::Close => loop_.exit(),
                ViewportCommand::StartDrag => {
                    let _ = w.drag_window();
                }
                ViewportCommand::InnerSize(size) => {
                    let _ = w.request_inner_size(LogicalSize::new(size.x, size.y));
                }
                #[cfg(feature = "showcase")]
                ViewportCommand::Screenshot(user_data) => {
                    self.input
                        .egui_input_mut()
                        .events
                        .push(egui::Event::Screenshot {
                            viewport_id: ViewportId::ROOT,
                            user_data,
                            image: self.canvas.image(size).into(),
                        });
                    w.request_redraw();
                }
                _ => (),
            }
        }
    }
}
unsafe fn present(h: HWND, [width, height]: [usize; 2], data: &[u8]) {
    let dc = CreateCompatibleDC(null_mut());
    if dc.is_null() {
        return;
    }
    let mut info: BITMAPINFO = zeroed();
    let size = SIZE {
        cx: width as i32,
        cy: height as i32,
    };
    info.bmiHeader = BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as _,
        biWidth: size.cx,
        biHeight: -size.cy,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB,
        ..zeroed()
    };
    let mut ptr = null_mut();
    let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut ptr, null_mut(), 0);
    if !ptr.is_null() && !bmp.is_null() {
        let target = std::slice::from_raw_parts_mut(ptr.cast::<u8>(), data.len());
        for (dst, src) in target.chunks_exact_mut(4).zip(data.chunks_exact(4)) {
            dst.copy_from_slice(&[src[2], src[1], src[0], src[3]]);
        }
        let old = SelectObject(dc, bmp);
        let mix = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as _,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as _,
        };
        UpdateLayeredWindow(
            h,
            null_mut(),
            null(),
            &size,
            dc,
            &POINT { x: 0, y: 0 },
            0,
            &mix,
            ULW_ALPHA,
        );
        SelectObject(dc, old);
    }
    if !bmp.is_null() {
        DeleteObject(bmp);
    }
    DeleteDC(dc);
}

struct Loop {
    host: Option<Host>,
    ctx: Context,
    wake: isize,
    next: Option<Instant>,
}
impl ApplicationHandler<Instant> for Loop {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.host.is_none() {
            let mut host = Host::new(el, self.ctx.clone(), self.wake);
            host.frame(el);
            self.host = Some(host);
        }
    }
    fn user_event(&mut self, _: &ActiveEventLoop, at: Instant) {
        self.next = Some(self.next.map_or(at, |a| a.min(at)));
    }
    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, ev: WindowEvent) {
        let Some(h) = &mut self.host else { return };
        match ev {
            WindowEvent::CloseRequested | WindowEvent::Destroyed => el.exit(),
            WindowEvent::RedrawRequested => h.frame(el),
            _ => {
                if h.input.on_window_event(&h.window, &ev).repaint {
                    h.window.request_redraw();
                }
            }
        }
    }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if let Some(at) = self.next {
            if at <= Instant::now() {
                self.next = None;
                if let Some(h) = &self.host {
                    h.window.request_redraw();
                }
            } else {
                el.set_control_flow(ControlFlow::WaitUntil(at));
                return;
            }
        }
        el.set_control_flow(ControlFlow::Wait);
    }
}
pub fn run(wake: isize) -> Result<(), Box<dyn std::error::Error>> {
    let loop_ = EventLoop::<Instant>::with_user_event().build()?;
    let proxy = loop_.create_proxy();
    let ctx = Context::default();
    ctx.set_request_repaint_callback(move |r| {
        if let Some(at) = Instant::now().checked_add(r.delay) {
            let _ = proxy.send_event(at);
        }
    });
    loop_.run_app(&mut Loop {
        host: None,
        ctx,
        wake,
        next: None,
    })?;
    Ok(())
}
