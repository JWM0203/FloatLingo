use super::*;
pub(super) const FLAT: Color32 = Color32::TRANSPARENT;
pub(super) const LEAF: Color32 = rgb(0x182824);
pub(super) const TINT: Color32 = rgb(0x30413e);
pub(super) const WARN: Color32 = rgb(0xffb79f);
pub(super) fn btn(p: &Painter, rect: Rect, s: &str) -> bool {
    button(p, rect, s, "sans", 13., FG, FLAT)
}
pub(super) fn action(p: &Painter, rect: Rect, s: &str) -> bool {
    button(p, rect, s, "bold", 13., LEAF, MINT)
}
pub(super) fn icon(p: &Painter, x: f32, y: f32, s: &str, c: Color32) -> bool {
    button(p, r(x, y, 27., 27.), s, "icons", 13., c, FLAT)
}
pub(super) fn wrap(p: &Painter, rect: Rect, s: &str, size: f32, c: Color32) {
    let g = p.layout(s.to_owned(), font("sans", size), c, rect.width());
    p.with_clip_rect(rect).galley(rect.min, g, c);
}
fn cut(p: &Painter, s: &str, w: f32, size: f32) -> String {
    let mut sample: String = s
        .chars()
        .take(128)
        .map(|x| if x.is_whitespace() { ' ' } else { x })
        .collect();
    let truncated = sample.len() < s.len();
    let fit = |s: &str| {
        p.layout_no_wrap(s.to_owned(), font("sans", size), FG)
            .size()
            .x
            <= w
    };
    if !truncated && fit(&sample) {
        return sample;
    }
    while !fit(&sample) && !sample.is_empty() {
        sample.pop();
    }
    while !fit(&format!("{sample}…")) && !sample.is_empty() {
        sample.pop();
    }
    format!("{sample}…")
}
fn ellipsis(p: &Painter, s: &str, x: f32, y: f32, w: f32, size: f32, c: Color32) {
    text(p, x, y, &cut(p, s, w, size), size, "sans", c)
}
pub(super) fn drag(p: &Painter, area: Rect) {
    let ctx = p.ctx();
    if ctx.pointer_hover_pos().is_some_and(|v| area.contains(v)) {
        ctx.set_cursor_icon(CursorIcon::Grab);
    }
    if ctx.input(|i| {
        i.pointer.primary_down()
            && i.pointer.press_origin().is_some_and(|v| area.contains(v))
            && i.pointer.is_decidedly_dragging()
    }) {
        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
    }
}
impl Float {
    pub(super) fn draw(&mut self, ui: &mut Ui, size: Vec2, rad: u8) {
        let p = ui.painter().clone();
        if matches!(self.view, View::Picking | View::Hidden) {
            return;
        }
        if self.view != View::Dot {
            shell(&p, size, rad)
        }
        if matches!(self.view, View::Dot | View::Tools)
            && p.ctx().input(|i| i.pointer.secondary_clicked())
        {
            self.goto(View::Menu);
            return;
        }
        match self.view {
            View::Dot | View::Tools => self.orb(&p),
            View::Menu => self.menu(&p),
            View::Bar => self.bar(&p),
            View::Text => self.text_panel(ui, &p),
            View::Editor => self.editor_panel(ui, &p),
            View::Options => self.options(ui, &p),
            View::Engines => self.engines(&p),
            View::Confirm => self.confirm_panel(&p),
            View::Reading => {
                self.title(
                    &p,
                    288.,
                    if self.cfg.gpu {
                        "本机识别  ·  GPU"
                    } else {
                        "本机识别  ·  Windows"
                    },
                    false,
                );
                ui.put(r(18., 55., 20., 20.), Spinner::new().color(MINT));
                text(
                    &p,
                    48.,
                    65.,
                    "正在识别选区，图片保留在本机",
                    13.,
                    "sans",
                    MUTED,
                );
            }
            View::Live => self.live(&p),
            _ => (),
        }
    }
    fn orb(&mut self, p: &Painter) {
        let tools = self.view == View::Tools;
        let d = if tools { 22. } else { 20. };
        let ring = r(0., 0., 2. * d, 2. * d);
        let inside = p
            .ctx()
            .pointer_hover_pos()
            .is_some_and(|v| ring.contains(v));
        if tools {
            p.circle_filled(ring.center(), 16., TINT);
        } else {
            p.circle_filled(
                ring.center(),
                19.5,
                if inside { rgb(0x37564c) } else { rgb(0x1b302c) },
            );
            p.circle_stroke(ring.center(), 19., Stroke::new(1., rgb(0x659a89)));
        }
        mark(
            p,
            d,
            d,
            if tools { 17. } else { 21. },
            if self.cfg.auto { MINT } else { MUTED },
        );
        if touch(p, ring) {
            self.goto(if tools { View::Dot } else { View::Tools });
            return;
        }
        drag(p, ring);
        if !tools {
            return;
        }
        for (i, label) in ["输入", "截图", "字幕"].iter().enumerate() {
            let y = 43. + i as f32 * 46.;
            let area = r(3., y, 38., 44.);
            let c = if p
                .ctx()
                .pointer_hover_pos()
                .is_some_and(|v| area.contains(v))
            {
                fill(p, area, TINT, 10);
                MINT
            } else {
                FG
            };
            match i {
                0 => text(p, 14., y + 13., "\u{e70f}", 16., "icons", c),
                1 => corners(p, 22., y + 13., c),
                _ => wave(p, 22., y + 13., c),
            }
            center(p, r(3., y + 23., 38., 19.), label, 11., "sans", c);
            if touch(p, area) {
                match i {
                    0 => {
                        self.reset();
                        self.editor()
                    }
                    1 => self.pick(),
                    _ => self.confirm(),
                }
                return;
            }
        }
        if button(
            p,
            r(9., 181., 26., 16.),
            "\u{e712}",
            "icons",
            14.,
            MUTED,
            FLAT,
        ) {
            self.goto(View::Menu)
        }
    }
    fn menu(&mut self, p: &Painter) {
        drag(p, r(0., 0., 151., 38.));
        mark(p, 22., 20., 16., MINT);
        text(p, 39., 19., "浮译", 14., "bold", FG);
        text(p, 78., 19., "FloatLingo", 12., "sans", MUTED);
        if icon(p, 155., 6., "\u{e8bb}", MUTED) {
            self.close();
            return;
        }
        for (i, (sym, label)) in [
            ("\u{e713}", "设置与快捷键"),
            (
                "\u{e8c8}",
                if self.cfg.auto {
                    "暂停自动划词"
                } else {
                    "恢复自动划词"
                },
            ),
            ("\u{ed1a}", "隐藏    Ctrl + Alt + H"),
            ("\u{e7e8}", "退出浮译"),
        ]
        .iter()
        .enumerate()
        {
            let y = 39. + i as f32 * 32.;
            let hit = r(7., y, 176., 31.);
            if p.ctx().pointer_hover_pos().is_some_and(|v| hit.contains(v)) {
                fill(p, hit, rgb(0x343a40), 7)
            }
            text(p, 18., y + 15., sym, 14., "icons", MUTED);
            text(
                p,
                45.,
                y + 15.,
                label,
                13.,
                "sans",
                if i == 2 && !self.can_hide() {
                    MUTED
                } else {
                    FG
                },
            );
            if touch(p, hit) {
                self.command(match i {
                    0 => Action::Settings,
                    1 => Action::SetAuto(!self.cfg.auto),
                    2 => Action::Hide,
                    _ => Action::Exit,
                });
                return;
            }
        }
    }
    fn bar(&mut self, p: &Painter) {
        drag(p, r(0., 0., 21., 38.));
        for x in [9., 13.] {
            for y in [14., 19., 24.] {
                p.circle_filled(pos2(x, y), 0.85, MUTED);
            }
        }
        if self.working {
            text(p, 31., 19., "正在读取选中文字…", 13., "sans", MINT);
            if icon(p, 171., 5., "\u{e8bb}", MUTED) {
                self.opts.invalidate();
                self.close();
            }
            return;
        }
        if let Some(source) = self.deferred {
            // The usual Translate hit area must never trigger a clipboard operation.
            let first = r(21., 5., 73., 28.);
            if source.can_capture() {
                if button(p, first, "框选识别", "sans", 13., MINT, TINT) {
                    self.pick();
                    return;
                }
            } else if btn(p, first, "手动输入") {
                self.deferred = None;
                self.editor();
                return;
            }
            if btn(p, r(96., 5., 74., 28.), "复制取词") {
                self.fetch_selection(source);
                return;
            }
            if icon(p, 171., 5., "\u{e8bb}", MUTED) {
                self.close()
            }
            return;
        }
        let main = r(21., 5., 62., 28.);
        fill(p, main, TINT, 7);
        mark(p, 36., 19., 14., MINT);
        text(p, 49., 19., "翻译", 13., "bold", MINT);
        if touch(p, main) {
            self.ask(false);
            return;
        }
        if self.cfg.provider == Provider::Offline {
            if btn(p, r(85., 5., 44., 28.), "编辑") {
                self.editor();
                return;
            }
        } else if btn(p, r(85., 5., 44., 28.), "解释") {
            self.ask(true);
            return;
        }
        if btn(p, r(129., 5., 41., 28.), "复制") {
            p.ctx().copy_text(self.source.clone());
            self.close();
            return;
        }
        if icon(p, 171., 5., "\u{e8bb}", MUTED) {
            self.close()
        }
    }
    pub(super) fn title(&mut self, p: &Painter, width: f32, label: &str, pin: bool) -> bool {
        grip(p, width);
        drag(p, r(0., 0., width - if pin { 79. } else { 40. }, 42.));
        if self.scan {
            corners(p, 25., 25., MINT)
        } else {
            mark(p, 25., 25., 18., MINT)
        }
        text(p, 45., 24., label, 14., "bold", FG);
        if pin
            && icon(
                p,
                width - 72.,
                11.,
                if self.pinned { "\u{e77a}" } else { "\u{e718}" },
                if self.pinned { MINT } else { MUTED },
            )
        {
            self.pinned = !self.pinned;
            self.opts
                .enabled
                .store(self.cfg.auto && !self.pinned, Ordering::Release);
        }
        if icon(p, width - 38., 11., "\u{e8bb}", MUTED) {
            self.close();
            return true;
        }
        false
    }
    fn engine(&mut self, p: &Painter, y: f32) -> bool {
        let name = if self.explain {
            "DeepSeek"
        } else {
            self.active().label()
        };
        let area = r(12., y, 106., 28.);
        if p.ctx()
            .pointer_hover_pos()
            .is_some_and(|v| area.contains(v))
        {
            fill(p, area, TINT, 7)
        }
        text(p, 18., y + 14., name, 12.5, "bold", MINT);
        let w = p
            .layout_no_wrap(name.into(), font("bold", 12.5), FG)
            .size()
            .x;
        text(p, 24. + w, y + 14., "\u{e70d}", 9., "icons", MUTED);
        if touch(p, area) {
            self.engine_back = self.view;
            self.goto(View::Engines);
            return true;
        }
        false
    }
    fn engines(&mut self, p: &Painter) {
        drag(p, r(0., 0., 195., 43.));
        text(
            p,
            16.,
            22.,
            if self.engine_back == View::Text {
                "用其他引擎重译"
            } else {
                "仅本次使用"
            },
            14.,
            "bold",
            FG,
        );
        if icon(p, 200., 9., "\u{e8bb}", MUTED) {
            self.goto(self.engine_back);
            return;
        }
        for (i, pv) in Provider::ALL.into_iter().enumerate() {
            let y = 45. + i as f32 * 34.;
            let row = r(8., y, 220., 32.);
            let active = pv == self.active() && !self.explain;
            let ready = self.cfg.ready(pv);
            if p.ctx().pointer_hover_pos().is_some_and(|v| row.contains(v)) {
                fill(p, row, TINT, 7)
            }
            let label = match pv {
                Provider::DeepSeek => "DeepSeek Flash",
                Provider::Google => "Google 公开接口",
                _ => pv.label(),
            };
            text(
                p,
                20.,
                y + 16.,
                label,
                13.5,
                "sans",
                if active { MINT } else { FG },
            );
            if !ready {
                text(p, 174., y + 16., "配置", 12., "sans", MUTED)
            } else if active {
                text(p, 193., y + 16., "\u{e73e}", 13., "icons", MINT)
            }
            if touch(p, row) {
                if !ready {
                    self.view = self.engine_back;
                    self.settings(0);
                    self.draft.provider = pv;
                    return;
                }
                self.once = Some(pv);
                if self.engine_back == View::Text {
                    self.ask(false)
                } else {
                    self.goto(View::Editor)
                }
                return;
            }
        }
        line(p, [15., 221.], [221., 221.], 1., BORDER);
        if btn(p, r(8., 226., 220., 31.), "默认引擎与密钥设置") {
            self.view = self.engine_back;
            self.settings(0);
        }
    }
    fn output(&self) -> (&str, Color32) {
        if !self.err.is_empty() {
            (&self.err, WARN)
        } else if self.body.is_empty() {
            (
                if self.explain {
                    "正在解释…"
                } else {
                    "正在翻译…"
                },
                MUTED,
            )
        } else {
            (&self.body, FG)
        }
    }
    pub(super) fn measure(&mut self, ctx: &Context) {
        let p = ctx.debug_painter();
        let (s, c) = self.output();
        let top = if self.expanded {
            p.layout(self.source.clone(), font("sans", 13.), MUTED, 303.)
                .size()
                .y
        } else {
            18.
        };
        let body = p.layout(s.to_owned(), font("sans", 16.), c, 305.).size().y;
        self.height = (116. + top + body).ceil().clamp(168., 352.);
    }
    fn text_panel(&mut self, ui: &mut Ui, p: &Painter) {
        let h = self.height;
        let heading = if self.explain {
            "解释  ·  DeepSeek Flash".into()
        } else {
            format!("自动识别    →    {}", self.lang.name())
        };
        if self.title(p, 356., &heading, true) {
            return;
        }
        if !self.explain && icon(p, 242., 11., "\u{e8ab}", MUTED) {
            self.lang = self.lang.switch();
            self.ask(false);
            return;
        }
        let content = r(17., 47., 325., h - 100.);
        let original = &self.source;
        let mut expand = false;
        let (value, color) = self.output();
        ui.scope_builder(UiBuilder::new().max_rect(content), |box_ui| {
            box_ui.set_clip_rect(content);
            ScrollArea::vertical()
                .id_salt(("body", self.generation))
                .max_height(content.height())
                .auto_shrink([false, false])
                .show(box_ui, |area| {
                    area.spacing_mut().item_spacing.y = 0.;
                    let subtitle = if self.expanded {
                        original.clone()
                    } else {
                        cut(p, original, 290., 13.)
                    };
                    let g = p.layout(subtitle, font("sans", 13.), MUTED, 303.);
                    let (pos, res) =
                        area.allocate_exact_size(vec2(311., g.size().y.max(18.)), Sense::click());
                    let q = area.painter();
                    fill(
                        q,
                        Rect::from_min_size(pos.min + vec2(0., 2.), vec2(2.5, pos.height() - 3.)),
                        rgb(0x57746e),
                        1,
                    );
                    q.galley(pos.min + vec2(10., 0.), g, MUTED);
                    if !self.expanded {
                        text(
                            q,
                            pos.min.x + 304.,
                            pos.min.y + 10.,
                            "\u{e70d}",
                            10.,
                            "icons",
                            MUTED,
                        );
                    }
                    expand = res.on_hover_cursor(CursorIcon::PointingHand).clicked();
                    area.add_space(10.);
                    area.set_max_width(306.);
                    area.add(
                        Label::new(RichText::new(value).font(font("sans", 16.)).color(color))
                            .wrap()
                            .selectable(true),
                    );
                });
        });
        if expand {
            self.expanded = !self.expanded;
        }
        let y = h - 39.;
        line(p, [16., y - 7.], [340., y - 7.], 1., rgb(0x363c40));
        if self.engine(p, y) {
            return;
        }
        if icon(p, 119., y, "\u{e70f}", MUTED) {
            self.cancel();
            self.err.clear();
            self.editor();
            return;
        }
        if icon(p, 151., y, "\u{e72c}", MUTED) {
            self.memo.clear();
            self.ask(self.explain);
            return;
        }
        if self.active() != Provider::Offline
            && btn(
                p,
                r(188., y, 61., 28.),
                if self.explain { "看翻译" } else { "解释" },
            )
        {
            self.ask(!self.explain);
            return;
        }
        if self.working {
            ui.put(r(295., y + 4., 20., 20.), Spinner::new().color(MINT));
        } else if !self.err.is_empty() {
            if action(p, r(260., y, 81., 28.), "设置") {
                self.settings(0);
                self.draft.provider = self.active()
            }
        } else {
            let now = p.ctx().input(|i| i.time);
            if button(
                p,
                r(260., y, 81., 28.),
                if self.copied > now {
                    "已复制"
                } else if self.explain {
                    "复制解释"
                } else {
                    "复制译文"
                },
                "sans",
                13.,
                MINT,
                TINT,
            ) {
                p.ctx().copy_text(self.body.clone());
                self.copied = now + 1.4;
                p.ctx().request_repaint_after(Duration::from_millis(1450));
            }
        }
    }
    fn editor_panel(&mut self, ui: &mut Ui, p: &Painter) {
        let heading = if self.deferred.is_some() {
            "取词预览"
        } else if self.scan {
            if self.cfg.gpu {
                "本机识别  ·  PaddleOCR"
            } else {
                "本机识别  ·  Windows"
            }
        } else {
            "输入原文"
        };
        if self.title(p, 356., heading, false) {
            return;
        }
        if self.scan && btn(p, r(250., 11., 56., 27.), "重截") {
            self.pick();
            return;
        }
        let input = r(16., 48., 324., if self.err.is_empty() { 108. } else { 75. });
        fill(p, input, rgb(0x191c20), 9);
        let response = ui
            .scope_builder(UiBuilder::new().max_rect(input.shrink(8.)), |area| {
                area.set_clip_rect(input.shrink(5.));
                ScrollArea::vertical()
                    .id_salt("manual-text")
                    .max_height(input.height() - 16.)
                    .auto_shrink([false, false])
                    .show(area, |area| {
                        area.add(
                            TextEdit::multiline(&mut self.source)
                                .id_salt("source")
                                .font(font("sans", 14.))
                                .text_color(FG)
                                .desired_width(296.)
                                .frame(false)
                                .hint_text("在这里粘贴文字，按 Ctrl + Enter 翻译"),
                        )
                    })
                    .inner
            })
            .inner;
        if self.focus {
            response.request_focus();
            self.focus = false;
        }
        if response.changed() {
            self.err.clear();
        }
        if !self.err.is_empty() {
            wrap(p, r(18., 127., 321., 38.), &self.err, 12., WARN)
        }
        if self.engine(p, 173.) {
            return;
        }
        if self.active() != Provider::Offline && btn(p, r(180., 173., 59., 29.), "解释") {
            self.lang = Target::guess(&self.source);
            self.ask(true);
            return;
        }
        if action(p, r(247., 172., 93., 31.), "翻译")
            || ui.input(|i| i.modifiers.ctrl && i.key_pressed(Key::Enter))
        {
            self.lang = Target::guess(&self.source);
            self.ask(false)
        }
    }
    fn confirm_panel(&mut self, p: &Painter) {
        if self.title(p, 356., "双语字幕", false) {
            return;
        }
        fill(p, r(16., 47., 324., 34.), TINT, 8);
        wave(p, 35., 64., MINT);
        ellipsis(p, &self.device, 55., 64., 271., 12.5, MINT);
        wrap(p,r(18.,93.,321.,68.),&format!("开始后，电脑播放的所有声音会发送到阿里云百炼识别。定稿文字交给{}翻译，可能产生费用。不会打开麦克风。",self.cfg.provider.label()),13.5,FG);
        if btn(p, r(11., 171., 67., 30.), "设置") {
            self.settings(2);
            return;
        }
        if btn(p, r(167., 171., 62., 30.), "取消") {
            self.close();
            return;
        }
        let label = if self.cfg.speech.is_empty() {
            "配置密钥"
        } else {
            "开始字幕"
        };
        if action(p, r(235., 171., 105., 30.), label) {
            self.start(None)
        }
    }
    fn live(&mut self, p: &Painter) {
        drag(p, r(0., 0., 332., 38.));
        grip(p, 434.);
        let color = if self.err.is_empty() { MINT } else { WARN };
        wave(p, 25., 23., color);
        text(
            p,
            46.,
            22.,
            if !self.err.is_empty() {
                "已停止"
            } else if self.ready {
                "正在听取系统声音"
            } else {
                "正在连接…"
            },
            13.,
            "bold",
            color,
        );
        text(p, 181., 22., self.cfg.provider.label(), 12., "sans", MUTED);
        if button(
            p,
            r(342., 9., 78., 27.),
            if self.err.is_empty() {
                "停止"
            } else {
                "关闭"
            },
            "sans",
            13.,
            WARN,
            rgb(0x433535),
        ) {
            self.close();
            return;
        }
        let source = if !self.partial.is_empty() && self.body.is_empty() {
            &self.partial
        } else if self.source.is_empty() {
            "等待播放语音…"
        } else {
            &self.source
        };
        ellipsis(p, source, 16., 53., 401., 14., MUTED);
        let result = if !self.err.is_empty() {
            self.err.as_str()
        } else if self.body.is_empty() {
            if self.segment > 0 {
                "正在翻译…"
            } else {
                "语句结束后显示译文"
            }
        } else {
            &self.body
        };
        let g = p.layout(result.into(), font("sans", 17.), FG, 394.);
        if g.size().y <= 54. {
            p.galley(pos2(16., 69.), g, FG)
        } else {
            ui_scroll(p, r(16., 69., 401., 52.), result);
        }
    }
}
fn ui_scroll(p: &Painter, area: Rect, s: &str) {
    let g = p.layout(s.into(), font("sans", 15.), FG, area.width());
    let y = (g.size().y - area.height()).max(0.);
    p.with_clip_rect(area).galley(area.min - vec2(0., y), g, FG);
}
