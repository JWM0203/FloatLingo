use egui::*;
use std::path::PathBuf;

pub const DARK: Color32 = rgb(0x23262a);
pub const FG: Color32 = rgb(0xf0f5f5);
pub const MUTED: Color32 = rgb(0xaab8c2);
pub const MINT: Color32 = rgb(0x8feed0);
pub const BORDER: Color32 = rgb(0x464b50);
pub const fn rgb(n: u32) -> Color32 {
    Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}
pub fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
pub fn fill(p: &Painter, rect: Rect, c: Color32, rad: u8) {
    p.rect_filled(rect, rad, c);
}
pub fn edge(p: &Painter, rect: Rect, c: Color32, rad: u8) {
    p.rect_stroke(rect, rad, Stroke::new(1., c), StrokeKind::Inside);
}
pub fn line(p: &Painter, a: [f32; 2], b: [f32; 2], w: f32, c: Color32) {
    p.line_segment([a.into(), b.into()], Stroke::new(w, c));
}
// Map immutable Windows fonts once per process. Only glyph tables actually used
// need to be faulted in. Views stay live for the static font data lifetime.
fn system_font(path: &std::path::Path) -> Option<FontData> {
    use std::{
        os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
        ptr::null,
    };
    use windows_sys::Win32::{Foundation::CloseHandle, System::Memory::*};
    let f = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(path)
        .ok()?;
    let len = usize::try_from(f.metadata().ok()?.len()).ok()?;
    if len == 0 || len > 128 * 1024 * 1024 {
        return None;
    }
    unsafe {
        let object = CreateFileMappingW(f.as_raw_handle(), null(), PAGE_READONLY, 0, 0, null());
        if object.is_null() {
            return None;
        }
        let view = MapViewOfFile(object, FILE_MAP_READ, 0, 0, len);
        CloseHandle(object);
        if view.Value.is_null() {
            return None;
        }
        Some(FontData::from_static(std::slice::from_raw_parts(
            view.Value.cast(),
            len,
        )))
    }
}
pub fn setup(ctx: &Context) {
    static FONTS: std::sync::OnceLock<FontDefinitions> = std::sync::OnceLock::new();
    let fonts = FONTS.get_or_init(|| {
        let dir = PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:/Windows".into()))
            .join("Fonts");
        let mut fonts = FontDefinitions::default();
        for (id, file, index) in [
            ("sans", "segoeui.ttf", 0),
            ("bold", "seguisb.ttf", 0),
            ("zh", "msyh.ttc", 1),
            ("icons", "segmdl2.ttf", 0),
            ("symbols", "seguisym.ttf", 0),
        ] {
            let path = dir.join(file);
            if let Some(mut face) =
                system_font(&path).or_else(|| std::fs::read(&path).ok().map(FontData::from_owned))
            {
                face.index = index;
                fonts.font_data.insert(id.into(), face.into());
            }
        }
        if !fonts.font_data.contains_key("zh") {
            if let Some(face) = ["Deng.ttf", "simsun.ttc", "msjh.ttc", "YuGothM.ttc"]
                .iter()
                .find_map(|s| system_font(&dir.join(s)))
            {
                fonts.font_data.insert("zh".into(), face.into());
            }
        }
        for id in ["sans", "bold", "icons"] {
            let mut faces: Vec<String> = [id, "zh", "sans", "symbols"]
                .into_iter()
                .filter(|x| fonts.font_data.contains_key(*x))
                .map(str::to_owned)
                .collect();
            faces.extend(fonts.families[&FontFamily::Proportional].clone());
            fonts.families.insert(FontFamily::Name(id.into()), faces);
        }
        if let Some(main) = fonts
            .families
            .get(&FontFamily::Name("sans".into()))
            .cloned()
        {
            fonts.families.insert(FontFamily::Monospace, main.clone());
            fonts.families.insert(FontFamily::Proportional, main);
        }
        fonts
    });
    ctx.set_fonts(fonts.clone());
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    ctx.set_visuals(Visuals::dark());
    ctx.style_mut(|s| {
        s.visuals.selection.bg_fill = rgb(0x37665b);
        s.visuals.extreme_bg_color = rgb(0x171a1e);
        s.visuals.widgets.hovered.bg_stroke = Stroke::new(1., MINT);
    });
}
pub fn font(family: &str, size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(family.to_owned().into()))
}
pub fn text(p: &Painter, x: f32, y: f32, s: &str, size: f32, face: &str, c: Color32) {
    p.text(pos2(x, y), Align2::LEFT_CENTER, s, font(face, size), c);
}
pub fn center(p: &Painter, rect: Rect, s: &str, size: f32, face: &str, c: Color32) {
    p.text(rect.center(), Align2::CENTER_CENTER, s, font(face, size), c);
}
pub fn button(
    p: &Painter,
    rect: Rect,
    s: &str,
    face: &str,
    size: f32,
    c: Color32,
    bg: Color32,
) -> bool {
    let ctx = p.ctx();
    let hover = ctx.pointer_interact_pos().is_some_and(|v| rect.contains(v));
    if hover {
        ctx.set_cursor_icon(CursorIcon::PointingHand);
        fill(
            p,
            rect,
            if bg == MINT {
                rgb(0xb9fbe4)
            } else if bg == Color32::TRANSPARENT {
                Color32::from_white_alpha(23)
            } else {
                rgb(0x3c474e)
            },
            7,
        );
    } else {
        fill(p, rect, bg, 7);
    }
    center(p, rect, s, size, face, c);
    hover
        && ctx.input(|i| {
            i.pointer.primary_clicked()
                && i.pointer.press_origin().is_none_or(|pt| rect.contains(pt))
        })
}

pub fn touch(p: &Painter, rect: Rect) -> bool {
    let c = p.ctx();
    let hover = c.pointer_interact_pos().is_some_and(|v| rect.contains(v));
    if hover {
        c.set_cursor_icon(CursorIcon::PointingHand);
    }
    hover
        && c.input(|i| {
            i.pointer.primary_clicked() && i.pointer.press_origin().is_none_or(|v| rect.contains(v))
        })
}
pub fn shell(p: &Painter, size: Vec2, rad: u8) {
    let b = Rect::from_min_size(Pos2::ZERO, size);
    fill(p, b, DARK, rad);
    edge(p, b, BORDER, rad);
}
pub fn mark(p: &Painter, x: f32, y: f32, s: f32, c: Color32) {
    text(p, x - 0.53 * s, y - 0.14 * s, "文", s * 0.78, "bold", c);
    text(p, x + 0.02 * s, y + 0.19 * s, "A", s * 0.82, "bold", c);
}
pub fn wave(p: &Painter, x: f32, y: f32, c: Color32) {
    for (i, h) in [6., 14., 19., 10., 6.].iter().enumerate() {
        fill(p, r(x - 9. + i as f32 * 4., y - h / 2., 2., *h), c, 1);
    }
}
pub fn corners(p: &Painter, x: f32, y: f32, c: Color32) {
    for a in [-1., 1.] {
        for b in [-1., 1.] {
            let t = [x + 9. * a, y + 8. * b];
            line(p, t, [x + 4. * a, t[1]], 1.6, c);
            line(p, t, [t[0], y + 3. * b], 1.6, c);
        }
    }
    center(p, r(x - 7., y - 7., 14., 14.), "T", 13., "bold", c);
}
pub fn grip(p: &Painter, w: f32) {
    fill(p, r(w / 2. - 12., 6., 24., 2.5), rgb(0x64686c), 2);
}
