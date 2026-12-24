mod state;
use state::{Command, Mode, RectPx};
use std::{
    cell::Cell,
    mem::size_of,
    ptr::{null, null_mut},
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, Magnification::*, WindowsAndMessaging::*},
    },
};
const CLOSE_BUTTON_ID: usize = 101;
const RATIOS: &[(&str, Option<(i32, i32)>)] = &[
    ("Libre", None),
    ("16:9", Some((16, 9))),
    ("4:3", Some((4, 3))),
    ("1:1", Some((1, 1))),
    ("3:2", Some((3, 2))),
    ("9:16", Some((9, 16))),
];
type Result<T> = std::result::Result<T, String>;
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
thread_local! {static SELECTION:Cell<RectPx>=Cell::default();}
unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, w: usize, l: isize) -> isize {
    if msg == WM_CLOSE || (msg == WM_COMMAND && w == CLOSE_BUTTON_ID && l != 0) {
        PostQuitMessage(0);
        return 0;
    }
    DefWindowProcW(hwnd, msg, w, l)
}
unsafe extern "system" fn overlay_proc(hwnd: HWND, msg: u32, w: usize, l: isize) -> isize {
    if msg != WM_PAINT {
        return procedure(hwnd, msg, w, l);
    }
    let mut paint = PAINTSTRUCT::default();
    let dc = BeginPaint(hwnd, &mut paint);
    FillRect(dc, &paint.rcPaint, GetStockObject(BLACK_BRUSH) as _);
    let r = SELECTION.get();
    let mut origin = POINT { x: r.x, y: r.y };
    ScreenToClient(hwnd, &mut origin);
    let frame = RECT {
        left: origin.x,
        top: origin.y,
        right: origin.x + r.width,
        bottom: origin.y + r.height,
    };
    FrameRect(dc, &frame, GetStockObject(WHITE_BRUSH) as _);
    let label = wide(&format!(
        "{} x {} px   Ctrl+W: ampliar   Esc: cancelar",
        r.width, r.height
    ));
    SetTextColor(dc, 0xffffff);
    SetBkColor(dc, 0);
    TextOutW(
        dc,
        origin.x.max(0),
        (origin.y - 22).max(0),
        label.as_ptr(),
        label.len() as i32 - 1,
    );
    EndPaint(hwnd, &paint);
    0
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
        if parent.is_null() { CW_USEDEFAULT } else { 0 },
        0,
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
    fixed_x: Option<i32>,
    fixed_y: Option<i32>,
}
impl Drag {
    fn start(r: RectPx, p: (i32, i32)) -> Self {
        let (right, bottom) = (r.x + r.width, r.y + r.height);
        let opposite = |v: i32, lo: i32, hi: i32| {
            if (v - lo).abs() <= 5 {
                Some(hi)
            } else if (v - hi).abs() <= 5 {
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
                fixed_x: x.is_none().then_some(right),
                fixed_y: y.is_none().then_some(bottom),
            }
        } else {
            Self {
                anchor: p,
                fixed_x: None,
                fixed_y: None,
            }
        }
    }
    fn rect(&self, p: (i32, i32), ratio: Option<(i32, i32)>, area: RECT) -> RectPx {
        if let Some((w, h)) = ratio {
            let (x, y) = self.anchor;
            let dx = self.fixed_x.unwrap_or(p.0) - x;
            let dy = self.fixed_y.unwrap_or(p.1) - y;
            let room_x = if dx < 0 {
                x - area.left
            } else {
                area.right - x
            };
            let room_y = if dy < 0 {
                y - area.top
            } else {
                area.bottom - y
            };
            let horizontal = dx.abs() / w;
            let vertical = dy.abs() / h;
            let scale = if self.fixed_x.is_some() {
                vertical
            } else if self.fixed_y.is_some() {
                horizontal
            } else {
                horizontal.max(vertical)
            }
            .min(room_x / w)
            .min(room_y / h);
            let width = scale * w;
            let height = scale * h;
            return RectPx::between(
                self.anchor,
                (
                    x + if dx < 0 { -width } else { width },
                    y + if dy < 0 { -height } else { height },
                ),
            );
        }
        RectPx::between(
            self.anchor,
            (self.fixed_x.unwrap_or(p.0), self.fixed_y.unwrap_or(p.1)),
        )
    }
}
#[cfg(test)]
mod selection_tests {
    use super::*;

    #[test]
    fn fixed_ratio_survives_reverse_drag_and_edge_resize_at_monitor_boundary() {
        let area = RECT {
            left: -200,
            top: 0,
            right: 0,
            bottom: 120,
        };
        let ratio = Some((16, 9));
        let drag = Drag::start(RectPx::default(), (-20, 100));
        let r = drag.rect((-200, 0), ratio, area);
        assert_eq!((r.x, r.y, r.width, r.height), (-196, 1, 176, 99));
        let edge = Drag::start(r, (-20, 50));
        let resized = edge.rect((-112, 50), ratio, area);
        assert_eq!(
            (resized.x, resized.y, resized.width, resized.height),
            (-196, 1, 80, 45)
        );
    }
}

// Keep middle gray stable while increasing the separation between tones.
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
    for (class, proc) in [
        (w!("LupaHost"), procedure as WindowProc),
        (w!("LupaSelector"), overlay_proc as WindowProc),
    ] {
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: GetModuleHandleW(null()),
            lpszClassName: class,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: GetStockObject(BLACK_BRUSH) as _,
            ..Default::default()
        };
        checked(RegisterClassW(&wc) as i32, "Registrar ventana")?;
    }
    let launcher = window(
        w!("LupaHost"),
        "Control de Lupa",
        WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU,
        0,
        null_mut(),
    )?;
    let help = window(
        w!("STATIC"),
        "Ctrl+Q  Seleccionar\r\nCtrl+W  Ampliar",
        WS_CHILD | WS_VISIBLE,
        0,
        launcher.0,
    )?;
    let close = window(
        w!("BUTTON"),
        "Cerrar Lupa",
        WS_CHILD | WS_VISIBLE | WS_TABSTOP,
        0,
        launcher.0,
    )?;
    let ratio_label = window(
        w!("STATIC"),
        "Proporción",
        WS_CHILD | WS_VISIBLE,
        0,
        launcher.0,
    )?;
    let ratios = window(
        w!("COMBOBOX"),
        "",
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | CBS_DROPDOWNLIST as u32,
        0,
        launcher.0,
    )?;
    for (label, _) in RATIOS {
        checked(
            (SendMessageW(ratios.0, CB_ADDSTRING, 0, wide(label).as_ptr() as isize) >= 0) as i32,
            "Añadir proporción",
        )?;
    }
    SendMessageW(ratios.0, CB_SETCURSEL, 0, 0);
    SetWindowLongPtrW(close.0, GWLP_ID, CLOSE_BUTTON_ID as isize);
    let dpi = GetDpiForWindow(launcher.0) as i32;
    let px = |dip: i32| (dip * dpi + 48) / 96;
    checked(
        SetWindowPos(
            launcher.0,
            HWND_TOPMOST,
            0,
            0,
            px(320),
            px(140),
            SWP_NOMOVE | SWP_NOACTIVATE,
        ),
        "Dimensionar panel",
    )?;
    checked(
        MoveWindow(help.0, px(8), px(6), px(160), px(45), 1),
        "Mostrar instrucciones",
    )?;
    checked(
        MoveWindow(ratio_label.0, px(8), px(58), px(95), px(25), 1),
        "Mostrar etiqueta de proporción",
    )?;
    checked(
        MoveWindow(ratios.0, px(106), px(54), px(125), px(190), 1),
        "Mostrar proporciones",
    )?;
    checked(
        MoveWindow(close.0, px(176), px(7), px(122), px(38), 1),
        "Mostrar botón de cierre",
    )?;
    let overlay = window(
        w!("LupaSelector"),
        "Seleccionar",
        WS_POPUP,
        WS_EX_LAYERED | WS_EX_TOOLWINDOW,
        null_mut(),
    )?;
    let output = window(
        w!("LupaHost"),
        "Lupa",
        WS_POPUP,
        WS_EX_LAYERED | WS_EX_TOOLWINDOW,
        null_mut(),
    )?;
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
    let mut enhanced = true;
    let mut ratio = None;
    let mut mode = Mode::Idle;
    let mut area = RECT::default();
    let mut drag = None::<Drag>;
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
                            Ok(()) => enhanced = !enhanced,
                            Err(error) => eprintln!("{error}"),
                        }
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
        if m.message == WM_TIMER && m.hwnd == output.0 {
            if let Some(v) = &view {
                if MagSetWindowSource(v.0, source(SELECTION.get())) == 0 {
                    eprintln!("Captura interrumpida");
                    command = Some(Command::Cancel)
                }
            }
        }
        if mode == Mode::Sampling
            && m.hwnd == overlay.0
            && matches!(m.message, WM_LBUTTONDOWN | WM_MOUSEMOVE | WM_LBUTTONUP)
        {
            let p = (
                (area.left + (m.lParam as i16 as i32)).clamp(area.left, area.right),
                (area.top + ((m.lParam >> 16) as i16 as i32)).clamp(area.top, area.bottom),
            );
            if m.message == WM_LBUTTONDOWN {
                SetCapture(overlay.0);
                drag = Some(Drag::start(SELECTION.get(), p))
            }
            if let Some(d) = &drag {
                SELECTION.set(d.rect(p, ratio, area));
                InvalidateRect(overlay.0, null(), 0);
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
                }
                if next == Mode::Sampling {
                    if mode == Mode::Idle {
                        ratio = RATIOS
                            .get(SendMessageW(ratios.0, CB_GETCURSEL, 0, 0) as usize)
                            .and_then(|entry| entry.1);
                        area = monitor()?;
                        SELECTION.set(RectPx {
                            x: area.left,
                            y: area.top,
                            ..Default::default()
                        });
                    }
                    SetWindowLongPtrW(launcher.0, GWLP_HWNDPARENT, overlay.0 as isize);
                    position(overlay.0, area)?;
                    ShowWindow(overlay.0, SW_SHOW);
                    SetForegroundWindow(overlay.0);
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
                EnableWindow(ratios.0, (next == Mode::Idle) as i32);
                mode = next;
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
