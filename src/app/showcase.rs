//! Opt-in developer renderer. Excluded from release archives.
//! Use synthetic fixtures only. Never open the microphone or capture desktop pixels.
use super::*;
use std::{env, fs, path::PathBuf};
pub(super) struct Reel {
    dir: PathBuf,
    step: usize,
    settle: u8,
    started: Instant,
}
const NAMES: [&str; 12] = [
    "orb",
    "tools",
    "menu",
    "selection",
    "translation",
    "expanded",
    "explain",
    "ocr",
    "ocr-translation",
    "offline",
    "settings",
    "captions",
];
impl Reel {
    pub(super) fn start() -> Option<Self> {
        if !env::args().any(|v| v == "--showcase") {
            return None;
        }
        let dir = PathBuf::from(env::var_os("FL_CAPTURE_DIR").expect("set FL_CAPTURE_DIR"));
        fs::create_dir_all(&dir).unwrap();
        Some(Self {
            dir,
            step: 0,
            settle: 10,
            started: Instant::now(),
        })
    }
}
impl Float {
    pub(super) fn showcase(&mut self, ctx: &Context) {
        let Some(mut reel) = self.reel.take() else {
            return;
        };
        if reel.started.elapsed() > Duration::from_secs(70) {
            let _ = fs::write(reel.dir.join("timeout"), NAMES[reel.step]);
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        if let Some(img) = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        }) {
            let bytes: Vec<u8> = img
                .pixels
                .iter()
                .flat_map(|c| c.to_srgba_unmultiplied())
                .collect();
            image::save_buffer(
                reel.dir.join(format!("{}.png", NAMES[reel.step])),
                &bytes,
                img.width() as u32,
                img.height() as u32,
                image::ColorType::Rgba8,
            )
            .unwrap();
            reel.step += 1;
            reel.settle = 7;
            reel.started = Instant::now();
            match reel.step {
                1 => self.goto(View::Tools),
                2 => self.goto(View::Menu),
                3 => {
                    self.cfg.provider = Provider::Google;
                    self.selected(
                        "A good translation preserves the tone and meaning of the original text."
                            .into(),
                        (170, 180),
                        false,
                    )
                }
                4 => self.ask(false),
                5 => self.expanded = true,
                6 => {
                    self.expanded = false;
                    self.ask(true)
                }
                7 => {
                    self.reset();
                    self.scan = true;
                    self.read(
                        image::open(env::var_os("FL_FIXTURE_IMAGE").unwrap())
                            .unwrap()
                            .to_rgba8(),
                    );
                }
                8 => self.ask(false),
                9 => {
                    self.reset();
                    self.source = "Where is the train station?".into();
                    self.cfg.provider = Provider::Offline;
                    self.lang = Target::Zh;
                    self.ask(false)
                }
                10 => {
                    self.reset();
                    self.cfg.provider = Provider::Google;
                    self.settings(0);
                    self.draft = Settings::default();
                }
                11 => self.start(Some(
                    fs::read(env::var_os("FL_FIXTURE_PCM").unwrap()).unwrap(),
                )),
                _ => {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                    return;
                }
            }
        } else if !self.working
            && self.view != View::Reading
            && (self.view != View::Live || !self.body.is_empty() || !self.err.is_empty())
        {
            if reel.settle == 1 {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
            reel.settle = reel.settle.saturating_sub(1);
        }
        self.reel = Some(reel);
        ctx.request_repaint_after(Duration::from_millis(15));
    }
}
