use super::*;
use std::cell::Cell;
use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, LinearGradient, Paint, PathBuilder, Pixmap, Point,
    SpreadMode, Stroke, Transform,
};
use windows_sys::Win32::{
    Graphics::Gdi::*,
    System::Registry::*,
    UI::{HiDpi::*, Input::KeyboardAndMouse::*},
};
const WIDTH: i32 = 540;
const HEIGHT: i32 = 600;
const BG: u32 = 0xf6f6f9;
const INK: u32 = 0x191a20;
const SUB: u32 = 0x636671;
const BLUE: u32 = 0x0066d8;
const LINE: u32 = 0xe2e3e9;
const WHITE: u32 = 0xffffff;
thread_local! {
 static DRAG:Cell<Option<u32>>=const{Cell::new(None)};
 static DOWN:Cell<i32>=const{Cell::new(0)};
 static FOCUS:Cell<i32>=const{Cell::new(0)};
}
fn dark() -> bool {
    let mut val = 1u32;
    let mut len = 4;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize").as_ptr(),
            wide("AppsUseLightTheme").as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut val as *mut u32).cast(),
            &mut len,
        );
    }
    val == 0
}
struct Canvas {
    p: Pixmap,
    s: f32,
    dark: bool,
    labels: Vec<(i32, i32, i32, i32, u32, i32, String)>,
}
impl Canvas {
    fn rgb(&self, c: u32) -> u32 {
        if !self.dark {
            return c;
        }
        match c {
            BG => 0x1c1c1e,
            WHITE => 0x2c2c2e,
            INK => 0xfafafa,
            SUB => 0xbabac3,
            LINE => 0x424246,
            BLUE => 0x63b5ff,
            0xe8f2ff => 0x193d63,
            0xd8d9df => 0x54545a,
            _ => c,
        }
    }
    fn color(&self, c: u32, a: u8) -> Color {
        let c = self.rgb(c);
        Color::from_rgba8((c >> 16) as _, (c >> 8) as _, c as _, a)
    }
    fn draw(
        &mut self,
        path: PathBuilder,
        c: u32,
        r: f32,
        grad: Option<(u32, u32, f32, f32, u8, u8)>,
    ) {
        let Some(path) = path.finish() else { return };
        let mut paint = Paint::default();
        paint.set_color(self.color(c, 255));
        if let Some((a, b, y, z, alpha, beta)) = grad {
            paint.shader = LinearGradient::new(
                Point::from_xy(0., y),
                Point::from_xy(0., z),
                vec![
                    GradientStop::new(0., self.color(a, alpha)),
                    GradientStop::new(1., self.color(b, beta)),
                ],
                SpreadMode::Pad,
                Transform::identity(),
            )
            .unwrap();
        }
        let tr = Transform::from_scale(self.s, self.s);
        if r > 0. {
            self.p.stroke_path(
                &path,
                &paint,
                &Stroke {
                    width: r,
                    line_cap: LineCap::Round,
                    ..Default::default()
                },
                tr,
                None,
            )
        } else {
            self.p.fill_path(&path, &paint, FillRule::Winding, tr, None)
        }
    }
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: u32) {
        let mut p = PathBuilder::new();
        let a = x + w;
        let b = y + h;
        let k = r * 0.448;
        p.move_to(x + r, y);
        p.line_to(a - r, y);
        p.cubic_to(a - k, y, a, y + k, a, y + r);
        p.line_to(a, b - r);
        p.cubic_to(a, b - k, a - k, b, a - r, b);
        p.line_to(x + r, b);
        p.cubic_to(x + k, b, x, b - k, x, b - r);
        p.line_to(x, y + r);
        p.cubic_to(x, y + k, x + k, y, x + r, y);
        p.close();
        self.draw(p, c, 0., None)
    }
    fn label(
        &mut self,
        x: i32,
        y: i32,
        size: i32,
        weight: i32,
        c: u32,
        align: i32,
        t: impl Into<String>,
    ) {
        self.labels
            .push((x, y, size, weight, self.rgb(c), align, t.into()))
    }
    fn ring(&mut self, pct: f32) {
        for active in [false, true] {
            let mut p = PathBuilder::new();
            for i in 0..=300 {
                let a = i as f32 / 300.
                    * std::f32::consts::TAU
                    * (if active { pct / 100. } else { 1. });
                let (x, y) = (127. + a.sin() * 69., 151. - a.cos() * 69.);
                if i == 0 {
                    p.move_to(x, y)
                } else {
                    p.line_to(x, y)
                }
            }
            self.draw(
                p,
                LINE,
                13.,
                active.then_some((0x007aff, 0x24c6c8, 78., 225., 255, 255)),
            )
        }
    }
    fn render(&mut self) {
        self.p.fill(self.color(BG, 255));
        let Some(m) = memory() else { return };
        let (paused, history, saved) =
            APP.with_borrow(|a| (a.policy.paused, a.history.clone(), a.policy.threshold));
        let threshold = DRAG.get().unwrap_or(saved);
        let total = m.ullTotalPhys as f64 / 1073741824.;
        let avail = m.ullAvailPhys as f64 / 1073741824.;
        let pct = (100. * (1. - avail / total)) as f32;
        let pressed = DOWN.get();
        let focus = FOCUS.get();
        self.label(28, 32, 25, 650, INK, 0, "Memory");
        self.label(510, 34, 14, 400, SUB, 2, format!("{total:.1} GiB usable"));
        self.rect(22., 61., 496., 318., 19., WHITE);
        self.ring(pct);
        self.label(127, 141, 34, 650, INK, 1, format!("{}%", m.dwMemoryLoad));
        self.label(127, 173, 14, 450, SUB, 1, "In use");
        for (i, title, val, c) in [
            (0, "In use", total - avail, 0x1486fa),
            (1, "Available", avail, 0xd8d9df),
        ] {
            let y = 104 + 49 * i;
            self.rect(236., y as f32 - 4., 9., 9., 4.5, c);
            self.label(255, y, 16, 400, INK, 0, title);
            self.label(487, y, 17, 600, INK, 2, format!("{val:.2} GiB"));
        }
        self.rect(236., 129., 251., 1., 0., LINE);
        self.rect(236., 178., 251., 1., 0., LINE);
        self.label(236, 202, 14, 400, SUB, 0, "Cleanup threshold");
        self.label(487, 202, 14, 600, SUB, 2, format!("{threshold}%"));
        self.rect(44., 243., 452., 1., 0., LINE);
        self.label(45, 267, 14, 600, INK, 0, "Usage history");
        self.label(494, 267, 13, 400, SUB, 2, "Last 5 minutes");
        let now = Instant::now();
        let top = ((pct / 10.).floor() * 10. + 10.).min(100.);
        let top = history.iter().map(|(_, v)| v.ceil()).fold(top, f32::max);
        let bottom = history
            .iter()
            .map(|(_, v)| v.floor())
            .fold(top - 20., f32::min)
            .max(0.);
        for (v, y) in [(top, 292), (bottom, 354)] {
            self.label(82, y, 12, 400, SUB, 2, format!("{v:.0}%"));
            self.rect(94., y as f32, 398., 1., 0., LINE);
        }
        if history.len() < 2 {
            self.label(284, 323, 13, 400, SUB, 1, "Collecting samples…");
        }
        let mut path = PathBuilder::new();
        let mut start = 492.;
        let mut end = 0.;
        for &(t, v) in &history {
            let x = 492. - 398. * (now.duration_since(t).as_secs_f32() / 300.).min(1.);
            let y = 354. - 62. * (v - bottom) / (top - bottom);
            if end == 0. {
                path.move_to(x, y);
                start = x
            } else {
                path.line_to(x, y)
            }
            end = y;
        }
        if end != 0. {
            path.line_to(492., end);
            let mut fill = path.clone();
            fill.line_to(492., 355.);
            fill.line_to(start, 355.);
            fill.close();
            self.draw(
                fill,
                BLUE,
                0.,
                Some((0x168bff, 0x168bff, 292., 355., 95, 4)),
            );
            self.draw(path, 0x1686fc, 2.5, None);
            self.rect(488., end - 4., 8., 8., 4., 0x1686fc);
        }
        self.rect(
            22.,
            394.,
            496.,
            135.,
            18.,
            if pressed == 1 { 0xe8f2ff } else { WHITE },
        );
        self.label(44, 419, 16, 600, INK, 0, "Automatic cleanup");
        self.label(
            44,
            447,
            13,
            400,
            SUB,
            0,
            if paused {
                "Paused. Memory monitoring continues.".to_owned()
            } else {
                format!("Trims minimized apps after 30 seconds at {threshold}% or higher.")
            },
        );
        self.rect(
            447.,
            421.,
            49.,
            28.,
            14.,
            if paused { 0xd8d9df } else { 0x28b75c },
        );
        self.rect(
            if paused { 449.5 } else { 470.5 },
            423.5,
            23.,
            23.,
            11.5,
            0xfffffe,
        );
        self.rect(44., 467., 452., 1., 0., LINE);
        self.label(44, 498, 14, 500, INK, 0, "Threshold");
        let offset = slider_offset(threshold);
        self.rect(149., 496., 294., 5., 2.5, 0xd8d9df);
        if offset > 0. {
            self.rect(149., 496., offset, 5., 2.5, BLUE);
        }
        let r = if pressed == 6 { 12. } else { 10. };
        self.rect(149. + offset - r, 498.5 - r, 2. * r, 2. * r, r, BLUE);
        self.rect(
            152. + offset - r,
            501.5 - r,
            2. * r - 6.,
            2. * r - 6.,
            r - 3.,
            0xfffffe,
        );
        self.label(496, 498, 16, 600, BLUE, 2, format!("{threshold}%"));
        for (id, x, name) in [(2, 90, "Activity log"), (3, 450, "Task Manager")] {
            if pressed == id {
                self.rect(x as f32 - 68., 544., 136., 38., 12., 0xe8f2ff)
            }
            self.label(x, 563, 15, 550, BLUE, 1, name)
        }
        if focus > 0 {
            let (x, y, w, h) = match focus {
                6 => (130., 479., 332., 39.),
                1 => (442., 416., 59., 38.),
                2 => (22., 544., 136., 38.),
                _ => (382., 544., 136., 38.),
            };
            for yy in [y, y + h] {
                self.rect(x, yy, w, 1., 0., BLUE)
            }
            for xx in [x, x + w] {
                self.rect(xx, y, 1., h, 0., BLUE)
            }
        }
    }
}
fn scale(hwnd: HWND) -> f32 {
    unsafe { GetDpiForWindow(hwnd) as f32 / 96. }
}
pub fn resize(hwnd: HWND) {
    unsafe {
        let s = scale(hwnd);
        let mut r = RECT {
            left: 0,
            top: 0,
            right: (WIDTH as f32 * s).round() as _,
            bottom: (HEIGHT as f32 * s).round() as _,
        };
        AdjustWindowRectExForDpi(
            &mut r,
            GetWindowLongW(hwnd, GWL_STYLE) as _,
            0,
            0,
            GetDpiForWindow(hwnd),
        );
        let mut area: RECT = std::mem::zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut area as *mut RECT).cast(), 0);
        let w = r.right - r.left;
        let h = r.bottom - r.top;
        let ratio = 1f32
            .min((area.bottom - area.top) as f32 / h as f32)
            .min((area.right - area.left) as f32 / w as f32);
        let (w, h) = ((w as f32 * ratio) as i32, (h as f32 * ratio) as i32);
        SetWindowPos(
            hwnd,
            null_mut(),
            (area.right + area.left - w) / 2,
            (area.bottom + area.top - h) / 2,
            w,
            h,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}
fn dimensions(hwnd: HWND) -> (i32, i32, f32) {
    let mut r: RECT = unsafe { std::mem::zeroed() };
    unsafe { GetClientRect(hwnd, &mut r) };
    (
        r.right,
        r.bottom,
        (r.right as f32 / WIDTH as f32).min(r.bottom as f32 / HEIGHT as f32),
    )
}
fn paint(hwnd: HWND, dc: HDC) {
    let (w, h, s) = dimensions(hwnd);
    let Some(p) = Pixmap::new(w as _, h as _) else {
        return;
    };
    let mut c = Canvas {
        p,
        s,
        dark: dark(),
        labels: vec![],
    };
    c.render();
    for pixel in c.p.data_mut().chunks_exact_mut(4) {
        pixel.swap(0, 2)
    }
    unsafe {
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as _;
        bi.bmiHeader.biWidth = w;
        bi.bmiHeader.biHeight = -h;
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        let canvas = CreateCompatibleDC(dc);
        let bmp = CreateCompatibleBitmap(dc, w, h);
        let old = SelectObject(canvas, bmp);
        SetDIBitsToDevice(
            canvas,
            0,
            0,
            w as _,
            h as _,
            0,
            0,
            0,
            h as _,
            c.p.data().as_ptr().cast(),
            &bi,
            DIB_RGB_COLORS,
        );
        SetBkMode(canvas, TRANSPARENT as _);
        for (x, y, size, weight, color, align, t) in c.labels {
            let px = |v: i32| (v as f32 * s).round() as i32;
            let font = CreateFontW(
                -px(size),
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                1,
                0,
                0,
                5,
                0,
                wide("Segoe UI Variable Text").as_ptr(),
            );
            let prev = SelectObject(canvas, font);
            SetTextColor(canvas, color.swap_bytes() >> 8);
            let mut rect = RECT {
                left: if align == 0 {
                    px(x)
                } else if align == 1 {
                    px(x) - px(90)
                } else {
                    0
                },
                right: if align == 2 {
                    px(x)
                } else if align == 1 {
                    px(x) + px(90)
                } else {
                    w
                },
                top: px(y - 24),
                bottom: px(y + 24),
            };
            DrawTextW(
                canvas,
                wide(&t).as_ptr(),
                -1,
                &mut rect,
                DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | align as u32,
            );
            SelectObject(canvas, prev);
            DeleteObject(font);
        }
        BitBlt(dc, 0, 0, w, h, canvas, 0, 0, SRCCOPY);
        SelectObject(canvas, old);
        DeleteObject(bmp);
        DeleteDC(canvas);
    }
}
fn slider_offset(value: u32) -> f32 {
    (value - 1) as f32 * 3.
}
fn slider_value(x: f32) -> u32 {
    (((x - 149.) / 3.).round() + 1.).clamp(1., 99.) as u32
}
fn drag_value(hwnd: HWND, l: LPARAM) -> u32 {
    slider_value(l as i16 as f32 / dimensions(hwnd).2)
}
#[test]
fn slider_precision() {
    for v in 1..=99 {
        assert_eq!(slider_value(149. + slider_offset(v)), v);
    }
    assert_eq!(slider_value(-50.), 1);
    assert_eq!(slider_value(600.), 99);
}
fn hit(hwnd: HWND, l: LPARAM) -> i32 {
    let s = dimensions(hwnd).2;
    let (x, y) = (
        (l as i16 as f32 / s) as i32,
        ((l >> 16) as i16 as f32 / s) as i32,
    );
    match (x, y) {
        (130..=462, 475..=523) => 6,
        (22..=518, 394..=467) => 1,
        (22..=158, 544..=582) => 2,
        (382..=518, 544..=582) => 3,
        _ => 0,
    }
}
pub fn show(hwnd: HWND) {
    unsafe {
        ShowWindow(hwnd, SW_RESTORE);
        SetForegroundWindow(hwnd);
        InvalidateRect(hwnd, null_mut(), 0);
    }
}
pub fn dispatch(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
    unsafe {
        match msg {
            WM_PAINT => {
                let mut ps = std::mem::zeroed();
                let dc = BeginPaint(hwnd, &mut ps);
                paint(hwnd, dc);
                EndPaint(hwnd, &ps);
            }
            WM_PRINTCLIENT => paint(hwnd, w as HDC),
            WM_ERASEBKGND => return Some(1),
            WM_CLOSE => {
                ShowWindow(hwnd, SW_HIDE);
            }
            WM_LBUTTONDOWN => {
                let id = hit(hwnd, l);
                DOWN.set(id);
                if id == 6 {
                    DRAG.set(Some(drag_value(hwnd, l)));
                }
                FOCUS.set(if id == 6 { 6 } else { 0 });
                SetCapture(hwnd);
            }
            WM_MOUSEMOVE if DOWN.get() == 6 => {
                DRAG.set(Some(drag_value(hwnd, l)));
            }
            WM_LBUTTONUP => {
                let id = DOWN.replace(0);
                ReleaseCapture();
                if id == 6 {
                    set_threshold(hwnd, drag_value(hwnd, l));
                } else if id != 0 && hit(hwnd, l) == id {
                    action(hwnd, id)
                }
            }
            WM_CAPTURECHANGED => {
                DOWN.set(0);
                DRAG.set(None);
            }
            WM_SETCURSOR if l as u16 == HTCLIENT as u16 => {
                let mut pt = std::mem::zeroed();
                GetCursorPos(&mut pt);
                ScreenToClient(hwnd, &mut pt);
                if hit(hwnd, ((pt.y as isize) << 16) | (pt.x as u16 as isize)) > 0 {
                    SetCursor(LoadCursorW(null_mut(), IDC_HAND));
                    return Some(1);
                }
                return None;
            }
            WM_KEYDOWN => match w as u16 {
                VK_ESCAPE => {
                    ShowWindow(hwnd, SW_HIDE);
                }
                VK_TAB => {
                    let order = [1, 6, 2, 3];
                    let back = GetKeyState(VK_SHIFT as i32) < 0;
                    let n = order
                        .iter()
                        .position(|&id| id == FOCUS.get())
                        .unwrap_or(if back { 0 } else { 3 });
                    FOCUS.set(order[(n + if back { 3 } else { 1 }) % 4]);
                }
                VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN | VK_HOME | VK_END if FOCUS.get() == 6 => {
                    let v = APP.with_borrow(|a| a.policy.threshold);
                    set_threshold(
                        hwnd,
                        match w as u16 {
                            VK_LEFT | VK_DOWN => v - 1,
                            VK_HOME => 1,
                            VK_END => 99,
                            _ => v + 1,
                        },
                    );
                }
                VK_SPACE | VK_RETURN if FOCUS.get() > 0 && l & (1 << 30) == 0 => {
                    action(hwnd, FOCUS.get())
                }
                _ => return None,
            },
            WM_SETTINGCHANGE | WM_THEMECHANGED => theme(hwnd),
            _ => return None,
        }
        if msg != WM_PAINT && msg != WM_PRINTCLIENT {
            InvalidateRect(hwnd, null_mut(), 0);
        }
        Some(0)
    }
}
pub fn theme(hwnd: HWND) {
    let d = dark() as i32;
    unsafe {
        windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
            hwnd,
            20,
            (&d as *const i32).cast(),
            4,
        );
    }
}
