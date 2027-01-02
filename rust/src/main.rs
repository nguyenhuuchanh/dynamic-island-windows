#![windows_subsystem = "windows"]

mod media;
mod renderer;
mod settings;
mod state;
mod system;

use std::cell::{Cell, RefCell};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, POINT, WPARAM,
};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::DataExchange::{
    AddClipboardFormatListener, RemoveClipboardFormatListener,
};
use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, CreateWaitableTimerExW, OpenEventW, SetEvent, SetWaitableTimer,
    WaitForSingleObject, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, EVENT_MODIFY_STATE, INFINITE,
    TIMER_ALL_ACCESS,
};
use windows::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, ReleaseCapture, SetCapture, TrackMouseEvent, UnregisterHotKey, MOD_CONTROL,
    MOD_NOREPEAT, MOD_SHIFT, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW,
    GetWindowLongPtrW, KillTimer, LoadCursorW, MsgWaitForMultipleObjects, PeekMessageW,
    PostMessageW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW, SetTimer,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, TranslateMessage, GWLP_USERDATA, HTCLIENT,
    HTTRANSPARENT, IDC_ARROW, MSG, PM_REMOVE, QS_ALLINPUT, SWP_NOACTIVATE, SWP_NOSIZE,
    SWP_NOZORDER, SW_HIDE, SW_SHOWNOACTIVATE, WM_CANCELMODE, WM_CAPTURECHANGED, WM_CLOSE,
    WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_DROPFILES, WM_HOTKEY, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCHITTEST,
    WM_RBUTTONDOWN, WM_RBUTTONUP, WM_TIMER, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use media::{MediaCmd, MediaWorker, WM_APP_WORKER_UPDATE};
use renderer::D2DRenderer;
use settings::Settings;
use state::{
    clean_clipboard_whitespace, tab_capsule_metrics, AmbientTheme, BorderStyle, ExpandedTab,
    FileLockStatus, GlassSkin, HitAction, HudKind, IslandAppState, IslandMode, PomodoroEngine,
    RectF, Rgba, CLIP_VISIBLE_ROWS, COMPACT_H, COMPACT_W, MIXER_VISIBLE_ROWS, PILL_TOP_Y, WIN_H,
    WIN_W,
};
use system::{
    clipboard_sequence_number, copy_files_to_clipboard_seq, find_file_locks,
    focus_app_window_by_name, format_local_clock, harden_dll_search_path, is_caps_lock_on,
    is_dangerous_executable_path, is_primary_monitor_fullscreen, launch_screen_snip,
    monitor_dock_metrics, open_path_shell, play_gentle_chime, read_battery,
    read_clipboard_text_if_safe, read_display_brightness, reveal_in_explorer, set_keep_awake,
    start_file_drag_out, trim_working_set, write_clipboard_text_seq, TrayIcon, CMD_AUTO_FS,
    CMD_BORDER_BASE, CMD_ECO_IDLE, CMD_EXIT, CMD_EXPAND, CMD_GPU_HW, CMD_HIDE_10S, CMD_HOVER,
    CMD_KEEP_AWAKE, CMD_POWER, CMD_SHORTCUT, CMD_SKIN_BASE, CMD_SNAP_CENTER, CMD_SNAP_LEFT,
    CMD_SNAP_RIGHT, CMD_STARTUP, CMD_THEME_BASE, IDM_QUICK_HUD, IDM_SMART_TAB, WM_TRAYICON,
};

const HOTKEY_EXPAND_ID: i32 = 0x5249;
const HOTKEY_POWER_ID: i32 = 0x524A;
const TIMER_TICK_ID: usize = 1;
const TIMER_TRIM_ID: usize = 2;
const TIMER_REST_TRIM_ID: usize = 3;
const REST_TRIM_DELAY_MS: u32 = 8000;
const ACTIVE_TICK_MS: u32 = 1000;
const ECO_TICK_MS: u32 = 10_000;
const WM_APP_TOGGLE_POWER: u32 = 0x8000 + 0x52;
const WM_APP_FILE_LOCKS_DONE: u32 = 0x8000 + 0x53;
const WM_CLIPBOARDUPDATE_MSG: u32 = 0x031D;
const WM_MOUSELEAVE_MSG: u32 = 0x02A3;

const WM_LBUTTONUP_TRAY: u32 = 0x0202;
const WM_LBUTTONDBLCLK_TRAY: u32 = 0x0203;
const WM_RBUTTONUP_TRAY: u32 = 0x0205;
const WM_CONTEXTMENU_TRAY: u32 = 0x007B;

#[derive(Clone, Debug)]
enum AppEvent {
    WorkerUpdate,
    TogglePower,
    HotkeyExpand,
    TimerTick,
    TrimOnce,
    RestTrim,
    FileLocksDone,
    DisplayChanged,
    DpiChanged(u32),
    TrayLeftClick,
    ShowContextMenu,
    LeftDown(f32, f32),
    MouseMove(f32, f32, bool),
    MouseLeave,
    CancelDrag,
    LeftUp(f32, f32, bool),
    RightUp(f32, f32, bool),
    MiddleClick(f32, f32),
    Wheel(f32, f32, i16, bool),
    KeyDown(u32),
    DropFiles(Vec<String>),
    ClipboardChanged,
    RecreateTray,
    Quit,
}

const MAX_BRIDGE_EVENTS: usize = 256;

struct WindowBridge {
    events: RefCell<Vec<AppEvent>>,
    pill_rect_dip: Cell<RectF>,
    dpi: Cell<u32>,
    crop_left_px: Cell<i32>,
    tracking_mouse_leave: Cell<bool>,
    releasing_capture: Cell<bool>,
    in_modal_loop: Cell<bool>,
    rbutton_down: Cell<bool>,
    last_tray_click: Cell<Option<Instant>>,
    taskbar_created_msg: Cell<u32>,
}

struct ModalLoopGuard<'a>(&'a Cell<bool>);

impl<'a> ModalLoopGuard<'a> {
    fn enter(flag: &'a Cell<bool>) -> Self {
        flag.set(true);
        Self(flag)
    }
}

impl Drop for ModalLoopGuard<'_> {
    fn drop(&mut self) {
        self.0.set(false);
    }
}

impl WindowBridge {
    fn new(dpi: u32, taskbar_created_msg: u32) -> Self {
        Self {
            events: RefCell::new(Vec::with_capacity(16)),
            pill_rect_dip: Cell::new(RectF::new(164.0, 0.0, 212.0, 30.0)),
            dpi: Cell::new(dpi.max(96)),
            crop_left_px: Cell::new(0),
            tracking_mouse_leave: Cell::new(false),
            releasing_capture: Cell::new(false),
            in_modal_loop: Cell::new(false),
            rbutton_down: Cell::new(false),
            last_tray_click: Cell::new(None),
            taskbar_created_msg: Cell::new(taskbar_created_msg),
        }
    }

    fn push(&self, ev: AppEvent) {
        if self.in_modal_loop.get()
            && matches!(
                ev,
                AppEvent::LeftDown(_, _)
                    | AppEvent::MouseMove(_, _, _)
                    | AppEvent::MouseLeave
                    | AppEvent::LeftUp(_, _, _)
                    | AppEvent::RightUp(_, _, _)
                    | AppEvent::MiddleClick(_, _)
                    | AppEvent::Wheel(_, _, _, _)
                    | AppEvent::KeyDown(_)
                    | AppEvent::DropFiles(_)
                    | AppEvent::TrayLeftClick
                    | AppEvent::ShowContextMenu
            )
        {
            return;
        }
        let mut q = self.events.borrow_mut();
        if q.len() >= MAX_BRIDGE_EVENTS {
            if matches!(ev, AppEvent::Quit) {
                q.pop();
                q.push(ev);
            }
            return;
        }
        q.push(ev);
    }

    fn drain(&self) -> Vec<AppEvent> {
        std::mem::take(&mut *self.events.borrow_mut())
    }
}

fn get_bridge<'a>(hwnd: HWND) -> Option<&'a WindowBridge> {
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowBridge };
    if ptr.is_null() {
        None
    } else {
        Some(unsafe { &*ptr })
    }
}

fn loword_i16(l: LPARAM) -> i16 {
    (l.0 & 0xFFFF) as u16 as i16
}

fn hiword_i16(l: LPARAM) -> i16 {
    ((l.0 >> 16) & 0xFFFF) as u16 as i16
}

fn client_lparam_to_dip(b: &WindowBridge, lparam: LPARAM) -> (f32, f32) {
    let scale = b.dpi.get() as f32 / 96.0;
    let x = (loword_i16(lparam) as i32 + b.crop_left_px.get()) as f32 / scale;
    let y = hiword_i16(lparam) as f32 / scale;
    (x, y)
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let bridge = get_bridge(hwnd);

    match msg {
        WM_NCHITTEST => {
            if let Some(b) = bridge {
                let mut pt = POINT {
                    x: loword_i16(lparam) as i32,
                    y: hiword_i16(lparam) as i32,
                };
                let _ = ScreenToClient(hwnd, &mut pt);
                let scale = b.dpi.get() as f32 / 96.0;
                let dx = (pt.x + b.crop_left_px.get()) as f32 / scale;
                let dy = pt.y as f32 / scale;
                let r = b.pill_rect_dip.get();
                if dx >= r.x - 2.0 && dx <= r.right() + 2.0 && dy >= 0.0 && dy <= r.bottom() + 2.0 {
                    return LRESULT(HTCLIENT as isize);
                }
            }
            LRESULT(HTTRANSPARENT as isize)
        }
        WM_LBUTTONDOWN => {
            if let Some(b) = bridge {
                let (x, y) = client_lparam_to_dip(b, lparam);
                let _ = SetCapture(hwnd);
                b.push(AppEvent::LeftDown(x, y));
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            if let Some(b) = bridge {
                if !b.tracking_mouse_leave.get() {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    if TrackMouseEvent(&mut tme).is_ok() {
                        b.tracking_mouse_leave.set(true);
                    }
                }
                let (x, y) = client_lparam_to_dip(b, lparam);
                let down = (wparam.0 & 0x0001) != 0; // MK_LBUTTON
                b.push(AppEvent::MouseMove(x, y, down));
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE_MSG => {
            if let Some(b) = bridge {
                b.tracking_mouse_leave.set(false);
                b.push(AppEvent::MouseLeave);
            }
            LRESULT(0)
        }
        WM_CAPTURECHANGED | WM_CANCELMODE => {
            if let Some(b) = bridge {
                let self_gain = msg == WM_CAPTURECHANGED && lparam.0 == hwnd.0 as isize;
                if !self_gain {
                    b.rbutton_down.set(false);
                }
                if !b.releasing_capture.get() && !self_gain {
                    b.push(AppEvent::CancelDrag);
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            if let Some(b) = bridge {
                let (x, y) = client_lparam_to_dip(b, lparam);
                let shift = (wparam.0 & 0x0004) != 0; // MK_SHIFT
                b.push(AppEvent::LeftUp(x, y, shift));
                b.releasing_capture.set(true);
            }
            let _ = ReleaseCapture();
            if let Some(b) = bridge {
                b.releasing_capture.set(false);
            }
            LRESULT(0)
        }
        WM_RBUTTONDOWN => {
            if let Some(b) = bridge {
                b.rbutton_down.set(true);
            }
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            if let Some(b) = bridge {
                if b.rbutton_down.replace(false) {
                    let (x, y) = client_lparam_to_dip(b, lparam);
                    let shift = (wparam.0 & 0x0004) != 0;
                    b.push(AppEvent::RightUp(x, y, shift));
                }
            }
            LRESULT(0)
        }
        WM_MBUTTONUP => {
            if let Some(b) = bridge {
                let (x, y) = client_lparam_to_dip(b, lparam);
                b.push(AppEvent::MiddleClick(x, y));
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            if let Some(b) = bridge {
                let mut pt = POINT {
                    x: loword_i16(lparam) as i32,
                    y: hiword_i16(lparam) as i32,
                };
                let _ = ScreenToClient(hwnd, &mut pt);
                let scale = b.dpi.get() as f32 / 96.0;
                let x = (pt.x + b.crop_left_px.get()) as f32 / scale;
                let y = pt.y as f32 / scale;
                let delta = ((wparam.0 >> 16) & 0xFFFF) as u16 as i16;
                let shift = (wparam.0 & 0x0004) != 0; // MK_SHIFT
                b.push(AppEvent::Wheel(x, y, delta, shift));
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if let Some(b) = bridge {
                b.push(AppEvent::KeyDown(wparam.0 as u32));
            }
            LRESULT(0)
        }
        WM_DROPFILES => {
            let hdrop = HDROP(wparam.0 as *mut _);
            let count = DragQueryFileW(hdrop, 0xFFFF_FFFF, None).min(32);
            let mut paths = Vec::with_capacity(count as usize);
            for i in 0..count {
                let len = DragQueryFileW(hdrop, i, None);
                if len > 0 && len <= 32_768 {
                    let mut buf = vec![0u16; (len + 1) as usize];
                    let got = DragQueryFileW(hdrop, i, Some(&mut buf));
                    if got > 0 {
                        let n = (got as usize).min(buf.len());
                        paths.push(String::from_utf16_lossy(&buf[..n]));
                    }
                }
            }
            DragFinish(hdrop);
            if let Some(b) = bridge {
                b.push(AppEvent::DropFiles(paths));
            }
            LRESULT(0)
        }
        WM_HOTKEY => {
            if let Some(b) = bridge {
                let id = wparam.0 as i32;
                if id == HOTKEY_EXPAND_ID {
                    b.push(AppEvent::HotkeyExpand);
                } else if id == HOTKEY_POWER_ID {
                    b.push(AppEvent::TogglePower);
                }
            }
            LRESULT(0)
        }
        WM_TRAYICON => {
            if let Some(b) = bridge {
                let ev = (lparam.0 & 0xFFFF) as u32;
                if ev == WM_LBUTTONUP_TRAY || ev == WM_LBUTTONDBLCLK_TRAY {
                    let now = Instant::now();
                    let allow = match b.last_tray_click.get() {
                        Some(prev) => now.duration_since(prev) >= Duration::from_millis(220),
                        None => true,
                    };
                    if allow {
                        b.last_tray_click.set(Some(now));
                        b.push(AppEvent::TrayLeftClick);
                    }
                } else if ev == WM_RBUTTONUP_TRAY || ev == WM_CONTEXTMENU_TRAY {
                    b.push(AppEvent::ShowContextMenu);
                }
            }
            LRESULT(0)
        }
        WM_TIMER => {
            if let Some(b) = bridge {
                if wparam.0 == TIMER_TICK_ID {
                    b.push(AppEvent::TimerTick);
                } else if wparam.0 == TIMER_TRIM_ID {
                    let _ = KillTimer(hwnd, TIMER_TRIM_ID);
                    b.push(AppEvent::TrimOnce);
                } else if wparam.0 == TIMER_REST_TRIM_ID {
                    let _ = KillTimer(hwnd, TIMER_REST_TRIM_ID);
                    b.push(AppEvent::RestTrim);
                }
            }
            LRESULT(0)
        }
        WM_DISPLAYCHANGE => {
            if let Some(b) = bridge {
                b.push(AppEvent::DisplayChanged);
            }
            LRESULT(0)
        }
        WM_DPICHANGED => {
            if let Some(b) = bridge {
                let new_dpi = (wparam.0 & 0xFFFF) as u32;
                b.dpi.set(new_dpi.max(96));
                b.push(AppEvent::DpiChanged(new_dpi.max(96)));
            }
            LRESULT(0)
        }
        WM_APP_WORKER_UPDATE => {
            if let Some(b) = bridge {
                b.push(AppEvent::WorkerUpdate);
            }
            LRESULT(0)
        }
        WM_APP_TOGGLE_POWER => {
            if let Some(b) = bridge {
                b.push(AppEvent::TogglePower);
            }
            LRESULT(0)
        }
        WM_APP_FILE_LOCKS_DONE => {
            if let Some(b) = bridge {
                b.push(AppEvent::FileLocksDone);
            }
            LRESULT(0)
        }
        WM_CLIPBOARDUPDATE_MSG => {
            if let Some(b) = bridge {
                b.push(AppEvent::ClipboardChanged);
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            if let Some(b) = bridge {
                b.push(AppEvent::Quit);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            if let Some(b) = bridge {
                b.push(AppEvent::Quit);
            }
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => {
            if let Some(b) = bridge {
                let tb = b.taskbar_created_msg.get();
                if tb != 0 && msg == tb {
                    b.push(AppEvent::RecreateTray);
                    return LRESULT(0);
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
    }
}

fn apply_window_bounds(
    hwnd: HWND,
    dpi: u32,
    offset_dip: f32,
    tight_compact: bool,
    shrink_swapchain: bool,
    renderer: &mut D2DRenderer,
    bridge: &WindowBridge,
) -> (f32, u32, u32) {
    let scale = dpi as f32 / 96.0;
    let (mon_left_px, mon_w_px, top_y_px) = monitor_dock_metrics(hwnd);
    let full_w_px = (WIN_W * scale).ceil() as i32;
    let full_h_px = (WIN_H * scale).ceil() as i32;
    let max_off_dip = ((mon_w_px as f32 / scale - WIN_W) * 0.5).max(0.0);
    let clamped_off = offset_dip.clamp(-max_off_dip, max_off_dip);
    let full_x_px =
        mon_left_px + ((mon_w_px - full_w_px) as f32 * 0.5 + clamped_off * scale).round() as i32;

    if tight_compact {
        let crop_left_px = (((WIN_W - COMPACT_W) * 0.5 - 12.0) * scale).floor().max(0.0) as i32;
        let w_px = ((COMPACT_W + 24.0) * scale).ceil() as i32;
        let h_px = ((PILL_TOP_Y + COMPACT_H + 9.0) * scale).ceil() as i32;
        bridge.crop_left_px.set(crop_left_px);
        let cur_sz = renderer.surface_size();
        if !shrink_swapchain && cur_sz == Some((full_w_px as u32, full_h_px as u32)) {
            renderer.set_visual_offset_x(-(crop_left_px as f32), true);
            unsafe {
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    full_x_px + crop_left_px,
                    top_y_px,
                    w_px,
                    h_px,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            (clamped_off, full_w_px as u32, full_h_px as u32)
        } else {
            renderer.set_visual_offset_x(0.0, true);
            let _ = renderer.resize_surface(w_px as u32, h_px as u32);
            unsafe {
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    full_x_px + crop_left_px,
                    top_y_px,
                    w_px,
                    h_px,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            (clamped_off, w_px as u32, h_px as u32)
        }
    } else {
        bridge.crop_left_px.set(0);
        renderer.set_visual_offset_x(0.0, true);
        let _ = renderer.resize_surface(full_w_px as u32, full_h_px as u32);
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                None,
                full_x_px,
                top_y_px,
                full_w_px,
                full_h_px,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
        (clamped_off, full_w_px as u32, full_h_px as u32)
    }
}

fn draw_crop_left_dip(
    dpi: u32,
    tight_compact: bool,
    renderer: &D2DRenderer,
    bridge: &WindowBridge,
) -> f32 {
    let scale = dpi as f32 / 96.0;
    let full_w_px = (WIN_W * scale).ceil() as u32;
    let full_h_px = (WIN_H * scale).ceil() as u32;
    if tight_compact && renderer.surface_size() == Some((full_w_px, full_h_px)) {
        0.0
    } else {
        bridge.crop_left_px.get() as f32 / scale
    }
}

fn move_window_x_only(hwnd: HWND, dpi: u32, offset_dip: f32, bridge: &WindowBridge) -> f32 {
    let scale = dpi as f32 / 96.0;
    let (mon_left_px, mon_w_px, top_y_px) = monitor_dock_metrics(hwnd);
    let full_w_px = (WIN_W * scale).ceil() as i32;
    let max_off_dip = ((mon_w_px as f32 / scale - WIN_W) * 0.5).max(0.0);
    let clamped_off = offset_dip.clamp(-max_off_dip, max_off_dip);
    let full_x_px =
        mon_left_px + ((mon_w_px - full_w_px) as f32 * 0.5 + clamped_off * scale).round() as i32;
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            None,
            full_x_px + bridge.crop_left_px.get(),
            top_y_px,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
    clamped_off
}

fn tray_tooltip(enabled: bool) -> &'static str {
    if enabled {
        "Dynamic Island (Rust): Đang BẬT (Ctrl+Shift+D để tắt)"
    } else {
        "Dynamic Island (Rust): Đang TẮT - 0% CPU (Bấm để bật)"
    }
}

fn resync_hud_baselines(
    last_caps_lock: &mut bool,
    last_brightness: &mut Option<u8>,
    brightness_supported: &mut bool,
) {
    *last_caps_lock = is_caps_lock_on();
    if let Some(b) = read_display_brightness() {
        *last_brightness = Some(b);
        *brightness_supported = true;
    }
}

fn save_all_settings(data_dir: &std::path::Path, state: &IslandAppState) {
    let s = Settings {
        theme: state.theme,
        skin: state.skin,
        border_style: state.border_style,
        active_tab: state.active_tab,
        pomo_minutes: state.pomodoro.preset_minutes,
        clip_paused: state.clip_history.paused,
        keep_awake: state.keep_awake,
        horizontal_offset_dip: state.horizontal_offset_dip,
        auto_hide_fullscreen: state.auto_hide_fullscreen,
        hover_to_expand: state.hover_to_expand,
        quick_hud_enabled: state.quick_hud_enabled,
        smart_tab: state.smart_tab,
        use_gpu_hw: state.use_gpu_hw,
        eco_idle: state.eco_idle,
        is_enabled: state.is_enabled,
    };
    settings::save_settings(&settings::settings_path(data_dir), &s);
}

fn main() {
    harden_dll_search_path();
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    // Single-instance mutex + named toggle Event so re-running .exe / shortcut toggles BẬT <-> TẮT
    let mutex_name = w!("Local\\DynamicIslandRust_SingleInstance");
    let event_name = w!("Local\\DynamicIslandRust_ToggleEvent");
    let _mutex = unsafe { CreateMutexW(None, true, mutex_name) };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        if let Ok(evt) = unsafe { OpenEventW(EVENT_MODIFY_STATE, false, event_name) } {
            unsafe {
                let _ = SetEvent(evt);
                let _ = CloseHandle(evt);
            }
        }
        return;
    }

    let toggle_event = unsafe { CreateEventW(None, false, false, event_name).ok() };
    let frame_timer = unsafe {
        CreateWaitableTimerExW(
            None,
            PCWSTR::null(),
            CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
            TIMER_ALL_ACCESS.0,
        )
        .ok()
    };

    let ole_init_ok = unsafe { OleInitialize(None).is_ok() };

    let data_dir = settings::get_data_dir();
    let cfg = settings::load_settings(&settings::settings_path(&data_dir));
    let is_autostart = std::env::args().any(|a| a.eq_ignore_ascii_case("--autostart"));

    let mut state = IslandAppState::new();
    state.theme = cfg.theme;
    state.skin = cfg.skin;
    state.border_style = cfg.border_style;
    state.active_tab = cfg.active_tab;
    let (tx, tw) = tab_capsule_metrics(state.active_tab);
    state.tab_capsule_x.snap(tx);
    state.tab_capsule_w.snap(tw);
    state
        .pomodoro
        .set_preset(cfg.pomo_minutes, PomodoroEngine::label_for_minutes(cfg.pomo_minutes));
    state.clip_history.paused = cfg.clip_paused;
    state.keep_awake = cfg.keep_awake;
    if state.keep_awake {
        set_keep_awake(true);
    }
    state.horizontal_offset_dip = cfg.horizontal_offset_dip;
    state.auto_hide_fullscreen = cfg.auto_hide_fullscreen;
    state.hover_to_expand = cfg.hover_to_expand;
    state.quick_hud_enabled = cfg.quick_hud_enabled;
    state.smart_tab = cfg.smart_tab;
    state.use_gpu_hw = cfg.use_gpu_hw;
    state.eco_idle = cfg.eco_idle;
    state.is_enabled = if is_autostart { cfg.is_enabled } else { true };
    state.clock_text = format_local_clock();
    state.battery = read_battery();
    state.startup_enabled = settings::startup_is_enabled();
    state.desktop_shortcut_exists = settings::has_desktop_shortcut();

    let saved_shelf = settings::load_shelf_paths(&settings::shelf_path(&data_dir));
    if !saved_shelf.is_empty() {
        state.shelf.add_paths(&saved_shelf);
    }

    let hinstance = unsafe { GetModuleHandleW(None).unwrap_or_default() };
    let class_name = w!("DynamicIslandRustWnd");
    let wc = WNDCLASSW {
        lpfnWndProc: Some(wnd_proc),
        hInstance: hinstance.into(),
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() },
        lpszClassName: class_name,
        ..Default::default()
    };
    unsafe {
        RegisterClassW(&wc);
    }

    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class_name,
            w!("Dynamic Island Rust"),
            WS_POPUP,
            0,
            0,
            WIN_W as i32,
            WIN_H as i32,
            None,
            None,
            hinstance,
            None,
        )
        .expect("Failed to create overlay HWND")
    };

    let dpi = unsafe { GetDpiForWindow(hwnd).max(96) };
    let taskbar_created_msg = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    let bridge = Box::new(WindowBridge::new(dpi, taskbar_created_msg));
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, (&*bridge as *const WindowBridge) as isize);
        DragAcceptFiles(hwnd, true);
        let _ = AddClipboardFormatListener(hwnd);
    }

    // Spawn tiny waiter thread for IPC toggle event
    if let Some(evt) = toggle_event {
        let evt_raw = evt.0 as isize;
        let hwnd_raw = hwnd.0 as isize;
        std::thread::spawn(move || loop {
            let h = windows::Win32::Foundation::HANDLE(evt_raw as *mut _);
            let wait = unsafe { WaitForSingleObject(h, INFINITE) };
            if wait.0 != 0 {
                break;
            }
            unsafe {
                let _ = PostMessageW(
                    HWND(hwnd_raw as *mut _),
                    WM_APP_TOGGLE_POWER,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        });
    }

    // Register global hotkeys: Ctrl+Shift+Space (expand) & Ctrl+Shift+D (power toggle)
    let mod_flags = MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT;
    unsafe {
        let _ = RegisterHotKey(hwnd, HOTKEY_EXPAND_ID, mod_flags, 0x20); // VK_SPACE
        let _ = RegisterHotKey(hwnd, HOTKEY_POWER_ID, mod_flags, 0x44); // VK_D
    }

    let mut tray = TrayIcon::new(hwnd, tray_tooltip(state.is_enabled));
    let worker = MediaWorker::start(hwnd, !state.is_enabled);
    let file_lock_results: Arc<Mutex<(u64, Vec<(String, FileLockStatus)>)>> =
        Arc::new(Mutex::new((0, Vec::new())));
    let mut renderer = D2DRenderer::new();
    let mut hits: Vec<(RectF, HitAction)> = Vec::with_capacity(40);
    let mut is_tight_window = true;
    let mut tick_period_ms: u32 = ACTIVE_TICK_MS;

    let (clamped_off, init_w, init_h) = apply_window_bounds(
        hwnd,
        dpi,
        state.horizontal_offset_dip,
        is_tight_window,
        true,
        &mut renderer,
        &bridge,
    );
    state.horizontal_offset_dip = clamped_off;
    let mut surf_px = (init_w, init_h);

    if state.is_enabled {
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let _ = SetTimer(hwnd, TIMER_TICK_ID, ACTIVE_TICK_MS, None);
            let _ = SetTimer(hwnd, TIMER_TRIM_ID, 3000, None);
        }
        let _ = renderer.ensure_ready(hwnd, dpi as f32, state.use_gpu_hw, surf_px.0, surf_px.1);
        let crop_left_dip = draw_crop_left_dip(dpi, is_tight_window, &renderer, &bridge);
        let _ = renderer.render(&state, &mut hits, crop_left_dip);
        bridge.pill_rect_dip.set(state.current_pill_rect().0);
    } else {
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
        trim_working_set();
    }

    // Pointer drag & interaction state
    let mut pointer_down = false;
    let mut dragging_pill = false;
    let mut dragging_vol = false;
    let mut dragging_seek = false;
    let mut dragging_app_pid: Option<u32> = None;
    let mut down_hit: Option<HitAction> = None;
    let mut last_self_clip_seq: Option<u32> = None;
    let mut last_media_gen: u64 = 0;
    let mut last_focus_seq: u64 = 0;
    let mut last_eco_sent = false;
    let mut last_clip_tab_active = false;
    let mut last_focus_tab_active = false;
    let mut last_mode = state.mode;
    let mut rest_trim_armed = false;
    let mut down_screen_x = 0i32;
    let mut down_start_offset = 0.0f32;
    let mut down_local = (0.0f32, 0.0f32);
    let mut last_charging = state.battery.is_charging;
    let mut prev_enabled = state.is_enabled;
    let mut last_caps_lock = is_caps_lock_on();
    let mut last_brightness: Option<u8> = read_display_brightness();
    let mut brightness_supported = last_brightness.is_some();
    let mut brightness_retry_ticks: u32 = 0;
    let mut wireless_init_done = false;
    let mut last_frame_time = Instant::now();
    let mut next_frame_at = Instant::now() + Duration::from_millis(50);
    let mut dirty = true;
    let mut hover_dirty = false;
    let mut running = true;

    let set_power = |enabled: bool,
                     state: &mut IslandAppState,
                     renderer: &mut D2DRenderer,
                     worker: &MediaWorker,
                     tray: &TrayIcon,
                     bridge: &WindowBridge,
                     is_tight: &mut bool,
                     surf_px: &mut (u32, u32),
                     tick_ms: &mut u32,
                     show_hud: bool| {
        state.is_enabled = enabled;
        tray.update_tooltip(tray_tooltip(enabled));
        if !enabled {
            unsafe {
                let _ = KillTimer(hwnd, TIMER_TICK_ID);
                let _ = KillTimer(hwnd, TIMER_TRIM_ID);
                let _ = KillTimer(hwnd, TIMER_REST_TRIM_ID);
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
            worker.send(MediaCmd::SetPaused(true));
            renderer.suspend();
            state.collapse();
            save_all_settings(&data_dir, state);
            trim_working_set();
        } else {
            state.temp_hide_until = None;
            state.is_fullscreen_hidden = false;
            state.clock_text = format_local_clock();
            state.battery = read_battery();
            if show_hud {
                state.trigger_hud(
                    HudKind::Tool,
                    "Đã BẬT Dynamic Island",
                    "Ctrl+Shift+D",
                    1.0,
                    1.7,
                    Rgba::new(52, 211, 153, 1.0),
                );
            }
            let want_tight = state.mode == IslandMode::Compact && state.geometry_settled();
            *is_tight = want_tight;
            let (off, sw, sh) = apply_window_bounds(
                hwnd,
                bridge.dpi.get(),
                state.horizontal_offset_dip,
                want_tight,
                true,
                renderer,
                bridge,
            );
            state.horizontal_offset_dip = off;
            *surf_px = (sw, sh);
            *tick_ms = ACTIVE_TICK_MS;
            unsafe {
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                let _ = SetTimer(hwnd, TIMER_TICK_ID, ACTIVE_TICK_MS, None);
                let _ = SetTimer(hwnd, TIMER_TRIM_ID, 3000, None);
            }
            worker.send(MediaCmd::SetPaused(false));
            let _ = renderer.ensure_ready(hwnd, bridge.dpi.get() as f32, state.use_gpu_hw, sw, sh);
            save_all_settings(&data_dir, state);
        }
    };

    while running {
        let morphing = state.is_enabled
            && !state.is_fullscreen_hidden
            && state.temp_hide_until.is_none()
            && !state.geometry_settled();
        let active_anim = state.is_enabled && state.needs_continuous_frame();
        let resting_compact = state.mode == IslandMode::Compact
            && state.geometry_settled()
            && !state.has_active_ripples()
            && state.hover_point.is_none();
        let want_vsync = state.is_enabled
            && !state.is_fullscreen_hidden
            && state.temp_hide_until.is_none()
            && (morphing || ((active_anim || hover_dirty) && !resting_compact));
        let mut frame_due = false;

        if want_vsync && !dirty {
            if unsafe { DwmFlush() }.is_err() {
                if let Some(t) = frame_timer {
                    let due_100ns: i64 = -166_667;
                    unsafe {
                        let _ = SetWaitableTimer(t, &due_100ns, 0, None, None, false);
                        let _ = MsgWaitForMultipleObjects(Some(&[t]), false, 50, QS_ALLINPUT);
                    }
                }
            }
            let mut msg = MSG::default();
            while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() } {
                if msg.message == 0x0012 {
                    running = false;
                    break;
                }
                unsafe {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            frame_due = true;
        } else if (active_anim || hover_dirty) && !dirty {
            let now = Instant::now();
            if now < next_frame_at {
                let wait_us = next_frame_at
                    .duration_since(now)
                    .as_micros()
                    .clamp(500, 40_000) as i64;
                if let Some(t) = frame_timer {
                    let due_100ns: i64 = -(wait_us * 10);
                    unsafe {
                        let _ = SetWaitableTimer(t, &due_100ns, 0, None, None, false);
                        let _ = MsgWaitForMultipleObjects(Some(&[t]), false, 100, QS_ALLINPUT);
                    }
                } else {
                    unsafe {
                        let _ = MsgWaitForMultipleObjects(
                            None,
                            false,
                            (wait_us / 1000).max(1) as u32,
                            QS_ALLINPUT,
                        );
                    }
                }
            }
            let mut msg = MSG::default();
            while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() } {
                if msg.message == 0x0012 {
                    running = false;
                    break;
                }
                unsafe {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        } else if !dirty && !hover_dirty {
            // Pure blocking wait when idle or Standby OFF -> 0.000% CPU!
            let mut msg = MSG::default();
            let ret = unsafe { GetMessageW(&mut msg, None, 0, 0) };
            if ret.0 <= 0 {
                break;
            }
            last_frame_time = Instant::now() - Duration::from_millis(16);
            next_frame_at = Instant::now();
            unsafe {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() } {
                if msg.message == 0x0012 {
                    running = false;
                    break;
                }
                unsafe {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        } else {
            let mut msg = MSG::default();
            while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() } {
                if msg.message == 0x0012 {
                    running = false;
                    break;
                }
                unsafe {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }

        if !running {
            break;
        }

        let mut open_context_menu = false;

        for ev in bridge.drain() {
            match ev {
                AppEvent::Quit => running = false,
                AppEvent::RecreateTray => {
                    tray.add(tray_tooltip(state.is_enabled));
                }
                AppEvent::CancelDrag => {
                    pointer_down = false;
                    dragging_pill = false;
                    dragging_vol = false;
                    dragging_seek = false;
                    dragging_app_pid = None;
                    down_hit = None;
                }
                AppEvent::ClipboardChanged => {
                    let seq = clipboard_sequence_number();
                    if last_self_clip_seq == Some(seq) {
                        continue;
                    }
                    last_self_clip_seq = None;
                    if !state.clip_history.paused {
                        if let Some(txt) = read_clipboard_text_if_safe(hwnd) {
                            let added = state.clip_history.push_text(&txt, &format_local_clock());
                            if added
                                && state.mode == IslandMode::Expanded
                                && state.active_tab == ExpandedTab::Clip
                            {
                                dirty = true;
                            }
                        }
                    }
                }
                AppEvent::WorkerUpdate => {
                    let (snap, ext_vol, dev_switched) = worker.take_snapshot();
                    let vol_changed = snap.volume_initialized
                        && (snap.volume_percent != state.volume_percent
                            || snap.is_muted != state.is_muted);
                    let dev_name_changed = snap.audio_device_name != state.audio_device_name;
                    let media_gen_changed = snap.media_generation != last_media_gen;
                    let prev_art_id = state.media.art.as_ref().map(|a| a.id).unwrap_or(0);
                    let next_art_id = snap.media.art.as_ref().map(|a| a.id).unwrap_or(0);
                    let compact_media_changed = snap.media.has_media != state.media.has_media
                        || snap.media.is_playing != state.media.is_playing
                        || snap.media.title != state.media.title
                        || next_art_id != prev_art_id;
                    let expanded_music_detail_changed = snap.media.artist != state.media.artist
                        || snap.media.pos_text != state.media.pos_text
                        || snap.media.dur_text != state.media.dur_text
                        || (snap.media.progress - state.media.progress).abs() > 0.002;
                    let wireless_changed = snap.wireless_devices != state.wireless_devices;
                    let apps_changed = snap.app_sessions != state.app_sessions;

                    last_media_gen = snap.media_generation;
                    if !dragging_vol {
                        state.volume_percent = snap.volume_percent;
                        state.is_muted = snap.is_muted;
                    }
                    state.audio_device_name = snap.audio_device_name;
                    if dragging_seek {
                        let kept_prog = state.media.progress;
                        let kept_pos = state.media.pos_text.clone();
                        state.media = snap.media;
                        state.media.progress = kept_prog;
                        state.media.pos_text = kept_pos;
                    } else {
                        state.media = snap.media;
                    }
                    let dragged_override = dragging_app_pid.and_then(|dpid| {
                        state
                            .app_sessions
                            .iter()
                            .find(|s| s.pid == dpid)
                            .map(|s| (dpid, s.volume_percent, s.is_muted))
                    });
                    state.app_sessions = snap.app_sessions;
                    if let Some((dpid, vol, muted)) = dragged_override {
                        if let Some(s) = state.app_sessions.iter_mut().find(|s| s.pid == dpid) {
                            s.volume_percent = vol;
                            s.is_muted = muted;
                        }
                    }
                    state.clamp_mixer_scroll();

                    if dev_switched && state.is_enabled && state.quick_hud_enabled && !state.audio_device_name.is_empty() {
                        state.trigger_hud(
                            HudKind::Volume,
                            "Thiết bị âm thanh",
                            state.audio_device_name.clone(),
                            1.0,
                            2.2,
                            Rgba::new(56, 189, 248, 1.0),
                        );
                        state.wake_activity();
                        dirty = true;
                    } else if ext_vol && vol_changed && !dragging_vol && state.is_enabled && state.quick_hud_enabled {
                        let lbl = if state.is_muted {
                            "Đã tắt tiếng"
                        } else {
                            "Âm lượng"
                        };
                        let vtxt = if state.is_muted {
                            "Tắt".to_string()
                        } else {
                            format!("{}%", state.volume_percent)
                        };
                        let prog = if state.is_muted {
                            0.0
                        } else {
                            state.volume_percent as f32 / 100.0
                        };
                        state.trigger_hud(
                            HudKind::Volume,
                            lbl,
                            vtxt,
                            prog,
                            2.0,
                            Rgba::new(56, 189, 248, 1.0),
                        );
                        state.wake_activity();
                        dirty = true;
                    }

                    if snap.wireless_probe_done {
                        if wireless_init_done && state.is_enabled {
                            if let Some(dev) = snap.wireless_devices.iter().find(|d| {
                                matches!(
                                    d.kind,
                                    state::WirelessKind::Mouse | state::WirelessKind::Keyboard
                                ) && !state.wireless_devices.iter().any(|old| {
                                    old.kind == d.kind && old.name.eq_ignore_ascii_case(&d.name)
                                })
                            }) {
                                let col = if dev.percent <= 20 {
                                    Rgba::new(251, 113, 133, 1.0)
                                } else if dev.percent <= 40 {
                                    Rgba::new(251, 191, 36, 1.0)
                                } else {
                                    Rgba::new(52, 211, 153, 1.0)
                                };
                                state.trigger_hud(
                                    HudKind::Power,
                                    format!("Pin {}", dev.kind.short_label()),
                                    format!("{}%", dev.percent),
                                    dev.percent as f32 / 100.0,
                                    2.2,
                                    col,
                                );
                                state.wake_activity();
                            }
                        }
                        wireless_init_done = true;
                        state.wireless_devices = snap.wireless_devices;
                    }

                    let mut focus_dirty = false;
                    if snap.focus_sample_seq != 0 && snap.focus_sample_seq != last_focus_seq {
                        last_focus_seq = snap.focus_sample_seq;
                        state.cpu_percent = snap.cpu_percent;
                        state.ram_percent = snap.ram_percent;
                        state.self_ws_mb = snap.self_ws_mb;
                        state.sparkline.push(snap.cpu_percent, snap.ram_percent);
                        state.top_processes = snap.top_processes;
                        if state.mode == IslandMode::Expanded
                            && state.active_tab == ExpandedTab::Focus
                        {
                            focus_dirty = true;
                        }
                    }

                    let show_apps_dirty = apps_changed
                        && state.mode == IslandMode::Expanded
                        && state.active_tab == ExpandedTab::Clip;
                    let music_tab_dirty = (media_gen_changed && expanded_music_detail_changed
                        || dev_name_changed)
                        && state.mode == IslandMode::Expanded
                        && state.active_tab == ExpandedTab::Music;
                    if compact_media_changed {
                        if state.media.is_playing {
                            state.wake_activity();
                        }
                        dirty = true;
                    } else if vol_changed
                        || wireless_changed
                        || show_apps_dirty
                        || music_tab_dirty
                        || focus_dirty
                    {
                        dirty = true;
                    }
                }
                AppEvent::TogglePower => {
                    let next = !state.is_enabled;
                    set_power(
                        next,
                        &mut state,
                        &mut renderer,
                        &worker,
                        &tray,
                        &bridge,
                        &mut is_tight_window,
                        &mut surf_px,
                        &mut tick_period_ms,
                        next,
                    );
                    last_frame_time = Instant::now();
                    dirty = true;
                }
                AppEvent::HotkeyExpand => {
                    if !state.is_enabled {
                        set_power(
                            true,
                            &mut state,
                            &mut renderer,
                            &worker,
                            &tray,
                            &bridge,
                            &mut is_tight_window,
                            &mut surf_px,
                            &mut tick_period_ms,
                            false,
                        );
                        state.expand(None);
                    } else {
                        state.temp_hide_until = None;
                        if state.is_fullscreen_hidden {
                            state.is_fullscreen_hidden = false;
                        }
                        worker.send(MediaCmd::SetPaused(false));
                        unsafe {
                            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                        }
                        state.toggle_expand();
                    }
                    state.wake_activity();
                    dirty = true;
                }
                AppEvent::TrayLeftClick => {
                    if !state.is_enabled {
                        set_power(
                            true,
                            &mut state,
                            &mut renderer,
                            &worker,
                            &tray,
                            &bridge,
                            &mut is_tight_window,
                            &mut surf_px,
                            &mut tick_period_ms,
                            true,
                        );
                    } else {
                        state.temp_hide_until = None;
                        if state.is_fullscreen_hidden {
                            state.is_fullscreen_hidden = false;
                        }
                        worker.send(MediaCmd::SetPaused(false));
                        unsafe {
                            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                        }
                        state.toggle_expand();
                    }
                    state.wake_activity();
                    dirty = true;
                }
                AppEvent::DisplayChanged => {
                    let (off, sw, sh) = apply_window_bounds(
                        hwnd,
                        bridge.dpi.get(),
                        state.horizontal_offset_dip,
                        is_tight_window,
                        true,
                        &mut renderer,
                        &bridge,
                    );
                    state.horizontal_offset_dip = off;
                    surf_px = (sw, sh);
                    dirty = true;
                }
                AppEvent::DpiChanged(new_dpi) => {
                    // Suspend old swapchain before bounds change so we don't ResizeBuffers a doomed surface.
                    renderer.suspend();
                    let (off, sw, sh) = apply_window_bounds(
                        hwnd,
                        new_dpi,
                        state.horizontal_offset_dip,
                        is_tight_window,
                        true,
                        &mut renderer,
                        &bridge,
                    );
                    state.horizontal_offset_dip = off;
                    surf_px = (sw, sh);
                    if state.is_enabled {
                        let _ =
                            renderer.ensure_ready(hwnd, new_dpi as f32, state.use_gpu_hw, sw, sh);
                    }
                    dirty = true;
                }
                AppEvent::TrimOnce => {
                    trim_working_set();
                }
                AppEvent::RestTrim => {
                    rest_trim_armed = false;
                    if state.is_enabled
                        && !state.is_fullscreen_hidden
                        && state.temp_hide_until.is_none()
                        && state.mode == IslandMode::Compact
                        && state.geometry_settled()
                    {
                        is_tight_window = true;
                        let (off, sw, sh) = apply_window_bounds(
                            hwnd,
                            bridge.dpi.get(),
                            state.horizontal_offset_dip,
                            true,
                            true,
                            &mut renderer,
                            &bridge,
                        );
                        state.horizontal_offset_dip = off;
                        surf_px = (sw, sh);
                        if !renderer.is_active() {
                            let _ = renderer.ensure_ready(
                                hwnd,
                                bridge.dpi.get() as f32,
                                state.use_gpu_hw,
                                surf_px.0,
                                surf_px.1,
                            );
                        }
                        let crop_left_dip =
                            draw_crop_left_dip(bridge.dpi.get(), is_tight_window, &renderer, &bridge);
                        if renderer.render(&state, &mut hits, crop_left_dip).is_ok() {
                            bridge.pill_rect_dip.set(state.current_pill_rect().0);
                        }
                    }
                    if !(state.media.has_media && state.media.is_playing) {
                        renderer.trim_idle();
                    }
                    trim_working_set();
                }
                AppEvent::FileLocksDone => {
                    let (scan_gen, results) = if let Ok(mut guard) = file_lock_results.lock() {
                        (guard.0, std::mem::take(&mut guard.1))
                    } else {
                        (0, Vec::new())
                    };
                    if scan_gen == state.shelf_scan_gen {
                        for (path, status) in results {
                            if let Some(item) = state
                                .shelf
                                .items
                                .iter_mut()
                                .find(|it| it.full_path.eq_ignore_ascii_case(&path))
                            {
                                item.lock_status = status;
                            }
                        }
                        state.shelf_lock_scanning = false;
                        dirty = true;
                    }
                }
                AppEvent::MouseLeave => {
                    if state.hover_point.take().is_some() {
                        dirty = true;
                    }
                }
                AppEvent::TimerTick => {
                    if !state.is_enabled {
                        continue;
                    }
                    let mut visual_changed = false;
                    if state.hover_point.is_some() {
                        let mut pt = POINT::default();
                        unsafe {
                            let _ = GetCursorPos(&mut pt);
                        }
                        let _ = unsafe { ScreenToClient(hwnd, &mut pt) };
                        let scale = bridge.dpi.get() as f32 / 96.0;
                        let (pr, _) = state.current_pill_rect();
                        if !pr.contains(
                            (pt.x + bridge.crop_left_px.get()) as f32 / scale,
                            pt.y as f32 / scale,
                        ) {
                            state.hover_point = None;
                            visual_changed = true;
                        }
                    }
                    // Keep Pomodoro accurate (wall-clock Instant) even during 10s temp-hide.
                    if state.pomodoro.is_running {
                        visual_changed = true;
                        if state.pomodoro.sync_elapsed(Instant::now()) {
                            if state.temp_hide_until.is_some() {
                                state.temp_hide_until = None;
                                if !state.is_fullscreen_hidden {
                                    unsafe {
                                        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                                    }
                                    worker.send(MediaCmd::SetPaused(false));
                                }
                            }
                            play_gentle_chime();
                            let done_title = if state.pomodoro.is_break {
                                "Hết giờ giải lao!"
                            } else {
                                "Hoàn thành phiên học!"
                            };
                            let done_sub = format!(
                                "{} • Tổng {} phiên",
                                state.pomodoro.preset_label, state.pomodoro.completed_sessions
                            );
                            state.trigger_hud(
                                HudKind::Power,
                                done_title,
                                done_sub,
                                1.0,
                                3.4,
                                Rgba::new(251, 191, 36, 1.0),
                            );
                            state.wake_activity();
                        }
                    }

                    if let Some(until) = state.temp_hide_until {
                        if Instant::now() >= until {
                            state.temp_hide_until = None;
                            resync_hud_baselines(
                                &mut last_caps_lock,
                                &mut last_brightness,
                                &mut brightness_supported,
                            );
                            if !state.is_fullscreen_hidden {
                                unsafe {
                                    let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                                }
                                worker.send(MediaCmd::SetPaused(false));
                            }
                            state.wake_activity();
                            visual_changed = true;
                        } else {
                            continue;
                        }
                    }
                    if state.auto_hide_fullscreen {
                        let is_fs = is_primary_monitor_fullscreen(hwnd);
                        if is_fs != state.is_fullscreen_hidden {
                            state.is_fullscreen_hidden = is_fs;
                            unsafe {
                                let _ = ShowWindow(
                                    hwnd,
                                    if is_fs { SW_HIDE } else { SW_SHOWNOACTIVATE },
                                );
                            }
                            worker.send(MediaCmd::SetPaused(is_fs));
                            if !is_fs {
                                resync_hud_baselines(
                                    &mut last_caps_lock,
                                    &mut last_brightness,
                                    &mut brightness_supported,
                                );
                                state.wake_activity();
                            }
                            visual_changed = true;
                        }
                    } else if state.is_fullscreen_hidden {
                        state.is_fullscreen_hidden = false;
                        unsafe {
                            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                        }
                        worker.send(MediaCmd::SetPaused(false));
                        resync_hud_baselines(
                            &mut last_caps_lock,
                            &mut last_brightness,
                            &mut brightness_supported,
                        );
                        state.wake_activity();
                        visual_changed = true;
                    }

                    // Quick HUD baselines (CapsLock & internal LCD brightness; never false-fires on launch)
                    if !state.is_fullscreen_hidden {
                        let cur_caps = is_caps_lock_on();
                        if cur_caps != last_caps_lock {
                            last_caps_lock = cur_caps;
                            if state.quick_hud_enabled {
                                let (sub, prog, col) = if cur_caps {
                                    ("Đang BẬT", 1.0, Rgba::new(251, 191, 36, 1.0))
                                } else {
                                    ("Đã TẮT", 0.0, Rgba::new(148, 163, 184, 1.0))
                                };
                                state.trigger_hud(HudKind::KeyLock, "CapsLock", sub, prog, 1.7, col);
                                state.wake_activity();
                                visual_changed = true;
                            }
                        }

                        let probe_brightness = if brightness_supported {
                            true
                        } else {
                            brightness_retry_ticks = brightness_retry_ticks.wrapping_add(1);
                            brightness_retry_ticks % 30 == 0
                        };
                        if probe_brightness {
                            if let Some(cur_b) = read_display_brightness() {
                                brightness_supported = true;
                                if let Some(prev_b) = last_brightness {
                                    if prev_b != cur_b && state.quick_hud_enabled {
                                        state.trigger_hud(
                                            HudKind::Brightness,
                                            "Độ sáng",
                                            format!("{cur_b}%"),
                                            cur_b as f32 / 100.0,
                                            1.8,
                                            Rgba::new(251, 191, 36, 1.0),
                                        );
                                        state.wake_activity();
                                        visual_changed = true;
                                    }
                                }
                                last_brightness = Some(cur_b);
                            } else {
                                brightness_supported = false;
                            }
                        }
                    }

                    let new_clock = format_local_clock();
                    if new_clock != state.clock_text {
                        state.clock_text = new_clock;
                        visual_changed = true;
                    }
                    let bat = read_battery();
                    if bat.has_battery && bat.is_charging != last_charging {
                        last_charging = bat.is_charging;
                        let msg = if bat.is_charging {
                            "Đang sạc pin"
                        } else {
                            "Rút bộ sạc"
                        };
                        state.trigger_hud(
                            HudKind::Power,
                            msg,
                            format!("{}%", bat.percent),
                            bat.percent as f32 / 100.0,
                            2.2,
                            Rgba::new(251, 191, 36, 1.0),
                        );
                        state.wake_activity();
                        visual_changed = true;
                    }
                    if bat.percent != state.battery.percent
                        || bat.is_charging != state.battery.is_charging
                        || bat.has_battery != state.battery.has_battery
                    {
                        state.battery = bat;
                        visual_changed = true;
                    }

                    if visual_changed {
                        dirty = true;
                    }
                }
                AppEvent::ShowContextMenu => {
                    open_context_menu = true;
                }
                AppEvent::MiddleClick(x, y) => {
                    state.wake_activity();
                    state.spawn_ripple(x, y, 48.0, state.active_accent());
                    if state.media.has_media {
                        state.play_scale.snap(0.86);
                        state.play_scale.target = 1.0;
                        worker.send(MediaCmd::PlayPause);
                    } else {
                        state.pomodoro.toggle();
                    }
                    dirty = true;
                }
                AppEvent::KeyDown(vk) => {
                    if state.mode == IslandMode::Expanded {
                        match vk {
                            0x1B => {
                                state.collapse();
                                dirty = true;
                            }
                            0x31 => {
                                state.select_tab(ExpandedTab::Music);
                                save_all_settings(&data_dir, &state);
                                dirty = true;
                            }
                            0x32 => {
                                state.select_tab(ExpandedTab::Shelf);
                                save_all_settings(&data_dir, &state);
                                dirty = true;
                            }
                            0x33 => {
                                state.select_tab(ExpandedTab::Clip);
                                save_all_settings(&data_dir, &state);
                                dirty = true;
                            }
                            0x34 => {
                                state.select_tab(ExpandedTab::Focus);
                                save_all_settings(&data_dir, &state);
                                dirty = true;
                            }
                            _ => {}
                        }
                    }
                }
                AppEvent::RightUp(x, y, shift) => {
                    if state.mode == IslandMode::Expanded {
                        let hit = hits.iter().rev().find(|(r, _)| r.contains(x, y)).copied();
                        if let Some((_, HitAction::OpenFile(idx))) = hit {
                            if let Some(item) = state.shelf.items.get(idx) {
                                if shift {
                                    reveal_in_explorer(&item.full_path);
                                } else if let Some(seq) = copy_files_to_clipboard_seq(
                                    hwnd,
                                    std::slice::from_ref(&item.full_path),
                                ) {
                                    last_self_clip_seq = Some(seq);
                                }
                                state.spawn_ripple(x, y, 48.0, Rgba::new(52, 211, 153, 1.0));
                                dirty = true;
                                continue;
                            }
                        } else if let Some((_, HitAction::CopyClipItem(idx))) = hit {
                            if state.clip_history.toggle_pin(idx) {
                                state.spawn_ripple(x, y, 44.0, Rgba::new(251, 191, 36, 1.0));
                                dirty = true;
                                continue;
                            }
                        }
                    }
                    open_context_menu = true;
                }
                AppEvent::LeftDown(x, y) => {
                    state.wake_activity();
                    if state.mode == IslandMode::Expanded {
                        state.pin_expanded();
                    }
                    pointer_down = true;
                    dragging_pill = false;
                    dragging_vol = false;
                    dragging_seek = false;
                    dragging_app_pid = None;
                    down_hit = None;
                    down_local = (x, y);
                    state.spawn_ripple(x, y, 54.0, state.active_accent());
                    let mut pt = POINT::default();
                    unsafe {
                        let _ = GetCursorPos(&mut pt);
                    }
                    down_screen_x = pt.x;
                    down_start_offset = state.horizontal_offset_dip;
                    dirty = true;

                    if state.mode == IslandMode::Expanded {
                        if let Some((r, act)) =
                            hits.iter().rev().find(|(r, _)| r.contains(x, y)).copied()
                        {
                            down_hit = Some(act);
                            match act {
                                HitAction::VolumeSlider => {
                                    dragging_vol = true;
                                    let ratio = ((x - r.x) / r.w.max(1.0)).clamp(0.0, 1.0);
                                    let v = (ratio * 100.0).round() as u8;
                                    state.volume_percent = v;
                                    state.is_muted = false;
                                    worker.send(MediaCmd::SetVolume(v));
                                    dirty = true;
                                }
                                HitAction::AppVolSlider(idx) => {
                                    if let Some(sess) = state.app_sessions.get_mut(idx) {
                                        dragging_app_pid = Some(sess.pid);
                                        let ratio = ((x - r.x) / r.w.max(1.0)).clamp(0.0, 1.0);
                                        let v = (ratio * 100.0).round() as u8;
                                        sess.volume_percent = v;
                                        sess.is_muted = false;
                                        worker.send(MediaCmd::SetAppVolume(sess.pid, v));
                                        dirty = true;
                                    }
                                }
                                HitAction::SeekBar => {
                                    dragging_seek = true;
                                    let ratio = ((x - r.x) / r.w.max(1.0)).clamp(0.0, 1.0);
                                    state.media.progress = ratio;
                                    if state.media.dur_secs > 0 {
                                        state.media.pos_text =
                                            media::format_secs(ratio as f64 * state.media.dur_secs as f64);
                                    }
                                    dirty = true;
                                }
                                _ => {}
                            }
                        }
                    }
                }
                AppEvent::MouseMove(x, y, down) => {
                    let entered = state.hover_point.is_none();
                    state.hover_point = Some((x, y));
                    state.wake_activity();
                    if entered && (!state.needs_continuous_frame() || state.mode == IslandMode::Compact) {
                        dirty = true;
                    } else {
                        hover_dirty = true;
                    }
                    if !pointer_down || !down {
                        continue;
                    }
                    if dragging_vol {
                        if let Some((r, _)) = hits
                            .iter()
                            .find(|(_, a)| *a == HitAction::VolumeSlider)
                            .copied()
                        {
                            let ratio = ((x - r.x) / r.w.max(1.0)).clamp(0.0, 1.0);
                            let v = (ratio * 100.0).round() as u8;
                            if v != state.volume_percent || state.is_muted {
                                state.volume_percent = v;
                                state.is_muted = false;
                                worker.send(MediaCmd::SetVolume(v));
                                hover_dirty = true;
                            }
                        }
                    } else if let Some(dpid) = dragging_app_pid {
                        if let Some(idx) = state.app_sessions.iter().position(|s| s.pid == dpid) {
                            if let Some((r, _)) = hits
                                .iter()
                                .find(|(_, a)| *a == HitAction::AppVolSlider(idx))
                                .copied()
                            {
                                if let Some(sess) = state.app_sessions.get_mut(idx) {
                                    let ratio = ((x - r.x) / r.w.max(1.0)).clamp(0.0, 1.0);
                                    let v = (ratio * 100.0).round() as u8;
                                    if v != sess.volume_percent || sess.is_muted {
                                        sess.volume_percent = v;
                                        sess.is_muted = false;
                                        worker.send(MediaCmd::SetAppVolume(sess.pid, v));
                                        hover_dirty = true;
                                    }
                                }
                            }
                        }
                    } else if dragging_seek {
                        if let Some((r, _)) =
                            hits.iter().find(|(_, a)| *a == HitAction::SeekBar).copied()
                        {
                            let ratio = ((x - r.x) / r.w.max(1.0)).clamp(0.0, 1.0);
                            state.media.progress = ratio;
                            if state.media.dur_secs > 0 {
                                state.media.pos_text =
                                    media::format_secs(ratio as f64 * state.media.dur_secs as f64);
                            }
                            hover_dirty = true;
                        }
                    } else if state.mode == IslandMode::Expanded {
                        if let Some(HitAction::OpenFile(idx)) = down_hit {
                            let dist_sq = (x - down_local.0).powi(2) + (y - down_local.1).powi(2);
                            if dist_sq >= 36.0 {
                                if let Some(path) = state
                                    .shelf
                                    .items
                                    .get(idx)
                                    .map(|i| i.full_path.clone())
                                {
                                    pointer_down = false;
                                    down_hit = None;
                                    bridge.releasing_capture.set(true);
                                    unsafe {
                                        let _ = ReleaseCapture();
                                    }
                                    bridge.releasing_capture.set(false);
                                    let dropped = if ole_init_ok {
                                        let _modal = ModalLoopGuard::enter(&bridge.in_modal_loop);
                                        start_file_drag_out(hwnd, &path)
                                    } else {
                                        false
                                    };
                                    if dropped {
                                        state.spawn_ripple(x, y, 52.0, Rgba::new(52, 211, 153, 1.0));
                                    }
                                    last_frame_time = Instant::now();
                                    dirty = true;
                                }
                            }
                        }
                    } else if state.mode == IslandMode::Compact {
                        let mut pt = POINT::default();
                        unsafe {
                            let _ = GetCursorPos(&mut pt);
                        }
                        let scale = bridge.dpi.get() as f32 / 96.0;
                        let dx_dip = (pt.x - down_screen_x) as f32 / scale;
                        if dragging_pill || dx_dip.abs() >= 12.0 {
                            dragging_pill = true;
                            state.horizontal_offset_dip = move_window_x_only(
                                hwnd,
                                bridge.dpi.get(),
                                down_start_offset + dx_dip,
                                &bridge,
                            );
                        }
                    }
                }
                AppEvent::LeftUp(x, y, shift) => {
                    let was_down = pointer_down;
                    let pressed_hit = down_hit.take();
                    pointer_down = false;
                    if dragging_vol {
                        dragging_vol = false;
                        continue;
                    }
                    if dragging_app_pid.is_some() {
                        dragging_app_pid = None;
                        continue;
                    }
                    if dragging_seek {
                        dragging_seek = false;
                        worker.send(MediaCmd::SeekRatio(state.media.progress));
                        continue;
                    }
                    if dragging_pill {
                        dragging_pill = false;
                        save_all_settings(&data_dir, &state);
                        continue;
                    }
                    if !was_down {
                        continue;
                    }

                    let moved_sq = (x - down_local.0).powi(2) + (y - down_local.1).powi(2);
                    if state.mode != IslandMode::Expanded {
                        if moved_sq <= 256.0 {
                            state.expand(None);
                            dirty = true;
                        }
                        continue;
                    }

                    if let Some((_, act)) = hits.iter().rev().find(|(r, _)| r.contains(x, y)).copied()
                    {
                        if pressed_hit.is_some() && pressed_hit != Some(act) {
                            continue;
                        }
                        match act {
                            HitAction::Tab(t) => {
                                state.spawn_ripple(x, y, 42.0, state.active_accent());
                                state.select_tab(t);
                                save_all_settings(&data_dir, &state);
                                if t == ExpandedTab::Shelf && state.shelf.prune_missing() {
                                    let paths: Vec<String> = state
                                        .shelf
                                        .items
                                        .iter()
                                        .map(|i| i.full_path.clone())
                                        .collect();
                                    settings::save_shelf_paths(
                                        &settings::shelf_path(&data_dir),
                                        &paths,
                                    );
                                }
                            }
                            HitAction::CycleSkin => {
                                state.skin = state.skin.next();
                                state.spawn_ripple(x, y, 60.0, state.active_accent());
                                save_all_settings(&data_dir, &state);
                            }
                            HitAction::CycleTheme => {
                                state.theme = state.theme.next();
                                state.spawn_ripple(x, y, 64.0, state.active_accent());
                                save_all_settings(&data_dir, &state);
                            }
                            HitAction::CycleBorder => {
                                state.border_style = state.border_style.next();
                                state.spawn_ripple(x, y, 52.0, state.active_accent());
                                save_all_settings(&data_dir, &state);
                            }
                            HitAction::Collapse => state.collapse(),
                            HitAction::PowerStandby => {
                                set_power(
                                    false,
                                    &mut state,
                                    &mut renderer,
                                    &worker,
                                    &tray,
                                    &bridge,
                                    &mut is_tight_window,
                                    &mut surf_px,
                                    &mut tick_period_ms,
                                    false,
                                );
                            }
                            HitAction::PrevTrack => worker.send(MediaCmd::Prev),
                            HitAction::PlayPause => {
                                state.play_scale.snap(0.84);
                                state.play_scale.target = 1.0;
                                worker.send(MediaCmd::PlayPause);
                            }
                            HitAction::NextTrack => worker.send(MediaCmd::Next),
                            HitAction::MuteToggle => worker.send(MediaCmd::ToggleMute),
                            HitAction::BatteryChip => {
                                state.select_tab(ExpandedTab::Focus);
                                save_all_settings(&data_dir, &state);
                            }
                            HitAction::FocusMediaApp => {
                                if !state.media.source_app.is_empty() {
                                    let _ = focus_app_window_by_name(&state.media.source_app);
                                }
                            }
                            HitAction::OpenFile(idx) => {
                                if let Some((full_path, file_name)) = state
                                    .shelf
                                    .items
                                    .get(idx)
                                    .map(|i| (i.full_path.clone(), i.file_name.clone()))
                                {
                                    if shift || is_dangerous_executable_path(&full_path) {
                                        reveal_in_explorer(&full_path);
                                        if !shift {
                                            state.spawn_ripple(
                                                x,
                                                y,
                                                52.0,
                                                Rgba::new(251, 191, 36, 1.0),
                                            );
                                            state.trigger_hud(
                                                HudKind::Tool,
                                                "Tệp thực thi — Đã mở thư mục",
                                                &file_name,
                                                1.0,
                                                2.2,
                                                Rgba::new(251, 191, 36, 1.0),
                                            );
                                        }
                                    } else {
                                        open_path_shell(&full_path);
                                    }
                                }
                            }
                            HitAction::RevealFile(idx) => {
                                if let Some(item) = state.shelf.items.get(idx) {
                                    reveal_in_explorer(&item.full_path);
                                }
                            }
                            HitAction::InspectLock(idx) => {
                                if let Some(item) = state.shelf.items.get(idx) {
                                    if let FileLockStatus::Locked(ref apps) = item.lock_status {
                                        let list = apps.join(", ");
                                        let _ = write_clipboard_text_seq(hwnd, &list).map(|s| {
                                            last_self_clip_seq = Some(s);
                                        });
                                        state.spawn_ripple(
                                            x,
                                            y,
                                            52.0,
                                            Rgba::new(251, 113, 133, 1.0),
                                        );
                                    }
                                }
                            }
                            HitAction::RemoveFile(idx) => {
                                if state.shelf.remove(idx) {
                                    let paths: Vec<String> = state
                                        .shelf
                                        .items
                                        .iter()
                                        .map(|i| i.full_path.clone())
                                        .collect();
                                    settings::save_shelf_paths(
                                        &settings::shelf_path(&data_dir),
                                        &paths,
                                    );
                                }
                            }
                            HitAction::CopyAllFiles => {
                                let paths: Vec<String> = state
                                    .shelf
                                    .items
                                    .iter()
                                    .map(|i| i.full_path.clone())
                                    .collect();
                                if let Some(seq) = copy_files_to_clipboard_seq(hwnd, &paths) {
                                    last_self_clip_seq = Some(seq);
                                    state.spawn_ripple(x, y, 52.0, Rgba::new(52, 211, 153, 1.0));
                                }
                            }
                            HitAction::ClearFiles => {
                                state.shelf.clear();
                                state.shelf_lock_scanning = false;
                                state.shelf_scan_gen = state.shelf_scan_gen.wrapping_add(1);
                                settings::save_shelf_paths(&settings::shelf_path(&data_dir), &[]);
                            }
                            HitAction::ScanFileLocks => {
                                if !state.shelf.items.is_empty() && !state.shelf_lock_scanning {
                                    state.shelf_lock_scanning = true;
                                    state.shelf_scan_gen = state.shelf_scan_gen.wrapping_add(1);
                                    let scan_gen = state.shelf_scan_gen;
                                    for item in &mut state.shelf.items {
                                        item.lock_status = FileLockStatus::Scanning;
                                    }
                                    let paths: Vec<String> = state
                                        .shelf
                                        .items
                                        .iter()
                                        .map(|i| i.full_path.clone())
                                        .collect();
                                    let results_slot = Arc::clone(&file_lock_results);
                                    let hwnd_raw = hwnd.0 as isize;
                                    let spawned = std::thread::Builder::new()
                                        .name("di-lock-scan".to_string())
                                        .spawn(move || {
                                            let scanned = find_file_locks(&paths);
                                            if let Ok(mut guard) = results_slot.lock() {
                                                // Never let a slower older scan overwrite newer results.
                                                if scan_gen >= guard.0 {
                                                    *guard = (scan_gen, scanned);
                                                }
                                            }
                                            unsafe {
                                                let _ = PostMessageW(
                                                    HWND(hwnd_raw as *mut _),
                                                    WM_APP_FILE_LOCKS_DONE,
                                                    WPARAM(0),
                                                    LPARAM(0),
                                                );
                                            }
                                        });
                                    if spawned.is_err() {
                                        state.shelf_lock_scanning = false;
                                        for item in &mut state.shelf.items {
                                            item.lock_status = FileLockStatus::Error;
                                        }
                                    }
                                }
                            }
                            HitAction::PomoPreset(mins) => {
                                state
                                    .pomodoro
                                    .set_preset(mins, PomodoroEngine::label_for_minutes(mins));
                                save_all_settings(&data_dir, &state);
                            }
                            HitAction::PomoToggle => state.pomodoro.toggle(),
                            HitAction::PomoReset => state.pomodoro.reset(),
                            HitAction::ScreenSnip => {
                                state.collapse();
                                launch_screen_snip();
                            }
                            HitAction::ToggleStartup => {
                                if let Ok(exe) = std::env::current_exe() {
                                    let next = !settings::startup_is_enabled();
                                    settings::startup_set_enabled(next, &exe);
                                    state.startup_enabled = next;
                                }
                            }
                            HitAction::ToggleDesktopShortcut => {
                                if let Ok(exe) = std::env::current_exe() {
                                    let next = !settings::has_desktop_shortcut();
                                    settings::set_shortcuts_enabled(next, &exe, &data_dir);
                                    state.desktop_shortcut_exists =
                                        settings::has_desktop_shortcut();
                                }
                            }
                            HitAction::ToggleEcoIdle => {
                                state.eco_idle = !state.eco_idle;
                                state.wake_activity();
                                save_all_settings(&data_dir, &state);
                            }
                            HitAction::ToggleKeepAwake => {
                                state.keep_awake = !state.keep_awake;
                                set_keep_awake(state.keep_awake);
                                save_all_settings(&data_dir, &state);
                            }
                            HitAction::CopyClipItem(idx) => {
                                if let Some(entry) = state.clip_history.items.get(idx) {
                                    let text = if shift {
                                        clean_clipboard_whitespace(&entry.full_text)
                                    } else {
                                        entry.full_text.clone()
                                    };
                                    if let Some(seq) = write_clipboard_text_seq(hwnd, &text) {
                                        last_self_clip_seq = Some(seq);
                                        state.spawn_ripple(
                                            x,
                                            y,
                                            48.0,
                                            Rgba::new(52, 211, 153, 1.0),
                                        );
                                    }
                                }
                            }
                            HitAction::ToggleClipPin(idx) => {
                                if state.clip_history.toggle_pin(idx) {
                                    state.spawn_ripple(x, y, 40.0, Rgba::new(251, 191, 36, 1.0));
                                }
                            }
                            HitAction::RemoveClipItem(idx) => {
                                state.clip_history.remove(idx);
                            }
                            HitAction::ToggleClipPause => {
                                state.clip_history.paused = !state.clip_history.paused;
                                save_all_settings(&data_dir, &state);
                            }
                            HitAction::ClearClipHistory => {
                                state.clip_history.clear();
                            }
                            HitAction::AppMuteToggle(idx) => {
                                if let Some(sess) = state.app_sessions.get_mut(idx) {
                                    sess.is_muted = !sess.is_muted;
                                    worker.send(MediaCmd::ToggleAppMute(sess.pid));
                                }
                            }
                            HitAction::SeekBar
                            | HitAction::VolumeSlider
                            | HitAction::AppVolSlider(_) => {}
                        }
                        dirty = true;
                    }
                }
                AppEvent::Wheel(x, y, delta, shift) => {
                    if delta != 0 {
                        state.wake_activity();
                        if shift && state.mode == IslandMode::Expanded {
                            let next_tab = if delta < 0 {
                                state.active_tab.next()
                            } else {
                                state.active_tab.prev()
                            };
                            state.select_tab(next_tab);
                            save_all_settings(&data_dir, &state);
                            dirty = true;
                            continue;
                        }

                        // Context-aware scrolling inside Expanded tabs (Clip list, Mixer list, Pomodoro minutes)
                        if state.mode == IslandMode::Expanded && y >= 42.0 {
                            let (pr, _) = state.current_pill_rect();
                            if state.active_tab == ExpandedTab::Clip {
                                let mid_x = pr.x + pr.w * 0.52;
                                if x < mid_x && state.clip_history.items.len() > CLIP_VISIBLE_ROWS {
                                    let step = if delta < 0 { 1 } else { -1 };
                                    if state.clip_history.scroll_by(step, CLIP_VISIBLE_ROWS) {
                                        dirty = true;
                                    }
                                    continue;
                                } else if x >= mid_x
                                    && state.app_sessions.len() > MIXER_VISIBLE_ROWS
                                {
                                    let step = if delta < 0 { 1 } else { -1 };
                                    if state.scroll_mixer_by(step) {
                                        dirty = true;
                                    }
                                    continue;
                                }
                            } else if state.active_tab == ExpandedTab::Focus
                                && x < pr.x + 210.0
                                && !state.pomodoro.is_running
                            {
                                state
                                    .pomodoro
                                    .adjust_minutes(if delta > 0 { 5 } else { -5 });
                                save_all_settings(&data_dir, &state);
                                dirty = true;
                                continue;
                            }
                        }

                        let step = if delta > 0 { 4i16 } else { -4i16 };
                        let next = (state.volume_percent as i16 + step).clamp(0, 100) as u8;
                        state.volume_percent = next;
                        state.is_muted = false;
                        worker.send(MediaCmd::SetVolume(next));
                        if state.mode != IslandMode::Expanded && state.quick_hud_enabled {
                            state.trigger_hud(
                                HudKind::Volume,
                                "Âm lượng",
                                format!("{next}%"),
                                next as f32 / 100.0,
                                1.6,
                                Rgba::new(56, 189, 248, 1.0),
                            );
                        }
                        dirty = true;
                    }
                }
                AppEvent::DropFiles(paths) => {
                    if state.shelf.add_paths(&paths) > 0 {
                        let saved: Vec<String> = state
                            .shelf
                            .items
                            .iter()
                            .map(|i| i.full_path.clone())
                            .collect();
                        settings::save_shelf_paths(&settings::shelf_path(&data_dir), &saved);
                    }
                    if !state.is_enabled {
                        set_power(
                            true,
                            &mut state,
                            &mut renderer,
                            &worker,
                            &tray,
                            &bridge,
                            &mut is_tight_window,
                            &mut surf_px,
                            &mut tick_period_ms,
                            false,
                        );
                    }
                    state.expand(Some(ExpandedTab::Shelf));
                    save_all_settings(&data_dir, &state);
                    dirty = true;
                }
            }
        }

        if open_context_menu {
            let startup_on = settings::startup_is_enabled();
            let lnk_on = settings::has_desktop_shortcut();
            let cmd = {
                let _modal = ModalLoopGuard::enter(&bridge.in_modal_loop);
                tray.show_context_menu(
                    state.is_enabled,
                    state.skin,
                    state.theme,
                    state.border_style,
                    state.hover_to_expand,
                    state.quick_hud_enabled,
                    state.smart_tab,
                    state.auto_hide_fullscreen,
                    state.use_gpu_hw,
                    state.eco_idle,
                    state.keep_awake,
                    startup_on,
                    lnk_on,
                )
            };
            match cmd {
                CMD_POWER => {
                    let next = !state.is_enabled;
                    set_power(
                        next,
                        &mut state,
                        &mut renderer,
                        &worker,
                        &tray,
                        &bridge,
                        &mut is_tight_window,
                        &mut surf_px,
                        &mut tick_period_ms,
                        next,
                    );
                }
                CMD_EXPAND => {
                    if !state.is_enabled {
                        set_power(
                            true,
                            &mut state,
                            &mut renderer,
                            &worker,
                            &tray,
                            &bridge,
                            &mut is_tight_window,
                            &mut surf_px,
                            &mut tick_period_ms,
                            false,
                        );
                        state.expand(None);
                    } else {
                        state.temp_hide_until = None;
                        state.is_fullscreen_hidden = false;
                        worker.send(MediaCmd::SetPaused(false));
                        unsafe {
                            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                        }
                        state.toggle_expand();
                    }
                }
                CMD_SNAP_LEFT => {
                    let (_, mon_w_px, _) = monitor_dock_metrics(hwnd);
                    let mon_dip = mon_w_px as f32 / (bridge.dpi.get() as f32 / 96.0);
                    let (off, sw, sh) = apply_window_bounds(
                        hwnd,
                        bridge.dpi.get(),
                        -mon_dip * 0.22,
                        is_tight_window,
                        false,
                        &mut renderer,
                        &bridge,
                    );
                    state.horizontal_offset_dip = off;
                    surf_px = (sw, sh);
                    save_all_settings(&data_dir, &state);
                }
                CMD_SNAP_RIGHT => {
                    let (_, mon_w_px, _) = monitor_dock_metrics(hwnd);
                    let mon_dip = mon_w_px as f32 / (bridge.dpi.get() as f32 / 96.0);
                    let (off, sw, sh) = apply_window_bounds(
                        hwnd,
                        bridge.dpi.get(),
                        mon_dip * 0.22,
                        is_tight_window,
                        false,
                        &mut renderer,
                        &bridge,
                    );
                    state.horizontal_offset_dip = off;
                    surf_px = (sw, sh);
                    save_all_settings(&data_dir, &state);
                }
                CMD_SNAP_CENTER => {
                    let (off, sw, sh) = apply_window_bounds(
                        hwnd,
                        bridge.dpi.get(),
                        0.0,
                        is_tight_window,
                        false,
                        &mut renderer,
                        &bridge,
                    );
                    state.horizontal_offset_dip = off;
                    surf_px = (sw, sh);
                    save_all_settings(&data_dir, &state);
                }
                CMD_HIDE_10S => {
                    state.collapse();
                    state.temp_hide_until = Some(Instant::now() + Duration::from_secs(10));
                    worker.send(MediaCmd::SetPaused(true));
                    unsafe {
                        let _ = ShowWindow(hwnd, SW_HIDE);
                    }
                    if tick_period_ms != ACTIVE_TICK_MS {
                        tick_period_ms = ACTIVE_TICK_MS;
                        unsafe {
                            let _ = SetTimer(hwnd, TIMER_TICK_ID, ACTIVE_TICK_MS, None);
                        }
                    }
                }
                CMD_HOVER => {
                    state.hover_to_expand = !state.hover_to_expand;
                    save_all_settings(&data_dir, &state);
                }
                IDM_QUICK_HUD => {
                    state.quick_hud_enabled = !state.quick_hud_enabled;
                    save_all_settings(&data_dir, &state);
                }
                IDM_SMART_TAB => {
                    state.smart_tab = !state.smart_tab;
                    save_all_settings(&data_dir, &state);
                }
                CMD_AUTO_FS => {
                    state.auto_hide_fullscreen = !state.auto_hide_fullscreen;
                    save_all_settings(&data_dir, &state);
                }
                CMD_ECO_IDLE => {
                    state.eco_idle = !state.eco_idle;
                    state.wake_activity();
                    save_all_settings(&data_dir, &state);
                }
                CMD_KEEP_AWAKE => {
                    state.keep_awake = !state.keep_awake;
                    set_keep_awake(state.keep_awake);
                    save_all_settings(&data_dir, &state);
                }
                CMD_GPU_HW => {
                    state.use_gpu_hw = !state.use_gpu_hw;
                    save_all_settings(&data_dir, &state);
                    renderer.suspend();
                    let (off, sw, sh) = apply_window_bounds(
                        hwnd,
                        bridge.dpi.get(),
                        state.horizontal_offset_dip,
                        is_tight_window,
                        true,
                        &mut renderer,
                        &bridge,
                    );
                    state.horizontal_offset_dip = off;
                    surf_px = (sw, sh);
                    if state.is_enabled {
                        let _ = renderer.ensure_ready(
                            hwnd,
                            bridge.dpi.get() as f32,
                            state.use_gpu_hw,
                            surf_px.0,
                            surf_px.1,
                        );
                    }
                    trim_working_set();
                }
                CMD_STARTUP => {
                    if let Ok(exe) = std::env::current_exe() {
                        let next = !settings::startup_is_enabled();
                        settings::startup_set_enabled(next, &exe);
                        state.startup_enabled = next;
                    }
                }
                CMD_SHORTCUT => {
                    if let Ok(exe) = std::env::current_exe() {
                        let next = !settings::has_desktop_shortcut();
                        settings::set_shortcuts_enabled(next, &exe, &data_dir);
                        state.desktop_shortcut_exists = settings::has_desktop_shortcut();
                    }
                }
                CMD_EXIT => unsafe {
                    let _ = DestroyWindow(hwnd);
                },
                c if (CMD_SKIN_BASE..CMD_SKIN_BASE + 10).contains(&c) => {
                    if let Some(sk) = GlassSkin::ALL.get((c - CMD_SKIN_BASE) as usize) {
                        state.skin = *sk;
                        save_all_settings(&data_dir, &state);
                    }
                }
                c if (CMD_THEME_BASE..CMD_THEME_BASE + 20).contains(&c) => {
                    if let Some(th) = AmbientTheme::ALL.get((c - CMD_THEME_BASE) as usize) {
                        state.theme = *th;
                        save_all_settings(&data_dir, &state);
                    }
                }
                c if (CMD_BORDER_BASE..CMD_BORDER_BASE + 20).contains(&c) => {
                    if let Some(bd) = BorderStyle::ALL.get((c - CMD_BORDER_BASE) as usize) {
                        state.border_style = *bd;
                        save_all_settings(&data_dir, &state);
                    }
                }
                _ => {}
            }
            dirty = true;
        }

        if !running {
            break;
        }

        if state.is_enabled && !prev_enabled {
            resync_hud_baselines(
                &mut last_caps_lock,
                &mut last_brightness,
                &mut brightness_supported,
            );
        }
        prev_enabled = state.is_enabled;

        if state.is_enabled && !state.is_fullscreen_hidden && state.temp_hide_until.is_none() {
            let now = Instant::now();
            if dirty
                || frame_due
                || ((state.needs_continuous_frame() || hover_dirty) && now >= next_frame_at)
            {
                let dt = now
                    .duration_since(last_frame_time)
                    .as_secs_f32()
                    .clamp(0.0, 0.05);
                last_frame_time = now;
                let pointer_over_pill = !pointer_down
                    && !dragging_pill
                    && state
                        .hover_point
                        .map(|(hx, hy)| state.current_pill_rect().0.contains(hx, hy))
                        .unwrap_or(false);
                let _ = state.step_hover_expand(dt, pointer_over_pill);
                state.step_animation(dt);
                let want_tight = state.mode == IslandMode::Compact && state.geometry_settled();
                if want_tight != is_tight_window {
                    is_tight_window = want_tight;
                    let (off, sw, sh) = apply_window_bounds(
                        hwnd,
                        bridge.dpi.get(),
                        state.horizontal_offset_dip,
                        is_tight_window,
                        false,
                        &mut renderer,
                        &bridge,
                    );
                    state.horizontal_offset_dip = off;
                    surf_px = (sw, sh);
                }
                if !renderer.is_active() {
                    let _ = renderer.ensure_ready(
                        hwnd,
                        bridge.dpi.get() as f32,
                        state.use_gpu_hw,
                        surf_px.0,
                        surf_px.1,
                    );
                }
                let crop_left_dip =
                    draw_crop_left_dip(bridge.dpi.get(), is_tight_window, &renderer, &bridge);
                if renderer.render(&state, &mut hits, crop_left_dip).is_ok() {
                    bridge.pill_rect_dip.set(state.current_pill_rect().0);
                }
                let resting_compact = state.mode == IslandMode::Compact
                    && state.geometry_settled()
                    && !state.has_active_ripples()
                    && state.hover_point.is_none();
                let frame_period = if resting_compact {
                    Duration::from_micros(33_333) // Locked 30 FPS resting Compact (exact 60 Hz divisor)
                } else {
                    Duration::from_micros(16_667) // DWM-synced 60 FPS Expanded / HUD / hover / morph
                };
                next_frame_at += frame_period;
                let after = Instant::now();
                if next_frame_at < after {
                    next_frame_at = after + frame_period;
                }
                dirty = false;
                hover_dirty = false;
            }
        } else {
            last_frame_time = Instant::now();
            dirty = false;
            hover_dirty = false;
        }

        // Sync tab/Eco gating with MediaWorker (all heavy Toolhelp32/WASAPI polling runs off-UI-thread)
        let clip_active = state.is_enabled
            && state.mode == IslandMode::Expanded
            && state.active_tab == ExpandedTab::Clip;
        if clip_active != last_clip_tab_active {
            last_clip_tab_active = clip_active;
            worker.send(MediaCmd::SetClipTabActive(clip_active));
        }
        let focus_active = state.is_enabled
            && state.mode == IslandMode::Expanded
            && state.active_tab == ExpandedTab::Focus;
        if focus_active != last_focus_tab_active {
            last_focus_tab_active = focus_active;
            if focus_active {
                state.top_processes.clear();
                state.startup_enabled = settings::startup_is_enabled();
                state.desktop_shortcut_exists = settings::has_desktop_shortcut();
                worker.send(MediaCmd::RefreshWireless);
            }
            worker.send(MediaCmd::SetFocusTabActive(focus_active));
        }

        let is_eco = state.is_eco_sleeping();
        let entered_compact =
            state.mode == IslandMode::Compact && last_mode != IslandMode::Compact;
        let left_compact_or_expanded =
            state.mode != IslandMode::Compact && last_mode == IslandMode::Compact;
        let entered_eco = is_eco && !last_eco_sent;
        let left_eco = !is_eco && last_eco_sent;
        if is_eco != last_eco_sent {
            last_eco_sent = is_eco;
            worker.send(MediaCmd::SetEcoMode(is_eco));
        }
        last_mode = state.mode;

        // Dynamic timer coalescing: 10s interval while Eco sleeping (unless Pomodoro or 10s hide is counting down!)
        if state.is_enabled {
            let desired_tick = if is_eco
                && !state.pomodoro.is_running
                && state.temp_hide_until.is_none()
            {
                ECO_TICK_MS
            } else {
                ACTIVE_TICK_MS
            };
            if desired_tick != tick_period_ms {
                tick_period_ms = desired_tick;
                unsafe {
                    let _ = SetTimer(hwnd, TIMER_TICK_ID, desired_tick, None);
                }
            }
        }

        if !state.is_enabled || left_compact_or_expanded || left_eco {
            if rest_trim_armed {
                unsafe {
                    let _ = KillTimer(hwnd, TIMER_REST_TRIM_ID);
                }
                rest_trim_armed = false;
            }
        } else if entered_compact || entered_eco {
            unsafe {
                let _ = SetTimer(hwnd, TIMER_REST_TRIM_ID, REST_TRIM_DELAY_MS, None);
            }
            rest_trim_armed = true;
        }
    }

    if state.keep_awake {
        set_keep_awake(false);
    }
    drop(worker);
    drop(tray);
    renderer.suspend();
    if let Some(t) = frame_timer {
        unsafe {
            let _ = CloseHandle(t);
        }
    }
    unsafe {
        let _ = RemoveClipboardFormatListener(hwnd);
        let _ = KillTimer(hwnd, TIMER_TICK_ID);
        let _ = KillTimer(hwnd, TIMER_TRIM_ID);
        let _ = KillTimer(hwnd, TIMER_REST_TRIM_ID);
        let _ = UnregisterHotKey(hwnd, HOTKEY_EXPAND_ID);
        let _ = UnregisterHotKey(hwnd, HOTKEY_POWER_ID);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        let _ = DestroyWindow(hwnd);
        if ole_init_ok {
            OleUninitialize();
        }
    }
    drop(bridge);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_bridge_drops_input_in_modal_loop_and_caps_queue() {
        let b = WindowBridge::new(96, 0);
        {
            let _g = ModalLoopGuard::enter(&b.in_modal_loop);
            b.push(AppEvent::MouseMove(1.0, 2.0, false));
            b.push(AppEvent::LeftDown(1.0, 2.0));
            b.push(AppEvent::KeyDown(0x1B));
            b.push(AppEvent::DropFiles(vec!["C:\\a.txt".to_string()]));
            b.push(AppEvent::TimerTick);
        }
        let drained = b.drain();
        assert_eq!(drained.len(), 1);
        assert!(matches!(drained[0], AppEvent::TimerTick));

        for _ in 0..(MAX_BRIDGE_EVENTS + 40) {
            b.push(AppEvent::TimerTick);
        }
        assert_eq!(b.events.borrow().len(), MAX_BRIDGE_EVENTS);
        b.push(AppEvent::Quit);
        assert_eq!(b.events.borrow().len(), MAX_BRIDGE_EVENTS);
        assert!(matches!(b.events.borrow().last(), Some(AppEvent::Quit)));
    }
}
