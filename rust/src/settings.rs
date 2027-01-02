use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Storage::FileSystem::{
    MoveFileExW, ReplaceFileW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
    REPLACEFILE_IGNORE_ACL_ERRORS, REPLACEFILE_IGNORE_MERGE_ERRORS, REPLACEFILE_WRITE_THROUGH,
};
use windows::Win32::System::Com::{
    CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ,
};
use windows::Win32::UI::Shell::{
    IShellLinkW, SHGetKnownFolderPath, ShellLink, FOLDERID_Desktop, FOLDERID_Programs,
    KF_FLAG_DEFAULT,
};
use windows::core::Interface;
use crate::state::{AmbientTheme, BorderStyle, ExpandedTab, GlassSkin};

const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE_NAME: &str = "DynamicIslandRust";
const DESKTOP_LNK_NAME: &str = "Bật-Tắt Dynamic Island (Rust).lnk";
const START_LNK_NAME: &str = "Dynamic Island (Rust).lnk";

#[derive(Clone, Debug)]
pub struct Settings {
    pub theme: AmbientTheme,
    pub skin: GlassSkin,
    pub border_style: BorderStyle,
    pub active_tab: ExpandedTab,
    pub pomo_minutes: u32,
    pub clip_paused: bool,
    pub keep_awake: bool,
    pub horizontal_offset_dip: f32,
    pub auto_hide_fullscreen: bool,
    pub hover_to_expand: bool,
    pub quick_hud_enabled: bool,
    pub smart_tab: bool,
    pub use_gpu_hw: bool,
    pub eco_idle: bool,
    pub is_enabled: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: AmbientTheme::CloudWaves,
            skin: GlassSkin::Obsidian,
            border_style: BorderStyle::AppleGlow,
            active_tab: ExpandedTab::Music,
            pomo_minutes: 25,
            clip_paused: false,
            keep_awake: false,
            horizontal_offset_dip: 0.0,
            auto_hide_fullscreen: true,
            hover_to_expand: false,
            quick_hud_enabled: true,
            smart_tab: true,
            use_gpu_hw: false,
            eco_idle: true,
            is_enabled: true,
        }
    }
}

pub fn get_data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(PathBuf::from))
                .unwrap_or_else(|| PathBuf::from("."))
        });
    let dir = base.join("DynamicIslandRust");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn settings_path(data_dir: &Path) -> PathBuf {
    data_dir.join("settings.conf")
}

pub fn shelf_path(data_dir: &Path) -> PathBuf {
    data_dir.join("shelf.txt")
}

pub fn serialize_settings(s: &Settings) -> String {
    let offset = if s.horizontal_offset_dip.is_finite() {
        s.horizontal_offset_dip
    } else {
        0.0
    };
    let pomo = s.pomo_minutes.clamp(5, 90);
    format!(
        "theme={}\nskin={}\nborder_style={}\nactive_tab={}\npomo_minutes={pomo}\nclip_paused={}\nkeep_awake={}\nhorizontal_offset_dip={offset:.1}\nauto_hide_fullscreen={}\nhover_to_expand={}\nquick_hud_enabled={}\nsmart_tab={}\nuse_gpu_hw={}\neco_idle={}\nis_enabled={}\n",
        s.theme.key(),
        s.skin.key(),
        s.border_style.key(),
        s.active_tab.key(),
        s.clip_paused,
        s.keep_awake,
        s.auto_hide_fullscreen,
        s.hover_to_expand,
        s.quick_hud_enabled,
        s.smart_tab,
        s.use_gpu_hw,
        s.eco_idle,
        s.is_enabled,
    )
}

pub fn parse_settings(text: &str) -> Settings {
    let mut s = Settings::default();
    let clean = text.trim_start_matches('\u{feff}');
    for raw_line in clean.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        match key {
            "theme" => {
                if let Some(t) = AmbientTheme::from_key(val) {
                    s.theme = t;
                }
            }
            "skin" => {
                if let Some(sk) = GlassSkin::from_key(val) {
                    s.skin = sk;
                }
            }
            "border_style" => {
                if let Some(b) = BorderStyle::from_key(val) {
                    s.border_style = b;
                }
            }
            "active_tab" => {
                if let Some(tab) = ExpandedTab::from_key(val) {
                    s.active_tab = tab;
                }
            }
            "pomo_minutes" => {
                if let Ok(m) = val.parse::<u32>() {
                    s.pomo_minutes = m.clamp(5, 90);
                }
            }
            "clip_paused" => {
                if let Ok(b) = val.parse::<bool>() {
                    s.clip_paused = b;
                }
            }
            "keep_awake" => {
                if let Ok(b) = val.parse::<bool>() {
                    s.keep_awake = b;
                }
            }
            "horizontal_offset_dip" => {
                if let Ok(num) = val.parse::<f32>() {
                    if num.is_finite() {
                        s.horizontal_offset_dip = num.clamp(-6000.0, 6000.0);
                    }
                }
            }
            "auto_hide_fullscreen" => {
                if let Ok(b) = val.parse::<bool>() {
                    s.auto_hide_fullscreen = b;
                }
            }
            "hover_to_expand" => {
                if let Ok(b) = val.parse::<bool>() {
                    s.hover_to_expand = b;
                }
            }
            "quick_hud_enabled" => {
                if let Ok(b) = val.parse::<bool>() {
                    s.quick_hud_enabled = b;
                }
            }
            "smart_tab" => {
                if let Ok(b) = val.parse::<bool>() {
                    s.smart_tab = b;
                }
            }
            "use_gpu_hw" => {
                if let Ok(b) = val.parse::<bool>() {
                    s.use_gpu_hw = b;
                }
            }
            "eco_idle" => {
                if let Ok(b) = val.parse::<bool>() {
                    s.eco_idle = b;
                }
            }
            "is_enabled" => {
                if let Ok(b) = val.parse::<bool>() {
                    s.is_enabled = b;
                }
            }
            _ => {}
        }
    }
    s
}

const MAX_SETTINGS_FILE_BYTES: u64 = 64 * 1024;
const MAX_SHELF_FILE_BYTES: u64 = 64 * 1024;
const MAX_SHELF_LINE_BYTES: usize = 4096;
const ERROR_SHARING_VIOLATION_CODE: i32 = 32;
const ERROR_ACCESS_DENIED_CODE: i32 = 5;
const ERROR_LOCK_VIOLATION_CODE: i32 = 33;
const ERROR_FILE_NOT_FOUND_CODE: i32 = 2;
const ERROR_UNABLE_TO_REMOVE_REPLACED_CODE: i32 = 1175;
const ERROR_UNABLE_TO_MOVE_REPLACEMENT_CODE: i32 = 1176;
const ERROR_UNABLE_TO_MOVE_REPLACEMENT_2_CODE: i32 = 1177;
const REPLACE_RETRY_BACKOFF_MS: [u64; 5] = [25, 45, 70, 105, 150];
static TMP_SEQ: AtomicU64 = AtomicU64::new(1);

fn is_retryable_lock_code(code: Option<i32>) -> bool {
    matches!(
        code,
        Some(ERROR_SHARING_VIOLATION_CODE)
            | Some(ERROR_ACCESS_DENIED_CODE)
            | Some(ERROR_LOCK_VIOLATION_CODE)
            | Some(ERROR_UNABLE_TO_REMOVE_REPLACED_CODE)
            | Some(ERROR_UNABLE_TO_MOVE_REPLACEMENT_CODE)
            | Some(ERROR_UNABLE_TO_MOVE_REPLACEMENT_2_CODE)
    )
}

fn quarantine_bad_file(path: &Path) -> Option<PathBuf> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let fname = path.file_name()?.to_string_lossy();
    let epoch_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    for suffix in 0u32..=1000 {
        let candidate_name = if suffix == 0 {
            format!("{fname}.bad.{epoch_secs}")
        } else {
            format!("{fname}.bad.{epoch_secs}.{suffix}")
        };
        let candidate = parent.join(candidate_name);
        if candidate.exists() {
            continue;
        }
        let src_h = HSTRING::from(path.to_string_lossy().as_ref());
        let dst_h = HSTRING::from(candidate.to_string_lossy().as_ref());
        // Flags = 0 ensures MoveFileExW fails rather than overwriting an existing .bad file.
        let moved = unsafe {
            MoveFileExW(
                PCWSTR(src_h.as_ptr()),
                PCWSTR(dst_h.as_ptr()),
                windows::Win32::Storage::FileSystem::MOVE_FILE_FLAGS(0),
            )
            .is_ok()
        };
        if moved {
            return Some(candidate);
        }
    }
    None
}

fn looks_corrupt_settings_text(txt: &str) -> bool {
    if txt.contains('\0') {
        return true;
    }
    let clean = txt.trim_start_matches('\u{feff}').trim();
    if clean.is_empty() {
        return false;
    }
    // Config format is line-based `key=value` or `# comment`; reject pure garbage with no structure.
    !clean.lines().any(|l| {
        let t = l.trim();
        t.starts_with('#') || t.contains('=')
    })
}

pub fn load_settings(path: &Path) -> Settings {
    for attempt in 0..=2usize {
        match std::fs::File::open(path) {
            Ok(file) => {
                let mut bytes = Vec::new();
                if file
                    .take(MAX_SETTINGS_FILE_BYTES + 1)
                    .read_to_end(&mut bytes)
                    .is_err()
                {
                    return Settings::default();
                }
                if bytes.len() as u64 > MAX_SETTINGS_FILE_BYTES {
                    let _ = quarantine_bad_file(path);
                    return Settings::default();
                }
                let Ok(txt) = String::from_utf8(bytes) else {
                    let _ = quarantine_bad_file(path);
                    return Settings::default();
                };
                if looks_corrupt_settings_text(&txt) {
                    let _ = quarantine_bad_file(path);
                    return Settings::default();
                }
                return parse_settings(&txt);
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {
                return Settings::default();
            }
            Err(e) if is_retryable_lock_code(e.raw_os_error()) && attempt < 2 => {
                std::thread::sleep(Duration::from_millis(REPLACE_RETRY_BACKOFF_MS[attempt]));
            }
            Err(e) if e.kind() == ErrorKind::InvalidData => {
                let _ = quarantine_bad_file(path);
                return Settings::default();
            }
            Err(_) => {
                // Transient/unknown I/O error: do NOT quarantine the file.
                return Settings::default();
            }
        }
    }
    Settings::default()
}

pub fn save_settings(path: &Path, s: &Settings) {
    let _ = atomic_write(path, serialize_settings(s).as_bytes());
}

pub fn load_shelf_paths(path: &Path) -> Vec<String> {
    let Ok(file) = std::fs::File::open(path) else {
        return Vec::new();
    };
    let file_len = file.metadata().map(|m| m.len()).unwrap_or(0);
    let mut buf = Vec::with_capacity((file_len.min(MAX_SHELF_FILE_BYTES)) as usize);
    if file.take(MAX_SHELF_FILE_BYTES).read_to_end(&mut buf).is_err() {
        return Vec::new();
    }
    let truncated = file_len > MAX_SHELF_FILE_BYTES;
    let txt = String::from_utf8_lossy(&buf);
    let mut lines: Vec<&str> = txt
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty() && l.len() <= MAX_SHELF_LINE_BYTES)
        .collect();
    if truncated && !lines.is_empty() {
        // Drop the trailing line that may have been sliced at the 64 KB cap.
        lines.pop();
    }
    lines
        .into_iter()
        .take(crate::state::MAX_SHELF_ITEMS)
        .rev()
        .map(|s| s.to_string())
        .collect()
}

pub fn save_shelf_paths(path: &Path, paths: &[String]) {
    let mut out = String::new();
    for p in paths {
        out.push_str(p);
        out.push('\n');
    }
    let _ = atomic_write(path, out.as_bytes());
}

fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent)?;
    let fname = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "config".to_string());
    let pid = std::process::id();

    let (tmp, mut file) = {
        let mut created = None;
        for _ in 0..8 {
            let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
            let candidate = parent.join(format!("{fname}.tmp.{pid}.{seq}"));
            match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&candidate)
            {
                Ok(f) => {
                    created = Some((candidate, f));
                    break;
                }
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        created.ok_or_else(|| std::io::Error::new(ErrorKind::AlreadyExists, "tmp file collision"))?
    };

    let write_res = (|| -> std::io::Result<()> {
        file.write_all(bytes)?;
        file.flush()?;
        file.sync_all()?;
        Ok(())
    })();
    drop(file); // Close handle before Win32 replace/move.
    if let Err(e) = write_res {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }

    let bak_seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let bak = parent.join(format!("{fname}.bak.{pid}.{bak_seq}"));
    let tmp_h = HSTRING::from(tmp.to_string_lossy().as_ref());
    let dst_h = HSTRING::from(path.to_string_lossy().as_ref());
    let bak_h = HSTRING::from(bak.to_string_lossy().as_ref());
    let mut last_err = std::io::Error::new(ErrorKind::Other, "atomic replace failed");
    let mut keep_tmp_as_recovery = false;
    for (attempt, &backoff_ms) in REPLACE_RETRY_BACKOFF_MS.iter().enumerate() {
        let res = unsafe {
            if path.exists() {
                let r = ReplaceFileW(
                    PCWSTR(dst_h.as_ptr()),
                    PCWSTR(tmp_h.as_ptr()),
                    PCWSTR(bak_h.as_ptr()),
                    REPLACEFILE_WRITE_THROUGH
                        | REPLACEFILE_IGNORE_MERGE_ERRORS
                        | REPLACEFILE_IGNORE_ACL_ERRORS,
                    None,
                    None,
                );
                match r {
                    Ok(()) => Ok(()),
                    Err(e) if (e.code().0 & 0xFFFF) == ERROR_FILE_NOT_FOUND_CODE => {
                        MoveFileExW(
                            PCWSTR(tmp_h.as_ptr()),
                            PCWSTR(dst_h.as_ptr()),
                            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
                        )
                    }
                    Err(e) => Err(e),
                }
            } else {
                MoveFileExW(
                    PCWSTR(tmp_h.as_ptr()),
                    PCWSTR(dst_h.as_ptr()),
                    MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
                )
            }
        };
        match res {
            Ok(()) => {
                let _ = std::fs::remove_file(&bak);
                return Ok(());
            }
            Err(e) => {
                let win_code = e.code().0 & 0xFFFF;
                last_err = std::io::Error::from_raw_os_error(win_code);
                // On 1176/1177, ReplaceFileW may have moved/removed the original target; restore backup if missing
                // and never delete the tmp file if it is the sole surviving valid copy.
                if (win_code == ERROR_UNABLE_TO_MOVE_REPLACEMENT_CODE
                    || win_code == ERROR_UNABLE_TO_MOVE_REPLACEMENT_2_CODE)
                    && !path.exists()
                {
                    if bak.exists() {
                        let _ = std::fs::rename(&bak, path);
                    } else if tmp.exists() {
                        keep_tmp_as_recovery = true;
                    }
                }
                if is_retryable_lock_code(Some(win_code))
                    && tmp.exists()
                    && attempt + 1 < REPLACE_RETRY_BACKOFF_MS.len()
                {
                    std::thread::sleep(Duration::from_millis(backoff_ms));
                    continue;
                }
                break;
            }
        }
    }
    if !path.exists() && bak.exists() {
        let _ = std::fs::rename(&bak, path);
    }
    if bak.exists() && path.exists() {
        let _ = std::fs::remove_file(&bak);
    }
    if !keep_tmp_as_recovery {
        let _ = std::fs::remove_file(&tmp);
    }
    Err(last_err)
}

pub fn startup_is_enabled() -> bool {
    unsafe {
        let mut hkey = HKEY::default();
        let sub = HSTRING::from(RUN_SUBKEY);
        if RegOpenKeyExW(HKEY_CURRENT_USER, &sub, 0, KEY_READ, &mut hkey).is_err() {
            return false;
        }
        let name = HSTRING::from(RUN_VALUE_NAME);
        let mut size: u32 = 0;
        let ok = RegQueryValueExW(hkey, &name, None, None, None, Some(&mut size)).is_ok() && size > 2;
        let _ = RegCloseKey(hkey);
        ok
    }
}

pub fn startup_set_enabled(enabled: bool, exe_path: &Path) -> bool {
    unsafe {
        let mut hkey = HKEY::default();
        let sub = HSTRING::from(RUN_SUBKEY);
        if RegOpenKeyExW(HKEY_CURRENT_USER, &sub, 0, KEY_WRITE, &mut hkey).is_err() {
            return false;
        }
        let name = HSTRING::from(RUN_VALUE_NAME);
        let ok = if enabled {
            let cmd = format!("\"{}\" --autostart", exe_path.display());
            let mut wide: Vec<u16> = cmd.encode_utf16().chain(std::iter::once(0)).collect();
            let byte_slice = std::slice::from_raw_parts(
                wide.as_mut_ptr() as *const u8,
                wide.len() * std::mem::size_of::<u16>(),
            );
            RegSetValueExW(hkey, &name, 0, REG_SZ, Some(byte_slice)).is_ok()
        } else {
            let _ = RegDeleteValueW(hkey, &name);
            true
        };
        let _ = RegCloseKey(hkey);
        ok
    }
}

fn known_folder(id: &windows::core::GUID) -> Option<PathBuf> {
    unsafe {
        let pwstr = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let s = pwstr.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(pwstr.0 as *const _));
        s.map(PathBuf::from)
    }
}

pub fn desktop_shortcut_path() -> Option<PathBuf> {
    known_folder(&FOLDERID_Desktop).map(|d| d.join(DESKTOP_LNK_NAME))
}

pub fn start_menu_shortcut_path() -> Option<PathBuf> {
    known_folder(&FOLDERID_Programs).map(|p| p.join(START_LNK_NAME))
}

pub fn has_desktop_shortcut() -> bool {
    desktop_shortcut_path().map(|p| p.exists()).unwrap_or(false)
}

pub fn set_shortcuts_enabled(enabled: bool, exe_path: &Path, data_dir: &Path) -> bool {
    let Some(desk_lnk) = desktop_shortcut_path() else {
        return false;
    };
    if !enabled {
        if desk_lnk.exists() {
            let _ = std::fs::remove_file(&desk_lnk);
        }
        if let Some(start_lnk) = start_menu_shortcut_path() {
            if start_lnk.exists() {
                let _ = std::fs::remove_file(&start_lnk);
            }
        }
        return true;
    }
    if !exe_path.exists() {
        return false;
    }
    let ico_path = ensure_app_icon(data_dir);
    let work_dir = exe_path.parent().unwrap_or_else(|| Path::new("."));
    let ok1 = create_shell_shortcut(
        &desk_lnk,
        exe_path,
        "--toggle",
        work_dir,
        ico_path.as_deref(),
        "Bấm để Bật hoặc Tắt nhanh Dynamic Island Rust (Ctrl+Shift+D)",
    );
    if let Some(start_lnk) = start_menu_shortcut_path() {
        let _ = create_shell_shortcut(
            &start_lnk,
            exe_path,
            "--toggle",
            work_dir,
            ico_path.as_deref(),
            "Bật / Tắt Dynamic Island Rust (Ctrl+Shift+D)",
        );
    }
    ok1
}

fn create_shell_shortcut(
    lnk_path: &Path,
    target_exe: &Path,
    args: &str,
    work_dir: &Path,
    icon_path: Option<&Path>,
    desc: &str,
) -> bool {
    unsafe {
        if let Some(parent) = lnk_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let Ok(link) = CoCreateInstance::<_, IShellLinkW>(&ShellLink, None, CLSCTX_INPROC_SERVER)
        else {
            return false;
        };
        let target_h = HSTRING::from(target_exe.to_string_lossy().as_ref());
        let args_h = HSTRING::from(args);
        let dir_h = HSTRING::from(work_dir.to_string_lossy().as_ref());
        let desc_h = HSTRING::from(desc);
        let _ = link.SetPath(PCWSTR(target_h.as_ptr()));
        let _ = link.SetArguments(PCWSTR(args_h.as_ptr()));
        let _ = link.SetWorkingDirectory(PCWSTR(dir_h.as_ptr()));
        let _ = link.SetDescription(PCWSTR(desc_h.as_ptr()));
        if let Some(ico) = icon_path {
            if ico.exists() {
                let ico_h = HSTRING::from(ico.to_string_lossy().as_ref());
                let _ = link.SetIconLocation(PCWSTR(ico_h.as_ptr()), 0);
            }
        }
        let Ok(persist) = link.cast::<IPersistFile>() else {
            return false;
        };
        let lnk_h = HSTRING::from(lnk_path.to_string_lossy().as_ref());
        persist.Save(PCWSTR(lnk_h.as_ptr()), true).is_ok()
    }
}

pub fn render_pill_icon_bgra() -> Vec<u32> {
    const SIZE: usize = 32;
    let mut pixels = vec![0u32; SIZE * SIZE];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let cx = px.clamp(8.5, 23.5);
            let dx = px - cx;
            let dy = py - 16.0;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist > 8.2 {
                pixels[y * SIZE + x] = 0x0000_0000;
                continue;
            }
            if dist >= 6.6 {
                let alpha = (((8.2 - dist) / 1.6) * 235.0).clamp(0.0, 235.0) as u32;
                pixels[y * SIZE + x] = (alpha << 24) | 0x007D_D3FC;
                continue;
            }
            let mut col = 0xFF0A_0D14u32;
            let ox = px - 10.0;
            let oy = py - 16.0;
            if ox * ox + oy * oy <= 9.0 {
                col = 0xFF38_BDF8;
            } else if (x == 17 || x == 18) && (14..=18).contains(&y) {
                col = 0xFF81_8CF8;
            } else if (x == 20 || x == 21) && (12..=20).contains(&y) {
                col = 0xFF38_BDF8;
            } else if (x == 23 || x == 24) && (14..=18).contains(&y) {
                col = 0xFF81_8CF8;
            }
            pixels[y * SIZE + x] = col;
        }
    }
    pixels
}

pub fn ensure_app_icon(data_dir: &Path) -> Option<PathBuf> {
    let _ = std::fs::create_dir_all(data_dir);
    let ico_path = data_dir.join("DynamicIslandRust.ico");
    if ico_path.exists() && std::fs::metadata(&ico_path).map(|m| m.len() > 512).unwrap_or(false) {
        return Some(ico_path);
    }

    const SIZE: usize = 32;
    let pixels = render_pill_icon_bgra();
    let bmp_info_size: u32 = 40;
    let xor_bytes: u32 = (SIZE * SIZE * 4) as u32;
    let and_bytes: u32 = ((SIZE / 8) * SIZE) as u32;
    let image_bytes = bmp_info_size + xor_bytes + and_bytes;

    let mut buf = Vec::with_capacity(22 + image_bytes as usize);
    // ICONDIR
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    // ICONDIRENTRY
    buf.push(SIZE as u8);
    buf.push(SIZE as u8);
    buf.push(0);
    buf.push(0);
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&32u16.to_le_bytes());
    buf.extend_from_slice(&image_bytes.to_le_bytes());
    buf.extend_from_slice(&22u32.to_le_bytes());
    // BITMAPINFOHEADER
    buf.extend_from_slice(&bmp_info_size.to_le_bytes());
    buf.extend_from_slice(&(SIZE as i32).to_le_bytes());
    buf.extend_from_slice(&((SIZE * 2) as i32).to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&32u16.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&(xor_bytes + and_bytes).to_le_bytes());
    buf.extend_from_slice(&0i32.to_le_bytes());
    buf.extend_from_slice(&0i32.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    // Bottom-up BGRA XOR bitmap
    for y in (0..SIZE).rev() {
        for x in 0..SIZE {
            buf.extend_from_slice(&pixels[y * SIZE + x].to_le_bytes());
        }
    }
    // 1-bit AND mask
    buf.resize(buf.len() + and_bytes as usize, 0);

    std::fs::write(&ico_path, buf).ok()?;
    Some(ico_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_roundtrip_and_sanitization() {
        let orig = Settings {
            theme: AmbientTheme::Sakura,
            skin: GlassSkin::CrystalDaylight,
            border_style: BorderStyle::Comet,
            active_tab: ExpandedTab::Clip,
            pomo_minutes: 45,
            clip_paused: true,
            keep_awake: true,
            horizontal_offset_dip: 123.5,
            auto_hide_fullscreen: false,
            hover_to_expand: true,
            quick_hud_enabled: false,
            smart_tab: false,
            use_gpu_hw: true,
            eco_idle: false,
            is_enabled: false,
        };
        let txt = serialize_settings(&orig);
        let parsed = parse_settings(&txt);
        assert_eq!(parsed.theme, AmbientTheme::Sakura);
        assert_eq!(parsed.skin, GlassSkin::CrystalDaylight);
        assert_eq!(parsed.border_style, BorderStyle::Comet);
        assert_eq!(parsed.active_tab, ExpandedTab::Clip);
        assert_eq!(parsed.pomo_minutes, 45);
        assert!(parsed.clip_paused);
        assert!(parsed.keep_awake);
        assert!((parsed.horizontal_offset_dip - 123.5).abs() < 0.1);
        assert!(!parsed.auto_hide_fullscreen);
        assert!(parsed.hover_to_expand);
        assert!(!parsed.quick_hud_enabled);
        assert!(!parsed.smart_tab);
        assert!(parsed.use_gpu_hw);
        assert!(!parsed.eco_idle);
        assert!(!parsed.is_enabled);
    }

    #[test]
    fn settings_v104_flags_default_true_when_missing() {
        let parsed = parse_settings("theme=CloudWaves\nskin=Obsidian\n");
        assert!(parsed.quick_hud_enabled);
        assert!(parsed.smart_tab);
    }

    #[test]
    fn settings_corrupt_falls_back_to_defaults() {
        let parsed = parse_settings("garbage\ntheme=Invalid\nhorizontal_offset_dip=NaN\nis_enabled=nope\n");
        assert_eq!(parsed.theme, AmbientTheme::CloudWaves);
        assert_eq!(parsed.skin, GlassSkin::Obsidian);
        assert_eq!(parsed.horizontal_offset_dip, 0.0);
        assert!(!parsed.use_gpu_hw);
        assert!(parsed.eco_idle);
        assert!(parsed.is_enabled);
    }

    #[test]
    fn settings_atomic_save_and_load_file() {
        let dir = std::env::temp_dir().join(format!("di_rs_test_{}", std::process::id()));
        let p = dir.join("settings.conf");
        let s = Settings {
            skin: GlassSkin::AuroraMidnight,
            horizontal_offset_dip: -45.0,
            ..Settings::default()
        };
        save_settings(&p, &s);
        let loaded = load_settings(&p);
        assert_eq!(loaded.skin, GlassSkin::AuroraMidnight);
        assert!((loaded.horizontal_offset_dip - (-45.0)).abs() < 0.1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_strips_utf8_bom() {
        let parsed = parse_settings("\u{feff}theme=Snow\nborder_style=PlasmaArc\n");
        assert_eq!(parsed.theme, AmbientTheme::Snow);
        assert_eq!(parsed.border_style, BorderStyle::PlasmaArc);
        let legacy = parse_settings("\u{feff}border_style=Aurora\n");
        assert_eq!(legacy.border_style, BorderStyle::AppleGlow);
    }

    #[test]
    fn atomic_write_replaces_existing_and_cleans_tmp() {
        let dir = std::env::temp_dir().join(format!("di_rs_atomic_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let p = dir.join("settings.conf");
        save_settings(&p, &Settings { skin: GlassSkin::Obsidian, ..Settings::default() });
        save_settings(&p, &Settings { skin: GlassSkin::CrystalDaylight, hover_to_expand: true, ..Settings::default() });
        let loaded = load_settings(&p);
        assert_eq!(loaded.skin, GlassSkin::CrystalDaylight);
        assert!(loaded.hover_to_expand);
        let tmp_count = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp."))
            .count();
        assert_eq!(tmp_count, 0, "leftover .tmp file found");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_settings_quarantines_corrupt_without_overwriting_bad() {
        let dir = std::env::temp_dir().join(format!("di_rs_bad_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("settings.conf");

        // Missing file returns default without creating .bad artifacts.
        let missing = load_settings(&p);
        assert_eq!(missing.theme, AmbientTheme::CloudWaves);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);

        let first_bad = vec![0xFFu8, 0xFE, 0x00, 0x01];
        std::fs::write(&p, &first_bad).unwrap();
        let loaded1 = load_settings(&p);
        assert_eq!(loaded1.skin, GlassSkin::Obsidian);
        assert!(!p.exists(), "corrupt file should be moved aside");

        let second_bad = vec![0xC3u8, 0x28, 0x41, 0x42];
        std::fs::write(&p, &second_bad).unwrap();
        let loaded2 = load_settings(&p);
        assert_eq!(loaded2.skin, GlassSkin::Obsidian);
        assert!(!p.exists());

        let mut bad_contents: Vec<Vec<u8>> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".bad."))
            .map(|e| std::fs::read(e.path()).unwrap())
            .collect();
        bad_contents.sort();
        let mut expected = vec![first_bad, second_bad];
        expected.sort();
        assert_eq!(bad_contents, expected, "existing .bad file must not be overwritten");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_shelf_paths_caps_64kb_and_max_items() {
        let dir = std::env::temp_dir().join(format!("di_rs_shelf_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("shelf.txt");

        let mut content = String::new();
        for i in 0..20 {
            content.push_str(&format!("C:\\temp\\item_{i}.txt\n"));
        }
        // Pad well past 64 KB with a single huge trailing line.
        content.push_str(&"X".repeat(70 * 1024));
        std::fs::write(&p, content.as_bytes()).unwrap();

        let paths = load_shelf_paths(&p);
        assert_eq!(paths.len(), crate::state::MAX_SHELF_ITEMS);
        assert_eq!(paths.last().unwrap(), "C:\\temp\\item_0.txt");
        assert_eq!(paths.first().unwrap(), "C:\\temp\\item_7.txt");
        assert!(!paths.iter().any(|s| s.starts_with("XXXX")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn retryable_lock_code_matches_individual_codes_not_bitwise_or() {
        for c in [5, 32, 33, 1175, 1176, 1177] {
            assert!(is_retryable_lock_code(Some(c)), "expected retryable for {c}");
        }
        // 32 | 5 | 33 == 37 was the previous bitwise-OR bug!
        for c in [0, 2, 37, 87, -1] {
            assert!(!is_retryable_lock_code(Some(c)), "expected non-retryable for {c}");
        }
        assert!(!is_retryable_lock_code(None));
    }

    #[test]
    fn atomic_write_replaces_existing_file_without_stray_temp_or_backup() {
        let dir = std::env::temp_dir().join(format!("di_rs_atomic_bak_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("settings.conf");

        atomic_write(&p, b"theme=CloudWaves\n").unwrap();
        atomic_write(&p, b"theme=Snow\n").unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "theme=Snow\n");
        let names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec!["settings.conf".to_string()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_settings_quarantines_oversized_file() {
        let dir = std::env::temp_dir().join(format!("di_rs_big_cfg_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("settings.conf");
        let mut huge = String::from("theme=Sakura\n");
        huge.push_str(&"#x".repeat((MAX_SETTINGS_FILE_BYTES as usize) / 2 + 64));
        std::fs::write(&p, huge.as_bytes()).unwrap();

        let loaded = load_settings(&p);
        assert_eq!(loaded.theme, AmbientTheme::CloudWaves);
        assert!(!p.exists(), "oversized settings file must be quarantined");
        let bad_count = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".bad."))
            .count();
        assert_eq!(bad_count, 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_shelf_paths_skips_lines_over_max_line_bytes() {
        let dir = std::env::temp_dir().join(format!("di_rs_shelf_line_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("shelf.txt");
        let long_line = format!("C:\\temp\\{}.txt\n", "a".repeat(MAX_SHELF_LINE_BYTES + 10));
        let content = format!("{long_line}C:\\temp\\ok.txt\n");
        std::fs::write(&p, content.as_bytes()).unwrap();

        let paths = load_shelf_paths(&p);
        assert_eq!(paths, vec!["C:\\temp\\ok.txt".to_string()]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
