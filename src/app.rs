//! The UI is the owner of the current selection. Each request has a short-lived generation.
mod settings;
#[cfg(feature = "showcase")]
mod showcase;
#[cfg(test)]
mod tests;
mod views;
use crate::{
    audio, capture,
    config::{Provider, Settings},
    desktop::{self, Place},
    ocr,
    selection::{self, CopyResult, Signal},
    style::*,
    translate::{self, Target},
    tray::{self, Action},
};
use egui::*;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq, Debug)]
enum View {
    Dot,
    Tools,
    Menu,
    Bar,
    Text,
    Editor,
    Picking,
    Reading,
    Options,
    Engines,
    Confirm,
    Live,
    Hidden,
}
impl View {
    fn input(self) -> bool {
        matches!(self, Self::Editor | Self::Options)
    }
    fn size(self, height: f32) -> (Vec2, u8) {
        let (w, h, r) = match self {
            Self::Dot | Self::Hidden | Self::Picking => (40., 40., 20),
            Self::Tools => (44., 202., 22),
            Self::Engines => (236., 266., 13),
            Self::Menu => (190., 176., 13),
            Self::Bar => (202., 38., 12),
            Self::Text => (356., height, 15),
            Self::Editor => (356., 216., 15),
            Self::Reading => (288., 102., 14),
            Self::Options => (372., 402., 16),
            Self::Confirm => (356., 216., 15),
            Self::Live => (434., 130., 14),
        };
        (vec2(w, h), r)
    }
}
pub enum Message {
    Wake,
    TrayOpened,
    Command(Action),
    Input(Signal),
    Copied(u64, u64, CopyResult),
    Part(u64, String),
    Done(u64, Result<String, String>),
    Area(u64, Result<Option<image::RgbaImage>, String>),
    Read(u64, Result<String, String>),
    Speech(u64, audio::Event),
    Ended(u64, Result<(), String>),
    Subtitle(u64, u64, String, Result<String, String>),
}
#[derive(Clone)]
pub struct Bus(mpsc::Sender<Message>, Context);
impl Bus {
    pub fn send(&self, m: Message) {
        if self.0.send(m).is_ok() {
            self.1.request_repaint()
        }
    }
}

pub struct Float {
    pub tx: Bus,
    rx: mpsc::Receiver<Message>,
    opts: Arc<selection::Options>,
    tray: Option<tray::Tray>,
    raise: bool,
    gpu: ocr::Pool,
    view: View,
    position: Place,
    home: Option<desktop::Position>,
    applied: Option<(View, Vec2, f32)>,
    once: Option<Provider>,
    memo: Vec<(Provider, Target, bool, String)>,
    engine_back: View,
    cfg: Settings,
    draft: Settings,
    tab: usize,
    last: View,
    settings_error: String,
    conflicts: String,
    generation: u64,
    cancel: Arc<AtomicBool>,
    deferred: Option<selection::Source>,
    source: String,
    body: String,
    err: String,
    lang: Target,
    explain: bool,
    pinned: bool,
    expanded: bool,
    scan: bool,
    working: bool,
    copied: f64,
    focus: bool,
    deadline: Option<Instant>,
    height: f32,
    segment: u64,
    rendered: u64,
    device: String,
    ready: bool,
    partial: String,
    #[cfg(feature = "showcase")]
    reel: Option<showcase::Reel>,
}
impl Float {
    pub fn new(ctx: &Context) -> Self {
        let (sender, rx) = mpsc::channel();
        let tx = Bus(sender, ctx.clone());
        let config = Settings::load();
        let warning = config.as_ref().err().cloned();
        let cfg = config.unwrap_or_else(|_| Settings {
            auto: false,
            provider: Provider::Offline,
            ..Default::default()
        });
        let opts = selection::Options::create(cfg.auto, cfg.exclude.clone());
        let mut app = Self {
            tray: None,
            raise: false,
            tx,
            rx,
            opts,
            gpu: ocr::Pool::new(),
            view: if warning.is_some() {
                View::Options
            } else {
                View::Dot
            },
            position: Place::Initial,
            home: None,
            applied: None,
            once: None,
            memo: Vec::new(),
            engine_back: View::Dot,
            draft: cfg.clone(),
            cfg,
            tab: 0,
            last: View::Dot,
            settings_error: warning.unwrap_or_default(),
            conflicts: String::new(),
            generation: 0,
            cancel: Arc::new(AtomicBool::new(false)),
            deferred: None,
            source: String::new(),
            body: String::new(),
            err: String::new(),
            lang: Target::Zh,
            explain: false,
            pinned: false,
            expanded: false,
            scan: false,
            working: false,
            copied: 0.,
            focus: false,
            deadline: None,
            height: 180.,
            segment: 0,
            rendered: 0,
            device: String::new(),
            ready: false,
            partial: String::new(),
            #[cfg(feature = "showcase")]
            reel: showcase::Reel::start(),
        };
        #[cfg(feature = "showcase")]
        if app.reel.is_some() {
            return app;
        }
        app.goto(app.view);
        if !cfg!(test) {
            app.tray = tray::Tray::start(app.tx.clone(), app.opts.clone());
            let writer = app.tx.clone();
            selection::listen(app.opts.clone(), move |sig| {
                writer.send(Message::Input(sig))
            });
        }
        app
    }
    fn goto(&mut self, v: View) {
        self.view = v;
        self.opts
            .compat
            .store(self.cfg.compat_copy, Ordering::Release);
        self.deadline = (v == View::Bar).then(|| Instant::now() + Duration::from_secs(10));
        self.opts.busy.store(
            matches!(
                v,
                View::Picking
                    | View::Options
                    | View::Editor
                    | View::Reading
                    | View::Confirm
                    | View::Live
            ),
            Ordering::Release,
        );
        self.opts.enabled.store(
            self.cfg.auto && v != View::Hidden && !self.pinned,
            Ordering::Release,
        );
        self.tx.1.request_repaint();
    }
    fn cancel(&mut self) {
        self.cancel.store(true, Ordering::Release);
        self.cancel = Arc::new(AtomicBool::new(false));
        self.generation += 1;
        self.working = false;
    }
    fn reset(&mut self) {
        self.cancel();
        self.once = None;
        self.memo.clear();
        self.pinned = false;
        self.explain = false;
        self.scan = false;
        self.expanded = false;
        self.copied = 0.;
        self.deferred = None;
        self.source.clear();
        self.body.clear();
        self.err.clear();
        self.partial.clear();
        self.ready = false;
        self.height = 180.;
    }
    fn close(&mut self) {
        self.reset();
        self.position = self.home.map_or(Place::Initial, Place::At);
        self.goto(View::Dot);
    }
    fn active(&self) -> Provider {
        self.once.unwrap_or(self.cfg.provider)
    }
    fn editor(&mut self) {
        self.memo.clear();
        self.focus = true;
        self.goto(View::Editor);
    }
    fn selected(&mut self, text: String, at: desktop::Position, explicit: bool) {
        self.reset();
        self.source = text;
        self.lang = Target::guess(&self.source);
        if explicit {
            self.position = Place::Near(at);
            self.ask(false)
        } else {
            self.position = Place::Toolbar(at);
            self.goto(View::Bar)
        }
    }
    // Only the dedicated compatibility button reaches this method.
    // The ordinary toolbar and the selection hotkey never issue Copy.
    fn fetch_selection(&mut self, source: selection::Source) {
        let id = self.opts.invalidate();
        let generation = self.generation;
        let opts = self.opts.clone();
        let tx = self.tx.clone();
        self.working = true;
        thread::spawn(move || {
            let result = source.copy_for_review(&opts, id);
            tx.send(Message::Copied(generation, id, result));
        });
    }

    fn after_copy(&mut self, id: u64, result: CopyResult) {
        self.working = false;
        if !self.opts.current(id) {
            self.close();
            return;
        }
        match result {
            CopyResult::Cancelled => self.close(),
            CopyResult::Failed(error) => {
                self.err = error.into();
                self.editor();
            }
            CopyResult::Review(text) => {
                self.source = text;
                self.lang = Target::guess(&self.source);
                self.editor();
            }
        }
    }
    fn ask(&mut self, explain: bool) {
        if self.source.trim().is_empty() {
            self.err = "请先输入文字。".into();
            return;
        }
        if explain && self.active() == Provider::Offline {
            self.err = "离线模式不发送原文。请先切换到在线引擎再使用解释。".into();
            self.editor();
            return;
        }
        self.cancel();
        self.explain = explain;
        self.working = true;
        self.copied = 0.;
        self.body.clear();
        self.err.clear();
        if let Some((_, _, _, result)) = self
            .memo
            .iter()
            .find(|(pv, t, x, _)| *pv == self.active() && *t == self.lang && *x == explain)
        {
            self.body = result.clone();
            self.working = false;
            self.goto(View::Text);
            return;
        }
        let (mut cfg, s, lang, id, stop, tx) = (
            self.cfg.clone(),
            self.source.clone(),
            self.lang,
            self.generation,
            self.cancel.clone(),
            self.tx.clone(),
        );
        cfg.provider = self.active();
        self.goto(View::Text);
        thread::spawn(move || {
            let result = translate::request(&cfg, &s, lang, explain, &stop, |s| {
                tx.send(Message::Part(id, s.to_string()))
            });
            tx.send(Message::Done(id, result));
        });
    }
    fn pick(&mut self) {
        self.reset();
        self.scan = true;
        self.goto(View::Picking);
        let id = self.generation;
        let tx = self.tx.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(100));
            tx.send(Message::Area(id, capture::pick()));
        });
    }
    fn read(&mut self, img: image::RgbaImage) {
        self.goto(View::Reading);
        let (id, tx, gpu, env, pool) = (
            self.generation,
            self.tx.clone(),
            self.cfg.gpu,
            self.cfg.ocr_env.clone(),
            self.gpu.clone(),
        );
        thread::spawn(move || {
            let text = if gpu {
                pool.predict(&env, img)
            } else {
                ocr::system(&img)
            };
            tx.send(Message::Read(id, text));
        });
    }
    fn confirm(&mut self) {
        self.reset();
        self.device = audio::output_name().unwrap_or_else(|| "未找到播放设备".into());
        self.goto(View::Confirm);
    }
    fn start(&mut self, sample: Option<Vec<u8>>) {
        if self.cfg.speech.is_empty() || !self.cfg.ready(self.cfg.provider) {
            self.settings(2);
            return;
        }
        self.reset();
        self.segment = 0;
        self.rendered = 0;
        self.goto(View::Live);
        let (cfg, id, stop, tx) = (
            self.cfg.clone(),
            self.generation,
            self.cancel.clone(),
            self.tx.clone(),
        );
        thread::spawn(move || {
            let result = audio::run(
                &cfg,
                &stop,
                |ev| tx.send(Message::Speech(id, ev)),
                sample.as_deref(),
            );
            tx.send(Message::Ended(id, result));
        });
    }
    fn caption(&mut self, line: String) {
        self.segment += 1;
        self.partial.clear();
        if self.segment == 1 {
            self.source = line.clone();
        }
        let (cfg, id, n, stop, tx) = (
            self.cfg.clone(),
            self.generation,
            self.segment,
            self.cancel.clone(),
            self.tx.clone(),
        );
        thread::spawn(move || {
            let result =
                translate::request(&cfg, &line, Target::guess(&line), false, &stop, |_| {});
            tx.send(Message::Subtitle(id, n, line, result));
        });
    }
    fn captures(&self) -> bool {
        matches!(self.view, View::Picking | View::Reading | View::Live)
    }
    fn editing(&self) -> bool {
        matches!(self.view, View::Options | View::Editor | View::Confirm)
    }
    fn can_hide(&self) -> bool {
        !self.conflicts.contains('H') || self.tray.as_ref().is_some_and(tray::Tray::ready)
    }
    fn command(&mut self, action: Action) {
        self.opts.invalidate();
        match action {
            Action::Settings if !self.captures() => {
                if self.view != View::Options {
                    self.settings(0);
                }
                self.raise = true;
            }
            Action::Show => {
                if self.view == View::Hidden {
                    self.close();
                } else if matches!(self.view, View::Dot | View::Menu) {
                    self.goto(View::Tools);
                }
                self.raise = self.view.input();
            }
            Action::SetAuto(value) => self.set_auto(value, Settings::save),
            Action::Hide if !self.captures() && !self.editing() && self.can_hide() => {
                self.close();
                self.goto(View::Hidden);
            }
            Action::Exit => {
                self.cancel();
                self.tx.1.send_viewport_cmd(ViewportCommand::Close)
            }
            _ => {}
        }
    }
    // A tray action must never save, replace or navigate away from a settings draft.
    fn set_auto(&mut self, value: bool, save: impl FnOnce(&Settings) -> Result<(), String>) {
        if self.view == View::Options && !self.settings_error.is_empty() {
            self.raise = true;
            return;
        }
        let mut saved = self.cfg.clone();
        saved.auto = value;
        if let Err(error) = save(&saved) {
            if !self.captures() {
                if self.view != View::Options {
                    self.settings(1);
                }
                self.settings_error = error;
                self.raise = true;
            }
            return;
        }
        self.cfg.auto = value;
        self.draft.auto = value;
        self.opts.enabled.store(
            value && self.view != View::Hidden && !self.pinned,
            Ordering::Release,
        );
        if matches!(self.view, View::Bar | View::Menu) {
            self.close();
        }
    }
    fn signal(&mut self, s: Signal) {
        match s {
            Signal::Conflict(ch) => {
                self.conflicts.push(ch);
                return;
            }
            Signal::Toggle => {
                self.command(if self.view == View::Hidden {
                    Action::Show
                } else {
                    Action::Hide
                });
                return;
            }
            Signal::Escape if self.view == View::Options => {
                self.back();
                return;
            }
            Signal::Escape if self.view != View::Picking && self.view != View::Hidden => {
                self.close();
                return;
            }
            Signal::Mic if self.view == View::Live => {
                self.close();
                return;
            }
            _ => (),
        }
        if self.opts.busy.load(Ordering::Acquire) {
            return;
        }
        match s {
            Signal::Outside if !self.pinned && !matches!(self.view, View::Hidden | View::Dot) => {
                self.close()
            }
            Signal::Shot => self.pick(),
            Signal::Mic => self.confirm(),
            Signal::Show(text, at, explicit, id)
                if self.opts.current(id)
                    && (explicit
                        || (!self.pinned && self.cfg.auto && self.view != View::Hidden)) =>
            {
                self.selected(text, at, explicit)
            }
            Signal::Offer(source, at, explicit, id)
                if self.cfg.compat_copy
                    && self.opts.current(id)
                    && (explicit
                        || (!self.pinned && self.cfg.auto && self.view != View::Hidden)) =>
            {
                self.reset();
                self.deferred = Some(source);
                self.position = Place::Toolbar(at);
                self.goto(View::Bar);
            }
            Signal::NoSelection(id) if self.opts.current(id) => {
                self.reset();
                self.err = "未读到选区，可粘贴原文或改用截图。".into();
                self.editor()
            }
            _ => (),
        }
    }
    fn handle(&mut self, m: Message) {
        use Message::*;
        match m {
            Wake => self.command(Action::Show),
            TrayOpened if matches!(self.view, View::Menu | View::Tools | View::Bar) => self.close(),
            Command(action) => self.command(action),
            Input(s) => self.signal(s),
            Copied(generation, id, result)
                if generation == self.generation && self.view == View::Bar && self.working =>
            {
                self.after_copy(id, result);
            }
            Part(id, s) if self.generation == id && self.working => self.body.push_str(&s),
            Done(id, res) if self.generation == id => {
                self.working = false;
                match res {
                    Ok(s) => {
                        self.memo
                            .push((self.active(), self.lang, self.explain, s.clone()));
                        self.body = s;
                    }
                    Err(e) => self.err = e,
                }
            }
            Area(id, area) if self.generation == id => {
                self.position = Place::Near(desktop::pointer());
                match area {
                    Ok(Some(img)) => self.read(img),
                    Ok(None) => self.close(),
                    Err(e) => {
                        self.err = e;
                        self.editor()
                    }
                }
            }
            Read(id, result) if self.generation == id => {
                match result {
                    Ok(s) if !s.trim().is_empty() => {
                        self.source = s;
                        self.lang = Target::guess(&self.source)
                    }
                    Ok(_) => self.err = "未识别出文字，请尝试更清晰的区域。".into(),
                    Err(e) => self.err = e,
                }
                self.editor()
            }
            Speech(id, ev) if id == self.generation => match ev {
                audio::Event::Ready => self.ready = true,
                audio::Event::Words {
                    line,
                    finalized: true,
                } => self.caption(line),
                audio::Event::Words { line, .. } => self.partial = line,
            },
            Subtitle(id, n, s, res) if id == self.generation && n > self.rendered => {
                self.rendered = n;
                self.source = s;
                self.body = res.unwrap_or_else(|s| s);
            }
            Ended(id, result) if id == self.generation => {
                self.ready = false;
                self.err = result.err().unwrap_or_else(|| "音频已结束".into());
            }
            _ => (),
        }
    }
}
impl Drop for Float {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release);
    }
}
impl Float {
    pub fn update(&mut self, ctx: &Context, frame: &winit::window::Window) {
        if self.applied.is_some_and(|(v, _, _)| v == View::Dot) && self.view == View::Dot {
            self.home = desktop::location(frame);
        }
        while let Ok(m) = self.rx.try_recv() {
            self.handle(m)
        }
        if let Some(mut deadline) = self.deadline {
            if ctx.pointer_hover_pos().is_some() {
                deadline = Instant::now() + Duration::from_secs(5);
                self.deadline = Some(deadline);
            }
            if Instant::now() >= deadline {
                self.close()
            } else {
                ctx.request_repaint_after(deadline.saturating_duration_since(Instant::now()));
            }
        }
        if self.view == View::Text {
            self.measure(ctx)
        }
        let (sz, rad) = self.view.size(self.height);
        let scale = ctx.pixels_per_point();
        if self.applied != Some((self.view, sz, scale))
            || !matches!(self.position, Place::Keep)
            || (ctx.screen_rect().size() - sz).length() > 1.25
        {
            if !desktop::fit(
                frame,
                sz,
                scale,
                rad as f32,
                self.position,
                self.view.input(),
                matches!(self.view, View::Hidden | View::Picking),
            ) {
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(sz));
            }
            self.applied = Some((self.view, sz, scale));
            self.position = Place::Keep;
            ctx.request_repaint();
        }
        if std::mem::take(&mut self.raise) && self.view.input() {
            desktop::raise(frame);
        }
        CentralPanel::default()
            .frame(Frame::NONE)
            .show(ctx, |ui| self.draw(ui, sz, rad));
        if let Some(tray) = &self.tray {
            tray.sync(
                self.cfg.auto,
                self.view == View::Hidden,
                self.captures(),
                self.editing(),
            );
        }
        #[cfg(feature = "showcase")]
        self.showcase(ctx);
    }
}
