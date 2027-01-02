use std::collections::HashMap;
use std::ffi::c_void;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::OnceLock;
use windows::core::{GUID, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Devices::DeviceQuery::{
    DevFreeObjects, DevGetObjects, DevObjectTypeAEP, DevObjectTypeDevice, DEVPROP_FILTER_EXPRESSION,
    DEVPROP_OPERATOR_AND_CLOSE, DEVPROP_OPERATOR_AND_OPEN, DEVPROP_OPERATOR_EQUALS,
    DEVPROP_OPERATOR_EXISTS, DEVPROP_OPERATOR_OR_CLOSE, DEVPROP_OPERATOR_OR_OPEN, DEV_OBJECT,
};
use windows::Win32::Devices::Properties::{
    DEVPKEY_Device_Class, DEVPKEY_Device_ContainerId, DEVPKEY_Device_FriendlyName,
    DEVPKEY_Device_IsPresent, DEVPKEY_NAME, DEVPROPCOMPKEY, DEVPROPERTY, DEVPROPKEY,
    DEVPROP_STORE_SYSTEM, DEVPROP_TRUE, DEVPROP_TYPE_BOOLEAN, DEVPROP_TYPE_BYTE,
    DEVPROP_TYPE_GUID, DEVPROP_TYPE_INT32, DEVPROP_TYPE_STRING, DEVPROP_TYPE_STRING_LIST,
    DEVPROP_TYPE_UINT32,
};
use windows::Win32::Foundation::{
    BOOL, CloseHandle, DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS,
    ERROR_MORE_DATA, ERROR_SUCCESS, E_NOINTERFACE, E_POINTER, FILETIME, GENERIC_READ, HANDLE,
    HGLOBAL, HWND, LPARAM, POINT, RECT, S_OK, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteObject, GetMonitorInfoW, MonitorFromWindow,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HGDIOBJ, MONITORINFO,
    MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    eMultimedia, eRender, AudioSessionStateActive, IAudioSessionControl2, IAudioSessionManager2,
    IMMDevice, IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, IDataObject, CLSCTX_ALL, STGM_READ};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber,
    IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Diagnostics::Debug::MessageBeep;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
    TH32CS_SNAPPROCESS,
};
use windows::Win32::System::LibraryLoader::{
    SetDefaultDllDirectories, LOAD_LIBRARY_SEARCH_SYSTEM32,
};
use windows::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE, GMEM_ZEROINIT,
};
use windows::Win32::System::Ole::{
    DoDragDrop, IDropSource, CF_HDROP, CF_UNICODETEXT, DROPEFFECT, DROPEFFECT_COPY,
};
use windows::Win32::System::Power::{
    GetSystemPowerStatus, SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED,
    SYSTEM_POWER_STATUS,
};
use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::RestartManager::{
    RmEndSession, RmGetList, RmRegisterResources, RmStartSession, CCH_RM_SESSION_KEY,
    RM_PROCESS_INFO,
};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetProcessTimes, GetSystemTimes, OpenProcess, QueryFullProcessImageNameW,
    SetProcessWorkingSetSize, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CAPITAL};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;
use windows::Win32::UI::Shell::{
    ILCreateFromPathW, ILFree, IShellFolder, SHBindToParent, SHOpenFolderAndSelectItems,
    SHParseDisplayName, SHQueryUserNotificationState, ShellExecuteW, Shell_NotifyIconW, DROPFILES,
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
    QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::core::Interface;
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, DestroyIcon, DestroyMenu, EnumWindows,
    GetClassNameW, GetCursorPos, GetForegroundWindow, GetWindowLongW, GetWindowRect,
    GetWindowTextLengthW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, PostMessageW,
    SetForegroundWindow, ShowWindow, TrackPopupMenuEx, GWL_STYLE, HICON, HMENU, ICONINFO,
    MB_ICONASTERISK, MF_CHECKED, MF_POPUP, MF_SEPARATOR, MF_STRING, SW_RESTORE, SW_SHOWNORMAL,
    TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_NULL, WS_MAXIMIZE,
};

use crate::settings::render_pill_icon_bgra;
use crate::state::{
    is_unc_path, AmbientTheme, AppAudioSession, BatteryState, BorderStyle, FileLockStatus,
    GlassSkin, ProcessEntry, WirelessDeviceBattery, WirelessKind, MAX_CLIP_CHARS, MAX_MIXER_APPS,
};

pub const WM_TRAYICON: u32 = 0x8000 + 0x42; // WM_APP + 0x42

pub fn read_battery() -> BatteryState {
    unsafe {
        let mut s = SYSTEM_POWER_STATUS::default();
        if GetSystemPowerStatus(&mut s).is_ok() {
            let no_bat = (s.BatteryFlag & 128) != 0 || s.BatteryLifePercent == 255;
            let pct = if no_bat {
                100
            } else {
                s.BatteryLifePercent.min(100)
            };
            BatteryState {
                percent: pct,
                is_charging: s.ACLineStatus == 1,
                has_battery: !no_bat,
            }
        } else {
            BatteryState::default()
        }
    }
}

pub fn is_caps_lock_on() -> bool {
    unsafe { (GetKeyState(VK_CAPITAL.0 as i32) & 1) != 0 }
}

const IOCTL_VIDEO_QUERY_DISPLAY_BRIGHTNESS: u32 = 0x0023_0498;

#[repr(C)]
struct DisplayBrightness {
    uc_display_policy: u8,
    uc_ac_brightness: u8,
    uc_dc_brightness: u8,
}

#[link(name = "kernel32")]
extern "system" {
    fn DeviceIoControl(
        h_device: *mut c_void,
        dw_io_control_code: u32,
        lp_in_buffer: *const c_void,
        n_in_buffer_size: u32,
        lp_out_buffer: *mut c_void,
        n_out_buffer_size: u32,
        lp_bytes_returned: *mut u32,
        lp_overlapped: *mut c_void,
    ) -> i32;
}

/// Reads internal LCD panel brightness via `\\.\LCD` + `IOCTL_VIDEO_QUERY_DISPLAY_BRIGHTNESS`.
/// Returns `None` gracefully on desktops or external monitors without an LCD driver.
pub fn read_display_brightness() -> Option<u8> {
    let dev_name = HSTRING::from(r"\\.\LCD");
    let handle = unsafe {
        CreateFileW(
            PCWSTR(dev_name.as_ptr()),
            GENERIC_READ.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            HANDLE::default(),
        )
        .ok()?
    };
    let mut info = DisplayBrightness {
        uc_display_policy: 0,
        uc_ac_brightness: 0,
        uc_dc_brightness: 0,
    };
    let mut bytes_returned: u32 = 0;
    let ok = unsafe {
        let rc = DeviceIoControl(
            handle.0,
            IOCTL_VIDEO_QUERY_DISPLAY_BRIGHTNESS,
            std::ptr::null(),
            0,
            (&mut info as *mut DisplayBrightness) as *mut c_void,
            std::mem::size_of::<DisplayBrightness>() as u32,
            &mut bytes_returned,
            std::ptr::null_mut(),
        );
        let _ = CloseHandle(handle);
        rc != 0 && bytes_returned as usize >= std::mem::size_of::<DisplayBrightness>()
    };
    if !ok {
        return None;
    }
    let raw = match info.uc_display_policy {
        1 => info.uc_ac_brightness,
        2 => info.uc_dc_brightness,
        _ => {
            let mut s = SYSTEM_POWER_STATUS::default();
            if unsafe { GetSystemPowerStatus(&mut s).is_ok() } && s.ACLineStatus == 0 {
                info.uc_dc_brightness
            } else {
                info.uc_ac_brightness
            }
        }
    };
    if raw <= 100 { Some(raw) } else { None }
}

// Minimal manual COM IDropSource for OLE drag-out (zero extra crates, zero leaks)
const MK_LBUTTON_FLAG: u32 = 0x0001;

#[repr(C)]
struct DropSourceVtbl {
    base: windows::core::IUnknown_Vtbl,
    query_continue_drag:
        unsafe extern "system" fn(*mut c_void, BOOL, u32) -> windows::core::HRESULT,
    give_feedback:
        unsafe extern "system" fn(*mut c_void, DROPEFFECT) -> windows::core::HRESULT,
}

#[repr(C)]
struct SimpleDropSource {
    vtbl: *const DropSourceVtbl,
    refs: AtomicU32,
}

static DROP_SOURCE_VTBL: DropSourceVtbl = DropSourceVtbl {
    base: windows::core::IUnknown_Vtbl {
        QueryInterface: drop_source_qi,
        AddRef: drop_source_add_ref,
        Release: drop_source_release,
    },
    query_continue_drag: drop_source_query_continue,
    give_feedback: drop_source_give_feedback,
};

fn drop_source_vtbl() -> *const DropSourceVtbl {
    &DROP_SOURCE_VTBL
}

unsafe extern "system" fn drop_source_qi(
    this: *mut c_void,
    iid: *const GUID,
    interface: *mut *mut c_void,
) -> windows::core::HRESULT {
    if interface.is_null() {
        return E_POINTER;
    }
    *interface = std::ptr::null_mut();
    if iid.is_null() {
        return E_NOINTERFACE;
    }
    if *iid == windows::core::IUnknown::IID || *iid == IDropSource::IID {
        *interface = this;
        drop_source_add_ref(this);
        S_OK
    } else {
        E_NOINTERFACE
    }
}

unsafe extern "system" fn drop_source_add_ref(this: *mut c_void) -> u32 {
    let src = &*(this as *const SimpleDropSource);
    src.refs.fetch_add(1, Ordering::Relaxed) + 1
}

unsafe extern "system" fn drop_source_release(this: *mut c_void) -> u32 {
    let src = &*(this as *const SimpleDropSource);
    let prev = src.refs.fetch_sub(1, Ordering::Release);
    if prev == 1 {
        std::sync::atomic::fence(Ordering::Acquire);
        drop(Box::from_raw(this as *mut SimpleDropSource));
    }
    prev.saturating_sub(1)
}

unsafe extern "system" fn drop_source_query_continue(
    _this: *mut c_void,
    f_escape_pressed: BOOL,
    grf_key_state: u32,
) -> windows::core::HRESULT {
    if f_escape_pressed.as_bool() {
        DRAGDROP_S_CANCEL
    } else if (grf_key_state & MK_LBUTTON_FLAG) == 0 {
        DRAGDROP_S_DROP
    } else {
        S_OK
    }
}

unsafe extern "system" fn drop_source_give_feedback(
    _this: *mut c_void,
    _dw_effect: DROPEFFECT,
) -> windows::core::HRESULT {
    DRAGDROP_S_USEDEFAULTCURSORS
}

fn create_drop_source() -> IDropSource {
    let boxed = Box::new(SimpleDropSource {
        vtbl: drop_source_vtbl(),
        refs: AtomicU32::new(1),
    });
    let raw = Box::into_raw(boxed) as *mut c_void;
    unsafe { IDropSource::from_raw(raw) }
}

struct PidlGuard(*mut ITEMIDLIST);

impl Drop for PidlGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                CoTaskMemFree(Some(self.0 as *const _));
            }
        }
    }
}

/// Initiates an OLE file copy drag-out operation (`DROPEFFECT_COPY`) using Shell `IDataObject`.
/// Caller must run on an OLE-initialized STA UI thread (`OleInitialize`).
pub fn start_file_drag_out(hwnd: HWND, path: &str) -> bool {
    if is_unc_path(path) || !Path::new(path).exists() {
        return false;
    }
    let path_h = HSTRING::from(path);
    unsafe {
        let mut pidl: *mut ITEMIDLIST = std::ptr::null_mut();
        if SHParseDisplayName(PCWSTR(path_h.as_ptr()), None, &mut pidl, 0, None).is_err()
            || pidl.is_null()
        {
            return false;
        }
        let _guard = PidlGuard(pidl);
        let mut child_pidl: *mut ITEMIDLIST = std::ptr::null_mut();
        let Ok(folder) = SHBindToParent::<IShellFolder>(pidl, Some(&mut child_pidl)) else {
            return false;
        };
        if child_pidl.is_null() {
            return false;
        }
        let items = [child_pidl as *const ITEMIDLIST];
        let Ok(data_obj) = folder.GetUIObjectOf::<_, IDataObject>(hwnd, &items, None) else {
            return false;
        };
        let drop_src = create_drop_source();
        let mut effect = DROPEFFECT(0);
        let hr = DoDragDrop(&data_obj, &drop_src, DROPEFFECT_COPY, &mut effect);
        hr == DRAGDROP_S_DROP
    }
}

const PKEY_AEP_IS_CONNECTED: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID::from_u128(0xa35996ab_11cf_4935_8b61_a6761081ecdf),
    pid: 7,
};
const PKEY_AEP_IS_PAIRED: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID::from_u128(0xa35996ab_11cf_4935_8b61_a6761081ecdf),
    pid: 16,
};
const PKEY_AEP_CATEGORY: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID::from_u128(0xa35996ab_11cf_4935_8b61_a6761081ecdf),
    pid: 17,
};
const PKEY_AEP_PROTOCOL_ID: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID::from_u128(0x3b2ce006_5e61_4fde_bab8_9b8aac9b26df),
    pid: 5,
};
const PKEY_AEP_CONTAINER_ID: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID::from_u128(0xe7c3fb29_caa7_4f47_8c8b_be59b330d4c5),
    pid: 2,
};
const PKEY_BT_BATTERY: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5),
    pid: 2,
};
const PKEY_HID_BATTERY: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID::from_u128(0x49cd1f76_5626_4b17_a4e8_18b4aa1a2213),
    pid: 10,
};

const GUID_BT_CLASSIC: GUID = GUID::from_u128(0xe0cbf06c_cd8b_4647_bb8a_263b43f0f974);
const GUID_BT_LE: GUID = GUID::from_u128(0xbb7bb05e_5972_42b5_94fc_76eaa7084d49);

#[derive(Clone, Debug, Default)]
pub struct RawWirelessCandidate {
    pub name: String,
    pub container_id: Option<[u8; 16]>,
    pub category: String,
    pub pnp_class: String,
    pub is_connected: bool,
    pub battery: Option<u8>,
}

fn comp_key(key: DEVPROPKEY) -> DEVPROPCOMPKEY {
    DEVPROPCOMPKEY {
        Key: key,
        Store: DEVPROP_STORE_SYSTEM,
        LocaleName: PCWSTR::null(),
    }
}

fn same_prop_key(a: &DEVPROPKEY, b: &DEVPROPKEY) -> bool {
    a.pid == b.pid && a.fmtid == b.fmtid
}

fn parse_battery_percent(raw_i32: i32) -> Option<u8> {
    if (0..=100).contains(&raw_i32) {
        Some(raw_i32 as u8)
    } else {
        None
    }
}

unsafe fn read_prop_string(prop: &DEVPROPERTY) -> Option<String> {
    if prop.Buffer.is_null() || prop.BufferSize < 2 {
        return None;
    }
    let words = prop.BufferSize as usize / 2;
    let slice = std::slice::from_raw_parts(prop.Buffer as *const u16, words);
    if prop.Type == DEVPROP_TYPE_STRING_LIST {
        let joined = slice
            .split(|&c| c == 0)
            .filter(|part| !part.is_empty())
            .map(String::from_utf16_lossy)
            .collect::<Vec<_>>()
            .join(" ");
        if joined.is_empty() { None } else { Some(joined) }
    } else if prop.Type == DEVPROP_TYPE_STRING {
        let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
        let s = String::from_utf16_lossy(&slice[..end]).trim().to_string();
        if s.is_empty() { None } else { Some(s) }
    } else {
        None
    }
}

unsafe fn read_prop_bool(prop: &DEVPROPERTY) -> Option<bool> {
    if prop.Buffer.is_null() || prop.BufferSize < 1 || prop.Type != DEVPROP_TYPE_BOOLEAN {
        return None;
    }
    Some(*(prop.Buffer as *const u8) != 0)
}

unsafe fn read_prop_guid(prop: &DEVPROPERTY) -> Option<[u8; 16]> {
    if prop.Buffer.is_null() || prop.BufferSize < 16 || prop.Type != DEVPROP_TYPE_GUID {
        return None;
    }
    let mut out = [0u8; 16];
    std::ptr::copy_nonoverlapping(prop.Buffer as *const u8, out.as_mut_ptr(), 16);
    Some(out)
}

unsafe fn read_prop_battery(prop: &DEVPROPERTY) -> Option<u8> {
    if prop.Buffer.is_null() || prop.BufferSize == 0 {
        return None;
    }
    if prop.Type == DEVPROP_TYPE_BYTE && prop.BufferSize >= 1 {
        parse_battery_percent(*(prop.Buffer as *const u8) as i32)
    } else if prop.Type == DEVPROP_TYPE_UINT32 && prop.BufferSize >= 4 {
        let v = std::ptr::read_unaligned(prop.Buffer as *const u32);
        if v <= 100 { Some(v as u8) } else { None }
    } else if prop.Type == DEVPROP_TYPE_INT32 && prop.BufferSize >= 4 {
        parse_battery_percent(std::ptr::read_unaligned(prop.Buffer as *const i32))
    } else {
        None
    }
}

unsafe fn parse_dev_object(obj: &DEV_OBJECT, is_aep: bool) -> RawWirelessCandidate {
    let mut cand = RawWirelessCandidate {
        is_connected: !is_aep,
        ..Default::default()
    };
    if obj.pProperties.is_null() || obj.cPropertyCount == 0 {
        return cand;
    }
    let props = std::slice::from_raw_parts(obj.pProperties, obj.cPropertyCount as usize);
    let mut friendly = String::new();
    let mut bt_bat = None;
    let mut hid_bat = None;
    for prop in props {
        let k = &prop.CompKey.Key;
        if same_prop_key(k, &DEVPKEY_NAME) {
            if let Some(s) = read_prop_string(prop) {
                cand.name = s;
            }
        } else if same_prop_key(k, &DEVPKEY_Device_FriendlyName) {
            if let Some(s) = read_prop_string(prop) {
                friendly = s;
            }
        } else if same_prop_key(k, &PKEY_AEP_IS_CONNECTED) {
            if let Some(b) = read_prop_bool(prop) {
                cand.is_connected = b;
            }
        } else if same_prop_key(k, &PKEY_AEP_CATEGORY) {
            if let Some(s) = read_prop_string(prop) {
                cand.category = s;
            }
        } else if same_prop_key(k, &DEVPKEY_Device_Class) {
            if let Some(s) = read_prop_string(prop) {
                cand.pnp_class = s;
            }
        } else if same_prop_key(k, &PKEY_AEP_CONTAINER_ID)
            || same_prop_key(k, &DEVPKEY_Device_ContainerId)
        {
            if let Some(g) = read_prop_guid(prop) {
                cand.container_id = Some(g);
            }
        } else if same_prop_key(k, &PKEY_BT_BATTERY) {
            bt_bat = bt_bat.or_else(|| read_prop_battery(prop));
        } else if same_prop_key(k, &PKEY_HID_BATTERY) {
            hid_bat = hid_bat.or_else(|| read_prop_battery(prop));
        }
    }
    if !friendly.is_empty() {
        cand.name = friendly;
    }
    cand.battery = bt_bat.or(hid_bat);
    cand
}

pub fn classify_wireless_kind(name: &str, category: &str, pnp_class: &str) -> WirelessKind {
    let meta = format!("{} {}", category, pnp_class).to_lowercase();
    if meta.contains("mouse") || meta.contains("pointing") {
        return WirelessKind::Mouse;
    }
    if meta.contains("keyboard") {
        return WirelessKind::Keyboard;
    }
    if meta.contains("audio")
        || meta.contains("headset")
        || meta.contains("headphone")
        || meta.contains("earbud")
        || meta.contains("speaker")
        || meta.contains("microphone")
    {
        return WirelessKind::Audio;
    }
    if meta.contains("gamepad") || meta.contains("joystick") || meta.contains("controller") {
        return WirelessKind::Gamepad;
    }

    let lower = name.to_lowercase();
    if lower.contains("mouse")
        || lower.contains("chuột")
        || lower.contains("trackball")
        || lower.contains("trackpad")
        || lower.contains("mx master")
        || lower.contains("mx anywhere")
        || lower.contains("superlight")
        || lower.contains("viper")
        || lower.contains("deathadder")
        || lower.contains("basilisk")
        || lower.contains("orochi")
        || lower.contains("pebble")
    {
        WirelessKind::Mouse
    } else if lower.contains("keyboard")
        || lower.contains("keyb")
        || lower.contains("kbd")
        || lower.contains("bàn phím")
        || lower.contains("keychron")
        || lower.contains("mx keys")
        || lower.contains("k380")
    {
        WirelessKind::Keyboard
    } else if lower.contains("airpod")
        || lower.contains("buds")
        || lower.contains("headset")
        || lower.contains("headphone")
        || lower.contains("earbud")
        || lower.contains("speaker")
        || lower.contains("tai nghe")
    {
        WirelessKind::Audio
    } else if lower.contains("xbox")
        || lower.contains("dualsense")
        || lower.contains("dualshock")
        || lower.contains("gamepad")
        || lower.contains("controller")
    {
        WirelessKind::Gamepad
    } else {
        WirelessKind::Other
    }
}

pub fn merge_wireless_candidates(
    aep: Vec<RawWirelessCandidate>,
    pnp: Vec<RawWirelessCandidate>,
) -> Vec<WirelessDeviceBattery> {
    let mut used_pnp = vec![false; pnp.len()];
    let mut entries: Vec<(Option<[u8; 16]>, WirelessDeviceBattery)> = Vec::new();

    for mut a in aep {
        let a_name_l = a.name.trim().to_lowercase();
        if a_name_l.is_empty() {
            continue;
        }
        // Match by exact ContainerId first, then case-insensitive substring name match
        let matched_idx = pnp
            .iter()
            .enumerate()
            .find(|(_, p)| a.container_id.is_some() && a.container_id == p.container_id)
            .or_else(|| {
                pnp.iter().enumerate().find(|(_, p)| {
                    let pn = p.name.trim().to_lowercase();
                    !pn.is_empty() && (a_name_l.contains(&pn) || pn.contains(&a_name_l))
                })
            })
            .map(|(i, _)| i);

        if let Some(idx) = matched_idx {
            used_pnp[idx] = true;
            if a.battery.is_none() {
                a.battery = pnp[idx].battery;
            }
            if a.pnp_class.is_empty() {
                a.pnp_class = pnp[idx].pnp_class.clone();
            }
            if a.container_id.is_none() {
                a.container_id = pnp[idx].container_id;
            }
        }

        if let Some(pct) = a.battery.filter(|&v| v <= 100) {
            if a.is_connected {
                let kind = classify_wireless_kind(&a.name, &a.category, &a.pnp_class);
                entries.push((
                    a.container_id,
                    WirelessDeviceBattery {
                        name: a.name.trim().to_string(),
                        kind,
                        percent: pct,
                        is_connected: true,
                    },
                ));
            }
        }
    }

    // Standalone present PnP nodes reporting battery (e.g., HID Battery 2.4GHz mouse/keyboard or BLE GATT node)
    for (idx, p) in pnp.into_iter().enumerate() {
        if used_pnp[idx] {
            continue;
        }
        let name = p.name.trim();
        if name.is_empty() {
            continue;
        }
        if let Some(pct) = p.battery.filter(|&v| v <= 100) {
            let kind = classify_wireless_kind(name, &p.category, &p.pnp_class);
            entries.push((
                p.container_id,
                WirelessDeviceBattery {
                    name: name.to_string(),
                    kind,
                    percent: pct,
                    is_connected: true,
                },
            ));
        }
    }

    // Deduplicate by container_id (when present) or lowercase name, keeping the most specific WirelessKind
    let mut dedup: Vec<(Option<[u8; 16]>, WirelessDeviceBattery)> = Vec::new();
    for (cid, dev) in entries {
        let dl = dev.name.to_lowercase();
        let existing = dedup.iter_mut().find(|(ecid, edev)| {
            (cid.is_some() && *ecid == cid) || edev.name.to_lowercase() == dl
        });
        if let Some((_, edev)) = existing {
            if dev.kind < edev.kind {
                *edev = dev;
            }
        } else {
            dedup.push((cid, dev));
        }
    }

    let mut out: Vec<WirelessDeviceBattery> = dedup.into_iter().map(|(_, d)| d).collect();
    out.sort_by(|a, b| a.kind.cmp(&b.kind).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    out.truncate(4);
    out
}

pub fn read_wireless_batteries() -> Vec<WirelessDeviceBattery> {
    let mut aep_cands = Vec::new();
    let mut pnp_cands = Vec::new();

    unsafe {
        // Query 1: Paired Bluetooth Classic + BLE Association Endpoints (tightly filtered to avoid 30s discovery stall)
        let req_aep = [
            comp_key(DEVPKEY_NAME),
            comp_key(PKEY_AEP_IS_CONNECTED),
            comp_key(PKEY_AEP_CATEGORY),
            comp_key(PKEY_AEP_CONTAINER_ID),
            comp_key(PKEY_BT_BATTERY),
            comp_key(PKEY_HID_BATTERY),
        ];
        let mut g_bt = GUID_BT_CLASSIC;
        let mut g_ble = GUID_BT_LE;
        let mut dev_true: u8 = DEVPROP_TRUE.0;
        let filt_aep = [
            DEVPROP_FILTER_EXPRESSION {
                Operator: DEVPROP_OPERATOR_AND_OPEN,
                Property: DEVPROPERTY::default(),
            },
            DEVPROP_FILTER_EXPRESSION {
                Operator: DEVPROP_OPERATOR_OR_OPEN,
                Property: DEVPROPERTY::default(),
            },
            DEVPROP_FILTER_EXPRESSION {
                Operator: DEVPROP_OPERATOR_EQUALS,
                Property: DEVPROPERTY {
                    CompKey: comp_key(PKEY_AEP_PROTOCOL_ID),
                    Type: DEVPROP_TYPE_GUID,
                    BufferSize: std::mem::size_of::<GUID>() as u32,
                    Buffer: (&mut g_bt as *mut GUID) as *mut c_void,
                },
            },
            DEVPROP_FILTER_EXPRESSION {
                Operator: DEVPROP_OPERATOR_EQUALS,
                Property: DEVPROPERTY {
                    CompKey: comp_key(PKEY_AEP_PROTOCOL_ID),
                    Type: DEVPROP_TYPE_GUID,
                    BufferSize: std::mem::size_of::<GUID>() as u32,
                    Buffer: (&mut g_ble as *mut GUID) as *mut c_void,
                },
            },
            DEVPROP_FILTER_EXPRESSION {
                Operator: DEVPROP_OPERATOR_OR_CLOSE,
                Property: DEVPROPERTY::default(),
            },
            DEVPROP_FILTER_EXPRESSION {
                Operator: DEVPROP_OPERATOR_EQUALS,
                Property: DEVPROPERTY {
                    CompKey: comp_key(PKEY_AEP_IS_PAIRED),
                    Type: DEVPROP_TYPE_BOOLEAN,
                    BufferSize: 1,
                    Buffer: (&mut dev_true as *mut u8) as *mut c_void,
                },
            },
            DEVPROP_FILTER_EXPRESSION {
                Operator: DEVPROP_OPERATOR_AND_CLOSE,
                Property: DEVPROPERTY::default(),
            },
        ];
        let mut count_aep: u32 = 0;
        let mut ptr_aep: *mut DEV_OBJECT = std::ptr::null_mut();
        if DevGetObjects(
            DevObjectTypeAEP,
            0,
            Some(&req_aep),
            Some(&filt_aep),
            &mut count_aep,
            &mut ptr_aep,
        )
        .is_ok()
            && !ptr_aep.is_null()
        {
            let slice = std::slice::from_raw_parts(ptr_aep, count_aep as usize);
            for obj in slice {
                aep_cands.push(parse_dev_object(obj, true));
            }
            DevFreeObjects(slice);
        }

        // Query 2: Present PnP devices exposing Bluetooth or HID Battery properties
        let req_pnp = [
            comp_key(DEVPKEY_NAME),
            comp_key(DEVPKEY_Device_FriendlyName),
            comp_key(DEVPKEY_Device_Class),
            comp_key(DEVPKEY_Device_ContainerId),
            comp_key(PKEY_BT_BATTERY),
            comp_key(PKEY_HID_BATTERY),
        ];
        let mut dev_present: u8 = DEVPROP_TRUE.0;
        let filt_pnp = [
            DEVPROP_FILTER_EXPRESSION {
                Operator: DEVPROP_OPERATOR_AND_OPEN,
                Property: DEVPROPERTY::default(),
            },
            DEVPROP_FILTER_EXPRESSION {
                Operator: DEVPROP_OPERATOR_EQUALS,
                Property: DEVPROPERTY {
                    CompKey: comp_key(DEVPKEY_Device_IsPresent),
                    Type: DEVPROP_TYPE_BOOLEAN,
                    BufferSize: 1,
                    Buffer: (&mut dev_present as *mut u8) as *mut c_void,
                },
            },
            DEVPROP_FILTER_EXPRESSION {
                Operator: DEVPROP_OPERATOR_OR_OPEN,
                Property: DEVPROPERTY::default(),
            },
            DEVPROP_FILTER_EXPRESSION {
                Operator: DEVPROP_OPERATOR_EXISTS,
                Property: DEVPROPERTY {
                    CompKey: comp_key(PKEY_BT_BATTERY),
                    ..Default::default()
                },
            },
            DEVPROP_FILTER_EXPRESSION {
                Operator: DEVPROP_OPERATOR_EXISTS,
                Property: DEVPROPERTY {
                    CompKey: comp_key(PKEY_HID_BATTERY),
                    ..Default::default()
                },
            },
            DEVPROP_FILTER_EXPRESSION {
                Operator: DEVPROP_OPERATOR_OR_CLOSE,
                Property: DEVPROPERTY::default(),
            },
            DEVPROP_FILTER_EXPRESSION {
                Operator: DEVPROP_OPERATOR_AND_CLOSE,
                Property: DEVPROPERTY::default(),
            },
        ];
        let mut count_pnp: u32 = 0;
        let mut ptr_pnp: *mut DEV_OBJECT = std::ptr::null_mut();
        if DevGetObjects(
            DevObjectTypeDevice,
            0,
            Some(&req_pnp),
            Some(&filt_pnp),
            &mut count_pnp,
            &mut ptr_pnp,
        )
        .is_ok()
            && !ptr_pnp.is_null()
        {
            let slice = std::slice::from_raw_parts(ptr_pnp, count_pnp as usize);
            for obj in slice {
                pnp_cands.push(parse_dev_object(obj, false));
            }
            DevFreeObjects(slice);
        }
    }

    merge_wireless_candidates(aep_cands, pnp_cands)
}

pub fn format_local_clock() -> String {
    unsafe {
        let st = windows::Win32::System::SystemInformation::GetLocalTime();
        format!("{:02}:{:02}", st.wHour, st.wMinute)
    }
}

pub struct SystemStatsSampler {
    prev_idle: u64,
    prev_total: u64,
    has_prev: bool,
}

impl Default for SystemStatsSampler {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemStatsSampler {
    pub fn new() -> Self {
        let mut s = Self {
            prev_idle: 0,
            prev_total: 0,
            has_prev: false,
        };
        let _ = s.sample_with_dt();
        s
    }

    pub fn reset(&mut self) {
        self.prev_idle = 0;
        self.prev_total = 0;
        self.has_prev = false;
    }

    pub fn sample_with_dt(&mut self) -> (u8, u8, f32, u64) {
        let (cpu, total_sys_dt) = self.sample_cpu_with_dt();
        let ram = sample_memory_percent();
        let self_ws = sample_self_ws_mb();
        (cpu, ram, self_ws, total_sys_dt)
    }

    #[allow(dead_code)]
    pub fn sample(&mut self) -> (u8, u8, f32) {
        let (cpu, ram, self_ws, _) = self.sample_with_dt();
        (cpu, ram, self_ws)
    }

    fn sample_cpu_with_dt(&mut self) -> (u8, u64) {
        unsafe {
            let mut idle = FILETIME::default();
            let mut kernel = FILETIME::default();
            let mut user = FILETIME::default();
            if GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).is_err() {
                return (0, 0);
            }
            let ft_to_u64 = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | (f.dwLowDateTime as u64);
            let i = ft_to_u64(idle);
            let k = ft_to_u64(kernel);
            let u = ft_to_u64(user);
            let total = k.saturating_add(u);
            if !self.has_prev {
                self.prev_idle = i;
                self.prev_total = total;
                self.has_prev = true;
                return (0, 0);
            }
            let dt = total.saturating_sub(self.prev_total);
            let di = i.saturating_sub(self.prev_idle);
            self.prev_idle = i;
            self.prev_total = total;
            if dt == 0 {
                return (0, 0);
            }
            let busy = dt.saturating_sub(di);
            let pct = (((busy as f64 / dt as f64) * 100.0).round() as i32).clamp(0, 100) as u8;
            (pct, dt)
        }
    }
}

pub struct TopProcessSampler {
    prev_times: HashMap<u32, u64>,
}

impl Default for TopProcessSampler {
    fn default() -> Self {
        Self::new()
    }
}

impl TopProcessSampler {
    pub fn new() -> Self {
        Self {
            prev_times: HashMap::new(),
        }
    }

    pub fn reset(&mut self) {
        self.prev_times.clear();
    }

    /// Captures a clean baseline snapshot so the next 1s sample computes accurate CPU deltas.
    pub fn seed(&mut self) {
        self.reset();
        let _ = self.sample(0);
    }

    pub fn sample(&mut self, total_sys_dt: u64) -> Vec<ProcessEntry> {
        let mut next_times: HashMap<u32, u64> = HashMap::with_capacity(self.prev_times.len().max(64));
        // Aggregate multi-process apps (Chrome, Edge, VS Code) by friendly name: (rep_pid, sum_cpu, sum_mem, count)
        let mut grouped: HashMap<String, (u32, f32, f32, u32)> = HashMap::with_capacity(48);
        let ft_to_u64 = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | (f.dwLowDateTime as u64);

        unsafe {
            let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
                return Vec::new();
            };
            let mut pe = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            if Process32FirstW(snap, &mut pe).is_ok() {
                loop {
                    let pid = pe.th32ProcessID;
                    if pid != 0 && pid != 4 {
                        if let Ok(proc_h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                            let name_end = pe
                                .szExeFile
                                .iter()
                                .position(|&c| c == 0)
                                .unwrap_or(pe.szExeFile.len());
                            let raw_name = String::from_utf16_lossy(&pe.szExeFile[..name_end]);
                            let app_name = format_app_name_from_exe(&raw_name);
                            let mut created = FILETIME::default();
                            let mut exited = FILETIME::default();
                            let mut kernel = FILETIME::default();
                            let mut user = FILETIME::default();
                            let times_ok = GetProcessTimes(
                                proc_h,
                                &mut created,
                                &mut exited,
                                &mut kernel,
                                &mut user,
                            )
                            .is_ok();
                            let mut pmc = PROCESS_MEMORY_COUNTERS {
                                cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
                                ..Default::default()
                            };
                            let mem_mb = if K32GetProcessMemoryInfo(proc_h, &mut pmc, pmc.cb).as_bool() {
                                pmc.WorkingSetSize as f32 / (1024.0 * 1024.0)
                            } else {
                                0.0
                            };
                            let _ = CloseHandle(proc_h);

                            if times_ok {
                                let cur_t = ft_to_u64(kernel).saturating_add(ft_to_u64(user));
                                next_times.insert(pid, cur_t);
                                if total_sys_dt > 0 {
                                    let cpu_pct = self
                                        .prev_times
                                        .get(&pid)
                                        .map(|&prev_t| {
                                            let dt = cur_t.saturating_sub(prev_t);
                                            ((dt as f64 / total_sys_dt as f64) * 100.0)
                                                .clamp(0.0, 100.0)
                                                as f32
                                        })
                                        .unwrap_or(0.0);
                                    let entry = grouped
                                        .entry(app_name)
                                        .or_insert((pid, 0.0, 0.0, 0));
                                    entry.1 = (entry.1 + cpu_pct).min(100.0);
                                    entry.2 += mem_mb;
                                    entry.3 += 1;
                                }
                            }
                        }
                    }
                    if Process32NextW(snap, &mut pe).is_err() {
                        break;
                    }
                }
            }
            let _ = CloseHandle(snap);
        }

        // Replacing prev_times prunes all exited PIDs every tick.
        self.prev_times = next_times;
        let mut entries: Vec<ProcessEntry> = grouped
            .into_iter()
            .map(|(base_name, (pid, cpu_pct, mem_mb, count))| {
                let name = if count > 1 {
                    format!("{base_name} ({count})")
                } else {
                    base_name
                };
                ProcessEntry {
                    pid,
                    name,
                    cpu_pct,
                    mem_mb,
                }
            })
            .collect();
        entries.sort_by(|a, b| {
            b.cpu_pct
                .total_cmp(&a.cpu_pct)
                .then_with(|| b.mem_mb.total_cmp(&a.mem_mb))
        });
        entries.truncate(3);
        entries
    }
}

struct RmSessionGuard(u32);

impl Drop for RmSessionGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = RmEndSession(self.0);
        }
    }
}

fn query_rm_batch(paths: &[&str]) -> Result<Vec<String>, ()> {
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let wide_paths: Vec<Vec<u16>> = paths
        .iter()
        .map(|p| p.encode_utf16().chain(std::iter::once(0)).collect())
        .collect();
    let pcwstrs: Vec<PCWSTR> = wide_paths.iter().map(|w| PCWSTR(w.as_ptr())).collect();

    unsafe {
        let mut session_handle: u32 = 0;
        let mut session_key = [0u16; (CCH_RM_SESSION_KEY as usize) + 1];
        if RmStartSession(&mut session_handle, 0, PWSTR(session_key.as_mut_ptr())) != ERROR_SUCCESS
        {
            return Err(());
        }
        let _guard = RmSessionGuard(session_handle);

        if RmRegisterResources(session_handle, Some(&pcwstrs), None, None) != ERROR_SUCCESS {
            return Err(());
        }

        let mut needed: u32 = 0;
        let mut count: u32 = 0;
        let mut reason: u32 = 0;
        let first_rc = RmGetList(session_handle, &mut needed, &mut count, None, &mut reason);
        if first_rc == ERROR_SUCCESS && needed == 0 {
            return Ok(Vec::new());
        }
        if first_rc != ERROR_MORE_DATA && needed == 0 {
            return Err(());
        }

        for _ in 0..3 {
            let cap = (needed as usize).clamp(1, 128);
            let mut apps = vec![RM_PROCESS_INFO::default(); cap];
            count = cap as u32;
            let rc = RmGetList(
                session_handle,
                &mut needed,
                &mut count,
                Some(apps.as_mut_ptr()),
                &mut reason,
            );
            if rc == ERROR_SUCCESS || (rc == ERROR_MORE_DATA && cap == 128 && count > 0) {
                let mut names: Vec<String> = Vec::new();
                for info in apps.iter().take((count as usize).min(cap)) {
                    let end = info
                        .strAppName
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(info.strAppName.len());
                    let raw = String::from_utf16_lossy(&info.strAppName[..end])
                        .trim()
                        .to_string();
                    let label = if raw.is_empty() {
                        format!("PID {}", info.Process.dwProcessId)
                    } else {
                        raw
                    };
                    if !names.iter().any(|n| n.eq_ignore_ascii_case(&label)) {
                        names.push(label);
                    }
                }
                return Ok(names);
            }
            if rc != ERROR_MORE_DATA {
                return Err(());
            }
        }
        Err(())
    }
}

fn resolve_lock_batch(batch: &[&str], out: &mut HashMap<String, FileLockStatus>) {
    if batch.is_empty() {
        return;
    }
    match query_rm_batch(batch) {
        Ok(lockers) if lockers.is_empty() => {
            for &p in batch {
                let status = if Path::new(p).exists() {
                    FileLockStatus::Clean
                } else {
                    FileLockStatus::Missing
                };
                out.insert(p.to_string(), status);
            }
        }
        Ok(lockers) if batch.len() == 1 => {
            let status = if Path::new(batch[0]).exists() {
                FileLockStatus::Locked(lockers)
            } else {
                FileLockStatus::Missing
            };
            out.insert(batch[0].to_string(), status);
        }
        Err(()) if batch.len() == 1 => {
            out.insert(batch[0].to_string(), FileLockStatus::Error);
        }
        Ok(_) | Err(()) => {
            let mid = batch.len() / 2;
            resolve_lock_batch(&batch[..mid], out);
            resolve_lock_batch(&batch[mid..], out);
        }
    }
}

pub fn find_file_locks(paths: &[String]) -> Vec<(String, FileLockStatus)> {
    let mut resolved: HashMap<String, FileLockStatus> = HashMap::with_capacity(paths.len());
    let mut existing: Vec<&str> = Vec::with_capacity(paths.len());
    for p in paths {
        if !Path::new(p).exists() {
            resolved.insert(p.clone(), FileLockStatus::Missing);
        } else {
            existing.push(p.as_str());
        }
    }
    if !existing.is_empty() {
        resolve_lock_batch(&existing, &mut resolved);
    }
    paths
        .iter()
        .map(|p| {
            let st = resolved.remove(p).unwrap_or(FileLockStatus::Error);
            (p.clone(), st)
        })
        .collect()
}

fn sample_memory_percent() -> u8 {
    unsafe {
        let mut mem = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        if GlobalMemoryStatusEx(&mut mem).is_ok() {
            mem.dwMemoryLoad.min(100) as u8
        } else {
            0
        }
    }
}

pub fn sample_self_ws_mb() -> f32 {
    unsafe {
        let mut pmc = PROCESS_MEMORY_COUNTERS {
            cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
            ..Default::default()
        };
        if K32GetProcessMemoryInfo(GetCurrentProcess(), &mut pmc, pmc.cb).as_bool() {
            pmc.WorkingSetSize as f32 / (1024.0 * 1024.0)
        } else {
            0.0
        }
    }
}

pub fn trim_working_set() {
    unsafe {
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

pub fn harden_dll_search_path() {
    unsafe {
        let _ = SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32);
    }
}

/// Pure geometric check separating true F11 / borderless fullscreen (`wr == mr`)
/// from normal maximized desktop windows (`wr` constrained to `rc_work` OR overhanging by `WS_MAXIMIZE` frame border).
pub fn is_rect_true_fullscreen(wr: RECT, mr: RECT, rc_work: RECT, style: u32) -> bool {
    const TOL: i32 = 1;
    let covers_monitor = wr.left <= mr.left + TOL
        && wr.top <= mr.top + TOL
        && wr.right >= mr.right - TOL
        && wr.bottom >= mr.bottom - TOL;
    if !covers_monitor {
        return false;
    }
    let is_maximized = (style & WS_MAXIMIZE.0) != 0;
    if is_maximized {
        // When taskbar is auto-hidden (`rc_work == mr`), a normal maximized window overhangs
        // the monitor edges by its invisible resize border (typically 7..11 px, e.g. -8,-8,1928,1088),
        // whereas browser F11 / fullscreen video snaps flush to (mr.left, mr.top, mr.right, mr.bottom).
        let overhangs_frame = wr.top < mr.top - 2 || wr.left < mr.left - 2;
        if overhangs_frame && rc_work.bottom >= mr.bottom - 2 {
            return false;
        }
    }
    true
}

pub fn is_primary_monitor_fullscreen(self_hwnd: HWND) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() || fg == self_hwnd {
            return false;
        }
        let mut buf = [0u16; 128];
        let len = GetClassNameW(fg, &mut buf).max(0) as usize;
        let cls = &buf[..len.min(buf.len())];
        let eq_ascii = |u: &[u16], s: &str| {
            u.len() == s.len() && u.iter().zip(s.bytes()).all(|(&w, b)| w == b as u16)
        };
        if eq_ascii(cls, "Progman")
            || eq_ascii(cls, "WorkerW")
            || eq_ascii(cls, "Shell_TrayWnd")
            || eq_ascii(cls, "Shell_SecondaryTrayWnd")
        {
            return false;
        }
        let self_mon = MonitorFromWindow(self_hwnd, MONITOR_DEFAULTTONEAREST);
        let fg_mon = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
        if fg_mon.0.is_null() || (!self_mon.0.is_null() && fg_mon != self_mon) {
            // Foreground window is on a different monitor -> never hide island on our monitor!
            return false;
        }
        if let Ok(state) = SHQueryUserNotificationState() {
            if state == QUNS_RUNNING_D3D_FULL_SCREEN || state == QUNS_PRESENTATION_MODE {
                return true;
            }
        }
        let mut wr = RECT::default();
        if GetWindowRect(fg, &mut wr).is_err() {
            return false;
        }
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(fg_mon, &mut mi).as_bool() {
            return false;
        }
        let style = GetWindowLongW(fg, GWL_STYLE) as u32;
        is_rect_true_fullscreen(wr, mi.rcMonitor, mi.rcWork, style)
    }
}

/// Returns `(monitor_left_px, monitor_width_px, safe_top_y_px)` for the monitor hosting `hwnd`.
/// On standard bottom/side taskbars, `safe_top_y_px == monitor_top_px` (`0` on primary), preserving Top-Docked Notch;
/// if the user docks the Windows taskbar at the top edge, shifts cleanly below `rcWork.top`.
pub fn monitor_dock_metrics(hwnd: HWND) -> (i32, i32, i32) {
    unsafe {
        let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if !mon.0.is_null() {
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(mon, &mut mi).as_bool() {
                let mr = mi.rcMonitor;
                let mw = (mr.right - mr.left).max(640);
                let top_y = if mi.rcWork.top > mr.top {
                    mi.rcWork.top
                } else {
                    mr.top
                };
                return (mr.left, mw, top_y);
            }
        }
        let sw = windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(
            windows::Win32::UI::WindowsAndMessaging::SM_CXSCREEN,
        )
        .max(640);
        (0, sw, 0)
    }
}

pub fn set_keep_awake(enable: bool) {
    unsafe {
        let flags = if enable {
            ES_CONTINUOUS | ES_DISPLAY_REQUIRED
        } else {
            ES_CONTINUOUS
        };
        let _ = SetThreadExecutionState(flags);
    }
}

pub fn play_gentle_chime() {
    unsafe {
        let _ = MessageBeep(MB_ICONASTERISK);
    }
}

pub fn is_dangerous_executable_path(path: &str) -> bool {
    let tail = path
        .trim()
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(path)
        .trim();
    let after_drive = if tail.len() >= 2
        && tail.as_bytes()[0].is_ascii_alphabetic()
        && tail.as_bytes()[1] == b':'
    {
        &tail[2..]
    } else {
        tail
    };
    let no_ads = after_drive
        .split_once(':')
        .map(|(head, _)| head)
        .unwrap_or(after_drive);
    let cleaned = no_ads.trim_end_matches(|c: char| c == '.' || c.is_whitespace());
    let ext = cleaned
        .rsplit_once('.')
        .map(|(_, e)| e.trim().to_ascii_lowercase())
        .unwrap_or_default();
    matches!(
        ext.as_str(),
        "exe"
            | "bat"
            | "cmd"
            | "com"
            | "msi"
            | "ps1"
            | "vbs"
            | "vbe"
            | "js"
            | "jse"
            | "wsf"
            | "wsh"
            | "scr"
            | "pif"
            | "hta"
            | "lnk"
            | "reg"
            | "msc"
            | "url"
            | "cpl"
            | "chm"
            | "jar"
            | "py"
            | "pyw"
            | "scf"
            | "sct"
            | "ws"
            | "application"
            | "appref-ms"
            | "xbap"
            | "msp"
            | "msu"
            | "diagcab"
            | "msix"
            | "appx"
            | "iso"
            | "vhd"
            | "vhdx"
            | "img"
            | "inf"
            | "gadget"
            | "psm1"
            | "psd1"
            | "ps1xml"
            | "docm"
            | "xlsm"
            | "pptm"
    )
}

pub fn reveal_in_explorer(target: &str) {
    if is_unc_path(target) || !Path::new(target).exists() {
        return;
    }
    unsafe {
        let path_h = HSTRING::from(target);
        let pidl = ILCreateFromPathW(PCWSTR(path_h.as_ptr()));
        if !pidl.is_null() {
            let _ = SHOpenFolderAndSelectItems(pidl, None, 0);
            ILFree(Some(pidl));
        }
    }
}

struct FocusSearchCtx {
    needle: String,
    found_hwnd: HWND,
}

pub fn app_names_match(source_app: &str, app_name: &str) -> bool {
    let needle = source_app.trim().to_lowercase();
    let cand = app_name.trim().to_lowercase();
    if needle.is_empty() || cand.is_empty() || needle == "hệ thống" || cand == "system" {
        return false;
    }
    if cand == needle {
        return true;
    }
    // Avoid accidental single/two-letter substring matches across unrelated apps.
    if needle.chars().count() < 3 || cand.chars().count() < 3 {
        return false;
    }
    cand.contains(&needle) || needle.contains(&cand)
}

unsafe extern "system" fn enum_focus_app_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam.0 as *mut FocusSearchCtx);
    if !IsWindowVisible(hwnd).as_bool() || GetWindowTextLengthW(hwnd) <= 0 {
        return BOOL(1);
    }
    let mut pid: u32 = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == 0 || pid == std::process::id() {
        return BOOL(1);
    }
    let app_name = process_friendly_name(pid);
    if app_names_match(&ctx.needle, &app_name) {
        ctx.found_hwnd = hwnd;
        return BOOL(0);
    }
    BOOL(1)
}

pub fn focus_app_window_by_name(source_app: &str) -> bool {
    let needle = source_app.trim().to_lowercase();
    if needle.is_empty() || needle == "hệ thống" {
        return false;
    }
    let mut ctx = FocusSearchCtx {
        needle,
        found_hwnd: HWND::default(),
    };
    unsafe {
        let _ = EnumWindows(
            Some(enum_focus_app_proc),
            LPARAM((&mut ctx as *mut FocusSearchCtx) as isize),
        );
        if !ctx.found_hwnd.0.is_null() {
            if IsIconic(ctx.found_hwnd).as_bool() {
                let _ = ShowWindow(ctx.found_hwnd, SW_RESTORE);
            }
            let _ = SetForegroundWindow(ctx.found_hwnd);
            return true;
        }
    }
    false
}

pub fn open_path_shell(target: &str) {
    if is_unc_path(target) || !Path::new(target).exists() {
        return;
    }
    let parent_h = Path::new(target)
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(|p| HSTRING::from(p.to_string_lossy().as_ref()));
    unsafe {
        let verb = HSTRING::from("open");
        let path = HSTRING::from(target);
        let dir = parent_h
            .as_ref()
            .map(|h| PCWSTR(h.as_ptr()))
            .unwrap_or(PCWSTR::null());
        let _ = ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(path.as_ptr()),
            None,
            dir,
            SW_SHOWNORMAL,
        );
    }
}

pub fn launch_screen_snip() {
    unsafe {
        let verb = HSTRING::from("open");
        let uri = HSTRING::from("ms-screenclip:");
        let _ = ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(uri.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        );
    }
}

unsafe fn open_clipboard_with_retry(hwnd: HWND) -> bool {
    for attempt in 0..3 {
        if OpenClipboard(hwnd).is_ok() {
            return true;
        }
        if attempt < 2 {
            std::thread::sleep(std::time::Duration::from_millis(6));
        }
    }
    false
}

pub fn copy_files_to_clipboard_seq(hwnd: HWND, paths: &[String]) -> Option<u32> {
    let valid: Vec<Vec<u16>> = paths
        .iter()
        .filter(|p| std::path::Path::new(p).exists())
        .map(|p| p.encode_utf16().chain(std::iter::once(0)).collect())
        .collect();
    if valid.is_empty() {
        return None;
    }

    let mut payload_u16: Vec<u16> = Vec::new();
    for p in valid {
        payload_u16.extend_from_slice(&p);
    }
    payload_u16.push(0); // final double-null terminator

    let header_size = std::mem::size_of::<DROPFILES>();
    let payload_bytes = payload_u16.len() * 2;
    let total_bytes = header_size + payload_bytes;

    unsafe {
        if !open_clipboard_with_retry(hwnd) {
            return None;
        }
        if EmptyClipboard().is_err() {
            let _ = CloseClipboard();
            return None;
        }
        let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, total_bytes) else {
            let _ = CloseClipboard();
            return None;
        };
        let ptr = GlobalLock(hmem) as *mut u8;
        if ptr.is_null() {
            let _ = windows::Win32::Foundation::GlobalFree(HGLOBAL(hmem.0));
            let _ = CloseClipboard();
            return None;
        }
        let df = DROPFILES {
            pFiles: header_size as u32,
            pt: POINT { x: 0, y: 0 },
            fNC: BOOL(0),
            fWide: BOOL(1),
        };
        std::ptr::write(ptr as *mut DROPFILES, df);
        std::ptr::copy_nonoverlapping(
            payload_u16.as_ptr() as *const u8,
            ptr.add(header_size),
            payload_bytes,
        );
        let _ = GlobalUnlock(hmem);

        let ok = SetClipboardData(CF_HDROP.0 as u32, HANDLE(hmem.0)).is_ok();
        let _ = CloseClipboard();
        // Read sequence number AFTER CloseClipboard so any synthesized format bump is included.
        let seq = if ok {
            Some(GetClipboardSequenceNumber())
        } else {
            None
        };
        // When SetClipboardData succeeds, clipboard owns HGLOBAL; do not free it.
        if !ok {
            let _ = windows::Win32::Foundation::GlobalFree(HGLOBAL(hmem.0));
        }
        seq
    }
}

pub fn clipboard_sequence_number() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}

/// Opens the clipboard ONCE (with retry), checks password-manager exclusion markers,
/// and reads UTF-16 text up to `MAX_CLIP_CHARS` without splitting surrogate pairs.
pub fn read_clipboard_text_if_safe(hwnd: HWND) -> Option<String> {
    static FMT_EXCLUDE: OnceLock<u32> = OnceLock::new();
    static FMT_CAN_HISTORY: OnceLock<u32> = OnceLock::new();

    let fmt_exclude = *FMT_EXCLUDE.get_or_init(|| unsafe {
        let name = HSTRING::from("ExcludeClipboardContentFromMonitorProcessing");
        RegisterClipboardFormatW(PCWSTR(name.as_ptr()))
    });
    let fmt_history = *FMT_CAN_HISTORY.get_or_init(|| unsafe {
        let name = HSTRING::from("CanIncludeInClipboardHistory");
        RegisterClipboardFormatW(PCWSTR(name.as_ptr()))
    });

    unsafe {
        if fmt_exclude != 0 && IsClipboardFormatAvailable(fmt_exclude).is_ok() {
            return None;
        }
        if IsClipboardFormatAvailable(CF_UNICODETEXT.0 as u32).is_err() {
            return None;
        }
        if !open_clipboard_with_retry(hwnd) {
            return None;
        }
        let out = (|| {
            if fmt_exclude != 0 && IsClipboardFormatAvailable(fmt_exclude).is_ok() {
                return None;
            }
            if fmt_history != 0 && IsClipboardFormatAvailable(fmt_history).is_ok() {
                if let Ok(h) = GetClipboardData(fmt_history) {
                    let hg = HGLOBAL(h.0);
                    if GlobalSize(hg) >= 4 {
                        let ptr = GlobalLock(hg) as *const u32;
                        if !ptr.is_null() {
                            let val = *ptr;
                            let _ = GlobalUnlock(hg);
                            if val == 0 {
                                return None;
                            }
                        }
                    }
                }
            }
            let h = GetClipboardData(CF_UNICODETEXT.0 as u32).ok()?;
            let hg = HGLOBAL(h.0);
            let byte_len = GlobalSize(hg);
            if byte_len < 2 {
                return None;
            }
            let ptr = GlobalLock(hg) as *const u16;
            if ptr.is_null() {
                return None;
            }
            let max_words = (byte_len / 2).min(MAX_CLIP_CHARS * 2 + 2);
            let slice = std::slice::from_raw_parts(ptr, max_words);
            let mut end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
            // Do not slice through a UTF-16 high surrogate at the cap boundary.
            if end > 0 && (0xD800..=0xDBFF).contains(&slice[end - 1]) {
                end -= 1;
            }
            let s = String::from_utf16_lossy(&slice[..end]);
            let _ = GlobalUnlock(hg);
            if s.trim().is_empty() { None } else { Some(s) }
        })();
        let _ = CloseClipboard();
        out
    }
}

pub fn write_clipboard_text_seq(hwnd: HWND, text: &str) -> Option<u32> {
    if text.is_empty() {
        return None;
    }
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let total_bytes = wide.len() * 2;
    unsafe {
        if !open_clipboard_with_retry(hwnd) {
            return None;
        }
        if EmptyClipboard().is_err() {
            let _ = CloseClipboard();
            return None;
        }
        let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, total_bytes) else {
            let _ = CloseClipboard();
            return None;
        };
        let ptr = GlobalLock(hmem) as *mut u8;
        if ptr.is_null() {
            let _ = windows::Win32::Foundation::GlobalFree(HGLOBAL(hmem.0));
            let _ = CloseClipboard();
            return None;
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr() as *const u8, ptr, total_bytes);
        let _ = GlobalUnlock(hmem);
        let ok = SetClipboardData(CF_UNICODETEXT.0 as u32, HANDLE(hmem.0)).is_ok();
        let _ = CloseClipboard();
        // Read sequence number AFTER CloseClipboard so any synthesized format bump is included.
        let seq = if ok {
            Some(GetClipboardSequenceNumber())
        } else {
            None
        };
        if !ok {
            let _ = windows::Win32::Foundation::GlobalFree(HGLOBAL(hmem.0));
        }
        seq
    }
}

pub fn format_app_name_from_exe(raw_path: &str) -> String {
    let base = raw_path
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(raw_path)
        .trim();
    let stem = base
        .strip_suffix(".exe")
        .or_else(|| base.strip_suffix(".EXE"))
        .unwrap_or(base)
        .trim();
    match stem.to_ascii_lowercase().as_str() {
        "chrome" => "Chrome".to_string(),
        "msedge" => "Edge".to_string(),
        "firefox" => "Firefox".to_string(),
        "spotify" => "Spotify".to_string(),
        "discord" => "Discord".to_string(),
        "code" => "VS Code".to_string(),
        "zalo" | "zalocall" => "Zalo".to_string(),
        "vlc" => "VLC".to_string(),
        "coccoc" | "browser" => "Cốc Cốc".to_string(),
        _ => {
            let mut chars = stem.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => "App".to_string(),
            }
        }
    }
}

fn process_friendly_name(pid: u32) -> String {
    if pid == 0 {
        return "System".to_string();
    }
    unsafe {
        let Ok(proc_h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return format!("App {pid}");
        };
        let mut buf = [0u16; 260];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            proc_h,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut size,
        )
        .is_ok();
        let _ = CloseHandle(proc_h);
        if ok && size > 0 {
            let path = String::from_utf16_lossy(&buf[..size as usize]);
            format_app_name_from_exe(&path)
        } else {
            format!("App {pid}")
        }
    }
}

fn shorten_audio_device_name(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    // Turn "Speakers (Realtek(R) Audio)" or "Headphones (AirPods Pro)" into concise badge text.
    if let Some((prefix, rest)) = trimmed.split_once('(') {
        let p = prefix.trim();
        let inner = rest.trim_end_matches(')').trim();
        let p_low = p.to_lowercase();
        if (p_low == "headphones" || p_low == "headset" || p_low.contains("tai nghe"))
            && !inner.is_empty()
            && !inner.to_lowercase().contains("realtek")
        {
            return inner.chars().take(18).collect();
        }
        if p_low == "speakers" {
            return "Loa".to_string();
        }
        if p_low == "headphones" || p_low == "headset" {
            return "Tai nghe".to_string();
        }
        if !p.is_empty() {
            return p.chars().take(18).collect();
        }
    }
    trimmed.chars().take(18).collect()
}

unsafe fn read_endpoint_id_and_name(device: &IMMDevice) -> (String, String) {
    let id = match device.GetId() {
        Ok(pwstr) => {
            let s = pwstr.to_string().unwrap_or_default();
            CoTaskMemFree(Some(pwstr.0 as *const _));
            s
        }
        Err(_) => String::new(),
    };
    let mut friendly = String::new();
    if let Ok(store) = device.OpenPropertyStore(STGM_READ) {
        let pkey = PROPERTYKEY {
            fmtid: DEVPKEY_Device_FriendlyName.fmtid,
            pid: DEVPKEY_Device_FriendlyName.pid,
        };
        if let Ok(pv) = store.GetValue(&pkey) {
            friendly = shorten_audio_device_name(&pv.to_string());
        }
    }
    (id, friendly)
}

pub struct AudioController {
    enumerator: Option<IMMDeviceEnumerator>,
    volume: Option<IAudioEndpointVolume>,
    session_mgr: Option<IAudioSessionManager2>,
    endpoint_id: String,
    device_name: String,
    proc_name_cache: HashMap<u32, String>,
}

impl Default for AudioController {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioController {
    pub fn new() -> Self {
        Self {
            enumerator: None,
            volume: None,
            session_mgr: None,
            endpoint_id: String::new(),
            device_name: String::new(),
            proc_name_cache: HashMap::new(),
        }
    }

    pub fn device_name(&self) -> &str {
        &self.device_name
    }

    fn cached_app_name(&mut self, pid: u32) -> String {
        if let Some(name) = self.proc_name_cache.get(&pid) {
            return name.clone();
        }
        let name = process_friendly_name(pid);
        self.proc_name_cache.insert(pid, name.clone());
        name
    }

    fn bind_device(&mut self, device: &IMMDevice) -> bool {
        unsafe {
            let Ok(vol) = device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) else {
                return false;
            };
            let (id, friendly) = read_endpoint_id_and_name(device);
            self.session_mgr = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None).ok();
            self.volume = Some(vol);
            if !id.is_empty() {
                self.endpoint_id = id;
            }
            if !friendly.is_empty() {
                self.device_name = friendly;
            }
            true
        }
    }

    /// Detects Bluetooth / USB DAC hot-plug changes by checking whether Windows switched
    /// the default `eRender` endpoint ID. Returns `true` when hot-swapped from a live device.
    pub fn check_default_endpoint_changed(&mut self) -> bool {
        unsafe {
            if self.enumerator.is_none() {
                self.enumerator =
                    CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
                        .ok();
            }
            let Some(ref enumr) = self.enumerator else {
                return false;
            };
            let Ok(device) = enumr.GetDefaultAudioEndpoint(eRender, eMultimedia) else {
                self.volume = None;
                self.session_mgr = None;
                return false;
            };
            let cur_id = match device.GetId() {
                Ok(pwstr) => {
                    let s = pwstr.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(pwstr.0 as *const _));
                    s
                }
                Err(_) => String::new(),
            };
            if self.volume.is_none() || (!cur_id.is_empty() && cur_id != self.endpoint_id) {
                let had_prev = !self.endpoint_id.is_empty();
                let ok = self.bind_device(&device);
                return ok && had_prev;
            }
            false
        }
    }

    fn ensure_init(&mut self) -> bool {
        if self.volume.is_some() {
            return true;
        }
        unsafe {
            if self.enumerator.is_none() {
                self.enumerator =
                    CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
                        .ok();
            }
            let Some(ref enumr) = self.enumerator else {
                return false;
            };
            let Ok(device) = enumr.GetDefaultAudioEndpoint(eRender, eMultimedia) else {
                return false;
            };
            self.bind_device(&device)
        }
    }

    pub fn read_state(&mut self) -> (u8, bool) {
        if !self.ensure_init() {
            return (0, false);
        }
        let Some(ref vol) = self.volume else {
            return (0, false);
        };
        unsafe {
            let Ok(scalar) = vol.GetMasterVolumeLevelScalar() else {
                self.volume = None;
                self.session_mgr = None;
                return (0, false);
            };
            let Ok(muted) = vol.GetMute() else {
                self.volume = None;
                self.session_mgr = None;
                return (0, false);
            };
            let pct = ((scalar * 100.0).round() as i32).clamp(0, 100) as u8;
            (pct, muted.as_bool())
        }
    }

    pub fn set_volume(&mut self, percent: u8) {
        if !self.ensure_init() {
            return;
        }
        let Some(ref vol) = self.volume else {
            return;
        };
        unsafe {
            let scalar = (percent.min(100) as f32) / 100.0;
            if vol.SetMasterVolumeLevelScalar(scalar, std::ptr::null()).is_err()
                || vol.SetMute(false, std::ptr::null()).is_err()
            {
                self.volume = None;
                self.session_mgr = None;
            }
        }
    }

    pub fn toggle_mute(&mut self) -> bool {
        let (_, muted) = self.read_state();
        let next = !muted;
        if !self.ensure_init() {
            return muted;
        }
        let Some(ref vol) = self.volume else {
            return muted;
        };
        unsafe {
            if vol.SetMute(next, std::ptr::null()).is_err() {
                self.volume = None;
                self.session_mgr = None;
                muted
            } else {
                next
            }
        }
    }

    pub fn list_app_sessions(&mut self) -> Vec<AppAudioSession> {
        if !self.ensure_init() {
            return Vec::new();
        }
        let Some(ref mgr) = self.session_mgr else {
            return Vec::new();
        };
        let mut sessions: Vec<AppAudioSession> = Vec::new();
        unsafe {
            let Ok(list) = mgr.GetSessionEnumerator() else {
                self.volume = None;
                self.session_mgr = None;
                return Vec::new();
            };
            let Ok(count) = list.GetCount() else {
                self.volume = None;
                self.session_mgr = None;
                return Vec::new();
            };
            let mut live_cache: HashMap<u32, String> = HashMap::new();
            let self_pid = std::process::id();
            for i in 0..count {
                let Ok(ctl) = list.GetSession(i) else {
                    continue;
                };
                let Ok(ctl2) = ctl.cast::<IAudioSessionControl2>() else {
                    continue;
                };
                if ctl2.IsSystemSoundsSession() == S_OK {
                    continue;
                }
                let Ok(pid) = ctl2.GetProcessId() else {
                    continue;
                };
                if pid == 0 || pid == self_pid {
                    continue;
                }
                let Ok(sv) = ctl.cast::<ISimpleAudioVolume>() else {
                    continue;
                };
                let Ok(scalar) = sv.GetMasterVolume() else {
                    continue;
                };
                let muted = sv.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                let active = ctl.GetState().map(|s| s == AudioSessionStateActive).unwrap_or(false);
                let pct = ((scalar * 100.0).round() as i32).clamp(0, 100) as u8;
                let name = if let Some(cached) = self.proc_name_cache.get(&pid) {
                    cached.clone()
                } else {
                    process_friendly_name(pid)
                };
                live_cache.insert(pid, name.clone());

                if let Some(existing) = sessions.iter_mut().find(|s| s.pid == pid || s.name.eq_ignore_ascii_case(&name)) {
                    existing.is_active |= active;
                    if pct > existing.volume_percent {
                        existing.volume_percent = pct;
                    }
                    existing.is_muted &= muted;
                } else {
                    sessions.push(AppAudioSession {
                        pid,
                        name,
                        volume_percent: pct,
                        is_muted: muted,
                        is_active: active,
                    });
                }
            }
            self.proc_name_cache = live_cache;
        }
        sessions.sort_by(|a, b| {
            b.is_active
                .cmp(&a.is_active)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        sessions.truncate(MAX_MIXER_APPS);
        sessions
    }

    pub fn set_app_volume(&mut self, target_pid: u32, percent: u8) {
        if !self.ensure_init() {
            return;
        }
        let scalar = (percent.min(100) as f32) / 100.0;
        let target_name = self.cached_app_name(target_pid);
        let Some(ref mgr) = self.session_mgr else {
            return;
        };
        let mut com_failed = false;
        unsafe {
            let Ok(list) = mgr.GetSessionEnumerator() else {
                self.volume = None;
                self.session_mgr = None;
                return;
            };
            let Ok(count) = list.GetCount() else {
                self.volume = None;
                self.session_mgr = None;
                return;
            };
            for i in 0..count {
                let Ok(ctl) = list.GetSession(i) else { continue };
                let Ok(ctl2) = ctl.cast::<IAudioSessionControl2>() else { continue };
                let Ok(pid) = ctl2.GetProcessId() else { continue };
                let matched = pid == target_pid
                    || (pid != 0
                        && self
                            .proc_name_cache
                            .get(&pid)
                            .map(|n| n.eq_ignore_ascii_case(&target_name))
                            .unwrap_or(false));
                if matched {
                    if let Ok(sv) = ctl.cast::<ISimpleAudioVolume>() {
                        if sv.SetMasterVolume(scalar, std::ptr::null()).is_err()
                            || sv.SetMute(false, std::ptr::null()).is_err()
                        {
                            com_failed = true;
                        }
                    }
                }
            }
        }
        if com_failed {
            self.volume = None;
            self.session_mgr = None;
        }
    }

    pub fn toggle_app_mute(&mut self, target_pid: u32) {
        if !self.ensure_init() {
            return;
        }
        let target_name = self.cached_app_name(target_pid);
        let Some(ref mgr) = self.session_mgr else {
            return;
        };
        let mut com_failed = false;
        unsafe {
            let Ok(list) = mgr.GetSessionEnumerator() else {
                self.volume = None;
                self.session_mgr = None;
                return;
            };
            let Ok(count) = list.GetCount() else {
                self.volume = None;
                self.session_mgr = None;
                return;
            };
            let mut cur_muted = false;
            let mut matches = Vec::new();
            for i in 0..count {
                let Ok(ctl) = list.GetSession(i) else { continue };
                let Ok(ctl2) = ctl.cast::<IAudioSessionControl2>() else { continue };
                let Ok(pid) = ctl2.GetProcessId() else { continue };
                let matched = pid == target_pid
                    || (pid != 0
                        && self
                            .proc_name_cache
                            .get(&pid)
                            .map(|n| n.eq_ignore_ascii_case(&target_name))
                            .unwrap_or(false));
                if matched {
                    if let Ok(sv) = ctl.cast::<ISimpleAudioVolume>() {
                        if matches.is_empty() {
                            cur_muted = sv.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                        }
                        matches.push(sv);
                    }
                }
            }
            let next = !cur_muted;
            for sv in matches {
                if sv.SetMute(next, std::ptr::null()).is_err() {
                    com_failed = true;
                }
            }
        }
        if com_failed {
            self.volume = None;
            self.session_mgr = None;
        }
    }
}

// Tray menu command IDs
pub const CMD_POWER: u32 = 1001;
pub const CMD_EXPAND: u32 = 1002;
pub const CMD_SNAP_RIGHT: u32 = 1003;
pub const CMD_SNAP_CENTER: u32 = 1004;
pub const CMD_HIDE_10S: u32 = 1005;
pub const CMD_HOVER: u32 = 1006;
pub const CMD_AUTO_FS: u32 = 1007;
pub const CMD_STARTUP: u32 = 1008;
pub const CMD_SHORTCUT: u32 = 1009;
pub const CMD_EXIT: u32 = 1010;
pub const CMD_GPU_HW: u32 = 1011;
pub const CMD_ECO_IDLE: u32 = 1012;
pub const CMD_SNAP_LEFT: u32 = 1013;
pub const CMD_KEEP_AWAKE: u32 = 1014;
pub const IDM_QUICK_HUD: u32 = 1015;
pub const IDM_SMART_TAB: u32 = 1016;
pub const CMD_SKIN_BASE: u32 = 1100;
pub const CMD_THEME_BASE: u32 = 1200;
pub const CMD_BORDER_BASE: u32 = 1300;

pub struct TrayIcon {
    hwnd: HWND,
    hicon: HICON,
    added: bool,
}

impl TrayIcon {
    pub fn new(hwnd: HWND, tooltip: &str) -> Self {
        let hicon = create_pill_hicon();
        let mut tray = Self {
            hwnd,
            hicon,
            added: false,
        };
        tray.add(tooltip);
        tray
    }

    fn fill_tip(dst: &mut [u16; 128], text: &str) {
        dst.fill(0);
        for (i, ch) in text.encode_utf16().take(127).enumerate() {
            dst[i] = ch;
        }
    }

    pub fn add(&mut self, tooltip: &str) {
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_TRAYICON,
            hIcon: self.hicon,
            ..Default::default()
        };
        Self::fill_tip(&mut nid.szTip, tooltip);
        unsafe {
            self.added = Shell_NotifyIconW(NIM_ADD, &nid).as_bool();
        }
    }

    pub fn update_tooltip(&self, tooltip: &str) {
        if !self.added {
            return;
        }
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: 1,
            uFlags: NIF_TIP,
            ..Default::default()
        };
        Self::fill_tip(&mut nid.szTip, tooltip);
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    pub fn show_context_menu(
        &self,
        is_enabled: bool,
        skin: GlassSkin,
        theme: AmbientTheme,
        border: BorderStyle,
        hover_to_expand: bool,
        quick_hud_enabled: bool,
        smart_tab: bool,
        auto_hide_fs: bool,
        use_gpu_hw: bool,
        eco_idle: bool,
        keep_awake: bool,
        startup_on: bool,
        desktop_lnk_on: bool,
    ) -> u32 {
        unsafe {
            let Ok(hmenu) = CreatePopupMenu() else {
                return 0;
            };
            let append_str = |m: HMENU, id: u32, label: &str, checked: bool| {
                let h = HSTRING::from(label);
                let flags = MF_STRING | if checked { MF_CHECKED } else { MF_STRING };
                let _ = AppendMenuW(m, flags, id as usize, PCWSTR(h.as_ptr()));
            };
            let append_sep = |m: HMENU| {
                let _ = AppendMenuW(m, MF_SEPARATOR, 0, None);
            };

            let power_label = if is_enabled {
                "Đang BẬT Dynamic Island (Ctrl+Shift+D để tắt)"
            } else {
                "Đang TẮT - 0% CPU (Bấm hoặc Ctrl+Shift+D để bật)"
            };
            append_str(hmenu, CMD_POWER, power_label, is_enabled);
            append_str(hmenu, CMD_EXPAND, "Mở rộng / Thu gọn (Ctrl+Shift+Space)", false);
            append_str(hmenu, CMD_SNAP_LEFT, "Đẩy sang trái", false);
            append_str(hmenu, CMD_SNAP_CENTER, "Về giữa màn hình", false);
            append_str(hmenu, CMD_SNAP_RIGHT, "Đẩy sang phải (tránh tab Chrome)", false);
            append_str(hmenu, CMD_HIDE_10S, "Tạm ẩn 10 giây", false);
            append_sep(hmenu);

            if let Ok(sub_skin) = CreatePopupMenu() {
                for (i, sk) in GlassSkin::ALL.iter().enumerate() {
                    append_str(sub_skin, CMD_SKIN_BASE + i as u32, sk.display_name(), *sk == skin);
                }
                let lbl = HSTRING::from("Giao diện vỏ");
                let _ = AppendMenuW(hmenu, MF_POPUP | MF_STRING, sub_skin.0 as usize, PCWSTR(lbl.as_ptr()));
            }
            if let Ok(sub_theme) = CreatePopupMenu() {
                for (i, th) in AmbientTheme::ALL.iter().enumerate() {
                    append_str(sub_theme, CMD_THEME_BASE + i as u32, th.display_name(), *th == theme);
                }
                let lbl = HSTRING::from("Hiệu ứng nền");
                let _ = AppendMenuW(hmenu, MF_POPUP | MF_STRING, sub_theme.0 as usize, PCWSTR(lbl.as_ptr()));
            }
            if let Ok(sub_border) = CreatePopupMenu() {
                for (i, bd) in BorderStyle::ALL.iter().enumerate() {
                    append_str(sub_border, CMD_BORDER_BASE + i as u32, bd.display_name(), *bd == border);
                }
                let lbl = HSTRING::from("Viền động");
                let _ = AppendMenuW(hmenu, MF_POPUP | MF_STRING, sub_border.0 as usize, PCWSTR(lbl.as_ptr()));
            }

            append_sep(hmenu);
            append_str(hmenu, CMD_HOVER, "Tự mở khi rê chuột", hover_to_expand);
            append_str(hmenu, IDM_QUICK_HUD, "HUD nhanh (Âm lượng / Sáng / CapsLock)", quick_hud_enabled);
            append_str(hmenu, IDM_SMART_TAB, "Tự chọn tab thông minh (Nhạc / Tập trung)", smart_tab);
            append_str(hmenu, CMD_AUTO_FS, "Tự ẩn khi toàn màn hình (F11/Game)", auto_hide_fs);
            append_str(hmenu, CMD_ECO_IDLE, "Chế độ Eco 0% CPU khi rảnh", eco_idle);
            append_str(hmenu, CMD_KEEP_AWAKE, "Giữ sáng màn hình (Caffeine)", keep_awake);
            append_str(hmenu, CMD_GPU_HW, "Tăng tốc GPU phần cứng (+~80MB RAM)", use_gpu_hw);
            append_sep(hmenu);
            append_str(hmenu, CMD_STARTUP, "Khởi động cùng Windows", startup_on);
            append_str(hmenu, CMD_SHORTCUT, "Đặt nút Bật/Tắt ra Màn hình chính", desktop_lnk_on);
            append_sep(hmenu);
            append_str(hmenu, CMD_EXIT, "Thoát hẳn ứng dụng", false);

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(self.hwnd);
            let cmd = TrackPopupMenuEx(
                hmenu,
                (TPM_RETURNCMD | TPM_RIGHTBUTTON).0,
                pt.x,
                pt.y,
                self.hwnd,
                None,
            )
            .0 as u32;
            let _ = PostMessageW(self.hwnd, WM_NULL, WPARAM(0), LPARAM(0));
            let _ = DestroyMenu(hmenu);
            cmd
        }
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        if self.added {
            let nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.hwnd,
                uID: 1,
                ..Default::default()
            };
            unsafe {
                let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            }
            self.added = false;
        }
        if !self.hicon.0.is_null() {
            unsafe {
                let _ = DestroyIcon(self.hicon);
            }
        }
    }
}

fn create_pill_hicon() -> HICON {
    const SIZE: i32 = 32;
    let pixels = render_pill_icon_bgra();
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: SIZE,
            biHeight: -SIZE,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    unsafe {
        let mut bits: *mut c_void = std::ptr::null_mut();
        let Ok(hcolor) = CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) else {
            return HICON::default();
        };
        if bits.is_null() {
            let _ = DeleteObject(HGDIOBJ(hcolor.0));
            return HICON::default();
        }
        std::ptr::copy_nonoverlapping(
            pixels.as_ptr() as *const u8,
            bits as *mut u8,
            pixels.len() * 4,
        );
        let hmask: HBITMAP = CreateBitmap(SIZE, SIZE, 1, 1, None);
        let ii = ICONINFO {
            fIcon: BOOL(1),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: hmask,
            hbmColor: hcolor,
        };
        let hicon = CreateIconIndirect(&ii).unwrap_or_default();
        let _ = DeleteObject(HGDIOBJ(hcolor.0));
        if !hmask.0.is_null() {
            let _ = DeleteObject(HGDIOBJ(hmask.0));
        }
        hicon
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wireless_kind_classification_covers_mouse_keyboard_audio_and_fallback() {
        assert_eq!(classify_wireless_kind("Device", "Input.Mouse", ""), WirelessKind::Mouse);
        assert_eq!(classify_wireless_kind("HID", "", "Keyboard"), WirelessKind::Keyboard);
        assert_eq!(classify_wireless_kind("MX Master 3S", "", ""), WirelessKind::Mouse);
        assert_eq!(classify_wireless_kind("Keychron K2", "", ""), WirelessKind::Keyboard);
        assert_eq!(classify_wireless_kind("AirPods Pro", "", ""), WirelessKind::Audio);
        assert_eq!(classify_wireless_kind("Xbox Wireless Controller", "", ""), WirelessKind::Gamepad);
        assert_eq!(classify_wireless_kind("Mystery Gadget", "", ""), WirelessKind::Other);
    }

    #[test]
    fn wireless_merge_joins_container_id_dedups_and_orders_mouse_keyboard_first() {
        let cid_mouse = [1u8; 16];
        let aep = vec![
            RawWirelessCandidate {
                name: "AirPods Pro".to_string(),
                container_id: None,
                category: "Communication.Headset.Bluetooth".to_string(),
                pnp_class: String::new(),
                is_connected: true,
                battery: Some(90),
            },
            RawWirelessCandidate {
                name: "Logi Pebble".to_string(),
                container_id: Some(cid_mouse),
                category: String::new(),
                pnp_class: String::new(),
                is_connected: true,
                battery: None,
            },
        ];
        let pnp = vec![
            RawWirelessCandidate {
                name: "HID-compliant mouse".to_string(),
                container_id: Some(cid_mouse),
                category: String::new(),
                pnp_class: "Mouse".to_string(),
                is_connected: true,
                battery: Some(72),
            },
            RawWirelessCandidate {
                name: "K380 Keyboard".to_string(),
                container_id: Some([2u8; 16]),
                category: String::new(),
                pnp_class: "Keyboard".to_string(),
                is_connected: true,
                battery: Some(55),
            },
        ];
        let merged = merge_wireless_candidates(aep, pnp);
        assert_eq!(merged.len(), 3);
        assert_eq!(merged[0].kind, WirelessKind::Mouse);
        assert_eq!(merged[0].name, "Logi Pebble");
        assert_eq!(merged[0].percent, 72);
        assert_eq!(merged[1].kind, WirelessKind::Keyboard);
        assert_eq!(merged[1].percent, 55);
        assert_eq!(merged[2].kind, WirelessKind::Audio);
    }

    #[test]
    fn wireless_merge_filters_disconnected_and_invalid_battery() {
        let aep = vec![
            RawWirelessCandidate {
                name: "Offline Mouse".to_string(),
                container_id: None,
                category: "Input.Mouse".to_string(),
                pnp_class: String::new(),
                is_connected: false,
                battery: Some(80),
            },
            RawWirelessCandidate {
                name: "Bad Battery Keyboard".to_string(),
                container_id: None,
                category: "Input.Keyboard".to_string(),
                pnp_class: String::new(),
                is_connected: true,
                battery: Some(255),
            },
        ];
        let merged = merge_wireless_candidates(aep, vec![]);
        assert!(merged.is_empty());
    }

    #[test]
    fn format_app_name_cleans_exe_paths() {
        assert_eq!(format_app_name_from_exe(r"C:\Program Files\Google\Chrome\Application\chrome.exe"), "Chrome");
        assert_eq!(format_app_name_from_exe(r"C:\Apps\Spotify.exe"), "Spotify");
        assert_eq!(format_app_name_from_exe("mytool.exe"), "Mytool");
    }

    #[test]
    fn dangerous_executable_filter_blocks_scripts_and_allows_docs() {
        for bad in [
            "a.exe",
            "run.BAT",
            "tool.cmd",
            "x.ps1",
            "drop.lnk",
            "evil.vbs",
            "s.msi",
            "p.scr",
            "evil.bat::$DATA",
            "drop.ps1:zone.identifier",
            "run.cmd. ",
            "macro.docm",
            "book.xlsm",
            "deck.pptm",
            "link.url",
            "panel.cpl",
            "help.chm",
            "app.jar",
            "script.pyw",
            "pkg.msix",
            "disk.vhdx",
            "disk.iso",
            "C:run.bat",
            "mod.psm1",
            "cfg.ps1xml",
            "app.xbap",
        ] {
            assert!(is_dangerous_executable_path(bad), "expected blocked: {bad}");
        }
        for safe in [
            "report.pdf",
            "notes.docx",
            "photo.png",
            "readme.txt",
            "song.mp3",
            "noext",
            "notes.pdf::$DATA",
        ] {
            assert!(!is_dangerous_executable_path(safe), "expected safe: {safe}");
        }
    }

    #[test]
    fn fullscreen_detection_handles_browser_f11_vs_maximized_chrome() {
        let mon = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        let work_normal = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1032,
        };
        let work_autohide = mon;

        // 1. Normal maximized Chrome with visible taskbar (-10,-10,1930,1025) -> NOT fullscreen
        let max_chrome = RECT {
            left: -10,
            top: -10,
            right: 1930,
            bottom: 1025,
        };
        assert!(!is_rect_true_fullscreen(
            max_chrome,
            mon,
            work_normal,
            WS_MAXIMIZE.0
        ));

        // 2. Maximized Chrome with auto-hide taskbar (-8,-8,1928,1088) -> NOT fullscreen
        let max_autohide = RECT {
            left: -8,
            top: -8,
            right: 1928,
            bottom: 1088,
        };
        assert!(!is_rect_true_fullscreen(
            max_autohide,
            mon,
            work_autohide,
            WS_MAXIMIZE.0
        ));

        // 3. Chrome / Edge F11 YouTube fullscreen (0,0,1920,1080) -> TRUE fullscreen!
        let f11_browser = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        assert!(is_rect_true_fullscreen(f11_browser, mon, work_normal, 0x00C0_0000));
        assert!(is_rect_true_fullscreen(
            f11_browser,
            mon,
            work_autohide,
            WS_MAXIMIZE.0
        ));
    }

    #[test]
    fn shorten_audio_device_name_cleans_endpoint_labels() {
        assert_eq!(shorten_audio_device_name("Speakers (Realtek(R) Audio)"), "Loa");
        assert_eq!(shorten_audio_device_name("Headphones (AirPods Pro)"), "AirPods Pro");
        assert_eq!(shorten_audio_device_name("Headphones (Realtek(R) Audio)"), "Tai nghe");
    }

    #[test]
    fn find_file_locks_detects_open_handle_and_clean_after_close() {
        let path = std::env::temp_dir().join(format!("di_rs_rm_lock_{}.tmp", std::process::id()));
        std::fs::write(&path, b"lock-probe").unwrap();
        let path_str = path.to_string_lossy().into_owned();

        let held = std::fs::File::open(&path).unwrap();
        let locked_res = find_file_locks(std::slice::from_ref(&path_str));
        assert_eq!(locked_res.len(), 1);
        assert!(
            matches!(&locked_res[0].1, FileLockStatus::Locked(apps) if !apps.is_empty()),
            "expected Locked status while File handle is open, got {:?}",
            locked_res[0].1
        );

        drop(held);
        let clean_res = find_file_locks(std::slice::from_ref(&path_str));
        assert_eq!(clean_res[0].1, FileLockStatus::Clean);

        let _ = std::fs::remove_file(&path);
        let missing_res = find_file_locks(std::slice::from_ref(&path_str));
        assert_eq!(missing_res[0].1, FileLockStatus::Missing);
    }

    #[test]
    fn app_names_match_coccoc_and_blocks_short_substrings() {
        assert_eq!(
            format_app_name_from_exe(r"C:\Program Files\CocCoc\Browser\Application\browser.exe"),
            "Cốc Cốc"
        );
        assert!(app_names_match("Cốc Cốc", "Cốc Cốc"));
        assert!(app_names_match("Chrome", "Google Chrome"));
        assert!(!app_names_match("a", "Spotify"));
        assert!(!app_names_match("ap", "App 123"));
        assert!(!app_names_match("Hệ thống", "System"));
    }

    #[test]
    fn drop_source_vtbl_matches_windows_idropsource_abi() {
        use windows::Win32::System::Ole::IDropSource_Vtbl;
        assert_eq!(
            std::mem::size_of::<DropSourceVtbl>(),
            std::mem::size_of::<IDropSource_Vtbl>()
        );
        assert_eq!(
            std::mem::align_of::<DropSourceVtbl>(),
            std::mem::align_of::<IDropSource_Vtbl>()
        );
        let src = create_drop_source();
        drop(src);
    }

    #[test]
    fn read_display_brightness_never_panics_and_is_bounded() {
        if let Some(pct) = read_display_brightness() {
            assert!(pct <= 100);
        }
        let _ = is_caps_lock_on();
    }
}
