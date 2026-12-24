use crate::state::RectPx;
use crate::theme::{ModeLabel, Palette, Style, Theme};
use std::mem::size_of;
use std::ptr::null_mut;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::WindowsAndMessaging::*,
};

pub const BTN_PRIMARY: i32 = 1;
pub const BTN_CLOSE: i32 = 2;
pub const BTN_THEME: i32 = 3;
pub const BTN_CONTRAST: i32 = 4;

#[derive(Clone, Copy, Default)]
pub struct PanelLayout {
    pub width: i32,
    pub height: i32,
    pub primary: RECT,
    pub close: RECT,
    pub theme: RECT,
    pub contrast: RECT,
}

impl PanelLayout {
    pub fn button_at(&self, x: i32, y: i32) -> Option<i32> {
        let hit = |r: RECT| x >= r.left && x < r.right && y >= r.top && y < r.bottom;
        if hit(self.primary) {
            Some(BTN_PRIMARY)
        } else if hit(self.close) {
            Some(BTN_CLOSE)
        } else if hit(self.theme) {
            Some(BTN_THEME)
        } else if hit(self.contrast) {
            Some(BTN_CONTRAST)
        } else {
            None
        }
    }
}

pub fn panel_layout(dpi: i32) -> PanelLayout {
    let px = |dip: i32| (dip * dpi + 48) / 96;
    let w = px(380);
    let h = px(324);
    let pad = px(16);
    let gap = px(8);
    let btn_h = px(40);
    let actions_y = h - pad - btn_h;
    let primary_w = px(214);
    PanelLayout {
        width: w,
        height: h,
        primary: RECT {
            left: pad,
            top: actions_y,
            right: pad + primary_w,
            bottom: actions_y + btn_h,
        },
        close: RECT {
            left: pad + primary_w + gap,
            top: actions_y,
            right: w - pad,
            bottom: actions_y + btn_h,
        },
        theme: RECT {
            left: pad,
            top: h - pad - btn_h - px(36),
            right: pad + px(168),
            bottom: h - pad - btn_h - px(4),
        },
        contrast: RECT {
            left: pad + px(176),
            top: h - pad - btn_h - px(36),
            right: w - pad,
            bottom: h - pad - btn_h - px(4),
        },
    }
}

struct FontSet {
    title: HFONT,
    body: HFONT,
    label: HFONT,
    value: HFONT,
    chip: HFONT,
    mono_value: HFONT,
}

impl Drop for FontSet {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.title as _);
            DeleteObject(self.body as _);
            DeleteObject(self.label as _);
            DeleteObject(self.value as _);
            DeleteObject(self.chip as _);
            DeleteObject(self.mono_value as _);
        }
    }
}

fn make_font(dpi: i32, dip: i32, weight: i32, mono: bool) -> HFONT {
    let dip = dip.max(8);
    let height = -((dip * dpi + 48) / 96);
    let face: *const u16 = if mono {
        windows_sys::core::w!("Consolas")
    } else {
        windows_sys::core::w!("Segoe UI")
    };
    unsafe {
        CreateFontW(
            height,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            CLEARTYPE_QUALITY as u32,
            (DEFAULT_PITCH | FF_DONTCARE) as u32,
            face,
        )
    }
}

fn fonts(dpi: i32) -> FontSet {
    FontSet {
        title: make_font(dpi, 13, 600, false),
        body: make_font(dpi, 12, 400, false),
        label: make_font(dpi, 10, 600, false),
        value: make_font(dpi, 13, 600, false),
        chip: make_font(dpi, 11, 500, false),
        mono_value: make_font(dpi, 12, 600, true),
    }
}

unsafe fn select_font(dc: HDC, font: HFONT) -> HFONT {
    SelectObject(dc, font as _) as _
}

fn solid(color: u32) -> HBRUSH {
    unsafe { CreateSolidBrush(color) }
}

fn pen(color: u32, width: i32) -> HPEN {
    unsafe { CreatePen(PS_SOLID, width, color) }
}

unsafe fn fill_rect_dc(dc: HDC, r: RECT, color: u32) {
    let brush = solid(color);
    FillRect(dc, &r, brush);
    DeleteObject(brush as _);
}

unsafe fn frame_rect_dc(dc: HDC, r: RECT, color: u32, width: i32) {
    let old_pen = SelectObject(dc, pen(color, width) as _);
    let old_brush = SelectObject(dc, GetStockObject(NULL_BRUSH));
    Rectangle(dc, r.left, r.top, r.right, r.bottom);
    SelectObject(dc, old_brush);
    let p = SelectObject(dc, old_pen);
    DeleteObject(p);
}

unsafe fn round_rect_dc(dc: HDC, r: RECT, radius: i32, fill: Option<u32>, stroke: Option<u32>, stroke_w: i32) {
    let brush = match fill {
        Some(c) => solid(c),
        None => GetStockObject(NULL_BRUSH) as _,
    };
    let p = match stroke {
        Some(c) => pen(c, stroke_w),
        None => GetStockObject(NULL_PEN) as _,
    };
    let old_b = SelectObject(dc, brush);
    let old_p = SelectObject(dc, p);
    RoundRect(dc, r.left, r.top, r.right, r.bottom, radius * 2, radius * 2);
    SelectObject(dc, old_b);
    SelectObject(dc, old_p);
    if fill.is_some() {
        DeleteObject(brush as _);
    }
    if stroke.is_some() {
        DeleteObject(p);
    }
}

unsafe fn text_out(dc: HDC, x: i32, y: i32, s: &str, color: u32) {
    let wide: Vec<u16> = s.encode_utf16().chain(Some(0)).collect();
    SetTextColor(dc, color);
    SetBkMode(dc, TRANSPARENT as i32);
    TextOutW(dc, x, y, wide.as_ptr(), s.encode_utf16().count() as i32);
}

unsafe fn text_center(dc: HDC, r: RECT, s: &str, color: u32) {
    let wide: Vec<u16> = s.encode_utf16().chain(Some(0)).collect();
    let mut sz = SIZE::default();
    GetTextExtentPoint32W(dc, wide.as_ptr(), s.encode_utf16().count() as i32, &mut sz);
    let x = r.left + ((r.right - r.left) - sz.cx) / 2;
    let y = r.top + ((r.bottom - r.top) - sz.cy) / 2;
    SetTextColor(dc, color);
    SetBkMode(dc, TRANSPARENT as i32);
    TextOutW(dc, x, y, wide.as_ptr(), s.encode_utf16().count() as i32);
}

unsafe fn draw_chip(dc: HDC, r: RECT, text: &str, pal: &Palette, f: HFONT, active: bool) {
    let bg = if active { pal.accent_bg } else { pal.chip_bg };
    let edge = if active { pal.accent } else { pal.chip_edge };
    round_rect_dc(dc, r, pal.radius.min(8), Some(bg), Some(edge), 1);
    select_font(dc, f);
    let color = if active { pal.accent } else { pal.text };
    text_center(dc, r, text, color);
}

unsafe fn draw_button(
    dc: HDC,
    r: RECT,
    label: &str,
    pal: &Palette,
    f: HFONT,
    kind: ButtonKind,
    hovered: bool,
) {
    let (bg, fg, edge) = match kind {
        ButtonKind::Primary => (
            if hovered {
                lighten(pal.primary_bg, 18)
            } else {
                pal.primary_bg
            },
            pal.primary_text,
            pal.primary_bg,
        ),
        ButtonKind::Ghost => (
            if hovered {
                pal.danger_bg
            } else {
                0x00000000 | pal.panel_bg
            },
            pal.danger,
            pal.danger,
        ),
        ButtonKind::Soft => (
            if hovered {
                pal.chip_edge
            } else {
                pal.chip_bg
            },
            pal.text,
            pal.chip_edge,
        ),
    };
    let fill = match kind {
        ButtonKind::Ghost if !hovered => Some(pal.panel_bg),
        _ => Some(bg),
    };
    round_rect_dc(dc, r, pal.radius.min(10), fill, Some(edge), 1);
    if kind == ButtonKind::Primary && hovered {
        // subtle inner highlight
        let inner = RECT {
            left: r.left + 1,
            top: r.top + 1,
            right: r.right - 1,
            bottom: r.top + 3,
        };
        fill_rect_dc(dc, inner, lighten(pal.primary_bg, 40));
    }
    select_font(dc, f);
    text_center(dc, r, label, fg);
}

#[derive(Clone, Copy, PartialEq)]
enum ButtonKind {
    Primary,
    Ghost,
    Soft,
}

fn lighten(color: u32, amount: u32) -> u32 {
    let r = ((color & 0xff) + amount).min(255);
    let g = (((color >> 8) & 0xff) + amount).min(255);
    let b = (((color >> 16) & 0xff) + amount).min(255);
    r | (g << 8) | (b << 16)
}

fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let r = ((a & 0xff) as f32 * (1.0 - t) + (b & 0xff) as f32 * t) as u32;
    let g = (((a >> 8) & 0xff) as f32 * (1.0 - t) + ((b >> 8) & 0xff) as f32 * t) as u32;
    let bl = (((a >> 16) & 0xff) as f32 * (1.0 - t) + ((b >> 16) & 0xff) as f32 * t) as u32;
    r | (g << 8) | (bl << 16)
}

pub struct PanelPaintArgs<'a> {
    pub theme: Theme,
    pub mode: ModeLabel,
    pub enhanced: bool,
    pub selection: RectPx,
    pub hovered: i32,
    pub dpi: i32,
    pub _marker: std::marker::PhantomData<&'a ()>,
}

pub unsafe fn paint_panel(dc: HDC, rc: RECT, args: &PanelPaintArgs) -> PanelLayout {
    let pal = args.theme.palette();
    let fonts = fonts(args.dpi);
    let layout = panel_layout(args.dpi);
    let _ = rc;

    // background
    let bg = RECT {
        left: 0,
        top: 0,
        right: layout.width,
        bottom: layout.height,
    };

    match pal.style {
        Style::Glass => {
            // translucent-looking panel: dark base + inner top highlight
            fill_rect_dc(dc, bg, pal.panel_bg);
            let top = RECT {
                left: 0,
                top: 0,
                right: layout.width,
                bottom: 2,
            };
            fill_rect_dc(dc, top, mix(pal.panel_bg, pal.panel_top, 0.55));
            let sheen = RECT {
                left: 0,
                top: 2,
                right: layout.width,
                bottom: (layout.height / 3).max(3),
            };
            fill_rect_dc(dc, sheen, mix(pal.panel_bg, 0x303040, 0.35));
        }
        Style::Signal => {
            fill_rect_dc(dc, bg, pal.panel_bg);
            let glow = RECT {
                left: 0,
                top: 0,
                right: layout.width,
                bottom: 2,
            };
            fill_rect_dc(dc, glow, pal.panel_top);
        }
        Style::Precision => {
            fill_rect_dc(dc, bg, pal.panel_bg);
            let bar = RECT {
                left: 0,
                top: 0,
                right: layout.width,
                bottom: 3,
            };
            fill_rect_dc(dc, bar, pal.panel_top);
            // faint grid
            let grid_pen = pen(pal.panel_edge, 1);
            let old = SelectObject(dc, grid_pen as _);
            let mut x = 0;
            while x < layout.width {
                MoveToEx(dc, x, 0, null_mut());
                LineTo(dc, x, layout.height);
                x += 32;
            }
            let mut y = 0;
            while y < layout.height {
                MoveToEx(dc, 0, y, null_mut());
                LineTo(dc, layout.width, y);
                y += 32;
            }
            let p = SelectObject(dc, old);
            DeleteObject(p);
        }
    }

    // outer edge
    let edge_color = match pal.style {
        Style::Glass => mix(pal.panel_edge, 0xffffff, 0.2),
        _ => pal.panel_edge,
    };
    frame_rect_dc(dc, bg, edge_color, 1);

    let pad = (16 * args.dpi + 48) / 96;
    let mut y = pad + 4;

    // ── header: brand + mode ──
    select_font(dc, fonts.title);
    let brand = if pal.style == Style::Precision {
        "LUPA"
    } else {
        "Lupa"
    };
    text_out(dc, pad, y, brand, pal.text);
    select_font(dc, fonts.label);
    let sub = match pal.style {
        Style::Precision => "CONTROL DE MUESTREO",
        Style::Signal => "MUESTREO",
        Style::Glass => "Muestreo de pantalla",
    };
    let sub_color = match pal.style {
        Style::Signal => pal.accent,
        _ => pal.muted,
    };
    text_out(dc, pad, y + (18 * args.dpi + 48) / 96, sub, sub_color);

    // mode pill
    let mode_text = args.mode.text();
    let mode_short = args.mode.short();
    let pill_w = match pal.style {
        Style::Precision => (110 * args.dpi + 48) / 96,
        _ => (130 * args.dpi + 48) / 96,
    };
    let pill_h = (28 * args.dpi + 48) / 96;
    let pill = RECT {
        left: layout.width - pad - pill_w,
        top: pad,
        right: layout.width - pad,
        bottom: pad + pill_h,
    };
    let pill_bg = match pal.style {
        Style::Signal | Style::Precision => pal.accent_bg,
        Style::Glass => pal.accent_bg,
    };
    let pill_edge = match pal.style {
        Style::Glass => mix(pal.accent, 0xffffff, 0.15),
        _ => mix(pal.accent, pal.panel_bg, 0.55),
    };
    round_rect_dc(dc, pill, pill_h / 2, Some(pill_bg), Some(pill_edge), 1);
    // led
    let led_r = (6 * args.dpi + 48) / 96;
    let led = RECT {
        left: pill.left + (10 * args.dpi + 48) / 96,
        top: pill.top + (pill_h - led_r) / 2,
        right: pill.left + (10 * args.dpi + 48) / 96 + led_r,
        bottom: pill.top + (pill_h + led_r) / 2,
    };
    let led_brush = solid(pal.accent);
    let led_pen = pen(pal.accent, 1);
    SelectObject(dc, led_brush as _);
    SelectObject(dc, led_pen as _);
    Ellipse(dc, led.left, led.top, led.right, led.bottom);
    DeleteObject(led_brush as _);
    DeleteObject(led_pen as _);

    select_font(dc, fonts.label);
    let mode_label = match pal.style {
        Style::Precision => mode_short,
        _ => mode_text,
    };
    let mode_rect = RECT {
        left: led.right + (6 * args.dpi + 48) / 96,
        top: pill.top,
        right: pill.right - (8 * args.dpi + 48) / 96,
        bottom: pill.bottom,
    };
    text_center(dc, mode_rect, mode_label, pal.accent);

    y += (52 * args.dpi + 48) / 96;

    // ── hint ──
    select_font(dc, fonts.body);
    let hint = match args.mode {
        ModeLabel::Idle => "Pulsa Seleccionar o Ctrl+Q para delimitar un área.",
        ModeLabel::Sampling => "Arrastra dentro para mover; desde el borde para ajustar.",
        ModeLabel::Magnifying => "Ctrl+Q reajusta · Esc o F3 salen del zoom · C cambia contraste.",
    };
    text_out(dc, pad, y, hint, pal.muted);
    y += (30 * args.dpi + 48) / 96;

    // ── shortcut chips (2x2) ──
    let chip_gap = (8 * args.dpi + 48) / 96;
    let chip_h = (34 * args.dpi + 48) / 96;
    let chip_w = (layout.width - pad * 2 - chip_gap) / 2;
    let chips = [
        ("Ctrl+Q", "Seleccionar"),
        ("Ctrl+W", "Ampliar"),
        ("Esc", "Cancelar"),
        ("C", "Contraste"),
    ];
    for (i, (key, label)) in chips.iter().enumerate() {
        let col = (i % 2) as i32;
        let row = (i / 2) as i32;
        let x0 = pad + col * (chip_w + chip_gap);
        let y0 = y + row * (chip_h + chip_gap);
        let r = RECT {
            left: x0,
            top: y0,
            right: x0 + chip_w,
            bottom: y0 + chip_h,
        };
        let active = *key == "C" && args.enhanced;
        round_rect_dc(
            dc,
            r,
            pal.radius.min(8),
            Some(if active { pal.accent_bg } else { pal.chip_bg }),
            Some(if active {
                mix(pal.accent, pal.chip_edge, 0.35)
            } else {
                pal.chip_edge
            }),
            1,
        );
        // key
        select_font(dc, fonts.chip);
        let key_rect = RECT {
            left: r.left + (10 * args.dpi + 48) / 96,
            top: r.top,
            right: r.left + (72 * args.dpi + 48) / 96,
            bottom: r.bottom,
        };
        let key_color = if active { pal.accent } else { pal.text };
        text_center(dc, key_rect, key, key_color);
        select_font(dc, fonts.chip);
        let lab_rect = RECT {
            left: key_rect.right,
            top: r.top,
            right: r.right - (6 * args.dpi + 48) / 96,
            bottom: r.bottom,
        };
        text_center(dc, lab_rect, label, pal.muted);
    }

    // ── theme / contrast row (already in layout.theme / contrast) ──
    let theme_r = layout.theme;
    select_font(dc, fonts.body);
    text_out(dc, pad, theme_r.top - (30 * args.dpi + 48) / 96, "Proporción", pal.text);
    let contrast_r = layout.contrast;
    let theme_hover = args.hovered == BTN_THEME;
    let contrast_hover = args.hovered == BTN_CONTRAST;
    let theme_label = format!("Tema  ·  {}", args.theme.short());
    draw_chip(
        dc,
        theme_r,
        &theme_label,
        &pal,
        fonts.chip,
        theme_hover,
    );
    let contrast_label = if args.enhanced {
        "Contraste  ON"
    } else {
        "Contraste  OFF"
    };
    draw_chip(
        dc,
        contrast_r,
        contrast_label,
        &pal,
        fonts.chip,
        contrast_hover || args.enhanced,
    );

    // ── action buttons ──
    let (primary_label, primary_kind) = match args.mode {
        ModeLabel::Idle => ("Seleccionar área", ButtonKind::Primary),
        ModeLabel::Sampling if args.selection.valid() => ("Ampliar selección", ButtonKind::Primary),
        ModeLabel::Sampling => ("Ampliar selección", ButtonKind::Soft),
        ModeLabel::Magnifying => ("Reajustar área", ButtonKind::Primary),
    };
    draw_button(
        dc,
        layout.primary,
        primary_label,
        &pal,
        fonts.value,
        primary_kind,
        args.hovered == BTN_PRIMARY,
    );
    draw_button(
        dc,
        layout.close,
        "Cerrar",
        &pal,
        fonts.value,
        ButtonKind::Ghost,
        args.hovered == BTN_CLOSE,
    );

    layout
}

pub struct OverlayPaintArgs {
    pub theme: Theme,
    pub dpi: i32,
}

pub unsafe fn paint_overlay(
    hwnd: HWND,
    dc: HDC,
    selection: RectPx,
    args: &OverlayPaintArgs,
) {
    let pal = args.theme.palette();
    let mut paint_size = RECT::default();
    GetClientRect(hwnd, &mut paint_size);

    // dim backdrop
    fill_rect_dc(dc, paint_size, pal.overlay_dim);

    let origin = POINT {
        x: selection.x,
        y: selection.y,
    };
    let mut origin = origin;
    ScreenToClient(hwnd, &mut origin);
    let frame = RECT {
        left: origin.x,
        top: origin.y,
        right: origin.x + selection.width.max(0),
        bottom: origin.y + selection.height.max(0),
    };

    // punch a clear hole so the selected area reads clearly
    if selection.width >= 2 && selection.height >= 2 {
        let border = match pal.style {
            Style::Glass => (2 * args.dpi + 48) / 96,
            _ => (1 * args.dpi + 48) / 96,
        };
        let hole = RECT {
            left: frame.left + border,
            top: frame.top + border,
            right: frame.right - border,
            bottom: frame.bottom - border,
        };
        if hole.right > hole.left && hole.bottom > hole.top {
            // Draw slightly lighter fill inside first (helps layered alpha read as "open")
            // then rely on region cut in apply_overlay_region.
            let open = RECT {
                left: hole.left,
                top: hole.top,
                right: hole.right,
                bottom: hole.bottom,
            };
            fill_rect_dc(dc, open, mix(pal.overlay_dim, 0x000000, 0.35));
        }
    }

    if selection.width < 8 || selection.height < 8 {
        return;
    }

    let scale = args.dpi as f32 / 96.0;
    match pal.style {
        Style::Signal => paint_signal_selection(dc, frame, &pal, scale, selection, args),
        Style::Glass => paint_glass_selection(dc, frame, &pal, scale, selection, args),
        Style::Precision => paint_precision_selection(dc, frame, &pal, scale, selection, args),
    }
}

unsafe fn paint_signal_selection(
    dc: HDC,
    frame: RECT,
    pal: &Palette,
    scale: f32,
    selection: RectPx,
    args: &OverlayPaintArgs,
) {
    let tick = (18.0 * scale) as i32;
    let border = 2 * ((args.dpi + 48) / 96).max(1);
    frame_rect_dc(dc, frame, pal.selection_border, border);

    // corner ticks (stronger)
    let corners = [
        (frame.left, frame.top, frame.left + tick, frame.top + border),
        (frame.left, frame.top, frame.left + border, frame.top + tick),
        (frame.right - tick, frame.top, frame.right, frame.top + border),
        (frame.right - border, frame.top, frame.right, frame.top + tick),
        (frame.left, frame.bottom - border, frame.left + tick, frame.bottom),
        (frame.left, frame.bottom - tick, frame.left + border, frame.bottom),
        (frame.right - tick, frame.bottom - border, frame.right, frame.bottom),
        (frame.right - border, frame.bottom - tick, frame.right, frame.bottom),
    ];
    for (l, t, r, b) in corners {
        let c = RECT {
            left: l,
            top: t,
            right: r,
            bottom: b,
        };
        fill_rect_dc(dc, c, pal.selection_border);
    }

    // handles
    draw_handles(dc, frame, pal.accent, (8.0 * scale) as i32, HandleShape::Square);

    // badge above
    let fonts = fonts(args.dpi);
    let badge_h = (28.0 * scale) as i32;
    let label = format!(
        "{}  ×  {}  px     Ctrl+W  ampliar    Esc  cancelar",
        selection.width, selection.height
    );
    select_font(dc, fonts.mono_value);
    let mut sz = SIZE::default();
    let wide: Vec<u16> = label.encode_utf16().chain(Some(0)).collect();
    GetTextExtentPoint32W(
        dc,
        wide.as_ptr(),
        label.encode_utf16().count() as i32,
        &mut sz,
    );
    let pad_x = (12.0 * scale) as i32;
    let badge_w = sz.cx + pad_x * 2;
    let bx = frame.left + ((frame.right - frame.left) - badge_w) / 2;
    let by = (frame.top - badge_h - (10.0 * scale) as i32).max(4);
    let badge = RECT {
        left: bx,
        top: by,
        right: bx + badge_w,
        bottom: by + badge_h,
    };
    fill_rect_dc(dc, badge, pal.badge_bg);
    frame_rect_dc(dc, badge, pal.badge_edge, 1);
    SetTextColor(dc, pal.badge_value);
    SetBkMode(dc, TRANSPARENT as i32);
    TextOutW(
        dc,
        badge.left + pad_x,
        badge.top + (badge_h - sz.cy) / 2,
        wide.as_ptr(),
        label.encode_utf16().count() as i32,
    );
}

unsafe fn paint_glass_selection(
    dc: HDC,
    frame: RECT,
    pal: &Palette,
    scale: f32,
    selection: RectPx,
    args: &OverlayPaintArgs,
) {
    let radius = ((pal.selection_radius as f32) * scale) as i32;
    // outer glow layers
    for i in 0..3 {
        let grow = ((6 - i * 2) as f32 * scale) as i32;
        let glow_color = mix(pal.accent, pal.overlay_dim, 0.15 + 0.18 * i as f32);
        let r = RECT {
            left: frame.left - grow,
            top: frame.top - grow,
            right: frame.right + grow,
            bottom: frame.bottom + grow,
        };
        round_rect_dc(dc, r, radius + grow, None, Some(glow_color), (2.0 * scale) as i32);
    }
    // main border
    round_rect_dc(
        dc,
        frame,
        radius,
        None,
        Some(pal.selection_border),
        (2.0 * scale) as i32,
    );
    draw_handles(dc, frame, pal.accent, (7.0 * scale) as i32, HandleShape::Round);

    // glass pill above
    let fonts = fonts(args.dpi);
    let badge_h = (32.0 * scale) as i32;
    let label = format!("{}  ×  {}  px", selection.width, selection.height);
    let keys = "Ctrl+W ampliar   Esc cancelar";
    select_font(dc, fonts.value);
    let mut sz = SIZE::default();
    let wide: Vec<u16> = label.encode_utf16().chain(Some(0)).collect();
    GetTextExtentPoint32W(
        dc,
        wide.as_ptr(),
        label.encode_utf16().count() as i32,
        &mut sz,
    );
    select_font(dc, fonts.chip);
    let mut sz2 = SIZE::default();
    let wide2: Vec<u16> = keys.encode_utf16().chain(Some(0)).collect();
    GetTextExtentPoint32W(
        dc,
        wide2.as_ptr(),
        keys.encode_utf16().count() as i32,
        &mut sz2,
    );
    let pad_x = (14.0 * scale) as i32;
    let badge_w = sz.cx + sz2.cx + pad_x * 3 + (10.0 * scale) as i32;
    let bx = frame.left + ((frame.right - frame.left) - badge_w) / 2;
    let by = (frame.top - badge_h - (12.0 * scale) as i32).max(4);
    let badge = RECT {
        left: bx,
        top: by,
        right: bx + badge_w,
        bottom: by + badge_h,
    };
    round_rect_dc(
        dc,
        badge,
        (badge_h / 2) as i32,
        Some(pal.badge_bg),
        Some(pal.badge_edge),
        1,
    );
    SetTextColor(dc, pal.badge_value);
    SetBkMode(dc, TRANSPARENT as i32);
    select_font(dc, fonts.value);
    let tx = badge.left + pad_x;
    let ty = badge.top + (badge_h - sz.cy) / 2;
    TextOutW(dc, tx, ty, wide.as_ptr(), label.encode_utf16().count() as i32);
    let div_x = tx + sz.cx + (10.0 * scale) as i32;
    let div = RECT {
        left: div_x,
        top: badge.top + (badge_h / 4),
        right: div_x + 1,
        bottom: badge.bottom - (badge_h / 4),
    };
    fill_rect_dc(dc, div, pal.badge_edge);
    select_font(dc, fonts.chip);
    SetTextColor(dc, pal.muted);
    TextOutW(
        dc,
        div_x + (12.0 * scale) as i32,
        badge.top + (badge_h - sz2.cy) / 2,
        wide2.as_ptr(),
        keys.encode_utf16().count() as i32,
    );
}

unsafe fn paint_precision_selection(
    dc: HDC,
    frame: RECT,
    pal: &Palette,
    scale: f32,
    selection: RectPx,
    args: &OverlayPaintArgs,
) {
    let border = ((1.0 * scale) as i32).max(1);
    frame_rect_dc(dc, frame, pal.selection_border, border);

    // rulers
    let step = (20.0 * scale) as i32;
    let tick_len = (6.0 * scale) as i32;
    let mut x = frame.left;
    while x < frame.right {
        let t = RECT {
            left: x,
            top: frame.top - tick_len,
            right: x + 1,
            bottom: frame.top,
        };
        fill_rect_dc(dc, t, mix(pal.selection_border, pal.overlay_dim, 0.35));
        x += step;
    }
    let mut y = frame.top;
    while y < frame.bottom {
        let t = RECT {
            left: frame.left - tick_len,
            top: y,
            right: frame.left,
            bottom: y + 1,
        };
        fill_rect_dc(dc, t, mix(pal.selection_border, pal.overlay_dim, 0.35));
        y += step;
    }

    // L corners (clean arms)
    let arm = (20.0 * scale) as i32;
    let thick = (3.0 * scale) as i32;
    let h_arm = RECT {
        left: frame.left,
        top: frame.top,
        right: frame.left + arm,
        bottom: frame.top + thick,
    };
    let v_arm = RECT {
        left: frame.left,
        top: frame.top,
        right: frame.left + thick,
        bottom: frame.top + arm,
    };
    fill_rect_dc(dc, h_arm, pal.selection_border);
    fill_rect_dc(dc, v_arm, pal.selection_border);
    let h_arm = RECT {
        left: frame.right - arm,
        top: frame.top,
        right: frame.right,
        bottom: frame.top + thick,
    };
    let v_arm = RECT {
        left: frame.right - thick,
        top: frame.top,
        right: frame.right,
        bottom: frame.top + arm,
    };
    fill_rect_dc(dc, h_arm, pal.selection_border);
    fill_rect_dc(dc, v_arm, pal.selection_border);
    let h_arm = RECT {
        left: frame.left,
        top: frame.bottom - thick,
        right: frame.left + arm,
        bottom: frame.bottom,
    };
    let v_arm = RECT {
        left: frame.left,
        top: frame.bottom - arm,
        right: frame.left + thick,
        bottom: frame.bottom,
    };
    fill_rect_dc(dc, h_arm, pal.selection_border);
    fill_rect_dc(dc, v_arm, pal.selection_border);
    let h_arm = RECT {
        left: frame.right - arm,
        top: frame.bottom - thick,
        right: frame.right,
        bottom: frame.bottom,
    };
    let v_arm = RECT {
        left: frame.right - thick,
        top: frame.bottom - arm,
        right: frame.right,
        bottom: frame.bottom,
    };
    fill_rect_dc(dc, h_arm, pal.selection_border);
    fill_rect_dc(dc, v_arm, pal.selection_border);

    // midpoint ticks
    let mid_w = (10.0 * scale) as i32;
    let mx = (frame.left + frame.right) / 2;
    let my = (frame.top + frame.bottom) / 2;
    fill_rect_dc(
        dc,
        RECT {
            left: mx - 1,
            top: frame.top - 1,
            right: mx + 1,
            bottom: frame.top + mid_w,
        },
        pal.selection_border,
    );
    fill_rect_dc(
        dc,
        RECT {
            left: mx - 1,
            top: frame.bottom - mid_w,
            right: mx + 1,
            bottom: frame.bottom + 1,
        },
        pal.selection_border,
    );
    fill_rect_dc(
        dc,
        RECT {
            left: frame.left - 1,
            top: my - 1,
            right: frame.left + mid_w,
            bottom: my + 1,
        },
        pal.selection_border,
    );
    fill_rect_dc(
        dc,
        RECT {
            left: frame.right - mid_w,
            top: my - 1,
            right: frame.right + 1,
            bottom: my + 1,
        },
        pal.selection_border,
    );

    draw_handles(dc, frame, pal.accent, (6.0 * scale) as i32, HandleShape::Square);

    // caliper badge below
    let fonts = fonts(args.dpi);
    let badge_h = (40.0 * scale) as i32;
    let cell_w = (96.0 * scale) as i32;
    let keys = "Ctrl+W ampliar   Esc cancelar";
    select_font(dc, fonts.chip);
    let mut szk = SIZE::default();
    let widek: Vec<u16> = keys.encode_utf16().chain(Some(0)).collect();
    GetTextExtentPoint32W(
        dc,
        widek.as_ptr(),
        keys.encode_utf16().count() as i32,
        &mut szk,
    );
    let badge_w = cell_w * 2 + szk.cx + (36.0 * scale) as i32;
    let bx = frame.left + ((frame.right - frame.left) - badge_w) / 2;
    let by = (frame.bottom + (12.0 * scale) as i32).min(
        (GetSystemMetrics(SM_CYSCREEN) as i32 - badge_h - 8).max(8),
    );
    let badge = RECT {
        left: bx,
        top: by,
        right: bx + badge_w,
        bottom: by + badge_h,
    };
    fill_rect_dc(dc, badge, pal.badge_bg);
    frame_rect_dc(dc, badge, pal.badge_edge, 1);

    let cell1 = RECT {
        left: badge.left,
        top: badge.top,
        right: badge.left + cell_w,
        bottom: badge.bottom,
    };
    let cell2 = RECT {
        left: cell1.right,
        top: badge.top,
        right: cell1.right + cell_w,
        bottom: badge.bottom,
    };
    fill_rect_dc(
        dc,
        RECT {
            left: cell1.right,
            top: badge.top + (8.0 * scale) as i32,
            right: cell1.right + 1,
            bottom: badge.bottom - (8.0 * scale) as i32,
        },
        pal.panel_edge,
    );

    select_font(dc, fonts.label);
    SetTextColor(dc, pal.dim);
    SetBkMode(dc, TRANSPARENT as i32);
    text_out(
        dc,
        cell1.left + (12.0 * scale) as i32,
        badge.top + (6.0 * scale) as i32,
        "ANCHO",
        pal.dim,
    );
    text_out(
        dc,
        cell2.left + (12.0 * scale) as i32,
        badge.top + (6.0 * scale) as i32,
        "ALTO",
        pal.dim,
    );
    select_font(dc, fonts.mono_value);
    let w_txt = format!("{} px", selection.width);
    let h_txt = format!("{} px", selection.height);
    text_out(
        dc,
        cell1.left + (12.0 * scale) as i32,
        badge.top + (18.0 * scale) as i32,
        &w_txt,
        pal.badge_value,
    );
    text_out(
        dc,
        cell2.left + (12.0 * scale) as i32,
        badge.top + (18.0 * scale) as i32,
        &h_txt,
        pal.badge_value,
    );
    select_font(dc, fonts.chip);
    text_out(
        dc,
        cell2.right + (14.0 * scale) as i32,
        badge.top + (badge_h - szk.cy) / 2,
        keys,
        pal.muted,
    );
}

#[derive(Clone, Copy)]
enum HandleShape {
    Square,
    Round,
}

unsafe fn draw_handles(dc: HDC, frame: RECT, color: u32, size: i32, shape: HandleShape) {
    let half = size / 2;
    let points = [
        (frame.left, frame.top),
        (frame.right, frame.top),
        (frame.left, frame.bottom),
        (frame.right, frame.bottom),
        ((frame.left + frame.right) / 2, frame.top),
        ((frame.left + frame.right) / 2, frame.bottom),
        (frame.left, (frame.top + frame.bottom) / 2),
        (frame.right, (frame.top + frame.bottom) / 2),
    ];
    for (x, y) in points {
        let r = RECT {
            left: x - half,
            top: y - half,
            right: x - half + size,
            bottom: y - half + size,
        };
        match shape {
            HandleShape::Square => {
                fill_rect_dc(dc, r, color);
                frame_rect_dc(dc, r, 0x0a0e14, 1);
            }
            HandleShape::Round => {
                let brush = solid(color);
                let p = pen(color, 1);
                SelectObject(dc, brush as _);
                SelectObject(dc, p as _);
                Ellipse(dc, r.left, r.top, r.right, r.bottom);
                DeleteObject(brush as _);
                DeleteObject(p as _);
            }
        }
    }
}

/// Cut the selection interior out of the overlay so content reads clearly.
pub unsafe fn apply_overlay_region(hwnd: HWND, selection: RectPx, dpi: i32) {
    let pal = Theme::Signal.palette(); // border width only; style-independent-ish
    let _ = pal;
    let mut client = RECT::default();
    GetClientRect(hwnd, &mut client);
    let w = client.right - client.left;
    let h = client.bottom - client.top;
    let full = CreateRectRgn(0, 0, w, h);
    let mut origin = POINT {
        x: selection.x,
        y: selection.y,
    };
    ScreenToClient(hwnd, &mut origin);
    if selection.width >= 8 && selection.height >= 8 {
        let border = ((3 * dpi + 48) / 96).max(2);
        let hole = CreateRectRgn(
            origin.x + border,
            origin.y + border,
            origin.x + selection.width - border,
            origin.y + selection.height - border,
        );
        CombineRgn(full, full, hole, RGN_DIFF);
        DeleteObject(hole as _);
    }
    SetWindowRgn(hwnd, full, 1);
}

// Ensure unused import for size_of is referenced if needed
const _: usize = size_of::<RECT>();
