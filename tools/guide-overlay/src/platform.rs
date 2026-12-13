//! Windows boundary: message delivery, window lifetime, and GDI painting.
//! The UI thread owns Scene. No worker threads, screen capture, network, or application hooks.
use crate::model::{Command, Marker, Scene, Shape};
use std::{
    mem::zeroed,
    ptr::{null, null_mut},
    time::Instant,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{
        DataExchange::COPYDATASTRUCT, LibraryLoader::GetModuleHandleW, Threading::CreateMutexW,
    },
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

const CLASS: &str = "GuideOverlay.Native.v1";
const WIRE_VERSION: usize = 0x47554931;
const STATUS_MSG: u32 = WM_APP + 1;
const MAX_PAYLOAD: usize = 4096;
const KEY_COLOR: u32 = 0x030201; // COLORREF: the RGB color #010203.
const STYLE: u32 =
    WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
fn error(context: &str) -> String {
    format!("{context}: {}", std::io::Error::last_os_error())
}
fn colorref(rgb: u32) -> u32 {
    (rgb & 0xff) << 16 | rgb & 0xff00 | rgb >> 16
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
struct Bounds {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}
fn desktop() -> Bounds {
    unsafe {
        Bounds {
            x: GetSystemMetrics(SM_XVIRTUALSCREEN),
            y: GetSystemMetrics(SM_YVIRTUALSCREEN),
            width: GetSystemMetrics(SM_CXVIRTUALSCREEN),
            height: GetSystemMetrics(SM_CYVIRTUALSCREEN),
        }
    }
}
fn local_rect(bounds: [i32; 4], origin: Bounds) -> RECT {
    RECT {
        left: bounds[0] - origin.x,
        top: bounds[1] - origin.y,
        right: bounds[2] - origin.x,
        bottom: bounds[3] - origin.y,
    }
}

struct GdiObject(HGDIOBJ);
impl Drop for GdiObject {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.0);
        }
    }
}
struct KernelHandle(HANDLE);
impl Drop for KernelHandle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

struct App {
    scene: Scene,
    bounds: Bounds,
    cursor: POINT,
    shortcuts: u8,
}
impl App {
    fn new() -> Self {
        Self {
            scene: Scene::default(),
            bounds: Bounds {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            },
            cursor: POINT { x: 0, y: 0 },
            shortcuts: 0,
        }
    }

    unsafe fn schedule(&self, hwnd: HWND) {
        KillTimer(hwnd, 1);
        if let Some(wait) = self.scene.next_wake(Instant::now()) {
            // No timer exists when idle or when only persistent static marks exist.
            SetTimer(
                hwnd,
                1,
                (wait.as_millis() + 1).clamp(10, u32::MAX as u128) as u32,
                None,
            );
        }
    }

    unsafe fn fit_surface(&mut self, hwnd: HWND) {
        let screen = desktop();
        let mut area: Option<[i32; 4]> = None;
        let mut include = |r: [i32; 4]| {
            let clipped = [
                r[0].max(screen.x),
                r[1].max(screen.y),
                r[2].min(screen.x + screen.width),
                r[3].min(screen.y + screen.height),
            ];
            if clipped[0] >= clipped[2] || clipped[1] >= clipped[3] {
                return;
            }
            area = Some(match area {
                None => clipped,
                Some(a) => [
                    a[0].min(clipped[0]),
                    a[1].min(clipped[1]),
                    a[2].max(clipped[2]),
                    a[3].max(clipped[3]),
                ],
            });
        };
        for entry in &self.scene.entries {
            include(entry.marker.bounds());
        }
        if self.scene.halo {
            include([
                self.cursor.x - 28,
                self.cursor.y - 28,
                self.cursor.x + 28,
                self.cursor.y + 28,
            ]);
        }
        let next = match area {
            Some(r) => Bounds {
                x: r[0],
                y: r[1],
                width: r[2] - r[0],
                height: r[3] - r[1],
            },
            None => Bounds {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            },
        };
        if next != self.bounds {
            self.bounds = next;
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                next.x,
                next.y,
                next.width,
                next.height,
                SWP_NOACTIVATE,
            );
            InvalidateRect(hwnd, null(), 0);
        }
    }

    unsafe fn dirty(&self, hwnd: HWND, bounds: [i32; 4]) {
        InvalidateRect(hwnd, &local_rect(bounds, self.bounds), 0);
    }

    unsafe fn dirty_halo(&self, hwnd: HWND) {
        self.dirty(
            hwnd,
            [
                self.cursor.x - 28,
                self.cursor.y - 28,
                self.cursor.x + 28,
                self.cursor.y + 28,
            ],
        );
    }

    unsafe fn apply(&mut self, hwnd: HWND, command: Command) -> bool {
        match command {
            Command::Add { marker } => {
                let area = marker.bounds();
                // Expiry is handled here too, so capacity can be reused between timer events.
                for entry in &self.scene.entries {
                    if entry.expires.is_some_and(|t| t <= Instant::now()) {
                        self.dirty(hwnd, entry.marker.bounds());
                    }
                }
                if self.scene.add(marker, Instant::now()).is_err() {
                    return false;
                }
                self.dirty(hwnd, area);
                SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
            Command::Clear => {
                for entry in &self.scene.entries {
                    self.dirty(hwnd, entry.marker.bounds());
                }
                self.scene.entries.clear();
            }
            Command::Halo { enabled } => {
                self.dirty_halo(hwnd);
                self.scene.halo = enabled;
                if enabled {
                    GetCursorPos(&mut self.cursor);
                    self.dirty_halo(hwnd);
                }
            }
            Command::Quit => {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            }
        }
        self.fit_surface(hwnd);
        self.schedule(hwnd);
        true
    }

    unsafe fn tick(&mut self, hwnd: HWND) {
        let now = Instant::now();
        for entry in &self.scene.entries {
            if entry.expires.is_some_and(|t| t <= now) {
                self.dirty(hwnd, entry.marker.bounds());
            }
        }
        self.scene.expire(now);
        if self.scene.halo {
            let mut cursor = self.cursor;
            if GetCursorPos(&mut cursor) != 0
                && (cursor.x != self.cursor.x || cursor.y != self.cursor.y)
            {
                self.dirty_halo(hwnd);
                self.cursor = cursor;
                self.dirty_halo(hwnd);
            }
        }
        self.fit_surface(hwnd);
        self.schedule(hwnd);
    }
}

// Every owned GDI object is restored out of its DC before being dropped.
unsafe fn draw_marker(dc: HDC, marker: &Marker, origin: Bounds) {
    let pen = GdiObject(CreatePen(PS_SOLID, 4, colorref(marker.color)));
    if pen.0.is_null() {
        return;
    }
    let old_pen = SelectObject(dc, pen.0);
    let old_brush = SelectObject(dc, GetStockObject(NULL_BRUSH));
    let (label_x, label_y) = match marker.shape {
        Shape::Circle { x, y, radius } => {
            let (x, y) = (x - origin.x, y - origin.y);
            Ellipse(dc, x - radius, y - radius, x + radius, y + radius);
            (x - radius, y - radius - 25)
        }
        Shape::Rect { x, y, x2, y2 } => {
            Rectangle(dc, x - origin.x, y - origin.y, x2 - origin.x, y2 - origin.y);
            (x - origin.x, y - origin.y - 25)
        }
        Shape::Arrow { x, y, x2, y2 } => {
            let (x, y, x2, y2) = (x - origin.x, y - origin.y, x2 - origin.x, y2 - origin.y);
            let dx = f64::from(x2 - x);
            let dy = f64::from(y2 - y);
            let len = dx.hypot(dy);
            let (ux, uy) = (dx / len, dy / len);
            let points = [
                POINT { x, y },
                POINT { x: x2, y: y2 },
                POINT {
                    x: (f64::from(x2) - 18.0 * ux + 8.0 * uy) as i32,
                    y: (f64::from(y2) - 18.0 * uy - 8.0 * ux) as i32,
                },
                POINT { x: x2, y: y2 },
                POINT {
                    x: (f64::from(x2) - 18.0 * ux - 8.0 * uy) as i32,
                    y: (f64::from(y2) - 18.0 * uy + 8.0 * ux) as i32,
                },
            ];
            Polyline(dc, points.as_ptr(), points.len() as i32);
            (x.min(x2), y.min(y2) - 25)
        }
    };
    if !marker.label.is_empty() {
        let label = wide(&marker.label);
        let old_font = SelectObject(dc, GetStockObject(DEFAULT_GUI_FONT));
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, 0);
        TextOutW(
            dc,
            label_x + 1,
            label_y + 1,
            label.as_ptr(),
            label.len() as i32 - 1,
        );
        SetTextColor(dc, colorref(marker.color));
        TextOutW(dc, label_x, label_y, label.as_ptr(), label.len() as i32 - 1);
        SelectObject(dc, old_font);
    }
    SelectObject(dc, old_brush);
    SelectObject(dc, old_pen);
}

unsafe fn paint(hwnd: HWND, app: &App) {
    let mut ps: PAINTSTRUCT = zeroed();
    let dc = BeginPaint(hwnd, &mut ps);
    if !dc.is_null() {
        // Windows clips drawing to the dirty region. Only that area is cleared.
        let brush = GdiObject(CreateSolidBrush(KEY_COLOR));
        FillRect(dc, &ps.rcPaint, brush.0);
        for entry in &app.scene.entries {
            draw_marker(dc, &entry.marker, app.bounds);
        }
        if app.scene.halo {
            draw_marker(
                dc,
                &Marker {
                    shape: Shape::Circle {
                        x: app.cursor.x,
                        y: app.cursor.y,
                        radius: 23,
                    },
                    label: String::new(),
                    color: 0x39ffbe,
                    seconds: 0.0,
                },
                app.bounds,
            );
        }
    }
    EndPaint(hwnd, &ps);
}

unsafe extern "system" fn wndproc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_NCCREATE {
        let create = &*(lparam as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize);
        return 1;
    }
    let app = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut App;
    if app.is_null() {
        return DefWindowProcW(hwnd, message, wparam, lparam);
    }
    match message {
        WM_COPYDATA => {
            if lparam == 0 {
                return 0;
            }
            let data = &*(lparam as *const COPYDATASTRUCT);
            if data.dwData != WIRE_VERSION
                || data.cbData == 0
                || data.cbData as usize > MAX_PAYLOAD
                || data.lpData.is_null()
            {
                return 0;
            }
            // WM_COPYDATA owns this buffer until return; deserialize an owned command now.
            let bytes = std::slice::from_raw_parts(data.lpData as *const u8, data.cbData as usize);
            let Ok(command) = serde_json::from_slice::<Command>(bytes) else {
                return 0;
            };
            (*app).apply(hwnd, command) as isize
        }
        STATUS_MSG => {
            1 | (((*app).scene.halo as isize) << 1)
                | (((*app).shortcuts as isize) << 2)
                | (((*app).scene.entries.len() as isize) << 8)
        }
        WM_TIMER => {
            (*app).tick(hwnd);
            0
        }
        WM_HOTKEY => {
            let command = match wparam {
                1 => Command::Halo {
                    enabled: !(*app).scene.halo,
                },
                2 => Command::Clear,
                3 => Command::Quit,
                _ => return 0,
            };
            (*app).apply(hwnd, command);
            0
        }
        WM_PAINT => {
            paint(hwnd, &*app);
            0
        }
        WM_ERASEBKGND => 1,
        WM_NCHITTEST => HTTRANSPARENT as isize,
        WM_MOUSEACTIVATE => MA_NOACTIVATE as isize,
        WM_DISPLAYCHANGE => {
            (*app).scene.entries.clear();
            (*app).fit_surface(hwnd);
            InvalidateRect(hwnd, null(), 0);
            (*app).schedule(hwnd);
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            KillTimer(hwnd, 1);
            for id in 1..=3 {
                UnregisterHotKey(hwnd, id);
            }
            PostQuitMessage(0);
            0
        }
        WM_NCDESTROY => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            DefWindowProcW(hwnd, message, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, message, wparam, lparam),
    }
}

pub fn run() -> Result<(), String> {
    unsafe {
        let mutex = KernelHandle(CreateMutexW(
            null(),
            0,
            wide("Local\\GuideOverlay.Native.v1").as_ptr(),
        ));
        if mutex.0.is_null() {
            return Err(error("Cannot create instance lock"));
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return Ok(());
        }
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let class = wide(CLASS);
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            ..zeroed()
        };
        if RegisterClassW(&wc) == 0 {
            return Err(error("Cannot register overlay window"));
        }
        let mut app = Box::new(App::new());
        let b = app.bounds;
        let hwnd = CreateWindowExW(
            STYLE,
            class.as_ptr(),
            wide("Guide Overlay").as_ptr(),
            WS_POPUP,
            b.x,
            b.y,
            b.width,
            b.height,
            null_mut(),
            null_mut(),
            instance,
            (&mut *app as *mut App).cast(),
        );
        if hwnd.is_null() {
            return Err(error("Cannot create overlay window"));
        }
        if SetLayeredWindowAttributes(hwnd, KEY_COLOR, 255, LWA_COLORKEY) == 0 {
            DestroyWindow(hwnd);
            return Err(error("Cannot enable transparency"));
        }
        for (id, key) in [(1, VK_F8), (2, VK_F9), (3, VK_F10)] {
            if RegisterHotKey(hwnd, id, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, key as u32) != 0 {
                app.shortcuts |= 1 << (id - 1);
            }
        }
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
        let mut message: MSG = zeroed();
        loop {
            match GetMessageW(&mut message, null_mut(), 0, 0) {
                -1 => {
                    DestroyWindow(hwnd);
                    return Err(error("Overlay message loop failed"));
                }
                0 => break,
                _ => {
                    TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
            }
        }
        Ok(())
    }
}

fn window() -> Result<HWND, String> {
    let hwnd = unsafe { FindWindowW(wide(CLASS).as_ptr(), null()) };
    if hwnd.is_null() {
        Err("Overlay is not running. Open Guide Overlay.exe first.".into())
    } else {
        Ok(hwnd)
    }
}

fn request(hwnd: HWND, msg: u32, data: isize) -> Result<usize, String> {
    let mut reply = 0;
    let sent = unsafe {
        SendMessageTimeoutW(
            hwnd,
            msg,
            0,
            data,
            SMTO_ABORTIFHUNG | SMTO_BLOCK,
            500,
            &mut reply,
        )
    };
    if sent == 0 {
        Err("Overlay did not respond within 500 ms".into())
    } else {
        Ok(reply)
    }
}

pub fn send(command: &Command) -> Result<(), String> {
    if let Command::Add { marker } = command {
        marker.validate()?;
    }
    let bytes = serde_json::to_vec(command).map_err(|e| e.to_string())?;
    send_bytes(&bytes)
}

/// Also used by the integration test to exercise rejection at the process boundary.
pub fn send_bytes(bytes: &[u8]) -> Result<(), String> {
    if bytes.len() > MAX_PAYLOAD {
        return Err("Command exceeds 4096 bytes".into());
    }
    let data = COPYDATASTRUCT {
        dwData: WIRE_VERSION,
        cbData: bytes.len() as u32,
        lpData: bytes.as_ptr().cast_mut().cast(),
    };
    let reply = request(window()?, WM_COPYDATA, &data as *const _ as isize)?;
    if reply == 1 {
        Ok(())
    } else {
        Err("Overlay rejected the command (invalid data or marker limit)".into())
    }
}

pub fn status() -> Result<serde_json::Value, String> {
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let hwnd = window()?;
    let bits = request(hwnd, STATUS_MSG, 0)?;
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        let mut rect: RECT = zeroed();
        GetWindowRect(hwnd, &mut rect);
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        Ok(
            serde_json::json!({"running": true, "pid":pid, "markers":bits>>8, "halo":bits & 2 != 0,
            "shortcuts_available": {"cursor_ring":bits & 4 != 0,"clear":bits & 8 != 0,"quit":bits & 16 != 0},
            "click_through":style & WS_EX_TRANSPARENT != 0,"no_activate":style & WS_EX_NOACTIVATE != 0,
            "topmost":style & WS_EX_TOPMOST != 0,"bounds":{"x":rect.left,"y":rect.top,"width":rect.right-rect.left,"height":rect.bottom-rect.top}}),
        )
    }
}

/// Read geometry only. Does not capture, activate, or control the target window.
pub fn window_geometry(title: &str) -> Result<serde_json::Value, String> {
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let hwnd = FindWindowW(null(), wide(title).as_ptr());
        if hwnd.is_null() {
            return Err("Target window was not found".into());
        }
        let mut rect: RECT = zeroed();
        let mut client: RECT = zeroed();
        let mut origin = POINT { x: 0, y: 0 };
        if GetWindowRect(hwnd, &mut rect) == 0
            || GetClientRect(hwnd, &mut client) == 0
            || ClientToScreen(hwnd, &mut origin) == 0
        {
            return Err(error("Cannot read target geometry"));
        }
        Ok(
            serde_json::json!({"window":{"x":rect.left,"y":rect.top,"width":rect.right-rect.left,"height":rect.bottom-rect.top},
            "client":{"x":origin.x,"y":origin.y,"width":client.right,"height":client.bottom},"dpi":GetDpiForWindow(hwnd)}),
        )
    }
}

pub fn show_error(message: &str) {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(message).as_ptr(),
            wide("Guide Overlay").as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rendering_places_outline_and_leaves_interior_transparent() {
        unsafe {
            let screen = GetDC(null_mut());
            let dc = CreateCompatibleDC(screen);
            let bitmap = GdiObject(CreateCompatibleBitmap(screen, 160, 120));
            assert!(!dc.is_null() && !bitmap.0.is_null());
            let previous = SelectObject(dc, bitmap.0);
            let clear = GdiObject(CreateSolidBrush(KEY_COLOR));
            FillRect(
                dc,
                &RECT {
                    left: 0,
                    top: 0,
                    right: 160,
                    bottom: 120,
                },
                clear.0,
            );
            draw_marker(
                dc,
                &Marker {
                    shape: Shape::Rect {
                        x: -80,
                        y: 30,
                        x2: 20,
                        y2: 90,
                    },
                    label: String::new(),
                    color: 0x39ffbe,
                    seconds: 1.0,
                },
                Bounds {
                    x: -100,
                    y: 0,
                    width: 160,
                    height: 120,
                },
            );
            assert_eq!(GetPixel(dc, 20, 60), colorref(0x39ffbe));
            assert_eq!(GetPixel(dc, 60, 60), KEY_COLOR);
            assert_eq!(GetPixel(dc, 5, 5), KEY_COLOR);
            SelectObject(dc, previous);
            DeleteDC(dc);
            ReleaseDC(null_mut(), screen);
        }
    }
}
