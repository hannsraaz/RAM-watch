#![windows_subsystem = "windows"]
use std::{
    collections::HashMap,
    mem::size_of,
    ptr::null_mut,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    System::{LibraryLoader::*, ProcessStatus::*, SystemInformation::*, Threading::*},
    UI::{Shell::*, WindowsAndMessaging::*},
};

mod ui;
const OPEN: u32 = WM_APP + 2;
const QUIT: u32 = WM_APP + 3;
const MIB: u64 = 1048576;
const TRAY: u32 = WM_APP + 1;
const IDLE: Duration = Duration::from_secs(120);
const REST: Duration = Duration::from_secs(300);
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn memory() -> Option<MEMORYSTATUSEX> {
    let mut m = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as _,
        ..unsafe { std::mem::zeroed() }
    };
    (unsafe { GlobalMemoryStatusEx(&mut m) } != 0).then_some(m)
}
#[derive(Default)]
struct Policy {
    low: Option<Instant>,
    last: Option<Instant>,
    paused: bool,
}
impl Policy {
    fn due(&mut self, now: Instant, available: u64, total: u64) -> bool {
        if self.paused || available >= total / 10 {
            self.low = None;
            return false;
        }
        now.duration_since(*self.low.get_or_insert(now)) >= Duration::from_secs(30)
            && self.last.is_none_or(|t| now.duration_since(t) >= REST)
    }
}
type Windows = HashMap<u32, bool>;
unsafe extern "system" fn collect(hwnd: HWND, arg: LPARAM) -> i32 {
    unsafe {
        if IsWindowVisible(hwnd) != 0 {
            let mut id = 0;
            GetWindowThreadProcessId(hwnd, &mut id);
            let minimized = IsIconic(hwnd) != 0 && hwnd != GetForegroundWindow();
            let map = &mut *(arg as *mut Windows);
            *map.entry(id).or_insert(true) &= minimized;
        }
    }
    1
}
fn minimized() -> Windows {
    let mut map = Windows::new();
    if unsafe { EnumWindows(Some(collect), &mut map as *mut _ as _) } == 0 {
        map.clear()
    }
    map.retain(|_, v| *v);
    map
}
fn eligible(name: &str) -> bool {
    matches!(
        name,
        "chrome.exe"
            | "msedge.exe"
            | "firefox.exe"
            | "brave.exe"
            | "opera.exe"
            | "vivaldi.exe"
            | "discord.exe"
            | "slack.exe"
            | "spotify.exe"
            | "steam.exe"
            | "chatgpt.exe"
            | "code.exe"
            | "telegram.exe"
            | "whatsapp.exe"
            | "notepad.exe"
            | "winword.exe"
            | "excel.exe"
            | "powerpnt.exe"
            | "thunderbird.exe"
    )
}
struct Process(HANDLE);
impl Drop for Process {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
fn resident(h: HANDLE) -> Option<usize> {
    let mut stats = unsafe { std::mem::zeroed::<PROCESS_MEMORY_COUNTERS>() };
    (unsafe { K32GetProcessMemoryInfo(h, &mut stats, size_of::<PROCESS_MEMORY_COUNTERS>() as _) }
        != 0)
        .then_some(stats.WorkingSetSize)
}
fn candidate(id: u32) -> Option<(usize, u32, String, Process)> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_SET_QUOTA, 0, id);
        if h.is_null() {
            return None;
        }
        let process = Process(h);
        let mut path = [0u16; 1024];
        let mut n = path.len() as u32;
        if QueryFullProcessImageNameW(h, 0, path.as_mut_ptr(), &mut n) == 0 {
            return None;
        }
        let name = String::from_utf16_lossy(&path[..n as usize])
            .rsplit('\\')
            .next()?
            .to_ascii_lowercase();
        if !eligible(&name) {
            return None;
        }
        let bytes = resident(h)?;
        (bytes >= 64 * 1024 * 1024).then_some((bytes, id, name, process))
    }
}
fn log_event(message: &str) {
    use std::io::Write;
    if let Some(root) = std::env::var_os("LOCALAPPDATA") {
        let dir = std::path::PathBuf::from(root).join("RamWatch");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("events.log");
        let append = path.metadata().is_ok_and(|m| m.len() < 131072);
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .append(append)
            .truncate(!append)
            .open(path)
        {
            let mut t = unsafe { std::mem::zeroed() };
            unsafe { GetLocalTime(&mut t) };
            let _ = writeln!(
                file,
                "{:04}-{:02}-{:02} {:02}:{:02}:{:02}  {}",
                t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, message
            );
        }
    }
}
#[derive(Default)]
struct Monitor {
    history: std::collections::VecDeque<(Instant, f32)>,
    policy: Policy,
    since: HashMap<u32, Instant>,
    last_action: String,
    previous: u32,
    added: bool,
    report: Option<Instant>,
}
impl Monitor {
    fn sample(&mut self, hwnd: HWND) {
        let Some(m) = memory() else { return };
        let now = Instant::now();
        self.history
            .retain(|(t, _)| now.duration_since(*t).as_secs() <= 300);
        if self
            .history
            .back()
            .is_none_or(|(t, _)| now.duration_since(*t).as_secs() >= 4)
        {
            self.history.push_back((
                now,
                100. * (1. - m.ullAvailPhys as f32 / m.ullTotalPhys as f32),
            ));
        }
        let ids = minimized();
        self.since.retain(|id, _| ids.contains_key(id));
        for id in ids.keys() {
            self.since.entry(*id).or_insert(now);
        }
        if self
            .report
            .is_none_or(|t| now.duration_since(t) >= Duration::from_secs(900))
        {
            log_event(&format!(
                "{}% used, {} MiB available, {} MiB commit headroom",
                m.dwMemoryLoad,
                m.ullAvailPhys / MIB,
                m.ullAvailPageFile / MIB
            ));
            self.report = Some(now);
        }
        if self.policy.due(now, m.ullAvailPhys, m.ullTotalPhys) {
            let best = self
                .since
                .iter()
                .filter(|(_, t)| now.duration_since(**t) >= IDLE)
                .filter_map(|(&id, _)| candidate(id))
                .max_by_key(|c| c.0);
            if let Some((before, id, name, p)) = best {
                if minimized().contains_key(&id)
                    && memory().is_some_and(|x| x.ullAvailPhys < x.ullTotalPhys / 10)
                {
                    self.policy.last = Some(now);
                    self.last_action = if unsafe { K32EmptyWorkingSet(p.0) } != 0 {
                        match resident(p.0) {
                            Some(after) => format!(
                                "{name} working set: {} to {} MiB",
                                before >> 20,
                                after >> 20
                            ),
                            None => format!("Trimmed {name}"),
                        }
                    } else {
                        format!("Could not trim {name}")
                    };
                    log_event(&self.last_action);
                }
            }
        }
        if self.previous != m.dwMemoryLoad || !self.added {
            self.previous = m.dwMemoryLoad;
            let first_add = !self.added;
            let mut data = tray_data(hwnd);
            data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            data.uCallbackMessage = TRAY;
            let tip = format!(
                "RAMWatch  |  {}% used  |  {:.1} GiB available  |  {}",
                m.dwMemoryLoad,
                m.ullAvailPhys as f64 / 1073741824.,
                if self.policy.paused { "Paused" } else { "Auto" }
            );
            for (out, c) in data.szTip.iter_mut().zip(wide(&tip)) {
                *out = c
            }
            unsafe {
                data.hIcon = badge(m.dwMemoryLoad, self.policy.paused);
                self.added =
                    Shell_NotifyIconW(if self.added { NIM_MODIFY } else { NIM_ADD }, &data) != 0;
                DestroyIcon(data.hIcon);
                if self.added && first_add {
                    log_event("Tray icon active");
                }
            }
        }
    }
}

fn tray_data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as _,
        hWnd: hwnd,
        uID: 1,
        ..unsafe { std::mem::zeroed() }
    }
}
// Draw a small two-digit meter without loading image files or fonts.
fn badge(load: u32, paused: bool) -> HICON {
    let bg = if paused {
        0xff475569u32
    } else if load >= 90 {
        0xffb42336
    } else if load >= 80 {
        0xff974500
    } else {
        0xff006b65
    };
    let mut pixels = [bg; 1024];
    let glyphs = [
        0o75557, 0o26227, 0o71747, 0o71717, 0o55711, 0o74717, 0o74757, 0o71111, 0o75757, 0o75717,
    ];
    let label = load.to_string();
    let scale = if load == 100 { 2 } else { 4 };
    let left = (32 - (4 * label.len() - 1) * scale) / 2;
    for (i, b) in label.bytes().enumerate() {
        let bits = glyphs[(b - b'0') as usize];
        for y in 0..5 * scale {
            for x in 0..3 * scale {
                if bits & (1 << (14 - 3 * (y / scale) - x / scale)) != 0 {
                    pixels[(31 - ((32 - 5 * scale) / 2 + y)) * 32 + left + i * 4 * scale + x] =
                        0xffffffff;
                }
            }
        }
    }
    unsafe {
        CreateIcon(
            null_mut(),
            32,
            32,
            1,
            32,
            [0u8; 128].as_ptr(),
            pixels.as_ptr().cast(),
        )
    }
}
thread_local! {
 static APP:std::cell::RefCell<Monitor>=std::cell::RefCell::default();
 static RESTART:u32=unsafe{RegisterWindowMessageW(wide("TaskbarCreated").as_ptr())};
}
fn refresh(hwnd: HWND, reset: bool) {
    APP.with(|app| {
        if let Ok(mut a) = app.try_borrow_mut() {
            if reset {
                a.added = false
            }
            a.sample(hwnd)
        }
    });
}
fn popup(hwnd: HWND) {
    let Some(m) = memory() else { return };
    let (paused, last) = APP.with_borrow(|a| (a.policy.paused, a.last_action.clone()));
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        let add = |id: usize, s: &str| {
            AppendMenuW(
                menu,
                if id == 0 { MF_GRAYED } else { MF_STRING },
                id,
                wide(s).as_ptr(),
            );
        };
        add(0, &format!("RAMWatch    •    {}% used", m.dwMemoryLoad));
        add(
            0,
            &format!(
                "{:.2} of {:.2} GiB available",
                m.ullAvailPhys as f64 / 1073741824.,
                m.ullTotalPhys as f64 / 1073741824.
            ),
        );
        add(
            0,
            if paused {
                "Automatic cleanup paused"
            } else if m.ullAvailPhys < m.ullTotalPhys / 10 {
                "Low memory • checking minimized apps"
            } else {
                "Monitoring • no cleanup needed"
            },
        );
        if !last.is_empty() {
            add(0, &last)
        }
        AppendMenuW(menu, MF_SEPARATOR, 0, null_mut());
        add(
            1,
            if paused {
                "Resume automatic cleanup"
            } else {
                "Pause automatic cleanup"
            },
        );
        add(5, "Open dashboard");
        add(2, "View activity log");
        add(3, "Open Task Manager");
        AppendMenuW(menu, MF_SEPARATOR, 0, null_mut());
        add(4, "Exit RAMWatch");
        let mut pt: POINT = std::mem::zeroed();
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            0,
            hwnd,
            null_mut(),
        );
        DestroyMenu(menu);
        PostMessageW(hwnd, WM_NULL, 0, 0);
        action(hwnd, cmd);
    }
}
fn action(hwnd: HWND, cmd: i32) {
    unsafe {
        match cmd {
            1 => {
                APP.with_borrow_mut(|a| {
                    a.policy.paused = !a.policy.paused;
                    a.policy.low = None;
                    a.previous = u32::MAX;
                });
                refresh(hwnd, false);
                windows_sys::Win32::Graphics::Gdi::InvalidateRect(hwnd, null_mut(), 0);
            }
            2 | 3 => {
                if let Some(root) = std::env::var_os("SystemRoot") {
                    let bin = std::path::PathBuf::from(root).join("System32");
                    if cmd == 3 {
                        let _ = std::process::Command::new(bin.join("Taskmgr.exe")).spawn();
                    } else if let Some(local) = std::env::var_os("LOCALAPPDATA") {
                        let _ = std::process::Command::new(bin.join("notepad.exe"))
                            .arg(std::path::PathBuf::from(local).join("RamWatch/events.log"))
                            .spawn();
                    }
                }
            }
            5 => ui::show(hwnd),
            4 => {
                DestroyWindow(hwnd);
            }
            _ => {}
        }
    }
}
unsafe extern "system" fn window(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_TIMER => {
                refresh(hwnd, false);
                if IsWindowVisible(hwnd) != 0 && IsIconic(hwnd) == 0 {
                    windows_sys::Win32::Graphics::Gdi::InvalidateRect(hwnd, null_mut(), 0);
                }
            }
            OPEN => ui::show(hwnd),
            QUIT => {
                DestroyWindow(hwnd);
            }
            TRAY if l as u32 == WM_LBUTTONUP => ui::show(hwnd),
            TRAY if matches!(l as u32, WM_RBUTTONUP) => popup(hwnd),
            WM_DESTROY => {
                Shell_NotifyIconW(NIM_DELETE, &tray_data(hwnd));
                PostQuitMessage(0);
            }
            _ if msg != 0 && msg == RESTART.with(|x| *x) => refresh(hwnd, true),
            _ => {
                return ui::dispatch(hwnd, msg, w, l)
                    .unwrap_or_else(|| DefWindowProcW(hwnd, msg, w, l));
            }
        }
    }
    0
}
fn main() {
    unsafe {
        windows_sys::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(
            windows_sys::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_SYSTEM_AWARE,
        );
        let background = std::env::args_os().any(|x| x == "--background");
        let class = wide(if cfg!(debug_assertions) {
            "RamWatchPreview"
        } else {
            "RamWatchTray_819A2"
        });
        let lock = CreateMutexW(
            null_mut(),
            0,
            wide(if cfg!(debug_assertions) {
                "Local\\RAMWatchPreview"
            } else {
                "Local\\RamWatch_819A2"
            })
            .as_ptr(),
        );
        if lock.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
            let existing = FindWindowW(class.as_ptr(), null_mut());
            if !background && !existing.is_null() {
                PostMessageW(existing, OPEN, 0, 0);
            }

            return;
        }
        let instance = GetModuleHandleW(null_mut());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(window),
            hIcon: LoadIconW(instance, 1 as _),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: class.as_ptr(),
            hInstance: instance,
            ..std::mem::zeroed()
        };
        if RegisterClassW(&wc) == 0 {
            return;
        }
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            wide("RAMWatch").as_ptr(),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            instance,
            null_mut(),
        );
        if hwnd.is_null() || SetTimer(hwnd, 1, 5000, None) == 0 {
            log_event("Startup failed");
            return;
        }
        ui::resize(hwnd);
        ui::theme(hwnd);
        refresh(hwnd, true);
        if !background {
            ui::show(hwnd)
        }
        let mut msg = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            DispatchMessageW(&msg);
        }
        CloseHandle(lock);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sustained_only() {
        let mut p = Policy::default();
        let t = Instant::now();
        assert!(!p.due(t, 9, 100));
        assert!(!p.due(t + Duration::from_secs(29), 9, 100));
        assert!(p.due(t + Duration::from_secs(30), 9, 100));
        assert!(!p.due(t + Duration::from_secs(31), 10, 100));
        assert!(!p.due(t + Duration::from_secs(32), 1, 100));
    }
    #[test]
    fn cooldown_and_pause() {
        let t = Instant::now();
        let mut p = Policy {
            low: Some(t),
            last: Some(t),
            paused: false,
        };
        assert!(!p.due(t + Duration::from_secs(299), 1, 100));
        assert!(p.due(t + REST, 1, 100));
        p.paused = true;
        assert!(!p.due(t + REST, 1, 100));
    }
    #[test]
    fn system_sanity() {
        assert!(memory().unwrap().ullTotalPhys > 0);
        assert!(!eligible("explorer.exe"));
        assert!(eligible("chrome.exe"));
        for i in 0..=100 {
            let h = badge(i, false);
            assert!(!h.is_null());
            unsafe {
                DestroyIcon(h);
            }
        }
    }
    #[test]
    fn trim_test_process_only() {
        unsafe {
            let h = GetCurrentProcess();
            assert!(resident(h).is_some());
            assert_ne!(K32EmptyWorkingSet(h), 0);
        }
    }
}
