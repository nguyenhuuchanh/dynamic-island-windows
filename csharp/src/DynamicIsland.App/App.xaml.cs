using System.Diagnostics;
using System.IO;
using System.Windows;
using System.Windows.Interop;
using System.Windows.Media;
using DynamicIsland.App.Native;
using DynamicIsland.App.Services;
using DynamicIsland.Core;

namespace DynamicIsland.App;

public partial class App : Application
{
    private const string MutexName = @"Local\DynamicIsland_SingleInstance";
    private const string ToggleEventName = @"Local\DynamicIsland_ToggleEvent";

    private Mutex? _singleInstanceMutex;
    private EventWaitHandle? _toggleEvent;
    private RegisteredWaitHandle? _toggleWaitHandle;
    private TrayIconService? _trayService;
    private GlobalHotkeyService? _hotkeyService;
    private MainWindow? _mainWindow;
    private string _dataDir = string.Empty;

    protected override void OnStartup(StartupEventArgs e)
    {
        // Force software rendering BEFORE creating any Window to avoid loading ~138 MB of Intel D3D9/shader DLLs!
        RenderOptions.ProcessRenderMode = RenderMode.SoftwareOnly;

        base.OnStartup(e);

        _dataDir = GetDataDir();
        AppDomain.CurrentDomain.UnhandledException += (_, args) =>
        {
            LogCrash(_dataDir, args.ExceptionObject?.ToString() ?? "Unknown fatal exception");
        };
        DispatcherUnhandledException += (_, args) =>
        {
            LogCrash(_dataDir, args.Exception.ToString());
            args.Handled = true;
        };

        _singleInstanceMutex = new Mutex(true, MutexName, out var isNew);
        if (!isNew)
        {
            // Running DynamicIsland.exe or Desktop/Start Menu shortcut again toggles BẬT <-> TẮT instantaneously!
            try
            {
                using var evt = EventWaitHandle.OpenExisting(ToggleEventName);
                evt.Set();
            }
            catch { }
            Shutdown(0);
            return;
        }

        try
        {
            _toggleEvent = new EventWaitHandle(false, EventResetMode.AutoReset, ToggleEventName);
            _toggleWaitHandle = ThreadPool.RegisterWaitForSingleObject(
                _toggleEvent,
                (_, _) => Dispatcher.BeginInvoke(() => _mainWindow?.ToggleIslandPower()),
                state: null,
                millisecondsTimeOutInterval: -1,
                executeOnlyOnce: false);
        }
        catch { }

        var isAutoStart = e.Args.Any(a => string.Equals(a, "--autostart", StringComparison.OrdinalIgnoreCase));
        _mainWindow = new MainWindow(_dataDir, forceWakeOnLaunch: !isAutoStart);
        _mainWindow.ContextMenuRequested += OnContextMenuRequested;
        _mainWindow.PowerStateChanged += UpdateTrayTooltip;
        _mainWindow.Show();

        _trayService = new TrayIconService(
            FormatTrayTooltip(_mainWindow.IsIslandEnabled),
            BuildTrayMenu,
            () => Dispatcher.Invoke(() => _mainWindow?.HandleTrayClick()));

        _hotkeyService = new GlobalHotkeyService(
            onExpandTriggered: () => Dispatcher.Invoke(() => _mainWindow?.TriggerHotkeyToggle()),
            onPowerTriggered: () => Dispatcher.Invoke(() => _mainWindow?.ToggleIslandPower()));
    }

    private void UpdateTrayTooltip(bool enabled)
    {
        _trayService?.UpdateTooltip(FormatTrayTooltip(enabled));
    }

    private static string FormatTrayTooltip(bool enabled)
        => enabled
            ? "Dynamic Island: Đang BẬT (Bấm mở rộng • Ctrl+Shift+D để tắt)"
            : "Dynamic Island: Đang TẮT - 0% CPU (Bấm hoặc Ctrl+Shift+D để bật)";

    private IReadOnlyList<TrayMenuEntry> BuildTrayMenu()
    {
        var mw = _mainWindow;
        var isOn = mw?.IsIslandEnabled ?? true;

        var skinChildren = GlassSkinCatalog.AllSkins
            .Select(skin => new TrayMenuEntry(
                GlassSkinCatalog.GetDisplayName(skin),
                OnClick: () => Dispatcher.Invoke(() => _mainWindow?.SetGlassSkin(skin)),
                IsChecked: mw?.CurrentSkin == skin))
            .ToArray();

        var themeChildren = AmbientSceneEngine.AllThemes
            .Select(theme => new TrayMenuEntry(
                AmbientSceneEngine.GetDisplayName(theme),
                OnClick: () => Dispatcher.Invoke(() => _mainWindow?.SetAmbientTheme(theme)),
                IsChecked: mw?.CurrentTheme == theme))
            .ToArray();

        var borderChildren = BorderAnimationEngine.AllStyles
            .Select(style => new TrayMenuEntry(
                BorderAnimationEngine.GetDisplayName(style),
                OnClick: () => Dispatcher.Invoke(() => _mainWindow?.SetBorderStyle(style)),
                IsChecked: mw?.CurrentBorderStyle == style))
            .ToArray();

        var startupEnabled = StartupRegistryService.IsEnabled();
        var hasDesktopShortcut = ShortcutService.HasDesktopShortcut();

        return new TrayMenuEntry[]
        {
            new(isOn ? "Đang BẬT Dynamic Island (Ctrl+Shift+D để tắt)" : "Đang TẮT (Bấm hoặc Ctrl+Shift+D để bật lại)",
                () => Dispatcher.Invoke(() => _mainWindow?.ToggleIslandPower()),
                IsChecked: isOn),
            new("Mở rộng / Thu gọn (Ctrl+Shift+Space)", () => Dispatcher.Invoke(() => _mainWindow?.TriggerHotkeyToggle())),
            new("Đẩy sang phải (tránh tab Chrome)", () => Dispatcher.Invoke(() => _mainWindow?.SnapToRightClearance())),
            new("Về giữa màn hình", () => Dispatcher.Invoke(() => _mainWindow?.SnapToCenter())),
            new("Tạm ẩn 10 giây", () => Dispatcher.Invoke(() => _mainWindow?.TemporaryHide(10))),
            new(null, IsSeparator: true),
            new("Giao diện vỏ", Children: skinChildren),
            new("Hiệu ứng nền", Children: themeChildren),
            new("Viền động", Children: borderChildren),
            new(null, IsSeparator: true),
            new("Mở Khay File tạm", () => Dispatcher.Invoke(() => _mainWindow?.OpenShelfFromTray())),
            new("Chế độ cảm ứng (nút lớn)", () => Dispatcher.Invoke(() =>
            {
                if (_mainWindow is not null) _mainWindow.TouchComfortMode = !_mainWindow.TouchComfortMode;
            }), IsChecked: mw?.TouchComfortMode ?? false),
            new("Âm phản hồi chạm", () => Dispatcher.Invoke(() =>
            {
                if (_mainWindow is not null) _mainWindow.TactileSoundEnabled = !_mainWindow.TactileSoundEnabled;
            }), IsChecked: mw?.TactileSoundEnabled ?? true),
            new("Giữ sáng màn hình", () => Dispatcher.Invoke(() => _mainWindow?.ToggleKeepAwake()), IsChecked: mw?.IsKeepAwakeEnabled ?? false),
            new("Tiết kiệm CPU / Pin", () => Dispatcher.Invoke(() =>
            {
                if (_mainWindow is not null) _mainWindow.EcoMode = !_mainWindow.EcoMode;
            }), IsChecked: mw?.EcoMode ?? false),
            new("Tự mở khi rê chuột", () => Dispatcher.Invoke(() =>
            {
                if (_mainWindow is not null) _mainWindow.HoverToExpand = !_mainWindow.HoverToExpand;
            }), IsChecked: mw?.HoverToExpand ?? false),
            new("Tự ẩn khi toàn màn hình", () => Dispatcher.Invoke(() =>
            {
                if (_mainWindow is not null) _mainWindow.AutoHideFullscreen = !_mainWindow.AutoHideFullscreen;
            }), IsChecked: mw?.AutoHideFullscreen ?? true),
            new(null, IsSeparator: true),
            new("Khởi động cùng Windows", () => Dispatcher.Invoke(() => _mainWindow?.ToggleStartupWithWindows()), IsChecked: startupEnabled),
            new("Đặt nút Bật/Tắt ra Màn hình chính", () => Dispatcher.Invoke(() => _mainWindow?.ToggleDesktopShortcut()), IsChecked: hasDesktopShortcut),
            new("Mở thư mục dữ liệu", () =>
            {
                try
                {
                    Directory.CreateDirectory(_dataDir);
                    Process.Start(new ProcessStartInfo("explorer.exe", _dataDir) { UseShellExecute = true });
                }
                catch { }
            }),
            new(null, IsSeparator: true),
            new("Thoát hẳn ứng dụng", () => Shutdown(0))
        };
    }

    private void OnContextMenuRequested()
    {
        _trayService?.ShowMenuAtCursor();
    }

    private static string GetDataDir()
    {
        var local = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
        var dir = Path.Combine(local, "DynamicIsland");
        Directory.CreateDirectory(dir);
        return dir;
    }

    private static void LogCrash(string dataDir, string message)
    {
        try
        {
            Directory.CreateDirectory(dataDir);
            File.AppendAllText(
                Path.Combine(dataDir, "crash.log"),
                $"[{DateTime.Now:yyyy-MM-dd HH:mm:ss}] {message}{Environment.NewLine}{Environment.NewLine}");
        }
        catch { }
    }

    protected override void OnExit(ExitEventArgs e)
    {
        if (_mainWindow is not null)
        {
            _mainWindow.ContextMenuRequested -= OnContextMenuRequested;
            _mainWindow.PowerStateChanged -= UpdateTrayTooltip;
        }

        if (_toggleWaitHandle is not null && _toggleEvent is not null)
        {
            try { _toggleWaitHandle.Unregister(_toggleEvent); } catch { }
            _toggleWaitHandle = null;
        }

        if (_toggleEvent is not null)
        {
            try { _toggleEvent.Dispose(); } catch { }
            _toggleEvent = null;
        }

        _hotkeyService?.Dispose();
        _hotkeyService = null;

        _trayService?.Dispose();
        _trayService = null;

        _mainWindow?.DisposeServices();

        if (_singleInstanceMutex is not null)
        {
            try { _singleInstanceMutex.ReleaseMutex(); } catch { }
            _singleInstanceMutex.Dispose();
            _singleInstanceMutex = null;
        }

        base.OnExit(e);
    }
}
