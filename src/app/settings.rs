use super::views::*;
use super::*;
fn field(
    ui: &mut Ui,
    p: &Painter,
    y: f32,
    name: &str,
    value: &mut String,
    secret: bool,
    hint: &str,
) {
    text(p, 19., y + 9., name, 12.5, "sans", MUTED);
    let box_rect = r(17., y + 23., 338., 32.);
    fill(p, box_rect, rgb(0x171b1e), 7);
    let response = ui.put(
        box_rect.shrink2(vec2(8., 5.)),
        TextEdit::singleline(value)
            .id_salt(name)
            .password(secret)
            .frame(false)
            .text_color(FG)
            .font(font("sans", 14.))
            .hint_text(hint)
            .desired_width(316.),
    );
    if response.has_focus() {
        edge(p, box_rect, MINT, 7)
    }
}
fn toggle(p: &Painter, y: f32, label: &str, value: &mut bool) {
    text(p, 19., y + 15., label, 14., "sans", FG);
    fill(
        p,
        r(311., y + 6., 41., 21.),
        if *value { MINT } else { BORDER },
        11,
    );
    p.circle_filled(
        pos2(if *value { 341. } else { 322. }, y + 16.5),
        7.5,
        if *value { LEAF } else { FG },
    );
    if touch(p, r(17., y, 338., 32.)) {
        *value = !*value;
    }
}
impl Float {
    pub(super) fn settings(&mut self, tab: usize) {
        if self.view == View::Options {
            self.raise = true;
            return;
        }
        self.last = self.view;
        self.draft = self.cfg.clone();
        self.tab = tab;
        self.settings_error.clear();
        self.goto(View::Options);
    }
    pub(super) fn back(&mut self) {
        self.draft = self.cfg.clone();
        if matches!(
            self.last,
            View::Editor | View::Confirm | View::Text | View::Hidden
        ) {
            self.goto(self.last)
        } else {
            self.close()
        }
    }
    pub(super) fn save_settings(&mut self) {
        self.draft.clean();
        match self.draft.save() {
            Ok(()) => {
                let changed = self.cfg.provider != self.draft.provider;
                if changed {
                    self.once = None;
                }
                self.cfg = self.draft.clone();
                *self.opts.blocked.write().unwrap() = self.cfg.exclude.clone();
                if self.last == View::Text && (changed || !self.err.is_empty()) {
                    self.cancel();
                    self.explain = false;
                    self.err.clear();
                    self.editor();
                } else {
                    self.back()
                }
            }
            Err(e) => {
                self.settings_error = e;
                self.goto(View::Options)
            }
        }
    }
    pub(super) fn options(&mut self, ui: &mut Ui, p: &Painter) {
        grip(p, 372.);
        drag(p, r(0., 0., 316., 45.));
        mark(p, 25., 25., 18., MINT);
        text(p, 47., 24., "浮译设置", 15., "bold", FG);
        text(
            p,
            121.,
            25.,
            concat!("v", env!("CARGO_PKG_VERSION")),
            12.,
            "sans",
            MUTED,
        );
        if icon(p, 332., 11., "\u{e8bb}", MUTED) {
            self.back();
            return;
        }
        for (i, t) in ["翻译引擎", "划词与截图", "语音字幕"].iter().enumerate() {
            let active = i == self.tab;
            if button(
                p,
                r(15. + i as f32 * 115., 49., 111., 31.),
                t,
                "sans",
                13.,
                if active { MINT } else { MUTED },
                if active { TINT } else { FLAT },
            ) {
                self.tab = i;
            }
        }
        let draft = &mut self.draft;
        match self.tab {
            0 => {
                for (i, pv) in Provider::ALL.into_iter().enumerate() {
                    let x = [17., 99., 163., 272., 17.][i];
                    let w = [76., 58., 103., 83., 142.][i];
                    let y = if i < 4 { 96. } else { 132. };
                    let b = r(x, y, w, 29.);
                    let sel = draft.provider == pv;
                    if button(
                        p,
                        b,
                        if pv == Provider::DeepSeek {
                            "DeepSeek Flash"
                        } else {
                            pv.label()
                        },
                        "sans",
                        12.5,
                        if sel { MINT } else { FG },
                        rgb(0x303539),
                    ) {
                        draft.provider = pv;
                    }
                    if sel {
                        edge(p, b, MINT, 7);
                    }
                }
                text(p, 171., 146., "选择一个常用翻译引擎", 12., "sans", MUTED);
                match draft.provider{
                    Provider::Google=>wrap(p,r(19.,177.,332.,56.),"Google 公开接口无需密钥。原文会随请求网址发出，可能受限或失效。需要官方服务时，请选 Google Cloud。",13.,FG),
                    Provider::Youdao=>{
                        field(ui,p,167.,"有道智云 · 应用 ID",&mut draft.app_id,true,"App Key");
                        field(ui,p,226.,"应用密钥",&mut draft.secret,true,"App Secret");
                    }
                    Provider::Cloud=>field(ui,p,176.,"Google Cloud Translation Basic",&mut draft.google,true,"API Key"),
                    Provider::Offline=>{
                        let installed=crate::config::home().ok().is_some_and(|dir|["runtime/Scripts/python.exe","en_zh/model/model.bin","zh_en/model/model.bin"].iter().all(|f|dir.join("offline").join(f).is_file()));
                        let status=if installed{"已检测到中英双向模型。"}else{"请先运行安装包中的 install_offline.py。"};
                        wrap(p,r(18.,178.,334.,97.),&format!("{status}使用本机 CPU，离线翻译不会转发到在线引擎。解释已停用，语音识别仍需使用云端服务。"),13.,FG)
                    }
                    Provider::DeepSeek=>wrap(p,r(18.,177.,334.,60.),"直译和解释均由 DeepSeek Flash 生成。原文将发送给 DeepSeek，按用量收费。",13.,FG),
                }
                if draft.provider != Provider::Offline {
                    let title = if draft.provider == Provider::DeepSeek {
                        "DeepSeek API Key · 直译与解释"
                    } else {
                        "DeepSeek API Key · 仅用于解释，可选"
                    };
                    field(
                        ui,
                        p,
                        if draft.provider == Provider::Youdao {
                            285.
                        } else {
                            252.
                        },
                        title,
                        &mut draft.deepseek,
                        true,
                        "API Key",
                    );
                }
            }
            1 => {
                toggle(p, 88., "选中文字时显示工具条", &mut draft.auto);
                field(
                    ui,
                    p,
                    124.,
                    "忽略这些应用，用逗号分隔",
                    &mut draft.exclude,
                    false,
                    "如 private.exe",
                );
                toggle(p, 187., "使用本机 GPU 识别截图", &mut draft.gpu);
                if draft.gpu {
                    field(
                        ui,
                        p,
                        220.,
                        "PaddleOCR 所在的 Conda 环境",
                        &mut draft.ocr_env,
                        false,
                        "paddleocr",
                    )
                } else {
                    wrap(
                        p,
                        r(19., 222., 331., 47.),
                        "目前使用 Windows OCR。截图留在本机，点翻译后才会提交识别出的文字。",
                        13.,
                        MUTED,
                    )
                }
                toggle(
                    p,
                    278.,
                    "兼容取词（仅点「复制取词」时复制）",
                    &mut draft.compat_copy,
                );
                wrap(p,r(19.,312.,333.,36.),"Ctrl + Alt + T   划词翻译          Ctrl + Alt + Q   截图\nCtrl + Alt + L   字幕开关          Ctrl + Alt + H   隐藏",12.5,FG);
            }
            _ => {
                field(
                    ui,
                    p,
                    99.,
                    "阿里云百炼 · 实时语音识别",
                    &mut draft.speech,
                    true,
                    "API Key",
                );
                field(
                    ui,
                    p,
                    168.,
                    "专属 WSS 地址 · 可选",
                    &mut draft.speech_url,
                    true,
                    "留空使用北京地域公共地址",
                );
                wrap(p,r(19.,242.,333.,99.),"仅在点击开始后，将默认播放设备的声音发送给百炼 Fun-ASR。字幕按句翻译，不保存录音或历史记录。使用前请取得相关人员同意。",13.,FG);
            }
        }
        line(p, [16., 350.], [356., 350.], 1., BORDER);
        let warning = if !self.settings_error.is_empty() {
            self.settings_error.clone()
        } else if !self.conflicts.is_empty() {
            format!("快捷键被占用  ·  {}", self.conflicts)
        } else {
            String::new()
        };
        if warning.is_empty() {
            text(
                p,
                19.,
                375.,
                "仅当前 Windows 用户可解密设置",
                12.,
                "sans",
                MUTED,
            );
        } else {
            wrap(p, r(18., 356., 228., 41.), &warning, 12., WARN)
        }
        if btn(p, r(237., 361., 46., 29.), "取消") {
            self.back();
            return;
        }
        if action(p, r(288., 361., 67., 29.), "保存") {
            self.save_settings()
        }
    }
}
