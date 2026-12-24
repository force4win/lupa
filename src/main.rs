mod config;
mod paint;
mod state;
mod theme;
use paint::{PanelPaintArgs, BTN_CLOSE, BTN_CONTRAST, BTN_PRIMARY, BTN_THEME};
use state::{Command, Mode, RectPx};
use std::{
    cell::Cell,
    mem::size_of,
    ptr::{null, null_mut},
};
use theme::{ModeLabel, Theme};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, Magnification::*, WindowsAndMessaging::*},
    },
};
type Result<T> = std::result::Result<T, String>;
const RATIOS: &[(&str, Option<(i32, i32)>)] = &[
    ("Libre", None), ("16:9", Some((16, 9))), ("4:3", Some((4, 3))),
    ("1:1", Some((1, 1))), ("3:2", Some((3, 2))), ("9:16", Some((9, 16))),
];
fn checked(ok: i32, action: &str) -> Result<()> {
    if ok == 0 {
        Err(format!("{action}: {}", std::io::Error::last_os_error()))
    } else {
        Ok(())
    }
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
thread_local! {
    static SELECTION: Cell<RectPx> = Cell::default();
    static THEME: Cell<Theme> = Cell::new(Theme::Signal);
    static HOVER: Cell<i32> = Cell::new(0);
    static ENHANCED: Cell<bool> = Cell::new(true);
    static MODE: Cell<Mode> = Cell::new(Mode::Idle);
}

unsafe fn mode_label() -> ModeLabel {
    match MODE.get() {
        Mode::Idle => ModeLabel::Idle,
        Mode::Sampling => ModeLabel::Sampling,
        Mode::Magnifying => ModeLabel::Magnifying,
    }
}

/// Undocumented user32 helper used for the Glass theme's blur-behind panel.
#[repr(C)]
struct AccentPolicy {
    accent_state: i32,
    accent_flags: u32,
    gradient_color: u32,
    animation_id: i32,
}
#[repr(C)]
struct WcaData {
    attrib: u32,
    data: *mut core::ffi::c_void,
    size: usize,
}
type SetWindowCompositionAttributeFn =
    unsafe extern "system" fn(HWND, *mut WcaData) -> i32;

fn set_glass_blur(hwnd: HWND, enable: bool) {
    unsafe {
        let user = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(w!("user32.dll"));
        if user.is_null() {
            return;
        }
        let sym = windows_sys::Win32::System::LibraryLoader::GetProcAddress(
            user,
            b"SetWindowCompositionAttribute\0".as_ptr(),
        );
        let Some(sym) = sym else {
            return;
        };
        let set_attr: SetWindowCompositionAttributeFn = std::mem::transmute(sym);
        let mut accent = AccentPolicy {
            accent_state: if enable { 3 } else { 0 }, // ACCENT_ENABLE_BLURBEHIND
            accent_flags: 2,
            gradient_color: if enable { 0xCC1C1E2A } else { 0 },
            animation_id: 0,
        };
        let mut data = WcaData {
            attrib: 19, // WCA_ACCENT_POLICY
            data: &mut accent as *mut _ as *mut _,
            size: size_of::<AccentPolicy>(),
        };
        set_attr(hwnd, &mut data);
    }
}

unsafe fn repaint_panel(hwnd: HWND) {
    InvalidateRect(hwnd, null(), 1);
}

fn persist_state() {
    config::save(THEME.get(), ENHANCED.get());
}

unsafe fn update_overlay_region(hwnd: HWND) {
    paint::apply_overlay_region(hwnd, SELECTION.get(), GetDpiForWindow(hwnd) as i32);
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, w: usize, l: isize) -> isize {
    match msg {
        WM_CLOSE => {
            PostQuitMessage(0);
            return 0;
        }
        WM_ERASEBKGND => return 1,
        WM_ACTIVATE => {
            // Keep the control panel above other windows while the session runs.
            SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
        WM_NCHITTEST => {
            let x = (l as u16) as i16 as i32;
            let y = ((l >> 16) as u16) as i16 as i32;
            let mut pt = POINT { x, y };
            ScreenToClient(hwnd, &mut pt);
            let dpi = GetDpiForWindow(hwnd) as i32;
            let layout = paint::panel_layout(dpi);
            if layout.button_at(pt.x, pt.y).is_none()
                && pt.y < (48 * dpi + 48) / 96
                && pt.y >= 0
                && pt.x >= 0
                && pt.x < layout.width
            {
                return HTCAPTION as isize;
            }
            return HTCLIENT as isize;
        }
        WM_MOUSEMOVE => {
            let x = (l as u16) as i16 as i32;
            let y = ((l >> 16) as u16) as i16 as i32;
            let dpi = GetDpiForWindow(hwnd) as i32;
            let layout = paint::panel_layout(dpi);
            let id = layout.button_at(x, y).unwrap_or(0);
            if HOVER.get() != id {
                HOVER.set(id);
                repaint_panel(hwnd);
            }
            return 0;
        }
        WM_LBUTTONUP => {
            let x = (l as u16) as i16 as i32;
            let y = ((l >> 16) as u16) as i16 as i32;
            let dpi = GetDpiForWindow(hwnd) as i32;
            let layout = paint::panel_layout(dpi);
            if let Some(id) = layout.button_at(x, y) {
                match id {
                    BTN_PRIMARY => {
                        PostMessageW(hwnd, WM_APP_COMMAND, 1, 0);
                    }
                    BTN_CLOSE => {
                        PostQuitMessage(0);
                        return 0;
                    }
                    BTN_THEME => {
                        THEME.set(THEME.get().next());
                        set_glass_blur(hwnd, THEME.get() == Theme::Glass);
                        persist_state();
                        repaint_panel(hwnd);
                    }
                    BTN_CONTRAST => {
                        PostMessageW(hwnd, WM_APP_COMMAND, 100, 0);
                    }
                    _ => {}
                }
            }
            return 0;
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut rc = RECT::default();
            GetClientRect(hwnd, &mut rc);
            let w = rc.right - rc.left;
            let h = rc.bottom - rc.top;
            let mem = CreateCompatibleDC(hdc);
            let bmp = CreateCompatibleBitmap(hdc, w, h);
            let old = SelectObject(mem, bmp as _);
            let args = PanelPaintArgs {
                theme: THEME.get(),
                mode: mode_label(),
                enhanced: ENHANCED.get(),
                selection: SELECTION.get(),
                hovered: HOVER.get(),
                dpi: GetDpiForWindow(hwnd) as i32,
                _marker: std::marker::PhantomData,
            };
            paint::paint_panel(mem, rc, &args);
            BitBlt(hdc, 0, 0, w, h, mem, 0, 0, SRCCOPY);
            SelectObject(mem, old);
            DeleteObject(bmp as _);
            DeleteDC(mem);
            EndPaint(hwnd, &mut ps);
            return 0;
        }
        _ => {}
    }
    if msg == WM_CLOSE || (msg == WM_COMMAND && w == 1 && l != 0) {
        PostQuitMessage(0);
        return 0;
    }
    DefWindowProcW(hwnd, msg, w, l)
}

/// User-defined message carrying a high-level command from the panel buttons.
const WM_APP_COMMAND: u32 = WM_APP + 1;

unsafe extern "system" fn overlay_proc(hwnd: HWND, msg: u32, w: usize, l: isize) -> isize {
    match msg {
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            let mut rc = RECT::default();
            GetClientRect(hwnd, &mut rc);
            let w = rc.right - rc.left;
            let h = rc.bottom - rc.top;
            let mem = CreateCompatibleDC(dc);
            let bmp = CreateCompatibleBitmap(dc, w, h);
            let old = SelectObject(mem, bmp as _);
            let args = crate::paint::OverlayPaintArgs {
                theme: THEME.get(),
                dpi: GetDpiForWindow(hwnd) as i32,
            };
            crate::paint::paint_overlay(hwnd, mem, SELECTION.get(), &args);
            BitBlt(dc, 0, 0, w, h, mem, 0, 0, SRCCOPY);
            SelectObject(mem, old);
            DeleteObject(bmp as _);
            DeleteDC(mem);
            EndPaint(hwnd, &mut ps);
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, w, l)
}

struct Window(HWND);
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.0);
        }
    }
}
unsafe fn window(
    class: *const u16,
    title: &str,
    style: u32,
    ex: u32,
    parent: HWND,
) -> Result<Window> {
    let h = CreateWindowExW(
        ex,
        class,
        wide(title).as_ptr(),
        style,
        if parent.is_null() { 24 } else { 0 },
        if parent.is_null() { 24 } else { 0 },
        630,
        105,
        parent,
        null_mut(),
        GetModuleHandleW(null()),
        null(),
    );
    checked((!h.is_null()) as i32, title)?;
    Ok(Window(h))
}
struct Mag;
impl Drop for Mag {
    fn drop(&mut self) {
        unsafe {
            MagUninitialize();
        }
    }
}
unsafe fn monitor() -> Result<RECT> {
    let mut p = POINT::default();
    checked(GetCursorPos(&mut p), "Cursor")?;
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as _,
        ..Default::default()
    };
    checked(
        GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut info),
        "Monitor",
    )?;
    Ok(info.rcMonitor)
}
unsafe fn position(h: HWND, r: RECT) -> Result<()> {
    checked(
        SetWindowPos(
            h,
            HWND_TOPMOST,
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            SWP_NOACTIVATE,
        ),
        "Posicionar ventana",
    )
}
struct Drag {
    anchor: (i32, i32),
    moving: Option<RectPx>,
    fixed_x: Option<i32>,
    fixed_y: Option<i32>,
}
impl Drag {
    fn start(r: RectPx, p: (i32, i32)) -> Self {
        let (right, bottom) = (r.x + r.width, r.y + r.height);
        let opposite = |v: i32, lo: i32, hi: i32| {
            let margin = 5.min((hi - lo) / 3);
            if (v - lo).abs() <= margin {
                Some(hi)
            } else if (v - hi).abs() <= margin {
                Some(lo)
            } else {
                None
            }
        };
        let x = opposite(p.0, r.x, right);
        let y = opposite(p.1, r.y, bottom);
        if r.valid()
            && p.0 >= r.x - 5
            && p.0 <= right + 5
            && p.1 >= r.y - 5
            && p.1 <= bottom + 5
            && (x.is_some() || y.is_some())
        {
            Self {
                anchor: (x.unwrap_or(r.x), y.unwrap_or(r.y)),
                moving: None,
                fixed_x: x.is_none().then_some(right),
                fixed_y: y.is_none().then_some(bottom),
            }
        } else {
            Self {
                anchor: p,
                moving: (r.valid() && p.0 > r.x && p.0 < right && p.1 > r.y && p.1 < bottom)
                    .then_some(r),
                fixed_x: None,
                fixed_y: None,
            }
        }
    }
    fn rect(&self, p: (i32, i32), ratio: Option<(i32, i32)>, area: RECT) -> RectPx {
        if let Some(r) = self.moving {
            return RectPx {
                x: (r.x + (p.0 - self.anchor.0)).clamp(area.left, area.right - r.width),
                y: (r.y + (p.1 - self.anchor.1)).clamp(area.top, area.bottom - r.height),
                ..r
            };
        }
        let end = (self.fixed_x.unwrap_or(p.0), self.fixed_y.unwrap_or(p.1));
        let Some((w, h)) = ratio else { return RectPx::between(self.anchor, end) };
        let (x, y) = self.anchor;
        let (dx, dy) = (end.0 - x, end.1 - y);
        let room_x = if dx < 0 { x - area.left } else { area.right - x };
        let room_y = if dy < 0 { y - area.top } else { area.bottom - y };
        let horizontal = dx.abs() / w;
        let vertical = dy.abs() / h;
        let scale = if self.fixed_x.is_some() {
            vertical
        } else if self.fixed_y.is_some() {
            horizontal
        } else {
            horizontal.max(vertical)
        };
        let scale = scale.min(room_x / w).min(room_y / h);
        let width = scale * w;
        let height = scale * h;
        RectPx::between(self.anchor, (
            x + if dx < 0 { -width } else { width },
            y + if dy < 0 { -height } else { height },
        ))
    }
}
// Keep middle gray stable while increasing the separation between tones.
#[cfg(test)]
mod selection_tests {
    use super::*;

    #[test]
    fn move_preserves_size_and_grab_offset_until_monitor_edge() {
        let area = RECT { left: -200, top: 0, right: 0, bottom: 120 };
        for (w, h) in [(64, 36), (8, 8)] {
            let r = RectPx { x: -150, y: 20, width: w, height: h };
            let grab = (r.x + w / 2, r.y + h / 2);
            let drag = Drag::start(r, grab);
            for (p, x, y) in [
                (grab, r.x, r.y),
                ((grab.0 + 10, grab.1 + 15), r.x + 10, r.y + 15),
                ((0, 120), -w, 120 - h),
                ((-200, 0), -200, 0),
            ] {
                assert_eq!(drag.rect(p, Some((16, 9)), area), RectPx { x, y, ..r });
            }
        }
    }

    #[test]
    fn resize_and_reverse_drag_respect_ratio_and_monitor() {
        let area = RECT { left: -200, top: 0, right: 0, bottom: 120 };
        let drag = Drag::start(RectPx::default(), (-20, 100));
        let free = drag.rect((-200, 0), None, area);
        assert_eq!((free.width, free.height), (180, 100));
        for &(_, ratio) in &RATIOS[1..] {
            let (w, h) = ratio.unwrap();
            let r = drag.rect((-200, 0), ratio, area);
            assert!(r.valid() && r.x >= area.left && r.y >= area.top);
            assert_eq!((r.x + r.width, r.y + r.height), drag.anchor);
            assert_eq!(r.width * h, r.height * w);
            let edge = Drag::start(r, (-20, r.y + r.height / 2));
            let resized = edge.rect((r.x + r.width / 2, 50), ratio, area);
            assert_eq!((resized.x, resized.y), (r.x, r.y));
            assert!(resized.valid() && resized.width < r.width);
            assert_eq!(resized.width * h, resized.height * w);
        }
    }
}

fn contrast_effect(enhanced: bool) -> MAGCOLOREFFECT {
    let gain = if enhanced { 1.08 } else { 1.0 };
    let offset = (1.0 - gain) * 0.5;
    MAGCOLOREFFECT {
        transform: [
            gain, 0., 0., 0., 0., 0., gain, 0., 0., 0., 0., 0., gain, 0., 0., 0., 0., 0., 1., 0.,
            offset, offset, offset, 0., 1.,
        ],
    }
}
unsafe fn set_contrast(view: HWND, enhanced: bool) -> Result<()> {
    checked(
        MagSetColorEffect(view, &mut contrast_effect(enhanced)),
        "Ajustar contraste",
    )
}
unsafe fn start_output(
    output: HWND,
    panel: HWND,
    area: RECT,
    r: RectPx,
    enhanced: bool,
) -> Result<Window> {
    position(output, area)?;
    checked(
        SetWindowDisplayAffinity(output, WDA_EXCLUDEFROMCAPTURE),
        "Excluir la lupa de la captura",
    )?;
    let view = window(
        WC_MAGNIFIER,
        "Lupa",
        WS_CHILD | WS_VISIBLE | MS_SHOWMAGNIFIEDCURSOR as u32,
        0,
        output,
    )?;
    checked(
        MagSetWindowFilterList(
            view.0,
            MW_FILTERMODE_EXCLUDE,
            2,
            [output, panel].as_mut_ptr(),
        ),
        "Filtrar la ventana",
    )?;
    let (w, h) = (area.right - area.left, area.bottom - area.top);
    let scale = (w as f32 / r.width as f32).min(h as f32 / r.height as f32);
    let (vw, vh) = (
        (scale * r.width as f32).round() as i32,
        (scale * r.height as f32).round() as i32,
    );
    checked(
        MoveWindow(view.0, (w - vw) / 2, (h - vh) / 2, vw, vh, 1),
        "Ajustar imagen",
    )?;
    checked(
        MagSetWindowTransform(
            view.0,
            &mut MAGTRANSFORM {
                v: [scale, 0., 0., 0., scale, 0., 0., 0., 1.],
            },
        ),
        "Escalar",
    )?;
    set_contrast(view.0, enhanced)?;
    checked(MagSetWindowSource(view.0, source(r)), "Seleccionar origen")?;
    checked(
        (SetTimer(output, 1, 16, None) != 0) as i32,
        "Iniciar refresco",
    )?;
    ShowWindow(output, SW_SHOW);
    Ok(view)
}
fn source(r: RectPx) -> RECT {
    RECT {
        left: r.x,
        top: r.y,
        right: r.x + r.width,
        bottom: r.y + r.height,
    }
}
unsafe fn run() -> Result<()> {
    checked(
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2),
        "Configurar DPI",
    )?;
    checked(MagInitialize(), "Iniciar lupa nativa")?;
    let _mag = Mag;
    let hinstance = GetModuleHandleW(null());
    // Resource ID 1 is the icon derived from assets/icon5.png (see build.rs).
    let app_icon = LoadIconW(hinstance, 1 as _);
    for (class, proc) in [
        (w!("LupaHost"), procedure as WindowProc),
        (w!("LupaSelector"), overlay_proc as WindowProc),
        (w!("LupaEntrada"), DefWindowProcW as WindowProc),
    ] {
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: hinstance,
            lpszClassName: class,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hIcon: app_icon,
            hbrBackground: null_mut(),
            ..Default::default()
        };
        checked(RegisterClassW(&wc) as i32, "Registrar ventana")?;
    }
    let launcher = window(
        w!("LupaHost"),
        "Control de Lupa",
        WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN,
        WS_EX_APPWINDOW,
        null_mut(),
    )?;
    let dpi = GetDpiForWindow(launcher.0) as i32;
    let layout = paint::panel_layout(dpi);
    let ratios = window(w!("COMBOBOX"), "", WS_CHILD | WS_VISIBLE | WS_TABSTOP | CBS_DROPDOWNLIST as u32, 0, launcher.0)?;
    for (label, _) in RATIOS {
        checked((SendMessageW(ratios.0, CB_ADDSTRING, 0, wide(label).as_ptr() as isize) >= 0) as i32, "Añadir proporción")?;
    }
    SendMessageW(ratios.0, CB_SETCURSEL, 0, 0);
    let px = |dip: i32| (dip * dpi + 48) / 96;
    checked(MoveWindow(ratios.0, layout.contrast.left, layout.theme.top - px(38),
        layout.contrast.right - layout.contrast.left, px(180), 1), "Mostrar proporciones")?;
    // Park the panel in the lower-left of the work area so it never covers the cursor work.
    let mut work = RECT::default();
    SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut work as *mut _ as *mut _, 0);
    let panel_x = work.left + (16 * dpi + 48) / 96;
    let panel_y = work.bottom - layout.height - (16 * dpi + 48) / 96;
    checked(
        SetWindowPos(
            launcher.0,
            HWND_TOPMOST,
            panel_x,
            panel_y,
            layout.width,
            layout.height,
            SWP_NOACTIVATE,
        ),
        "Dimensionar panel",
    )?;
    set_glass_blur(launcher.0, THEME.get() == Theme::Glass);
    if !app_icon.is_null() {
        SendMessageW(launcher.0, WM_SETICON, ICON_BIG as usize, app_icon as isize);
        SendMessageW(launcher.0, WM_SETICON, ICON_SMALL as usize, app_icon as isize);
    }

    // The visual overlay has a cutout. Its nearly transparent owner receives
    // clicks inside that cutout and shares the overlay's monitor coordinates.
    let input = window(w!("LupaEntrada"), "", WS_POPUP,
        WS_EX_LAYERED | WS_EX_TOOLWINDOW, null_mut())?;
    checked(SetLayeredWindowAttributes(input.0, 0, 1, LWA_ALPHA), "Preparar arrastre")?;
    let overlay = window(
        w!("LupaSelector"),
        "Seleccionar",
        WS_POPUP,
        WS_EX_LAYERED | WS_EX_TOOLWINDOW,
        input.0,
    )?;
    let output = window(
        w!("LupaHost"),
        "Lupa",
        WS_POPUP,
        WS_EX_LAYERED | WS_EX_TOOLWINDOW,
        null_mut(),
    )?;
    for hwnd in [overlay.0, output.0] {
        if !app_icon.is_null() {
            SendMessageW(hwnd, WM_SETICON, ICON_BIG as usize, app_icon as isize);
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL as usize, app_icon as isize);
        }
    }
    checked(
        SetLayeredWindowAttributes(overlay.0, 0, 145, LWA_ALPHA),
        "Transparencia",
    )?;
    checked(
        SetLayeredWindowAttributes(output.0, 0, 255, LWA_ALPHA),
        "Opacidad",
    )?;
    ShowWindow(launcher.0, SW_SHOW);
    SetWindowPos(
        launcher.0,
        HWND_TOPMOST,
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
    );
    let appearance = config::load();
    THEME.set(appearance.theme);
    let mut enhanced = appearance.enhanced;
    ENHANCED.set(enhanced);
    let mut mode = Mode::Idle;
    MODE.set(Mode::Idle);
    let mut area = RECT::default();
    let mut drag = None::<Drag>;
    let mut ratio = None;
    let mut view = None::<Window>;
    let mut m = MSG::default();
    loop {
        let status = GetMessageW(&mut m, null_mut(), 0, 0);
        if status == 0 {
            break;
        }
        checked((status > 0) as i32, "Leer mensajes")?;
        let mut command = None;
        if m.message == WM_KEYDOWN && m.lParam & (1 << 30) == 0 {
            let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
            let plain = GetKeyState(VK_SHIFT as i32) >= 0 && GetKeyState(VK_MENU as i32) >= 0;
            if plain {
                if !ctrl && m.wParam == 0x43 {
                    if let Some(v) = &view {
                        match set_contrast(v.0, !enhanced) {
                            Ok(()) => {
                                enhanced = !enhanced;
                                ENHANCED.set(enhanced);
                                persist_state();
                                repaint_panel(launcher.0);
                            }
                            Err(error) => eprintln!("{error}"),
                        }
                    }
                }
                if !ctrl && (m.wParam == 0x54) {
                    THEME.set(THEME.get().next());
                    set_glass_blur(launcher.0, THEME.get() == Theme::Glass);
                    persist_state();
                    repaint_panel(launcher.0);
                    if mode == Mode::Sampling {
                        update_overlay_region(overlay.0);
                        InvalidateRect(overlay.0, null(), 1);
                    }
                }
                command = match (ctrl, m.wParam) {
                    (true, 0x51) => Some(Command::Select),
                    (true, 0x57) => Some(Command::Zoom),
                    (false, 27) => Some(Command::Cancel),
                    (false, 114) if mode == Mode::Magnifying => Some(Command::Cancel),
                    _ => None,
                };
            }
        }
        if m.message == WM_APP_COMMAND {
            if m.wParam == 100 {
                // contrast toggle from panel
                if let Some(v) = &view {
                    match set_contrast(v.0, !enhanced) {
                        Ok(()) => {
                            enhanced = !enhanced;
                            ENHANCED.set(enhanced);
                            persist_state();
                            repaint_panel(launcher.0);
                        }
                        Err(error) => eprintln!("{error}"),
                    }
                } else {
                    enhanced = !enhanced;
                    ENHANCED.set(enhanced);
                    persist_state();
                    repaint_panel(launcher.0);
                }
            } else {
                // Button-driven select: map primary action by mode
                let cmd = match mode {
                    Mode::Idle => Some(Command::Select),
                    Mode::Sampling if SELECTION.get().valid() => Some(Command::Zoom),
                    Mode::Sampling => Some(Command::Select),
                    Mode::Magnifying => Some(Command::Select),
                };
                command = cmd;
            }
        }
        if m.message == WM_TIMER && m.hwnd == output.0 {
            if let Some(v) = &view {
                if MagSetWindowSource(v.0, source(SELECTION.get())) == 0 {
                    eprintln!("Captura interrumpida");
                    command = Some(Command::Cancel)
                }
            }
        }
        if mode == Mode::Sampling
            && (m.hwnd == overlay.0 || m.hwnd == input.0)
            && matches!(m.message, WM_LBUTTONDOWN | WM_MOUSEMOVE | WM_LBUTTONUP)
        {
            let p = (
                (area.left + (m.lParam as i16 as i32)).clamp(area.left, area.right),
                (area.top + ((m.lParam >> 16) as i16 as i32)).clamp(area.top, area.bottom),
            );
            if m.message == WM_LBUTTONDOWN {
                SetCapture(m.hwnd);
                drag = Some(Drag::start(SELECTION.get(), p))
            }
            if let Some(d) = &drag {
                SELECTION.set(d.rect(p, ratio, area));
                InvalidateRect(overlay.0, null(), 0);
                update_overlay_region(overlay.0);
                repaint_panel(launcher.0);
            }
            if m.message == WM_LBUTTONUP {
                ReleaseCapture();
                drag = None
            }
        }
        if let Some(c) = command {
            let mut next = mode.next(c, SELECTION.get().valid());
            if next != mode {
                // Detach before hiding the owner so Windows keeps the control panel visible.
                SetWindowLongPtrW(launcher.0, GWLP_HWNDPARENT, 0);
                if mode == Mode::Magnifying {
                    KillTimer(output.0, 1);
                    ShowWindow(output.0, SW_HIDE);
                    view.take();
                }
                if mode == Mode::Sampling {
                    ReleaseCapture();
                    drag = None;
                    ShowWindow(overlay.0, SW_HIDE);
                    ShowWindow(input.0, SW_HIDE);
                }
                if next == Mode::Sampling {
                    if mode == Mode::Idle {
                        area = monitor()?;
                        let index = SendMessageW(ratios.0, CB_GETCURSEL, 0, 0) as usize;
                        ratio = RATIOS.get(index).and_then(|entry| entry.1);
                        SELECTION.set(RectPx {
                            x: area.left,
                            y: area.top,
                            ..Default::default()
                        });
                    }
                    SetWindowLongPtrW(launcher.0, GWLP_HWNDPARENT, overlay.0 as isize);
                    position(input.0, area)?;
                    ShowWindow(input.0, SW_SHOWNOACTIVATE);
                    position(overlay.0, area)?;
                    ShowWindow(overlay.0, SW_SHOW);
                    SetForegroundWindow(overlay.0);
                    update_overlay_region(overlay.0);
                    InvalidateRect(overlay.0, null(), 1);
                }
                if next == Mode::Magnifying {
                    match start_output(output.0, launcher.0, area, SELECTION.get(), enhanced) {
                        Ok(v) => {
                            SetWindowLongPtrW(launcher.0, GWLP_HWNDPARENT, output.0 as isize);
                            view = Some(v);
                            SetForegroundWindow(output.0);
                            SetFocus(output.0);
                        }
                        Err(e) => {
                            MessageBoxW(null_mut(), wide(&e).as_ptr(), w!("Lupa"), MB_ICONERROR);
                            next = Mode::Idle;
                        }
                    }
                }
                if next == Mode::Idle {
                    ShowWindow(launcher.0, SW_SHOW);
                    SetWindowPos(
                        launcher.0,
                        HWND_TOPMOST,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
                    );
                }
                mode = next;
                EnableWindow(ratios.0, (mode == Mode::Idle) as i32);
                MODE.set(mode);
                repaint_panel(launcher.0);
            }
        }
        TranslateMessage(&m);
        DispatchMessageW(&m);
    }
    Ok(())
}
type WindowProc = unsafe extern "system" fn(HWND, u32, usize, isize) -> isize;
fn main() {
    if let Err(e) = unsafe { run() } {
        eprintln!("{e}");
        unsafe {
            MessageBoxW(null_mut(), wide(&e).as_ptr(), w!("Lupa"), MB_ICONERROR);
        }
        std::process::exit(1)
    }
}
