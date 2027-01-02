use std::sync::atomic::{AtomicBool, AtomicI16, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, SyncSender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use windows::core::Interface;
use windows::Foundation::{AsyncStatus, IAsyncAction, IAsyncInfo, IAsyncOperation, TimeSpan};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Storage::Streams::DataReader;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom,
    WICDecodeMetadataCacheOnLoad,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use crate::state::{
    AlbumArtData, AppAudioSession, MediaInfo, ProcessEntry, Rgba, WirelessDeviceBattery,
};
use crate::system::{
    read_wireless_batteries, AudioController, SystemStatsSampler, TopProcessSampler,
};

pub const WM_APP_WORKER_UPDATE: u32 = 0x8000 + 0x51;

#[derive(Clone, Debug)]
pub enum MediaCmd {
    PlayPause,
    Next,
    Prev,
    SeekRatio(f32),
    SetVolume(u8),
    ToggleMute,
    SetAppVolume(u32, u8),
    ToggleAppMute(u32),
    #[allow(dead_code)]
    RefreshAppAudio,
    RefreshWireless,
    SetClipTabActive(bool),
    SetFocusTabActive(bool),
    SetEcoMode(bool),
    SetPaused(bool),
    Shutdown,
}

#[derive(Clone, Debug)]
pub struct WorkerSnapshot {
    pub media: MediaInfo,
    pub volume_percent: u8,
    pub is_muted: bool,
    pub audio_device_name: String,
    pub audio_device_switched: bool,
    pub volume_initialized: bool,
    pub volume_changed_externally: bool,
    pub media_generation: u64,
    pub wireless_devices: Vec<WirelessDeviceBattery>,
    pub wireless_probe_done: bool,
    pub app_sessions: Vec<AppAudioSession>,
    pub cpu_percent: u8,
    pub ram_percent: u8,
    pub self_ws_mb: f32,
    pub top_processes: Vec<ProcessEntry>,
    pub focus_sample_seq: u64,
}

impl Default for WorkerSnapshot {
    fn default() -> Self {
        Self {
            media: MediaInfo::default(),
            volume_percent: 50,
            is_muted: false,
            audio_device_name: String::new(),
            audio_device_switched: false,
            volume_initialized: false,
            volume_changed_externally: false,
            media_generation: 0,
            wireless_devices: Vec::new(),
            wireless_probe_done: false,
            app_sessions: Vec::new(),
            cpu_percent: 0,
            ram_percent: 0,
            self_ws_mb: 0.0,
            top_processes: Vec::new(),
            focus_sample_seq: 0,
        }
    }
}

const MEDIA_CMD_QUEUE_CAP: usize = 64;

pub struct MediaWorker {
    tx: SyncSender<MediaCmd>,
    latest_sys_vol: Arc<AtomicI16>,
    latest_app_vol: Arc<Mutex<Option<(u32, u8)>>>,
    snapshot: Arc<Mutex<WorkerSnapshot>>,
    shutdown: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl MediaWorker {
    pub fn start(notify_hwnd: HWND, start_paused: bool) -> Self {
        let (tx, rx) = mpsc::sync_channel::<MediaCmd>(MEDIA_CMD_QUEUE_CAP);
        let latest_sys_vol = Arc::new(AtomicI16::new(-1));
        let latest_app_vol = Arc::new(Mutex::new(None));
        let snapshot = Arc::new(Mutex::new(WorkerSnapshot::default()));
        let shutdown = Arc::new(AtomicBool::new(false));
        let snap_clone = Arc::clone(&snapshot);
        let stop_clone = Arc::clone(&shutdown);
        let sys_vol_clone = Arc::clone(&latest_sys_vol);
        let app_vol_clone = Arc::clone(&latest_app_vol);
        let hwnd_val = notify_hwnd.0 as isize;

        let handle = thread::Builder::new()
            .name("di-media-mta".to_string())
            .spawn(move || {
                unsafe {
                    let _ = RoInitialize(RO_INIT_MULTITHREADED);
                }
                worker_loop(
                    HWND(hwnd_val as *mut _),
                    rx,
                    sys_vol_clone,
                    app_vol_clone,
                    snap_clone,
                    stop_clone,
                    start_paused,
                );
                unsafe {
                    RoUninitialize();
                }
            })
            .ok();

        Self {
            tx,
            latest_sys_vol,
            latest_app_vol,
            snapshot,
            shutdown,
            handle,
        }
    }

    pub fn send(&self, cmd: MediaCmd) {
        match cmd {
            MediaCmd::SetVolume(v) => {
                // Coalesce slider bursts into at most 1 queue slot so critical cmds are never dropped.
                let was_empty = self.latest_sys_vol.swap(v as i16, Ordering::AcqRel) < 0;
                if was_empty {
                    let _ = self.tx.try_send(MediaCmd::SetVolume(v));
                }
            }
            MediaCmd::SetAppVolume(pid, v) => {
                let was_empty = if let Ok(mut g) = self.latest_app_vol.lock() {
                    let empty = g.is_none();
                    *g = Some((pid, v));
                    empty
                } else {
                    false
                };
                if was_empty {
                    let _ = self.tx.try_send(MediaCmd::SetAppVolume(pid, v));
                }
            }
            other => {
                let _ = self.tx.try_send(other);
            }
        }
    }

    pub fn take_snapshot(&self) -> (WorkerSnapshot, bool, bool) {
        if let Ok(mut guard) = self.snapshot.lock() {
            let ext_vol = guard.volume_changed_externally;
            let dev_sw = guard.audio_device_switched;
            guard.volume_changed_externally = false;
            guard.audio_device_switched = false;
            (guard.clone(), ext_vol, dev_sw)
        } else {
            (WorkerSnapshot::default(), false, false)
        }
    }
}

impl Drop for MediaWorker {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Release);
        let _ = self.tx.try_send(MediaCmd::Shutdown);
        if let Some(h) = self.handle.take() {
            // Bounded join: await_async_op aborts within <=10ms once `shutdown` is set;
            // never hang forever on exit if a third-party media app COM server is wedged.
            for _ in 0..25 {
                if h.is_finished() {
                    let _ = h.join();
                    break;
                }
                thread::sleep(Duration::from_millis(10));
            }
        }
    }
}

/// Polls a WinRT `IAsyncOperation<T>` with a strict timeout so a hung media app
/// (Chrome tab / Spotify / VLC Not Responding) can NEVER freeze volume, mixer, or app shutdown.
fn await_async_op<T: windows::core::RuntimeType>(
    op: IAsyncOperation<T>,
    shutdown: &AtomicBool,
    max_ms: u64,
) -> Option<T> {
    let info: IAsyncInfo = op.cast().ok()?;
    let start = Instant::now();
    let deadline = Duration::from_millis(max_ms);
    loop {
        if shutdown.load(Ordering::Acquire) {
            let _ = info.Cancel();
            return None;
        }
        match info.Status() {
            Ok(AsyncStatus::Completed) => return op.GetResults().ok(),
            Ok(AsyncStatus::Started) => {
                if start.elapsed() >= deadline {
                    let _ = info.Cancel();
                    return None;
                }
                thread::sleep(Duration::from_millis(6));
            }
            _ => return None,
        }
    }
}

#[allow(dead_code)]
fn await_async_action(op: IAsyncAction, shutdown: &AtomicBool, max_ms: u64) -> bool {
    let Ok(info) = op.cast::<IAsyncInfo>() else {
        return false;
    };
    let start = Instant::now();
    let deadline = Duration::from_millis(max_ms);
    loop {
        if shutdown.load(Ordering::Acquire) {
            let _ = info.Cancel();
            return false;
        }
        match info.Status() {
            Ok(AsyncStatus::Completed) => return op.GetResults().is_ok(),
            Ok(AsyncStatus::Started) => {
                if start.elapsed() >= deadline {
                    let _ = info.Cancel();
                    return false;
                }
                thread::sleep(Duration::from_millis(6));
            }
            _ => return false,
        }
    }
}

fn worker_loop(
    hwnd: HWND,
    rx: mpsc::Receiver<MediaCmd>,
    latest_sys_vol: Arc<AtomicI16>,
    latest_app_vol: Arc<Mutex<Option<(u32, u8)>>>,
    snapshot: Arc<Mutex<WorkerSnapshot>>,
    shutdown: Arc<AtomicBool>,
    start_paused: bool,
) {
    let mut audio = AudioController::new();
    let mut stats = SystemStatsSampler::new();
    let mut top_procs = TopProcessSampler::new();
    let mut manager: Option<GlobalSystemMediaTransportControlsSessionManager> = None;
    let mut wic: Option<IWICImagingFactory> = None;
    let mut last_track_key = String::new();
    let mut cached_art: Option<Arc<AlbumArtData>> = None;
    let mut cached_accent = Rgba::new(56, 189, 248, 1.0);
    let mut art_retry_left: u8 = 0;
    let mut art_id_seq: u64 = 1;
    let mut media_gen: u64 = 0;
    let mut focus_seq: u64 = 0;

    let mut paused = start_paused;
    let mut clip_tab_active = false;
    let mut focus_tab_active = false;
    let mut eco_mode = false;
    let mut app_audio_refresh_at: Option<Instant> = None;
    let mut last_vol: u8 = 0;
    let mut last_mute = false;
    let mut vol_init = false;
    let mut last_hotplug_check = Instant::now();
    let mut last_media_poll = Instant::now() - Duration::from_secs(10);
    let mut last_media_sig = String::new();
    let mut last_is_playing = false;
    let mut last_wireless_poll = Instant::now() - Duration::from_secs(28);
    let wireless_cache: Arc<Mutex<Vec<WirelessDeviceBattery>>> = Arc::new(Mutex::new(Vec::new()));
    let wireless_busy = Arc::new(AtomicBool::new(false));
    let mut last_app_audio_poll = Instant::now() - Duration::from_secs(10);
    let mut last_app_sessions: Vec<AppAudioSession> = Vec::new();
    let mut last_focus_poll = Instant::now() - Duration::from_secs(5);
    let mut suppress_ext_vol_until = Instant::now();

    if !paused {
        let _ = audio.check_default_endpoint_changed();
        let (v, m) = audio.read_state();
        last_vol = v;
        last_mute = m;
        vol_init = true;
        if let Ok(mut g) = snapshot.lock() {
            g.volume_percent = v;
            g.is_muted = m;
            g.audio_device_name = audio.device_name().to_string();
            g.volume_initialized = true;
        }
        notify_ui(hwnd);
    }

    loop {
        if shutdown.load(Ordering::Acquire) {
            break;
        }
        let first_cmd = if paused {
            match rx.recv() {
                Ok(c) => Some(c),
                Err(_) => break,
            }
        } else {
            let base_timeout = if eco_mode {
                Duration::from_millis(800)
            } else {
                Duration::from_millis(320)
            };
            let mut timeout = match app_audio_refresh_at {
                Some(at) if clip_tab_active => at
                    .saturating_duration_since(Instant::now())
                    .min(base_timeout),
                _ => base_timeout,
            };
            if focus_tab_active {
                let target_iv = if focus_seq == 0 {
                    Duration::from_millis(450)
                } else {
                    Duration::from_millis(1000)
                };
                let next_focus = target_iv.saturating_sub(last_focus_poll.elapsed());
                timeout = timeout.min(next_focus.max(Duration::from_millis(20)));
            }
            match rx.recv_timeout(timeout) {
                Ok(c) => Some(c),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => break,
            }
        };

        let mut force_media = false;
        let mut force_wireless = false;
        let mut force_app_audio = false;
        let mut force_focus_seed = false;
        let mut coalesced_sys_vol: Option<u8> = None;
        let mut coalesced_app_vol: Option<(u32, u8)> = None;

        // Drain burst commands so rapid slider drags coalesce to the latest value with 0 COM lag.
        let mut batch = Vec::with_capacity(8);
        if let Some(c) = first_cmd {
            batch.push(c);
            while let Ok(more) = rx.try_recv() {
                batch.push(more);
            }
        }

        let mut quit_now = false;
        for c in batch {
            match c {
                MediaCmd::Shutdown => {
                    quit_now = true;
                    break;
                }
                MediaCmd::RefreshWireless => {
                    force_wireless = true;
                }
                MediaCmd::RefreshAppAudio => {
                    force_app_audio = true;
                    app_audio_refresh_at = None;
                }
                MediaCmd::SetClipTabActive(active) => {
                    clip_tab_active = active;
                    if active {
                        force_app_audio = true;
                    } else {
                        app_audio_refresh_at = None;
                        if let Ok(mut g) = snapshot.lock() {
                            g.app_sessions.clear();
                        }
                    }
                }
                MediaCmd::SetFocusTabActive(active) => {
                    if active && !focus_tab_active {
                        force_focus_seed = true;
                    } else if !active && focus_tab_active {
                        if let Ok(mut g) = snapshot.lock() {
                            g.top_processes.clear();
                        }
                    }
                    focus_tab_active = active;
                }
                MediaCmd::SetEcoMode(eco) => {
                    eco_mode = eco;
                }
                MediaCmd::SetAppVolume(pid, v) => {
                    coalesced_app_vol = Some((pid, v));
                }
                MediaCmd::ToggleAppMute(pid) => {
                    audio.toggle_app_mute(pid);
                    force_app_audio = true;
                    app_audio_refresh_at = None;
                }
                MediaCmd::SetPaused(p) => {
                    paused = p;
                    if !paused {
                        let _ = audio.check_default_endpoint_changed();
                        let (v, m) = audio.read_state();
                        last_vol = v;
                        last_mute = m;
                        vol_init = true;
                        if let Ok(mut g) = snapshot.lock() {
                            g.volume_percent = v;
                            g.is_muted = m;
                            g.audio_device_name = audio.device_name().to_string();
                            g.volume_initialized = true;
                        }
                        notify_ui(hwnd);
                        force_media = true;
                        force_wireless = true;
                    }
                }
                MediaCmd::SetVolume(v) => {
                    coalesced_sys_vol = Some(v);
                }
                MediaCmd::ToggleMute => {
                    let m = audio.toggle_mute();
                    last_mute = m;
                    suppress_ext_vol_until = Instant::now() + Duration::from_millis(450);
                    if let Ok(mut g) = snapshot.lock() {
                        g.is_muted = m;
                    }
                    notify_ui(hwnd);
                }
                MediaCmd::PlayPause => {
                    smtc_action(&mut manager, SmtcOp::PlayPause, &shutdown);
                    force_media = true;
                }
                MediaCmd::Next => {
                    smtc_action(&mut manager, SmtcOp::Next, &shutdown);
                    force_media = true;
                }
                MediaCmd::Prev => {
                    smtc_action(&mut manager, SmtcOp::Prev, &shutdown);
                    force_media = true;
                }
                MediaCmd::SeekRatio(r) => {
                    smtc_seek(&mut manager, r, &shutdown);
                    force_media = true;
                }
            }
        }
        if quit_now || shutdown.load(Ordering::Acquire) {
            break;
        }

        // Prefer latest atomic slot so the final slider value is never lost even under queue saturation.
        let pending_sys = latest_sys_vol.swap(-1, Ordering::AcqRel);
        if pending_sys >= 0 {
            coalesced_sys_vol = Some(pending_sys.clamp(0, 100) as u8);
        }
        if let Ok(mut g) = latest_app_vol.lock() {
            if let Some(pair) = g.take() {
                coalesced_app_vol = Some(pair);
            }
        }

        if let Some(v) = coalesced_sys_vol {
            audio.set_volume(v);
            last_vol = v;
            last_mute = false;
            suppress_ext_vol_until = Instant::now() + Duration::from_millis(450);
            if let Ok(mut g) = snapshot.lock() {
                g.volume_percent = v;
                g.is_muted = false;
            }
        }
        if let Some((pid, v)) = coalesced_app_vol {
            audio.set_app_volume(pid, v);
            if clip_tab_active {
                app_audio_refresh_at = Some(Instant::now() + Duration::from_millis(300));
            }
        }

        if paused {
            continue;
        }

        // Detect Bluetooth / USB audio endpoint hot-plug every ~1.2s (or 2.4s in Eco)
        let hotplug_interval = if eco_mode {
            Duration::from_millis(2400)
        } else {
            Duration::from_millis(1200)
        };
        let mut device_switched = false;
        if last_hotplug_check.elapsed() >= hotplug_interval {
            last_hotplug_check = Instant::now();
            device_switched = audio.check_default_endpoint_changed();
            if device_switched {
                force_wireless = true;
                if clip_tab_active {
                    force_app_audio = true;
                }
            }
        }

        // Poll CoreAudio volume/mute state
        let (cur_v, cur_m) = audio.read_state();
        if !vol_init || cur_v != last_vol || cur_m != last_mute || device_switched {
            let external = vol_init && !device_switched && Instant::now() >= suppress_ext_vol_until;
            last_vol = cur_v;
            last_mute = cur_m;
            vol_init = true;
            if let Ok(mut g) = snapshot.lock() {
                g.volume_percent = cur_v;
                g.is_muted = cur_m;
                g.audio_device_name = audio.device_name().to_string();
                g.volume_initialized = true;
                if device_switched {
                    g.audio_device_switched = true;
                } else if external {
                    g.volume_changed_externally = true;
                }
            }
            notify_ui(hwnd);
        }

        // Background Focus telemetry (offloads Toolhelp32 + 250x OpenProcess completely off the 60Hz UI thread!)
        if force_focus_seed {
            stats.reset();
            let (_, ram, self_mb, _) = stats.sample_with_dt();
            top_procs.seed();
            // Do NOT bump focus_sample_seq with a bogus 0% CPU sample; first real delta runs 450ms later.
            last_focus_poll = Instant::now();
            focus_seq = 0;
            if let Ok(mut g) = snapshot.lock() {
                g.ram_percent = ram;
                g.self_ws_mb = self_mb;
            }
            notify_ui(hwnd);
        } else if focus_tab_active
            && last_focus_poll.elapsed()
                >= if focus_seq == 0 {
                    Duration::from_millis(450)
                } else {
                    Duration::from_millis(1000)
                }
        {
            last_focus_poll = Instant::now();
            let (cpu, ram, self_mb, sys_dt) = stats.sample_with_dt();
            let procs = top_procs.sample(sys_dt);
            focus_seq = focus_seq.wrapping_add(1).max(1);
            if let Ok(mut g) = snapshot.lock() {
                g.cpu_percent = cpu;
                g.ram_percent = ram;
                g.self_ws_mb = self_mb;
                if !procs.is_empty() {
                    g.top_processes = procs;
                }
                g.focus_sample_seq = focus_seq;
            }
            notify_ui(hwnd);
        }

        // Poll WinRT SMTC (~950ms while actively playing so progress ticks smoothly every second,
        // ~1500ms paused, ~3000ms Eco, or immediately after transport commands)
        let smtc_interval = if eco_mode {
            Duration::from_millis(3000)
        } else if last_is_playing {
            Duration::from_millis(950)
        } else {
            Duration::from_millis(1500)
        };
        if force_media || last_media_poll.elapsed() >= smtc_interval {
            last_media_poll = Instant::now();
            let info = read_smtc(
                &mut manager,
                &mut wic,
                &mut last_track_key,
                &mut cached_art,
                &mut cached_accent,
                &mut art_retry_left,
                &mut art_id_seq,
                &shutdown,
            );
            last_is_playing = info.has_media && info.is_playing;
            let sig = format!(
                "{}|{}|{}|{}|{}|{}|{}",
                info.has_media,
                info.is_playing,
                info.title,
                info.artist,
                info.pos_text,
                info.dur_text,
                info.art.as_ref().map(|a| a.id).unwrap_or(0)
            );
            if sig != last_media_sig {
                last_media_sig = sig;
                media_gen = media_gen.wrapping_add(1);
                if let Ok(mut g) = snapshot.lock() {
                    g.media = info;
                    g.media_generation = media_gen;
                }
                notify_ui(hwnd);
            }
        }

        // Poll native Windows wireless/Bluetooth/HID battery devices on an isolated non-blocking probe
        // so `DevGetObjects(DevObjectTypeAEP)` never stalls audio, mixer, or 1Hz Focus telemetry when BT radio is OFF!
        let wireless_iv = if eco_mode {
            Duration::from_secs(60)
        } else {
            Duration::from_secs(30)
        };
        if (force_wireless || last_wireless_poll.elapsed() >= wireless_iv)
            && !wireless_busy.swap(true, Ordering::AcqRel)
        {
            last_wireless_poll = Instant::now();
            let busy_flag = Arc::clone(&wireless_busy);
            let snap_ref = Arc::clone(&snapshot);
            let cache_ref = Arc::clone(&wireless_cache);
            let stop_ref = Arc::clone(&shutdown);
            let hwnd_raw = hwnd.0 as isize;
            let spawn_res = thread::Builder::new()
                .name("di-bt-probe".to_string())
                .spawn(move || {
                    let devices = read_wireless_batteries();
                    if !stop_ref.load(Ordering::Acquire) {
                        let mut changed = false;
                        if let Ok(mut prev) = cache_ref.lock() {
                            if *prev != devices {
                                *prev = devices.clone();
                                changed = true;
                            }
                        }
                        let mut should_notify = changed;
                        if let Ok(mut g) = snap_ref.lock() {
                            if !g.wireless_probe_done {
                                g.wireless_probe_done = true;
                                should_notify = true;
                            }
                            if changed {
                                g.wireless_devices = devices;
                            }
                        }
                        if should_notify {
                            notify_ui(HWND(hwnd_raw as *mut _));
                        }
                    }
                    busy_flag.store(false, Ordering::Release);
                });
            if spawn_res.is_err() {
                wireless_busy.store(false, Ordering::Release);
            }
        }

        // Poll WASAPI per-app audio sessions ONLY when Clip tab is active or explicitly forced
        let debounce_due = app_audio_refresh_at
            .map(|at| Instant::now() >= at)
            .unwrap_or(false);
        if debounce_due {
            app_audio_refresh_at = None;
        }
        if force_app_audio
            || (clip_tab_active
                && (debounce_due || last_app_audio_poll.elapsed() >= Duration::from_millis(2500)))
        {
            last_app_audio_poll = Instant::now();
            let sessions = audio.list_app_sessions();
            if sessions != last_app_sessions {
                last_app_sessions = sessions.clone();
                if let Ok(mut g) = snapshot.lock() {
                    g.app_sessions = sessions;
                }
                notify_ui(hwnd);
            }
        }
    }
}

fn notify_ui(hwnd: HWND) {
    if !hwnd.0.is_null() {
        unsafe {
            let _ = PostMessageW(hwnd, WM_APP_WORKER_UPDATE, WPARAM(0), LPARAM(0));
        }
    }
}

enum SmtcOp {
    PlayPause,
    Next,
    Prev,
}

fn ensure_manager(
    manager: &mut Option<GlobalSystemMediaTransportControlsSessionManager>,
    shutdown: &AtomicBool,
) -> Option<GlobalSystemMediaTransportControlsSessionManager> {
    if manager.is_none() {
        if let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() {
            if let Some(mgr) = await_async_op(op, shutdown, 450) {
                *manager = Some(mgr);
            }
        }
    }
    manager.clone()
}

fn smtc_action(
    manager: &mut Option<GlobalSystemMediaTransportControlsSessionManager>,
    op: SmtcOp,
    shutdown: &AtomicBool,
) {
    let Some(mgr) = ensure_manager(manager, shutdown) else {
        return;
    };
    let Ok(session) = mgr.GetCurrentSession() else {
        return;
    };
    match op {
        SmtcOp::PlayPause => {
            if let Ok(async_op) = session.TryTogglePlayPauseAsync() {
                let _ = await_async_op(async_op, shutdown, 350);
            }
        }
        SmtcOp::Next => {
            if let Ok(async_op) = session.TrySkipNextAsync() {
                let _ = await_async_op(async_op, shutdown, 350);
            }
        }
        SmtcOp::Prev => {
            if let Ok(async_op) = session.TrySkipPreviousAsync() {
                let _ = await_async_op(async_op, shutdown, 350);
            }
        }
    }
}

fn smtc_seek(
    manager: &mut Option<GlobalSystemMediaTransportControlsSessionManager>,
    ratio: f32,
    shutdown: &AtomicBool,
) {
    if !ratio.is_finite() {
        return;
    }
    let Some(mgr) = ensure_manager(manager, shutdown) else {
        return;
    };
    let Ok(session) = mgr.GetCurrentSession() else {
        return;
    };
    let Ok(timeline) = session.GetTimelineProperties() else {
        return;
    };
    let (Ok(start), Ok(end)) = (timeline.StartTime(), timeline.EndTime()) else {
        return;
    };
    let span = end.Duration - start.Duration;
    if span <= 10_000_000 {
        return;
    }
    let target = start.Duration + ((span as f64) * (ratio.clamp(0.0, 1.0) as f64)) as i64;
    if let Ok(op) = session.TryChangePlaybackPositionAsync(target) {
        let _ = await_async_op(op, shutdown, 350);
    }
}

#[allow(clippy::too_many_arguments)]
fn read_smtc(
    manager: &mut Option<GlobalSystemMediaTransportControlsSessionManager>,
    wic: &mut Option<IWICImagingFactory>,
    last_track_key: &mut String,
    cached_art: &mut Option<Arc<AlbumArtData>>,
    cached_accent: &mut Rgba,
    art_retry_left: &mut u8,
    art_id_seq: &mut u64,
    shutdown: &AtomicBool,
) -> MediaInfo {
    let Some(mgr) = ensure_manager(manager, shutdown) else {
        return MediaInfo::default();
    };
    let Ok(session) = mgr.GetCurrentSession() else {
        last_track_key.clear();
        *cached_art = None;
        *cached_accent = Rgba::new(56, 189, 248, 1.0);
        *art_retry_left = 0;
        return MediaInfo::default();
    };

    let pb_info = session.GetPlaybackInfo().ok();
    let is_playing = pb_info
        .as_ref()
        .and_then(|pb| pb.PlaybackStatus().ok())
        .map(|s| s == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
        .unwrap_or(false);
    let playback_rate = pb_info
        .as_ref()
        .and_then(|pb| pb.PlaybackRate().ok())
        .and_then(|r| r.Value().ok())
        .unwrap_or(1.0);

    let props = session
        .TryGetMediaPropertiesAsync()
        .ok()
        .and_then(|op| await_async_op(op, shutdown, 420));
    let title_raw = props
        .as_ref()
        .and_then(|p| p.Title().ok())
        .map(|h| h.to_string_lossy())
        .unwrap_or_default();
    let artist_raw = props
        .as_ref()
        .and_then(|p| p.Artist().ok())
        .map(|h| h.to_string_lossy())
        .unwrap_or_default();
    let source_raw = session
        .SourceAppUserModelId()
        .map(|h| h.to_string_lossy())
        .unwrap_or_default();

    let title = if title_raw.trim().is_empty() {
        "Đang phát phương tiện".to_string()
    } else {
        title_raw.trim().to_string()
    };
    let artist = artist_raw.trim().to_string();
    let source_app = format_source_app(&source_raw);

    let (pos_sec, dur_sec) = match session.GetTimelineProperties() {
        Ok(tl) => {
            let st = tl.StartTime().unwrap_or(TimeSpan { Duration: 0 }).Duration;
            let en = tl.EndTime().unwrap_or(TimeSpan { Duration: 0 }).Duration;
            let po = tl.Position().unwrap_or(TimeSpan { Duration: 0 }).Duration;
            let updated_ut = tl.LastUpdatedTime().map(|dt| dt.UniversalTime).unwrap_or(0);
            compute_live_position_sec(
                st,
                en,
                po,
                updated_ut,
                now_windows_ut_100ns(),
                is_playing,
                playback_rate,
            )
        }
        Err(_) => (0.0, 0.0),
    };

    let can_seek = dur_sec > 1.0;
    let progress = if dur_sec > 0.5 {
        (pos_sec / dur_sec).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };

    let track_key = format!("{source_app}|{title}|{artist}");
    let is_new_track = track_key != *last_track_key;
    if is_new_track {
        *last_track_key = track_key;
        *cached_art = None;
        *cached_accent = Rgba::new(56, 189, 248, 1.0);
        *art_retry_left = 4;
    }
    if cached_art.is_none() && *art_retry_left > 0 {
        *art_retry_left -= 1;
        if let Some(p) = &props {
            if let Ok(thumb_ref) = p.Thumbnail() {
                if let Some(art) = decode_thumbnail_wic(thumb_ref, wic, art_id_seq, shutdown) {
                    *cached_accent = extract_accent(&art);
                    *cached_art = Some(Arc::new(art));
                    *art_retry_left = 0;
                }
            }
        }
    }

    MediaInfo {
        has_media: true,
        is_playing,
        title,
        artist,
        source_app,
        progress,
        pos_text: format_secs(pos_sec),
        dur_text: format_secs(dur_sec),
        dur_secs: dur_sec.max(0.0).round() as u32,
        can_seek,
        accent: *cached_accent,
        art: cached_art.clone(),
    }
}

fn is_valid_wic_dimensions(w: u32, h: u32) -> bool {
    (1..=4096).contains(&w) && (1..=4096).contains(&h)
}

fn decode_thumbnail_wic(
    thumb_ref: windows::Storage::Streams::IRandomAccessStreamReference,
    wic_cache: &mut Option<IWICImagingFactory>,
    art_id_seq: &mut u64,
    shutdown: &AtomicBool,
) -> Option<AlbumArtData> {
    let open_op = thumb_ref.OpenReadAsync().ok()?;
    let stream = await_async_op(open_op, shutdown, 450)?;
    let size = stream.Size().ok()?;
    if size == 0 || size > 4 * 1024 * 1024 {
        return None;
    }
    let size_u32 = size as u32;
    let reader = DataReader::CreateDataReader(&stream).ok()?;
    let load_op: IAsyncOperation<u32> = reader.LoadAsync(size_u32).ok()?.cast().ok()?;
    let loaded = await_async_op(load_op, shutdown, 450)?;
    if loaded == 0 {
        return None;
    }
    let mut raw_bytes = vec![0u8; loaded as usize];
    reader.ReadBytes(&mut raw_bytes).ok()?;

    unsafe {
        if wic_cache.is_none() {
            let factory: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
            *wic_cache = Some(factory);
        }
        let factory = wic_cache.as_ref()?;
        let wic_stream = factory.CreateStream().ok()?;
        wic_stream.InitializeFromMemory(&raw_bytes).ok()?;
        let decoder = factory
            .CreateDecoderFromStream(&wic_stream, std::ptr::null(), WICDecodeMetadataCacheOnLoad)
            .ok()?;
        let frame = decoder.GetFrame(0).ok()?;
        let mut w = 0u32;
        let mut h = 0u32;
        frame.GetSize(&mut w, &mut h).ok()?;
        if !is_valid_wic_dimensions(w, h) {
            return None;
        }

        let target_max = 128u32;
        let (out_w, out_h) = if w > target_max || h > target_max {
            let scale = (target_max as f32 / w.max(h) as f32).min(1.0);
            (
                ((w as f32 * scale).round() as u32).max(1),
                ((h as f32 * scale).round() as u32).max(1),
            )
        } else {
            (w, h)
        };

        let converter = factory.CreateFormatConverter().ok()?;
        if out_w != w || out_h != h {
            let scaler = factory.CreateBitmapScaler().ok()?;
            scaler
                .Initialize(&frame, out_w, out_h, WICBitmapInterpolationModeFant)
                .ok()?;
            converter
                .Initialize(
                    &scaler,
                    &GUID_WICPixelFormat32bppPBGRA,
                    WICBitmapDitherTypeNone,
                    None,
                    0.0,
                    WICBitmapPaletteTypeCustom,
                )
                .ok()?;
        } else {
            converter
                .Initialize(
                    &frame,
                    &GUID_WICPixelFormat32bppPBGRA,
                    WICBitmapDitherTypeNone,
                    None,
                    0.0,
                    WICBitmapPaletteTypeCustom,
                )
                .ok()?;
        }

        let stride = out_w * 4;
        let mut pixels = vec![0u8; (stride * out_h) as usize];
        converter
            .CopyPixels(std::ptr::null(), stride, &mut pixels)
            .ok()?;

        *art_id_seq = art_id_seq.wrapping_add(1);
        Some(AlbumArtData {
            id: *art_id_seq,
            width: out_w,
            height: out_h,
            pixels,
        })
    }
}

fn extract_accent(art: &AlbumArtData) -> Rgba {
    let w = art.width as usize;
    let h = art.height as usize;
    if w == 0 || h == 0 || art.pixels.len() < w * h * 4 {
        return Rgba::new(56, 189, 248, 1.0);
    }
    let (mut sr, mut sg, mut sb, mut sw) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for gy in 0..8 {
        let py = ((gy * 2 + 1) * h / 16).min(h - 1);
        for gx in 0..8 {
            let px = ((gx * 2 + 1) * w / 16).min(w - 1);
            let idx = (py * w + px) * 4;
            let b = art.pixels[idx] as f64;
            let g = art.pixels[idx + 1] as f64;
            let r = art.pixels[idx + 2] as f64;
            let max = r.max(g.max(b));
            let min = r.min(g.min(b));
            let sat = if max > 0.0 { (max - min) / max } else { 0.0 };
            let lum = max / 255.0;
            if lum < 0.16 || sat < 0.18 {
                continue;
            }
            let wt = sat * lum;
            sr += r * wt;
            sg += g * wt;
            sb += b * wt;
            sw += wt;
        }
    }
    if sw < 0.05 {
        return Rgba::new(56, 189, 248, 1.0);
    }
    let mut r = sr / sw;
    let mut g = sg / sw;
    let mut b = sb / sw;
    let peak = r.max(g.max(b));
    if peak > 1.0 && peak < 210.0 {
        let lift = (225.0 / peak).min(1.65);
        r = (r * lift).min(255.0);
        g = (g * lift).min(255.0);
        b = (b * lift).min(255.0);
    }
    Rgba::new(
        r.round().clamp(60.0, 255.0) as u8,
        g.round().clamp(60.0, 255.0) as u8,
        b.round().clamp(60.0, 255.0) as u8,
        1.0,
    )
}

// 100ns ticks between 1601-01-01 (Windows FILETIME / WinRT DateTime epoch) and 1970-01-01 (Unix epoch)
const WINDOWS_EPOCH_OFFSET_100NS: i64 = 116_444_736_000_000_000;

fn now_windows_ut_100ns() -> i64 {
    match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        Ok(d) => WINDOWS_EPOCH_OFFSET_100NS
            .saturating_add((d.as_secs() as i64).saturating_mul(10_000_000))
            .saturating_add((d.subsec_nanos() / 100) as i64),
        Err(_) => 0,
    }
}

/// Extrapolates real-time SMTC playback position using `LastUpdatedTime` while playing.
/// Browsers (Chrome/Edge/YouTube) only update `Position` on play/pause/seek/track change,
/// so without extrapolation the progress bar stays frozen at the last snapshot timestamp.
pub fn compute_live_position_sec(
    start_ticks: i64,
    end_ticks: i64,
    pos_ticks: i64,
    last_updated_ut: i64,
    now_ut: i64,
    is_playing: bool,
    playback_rate: f64,
) -> (f64, f64) {
    let dur_sec = ((end_ticks.saturating_sub(start_ticks)).max(0) as f64) / 10_000_000.0;
    let mut pos_sec = ((pos_ticks.saturating_sub(start_ticks)).max(0) as f64) / 10_000_000.0;
    if is_playing && last_updated_ut > WINDOWS_EPOCH_OFFSET_100NS && now_ut > last_updated_ut {
        let elapsed_sec = ((now_ut - last_updated_ut) as f64) / 10_000_000.0;
        if elapsed_sec.is_finite() && elapsed_sec > 0.0 && elapsed_sec <= 86_400.0 {
            let rate = if playback_rate.is_finite() {
                playback_rate.clamp(0.25, 4.0)
            } else {
                1.0
            };
            pos_sec += elapsed_sec * rate;
        }
    }
    if dur_sec > 0.0 && pos_sec > dur_sec {
        pos_sec = dur_sec;
    }
    (pos_sec.max(0.0), dur_sec.max(0.0))
}

pub fn format_secs(secs_f: f64) -> String {
    let s = secs_f.max(0.0) as u64;
    let h = s / 3600;
    let m = (s % 3600) / 60;
    let sec = s % 60;
    if h > 0 {
        format!("{h}:{m:02}:{sec:02}")
    } else {
        format!("{m:02}:{sec:02}")
    }
}

fn format_source_app(raw: &str) -> String {
    let lower = raw.to_ascii_lowercase();
    if lower.contains("chrome") {
        "Chrome".to_string()
    } else if lower.contains("msedge") || lower.contains("edge") {
        "Edge".to_string()
    } else if lower.contains("spotify") {
        "Spotify".to_string()
    } else if lower.contains("firefox") {
        "Firefox".to_string()
    } else if lower.contains("coccoc") {
        "Cốc Cốc".to_string()
    } else if lower.contains("brave") {
        "Brave".to_string()
    } else if lower.contains("zalo") {
        "Zalo".to_string()
    } else if lower.contains("vlc") {
        "VLC".to_string()
    } else if raw.trim().is_empty() {
        "Hệ thống".to_string()
    } else {
        let trimmed = raw.trim().replace(".exe", "");
        trimmed
            .rsplit(['\\', '/', '.'])
            .next()
            .unwrap_or("Hệ thống")
            .to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T_100NS: i64 = 10_000_000;
    const BASE_NOW: i64 = WINDOWS_EPOCH_OFFSET_100NS + 1_798_700_000 * T_100NS;

    #[test]
    fn smtc_extrapolates_live_position_only_while_playing() {
        let start = 0;
        let end = 256 * T_100NS; // 04:16
        let pos = 192 * T_100NS; // 03:12 snapshot
        let updated = BASE_NOW - 18 * T_100NS; // 18s ago

        let (p_play, d_play) =
            compute_live_position_sec(start, end, pos, updated, BASE_NOW, true, 1.0);
        assert!((p_play - 210.0).abs() < 0.01);
        assert!((d_play - 256.0).abs() < 0.01);
        assert_eq!(format_secs(p_play), "03:30");

        let (p_pause, _) =
            compute_live_position_sec(start, end, pos, updated, BASE_NOW, false, 1.0);
        assert!((p_pause - 192.0).abs() < 0.01);
    }

    #[test]
    fn smtc_respects_playback_rate_and_clamps_to_duration() {
        let start = 0;
        let end = 100 * T_100NS;
        let pos = 20 * T_100NS;
        let updated = BASE_NOW - 10 * T_100NS;

        let (p_fast, _) =
            compute_live_position_sec(start, end, pos, updated, BASE_NOW, true, 1.5);
        assert!((p_fast - 35.0).abs() < 0.01);

        let (p_end, _) =
            compute_live_position_sec(start, end, 95 * T_100NS, updated, BASE_NOW, true, 2.0);
        assert!((p_end - 100.0).abs() < 0.01);
    }

    #[test]
    fn smtc_ignores_invalid_or_future_timestamps() {
        let start = 0;
        let end = 200 * T_100NS;
        let pos = 50 * T_100NS;

        let (p_zero, _) = compute_live_position_sec(start, end, pos, 0, BASE_NOW, true, 1.0);
        assert!((p_zero - 50.0).abs() < 0.01);

        let (p_future, _) =
            compute_live_position_sec(start, end, pos, BASE_NOW + 5 * T_100NS, BASE_NOW, true, 1.0);
        assert!((p_future - 50.0).abs() < 0.01);

        let (p_huge, _) = compute_live_position_sec(
            start,
            end,
            pos,
            BASE_NOW - 100_000 * T_100NS,
            BASE_NOW,
            true,
            1.0,
        );
        assert!((p_huge - 50.0).abs() < 0.01);
    }

    #[test]
    fn wic_dimensions_reject_zero_and_oversized() {
        assert!(!is_valid_wic_dimensions(0, 128));
        assert!(!is_valid_wic_dimensions(128, 0));
        assert!(!is_valid_wic_dimensions(4097, 100));
        assert!(!is_valid_wic_dimensions(100, 4097));
        assert!(is_valid_wic_dimensions(1, 1));
        assert!(is_valid_wic_dimensions(4096, 4096));
    }

    #[test]
    fn volume_burst_coalesces_to_one_slot_and_preserves_control_cmds() {
        let (tx, rx) = mpsc::sync_channel::<MediaCmd>(MEDIA_CMD_QUEUE_CAP);
        let worker = MediaWorker {
            tx,
            latest_sys_vol: Arc::new(AtomicI16::new(-1)),
            latest_app_vol: Arc::new(Mutex::new(None)),
            snapshot: Arc::new(Mutex::new(WorkerSnapshot::default())),
            shutdown: Arc::new(AtomicBool::new(false)),
            handle: None,
        };
        for v in 0..200u16 {
            worker.send(MediaCmd::SetVolume((v % 101) as u8));
            worker.send(MediaCmd::SetAppVolume(42, (v % 101) as u8));
        }
        worker.send(MediaCmd::SetPaused(true));
        let mut cmds = Vec::new();
        while let Ok(c) = rx.try_recv() {
            cmds.push(c);
        }
        assert_eq!(cmds.len(), 3, "expected 1 sys vol + 1 app vol + SetPaused");
        assert!(matches!(cmds[2], MediaCmd::SetPaused(true)));
        assert_eq!(worker.latest_sys_vol.load(Ordering::Acquire), 98);
        assert_eq!(*worker.latest_app_vol.lock().unwrap(), Some((42, 98)));
    }
}
