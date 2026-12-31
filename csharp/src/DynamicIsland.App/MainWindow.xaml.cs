using System.Collections.Specialized;
using System.Diagnostics;
using System.IO;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Threading;
using Microsoft.Win32;
using DynamicIsland.App.Controls;
using DynamicIsland.App.Native;
using DynamicIsland.App.Services;
using DynamicIsland.Core;
using WpfBrush = System.Windows.Media.Brush;
using WpfBrushes = System.Windows.Media.Brushes;
using WpfColor = System.Windows.Media.Color;
using WpfCursors = System.Windows.Input.Cursors;
using WpfDataObject = System.Windows.DataObject;
using WpfDragDrop = System.Windows.DragDrop;
using WpfDragEventArgs = System.Windows.DragEventArgs;
using WpfPoint = System.Windows.Point;
using WpfPath = System.IO.Path;
using WpfButton = System.Windows.Controls.Button;
using WpfClipboard = System.Windows.Clipboard;
using WpfDragDropEffects = System.Windows.DragDropEffects;
using WpfShapePath = System.Windows.Shapes.Path;
using WpfTextBox = System.Windows.Controls.TextBox;

namespace DynamicIsland.App;

public partial class MainWindow : Window
{
    private const double HudW = 320;
    private const double HudH = 58;
    private const double HudR = 29;
    private const double HudWinW = 348;
    private const double HudWinH = 78;

    // Pre-frozen static brushes (zero per-second allocations)
    private static readonly SolidColorBrush BrushTextWhite = FreezeBrush(WpfColor.FromRgb(241, 245, 249));
    private static readonly SolidColorBrush BrushTextMint = FreezeBrush(WpfColor.FromRgb(110, 231, 183));
    private static readonly SolidColorBrush BrushTextRose = FreezeBrush(WpfColor.FromRgb(253, 164, 175));
    private static readonly SolidColorBrush BrushTextSky = FreezeBrush(WpfColor.FromRgb(147, 197, 253));
    private static readonly SolidColorBrush BrushTextAmber = FreezeBrush(WpfColor.FromRgb(251, 191, 36));
    private static readonly SolidColorBrush BrushTextMuted = FreezeBrush(WpfColor.FromRgb(148, 163, 184));
    private static readonly SolidColorBrush BrushAmberBg = FreezeBrush(WpfColor.FromArgb(62, 245, 158, 11));
    private static readonly SolidColorBrush BrushAmberBorder = FreezeBrush(WpfColor.FromArgb(140, 251, 191, 36));
    private static readonly SolidColorBrush BrushAmberText = FreezeBrush(WpfColor.FromRgb(254, 243, 199));
    private static readonly SolidColorBrush BrushChipBg = FreezeBrush(WpfColor.FromArgb(20, 255, 255, 255));
    private static readonly SolidColorBrush BrushChipBorder = FreezeBrush(WpfColor.FromArgb(32, 255, 255, 255));
    private static readonly SolidColorBrush BrushChipText = FreezeBrush(WpfColor.FromRgb(226, 232, 240));
    private static readonly SolidColorBrush BrushTabActiveBg = FreezeBrush(WpfColor.FromArgb(42, 255, 255, 255));
    private static readonly SolidColorBrush BrushTabActiveBorder = FreezeBrush(WpfColor.FromArgb(54, 255, 255, 255));
    private static readonly SolidColorBrush BrushTabInactiveFg = FreezeBrush(WpfColor.FromRgb(142, 153, 172));
    private static readonly SolidColorBrush BrushBtBadge = FreezeBrush(WpfColor.FromRgb(167, 243, 208));
    private static readonly SolidColorBrush BrushLightTextPrimary = FreezeBrush(WpfColor.FromRgb(15, 23, 42));
    private static readonly SolidColorBrush BrushLightTextMint = FreezeBrush(WpfColor.FromRgb(4, 120, 87));
    private static readonly SolidColorBrush BrushLightTextRose = FreezeBrush(WpfColor.FromRgb(190, 18, 60));
    private static readonly SolidColorBrush BrushLightTextSky = FreezeBrush(WpfColor.FromRgb(3, 105, 161));
    private static readonly SolidColorBrush BrushLightAmberText = FreezeBrush(WpfColor.FromRgb(146, 64, 14));
    private static readonly SolidColorBrush BrushMintBg = FreezeBrush(WpfColor.FromArgb(52, 16, 185, 129));
    private static readonly SolidColorBrush BrushMintBorder = FreezeBrush(WpfColor.FromArgb(132, 52, 211, 153));
    private static readonly SolidColorBrush BrushSkyBg = FreezeBrush(WpfColor.FromArgb(52, 14, 165, 233));
    private static readonly SolidColorBrush BrushSkyBorder = FreezeBrush(WpfColor.FromArgb(132, 56, 189, 248));

    // Pre-frozen vector geometries (zero per-tick Geometry.Parse allocations)
    private static readonly Geometry GeoPause = FreezeGeo("M3,2 L6,2 L6,14 L3,14 Z M10,2 L13,2 L13,14 L10,14 Z");
    private static readonly Geometry GeoPlay = FreezeGeo("M4,2 L13,8 L4,14 Z");
    private static readonly Geometry GeoVolMuted = FreezeGeo("M2,6 L5,6 L9,2.5 L9,13.5 L5,10 L2,10 Z M11.5,5.5 L15,10.5 M15,5.5 L11.5,10.5");
    private static readonly Geometry GeoVolActive = FreezeGeo("M2,6 L5,6 L9,2.5 L9,13.5 L5,10 L2,10 Z M12,5.5 C13.6,7 13.6,9 12,10.5");
    private static readonly Geometry GeoHeadphone = FreezeGeo("M4,6 C4,3.8 5.8,2 8,2 C10.2,2 12,3.8 12,6 L12,10 C12,10.6 11.6,11 11,11 L10,11 L10,6 C10,4.9 9.1,4 8,4 C6.9,4 6,4.9 6,6 L6,11 L5,11 C4.4,11 4,10.6 4,10 Z");
    private static readonly Geometry GeoPomoBadge = FreezeGeo("M8,1 A7,7 0 1,1 7.99,1 M8,4 L8,8.5 L11,10.5");
    private static readonly Geometry GeoHudBt = FreezeGeo("M4.5,4.8 L11.5,11.2 L8,14 L8,2 L11.5,4.8 L4.5,11.2");
    private static readonly Geometry GeoHudPower = FreezeGeo("M9,1 L3,9 L8,9 L7,15 L13,7 L8,7 Z");
    private static readonly Geometry GeoHudTool = FreezeGeo("M8,1.5 L9.3,5.2 L13,6.5 L9.3,7.8 L8,11.5 L6.7,7.8 L3,6.5 L6.7,5.2 Z");
    private static readonly Geometry GeoHudVol = FreezeGeo("M2,6 L5.5,6 L9.5,2.5 L9.5,13.5 L5.5,10 L2,10 Z M12,5.5 C13.5,7 13.5,9 12,10.5");

    private static SolidColorBrush FreezeBrush(WpfColor c)
    {
        var b = new SolidColorBrush(c);
        b.Freeze();
        return b;
    }

    private static Geometry FreezeGeo(string data)
    {
        var g = Geometry.Parse(data);
        g.Freeze();
        return g;
    }

    private readonly string _dataDir;
    private readonly string _shelfJsonPath;
    private readonly string _settingsJsonPath;
    private readonly string _notePath;
    private readonly IslandStateMachine _state = new();
    private readonly PomodoroEngine _pomodoro = new(25, "Học 25p");
    private readonly FileShelfStore _shelf = new();
    private readonly ClipboardHistoryStore _clipboardStore = new();
    private readonly SystemMonitorService _sysMonitor = new();
    private readonly AudioEndpointService _audio = new();
    private readonly MediaSessionService _media = new();
    private readonly BluetoothBatteryService _bluetooth = new();

    private readonly DispatcherTimer _hoverExpandTimer;
    private readonly DispatcherTimer _hoverLeaveTimer;
    private readonly DispatcherTimer _fastTimer;
    private readonly DispatcherTimer _secondTimer;
    private readonly DispatcherTimer _btTimer;
    private readonly DispatcherTimer _noteSaveTimer;
    private readonly DispatcherTimer _startupTrimTimer;
    private readonly Stopwatch _renderClock = new();
    private bool _isVsyncSubscribed;
    private TimeSpan _lastRenderingTime = TimeSpan.MinValue;
    private double _lastRenderSec;
    private double _lastFrameAdvanceSec;
    private double _lastAppliedBorderAngle = -999.0;
    private double _boost60UntilSec;
    private bool _lastScalePlaying;
    private bool _isEqRunning;
    private double _lastAmbientGlowOpacity = -1.0;
    private WpfColor _lastAmbientGlowColor;
    private string _lastOrbKey = string.Empty;
    private uint _lastClipSeq;
    private bool _suppressNextClipSeq;
    private bool _suppressNoteChange;
    private int _secondCounter;
    private WpfColor? _customToolHudColor;
    private bool _isKeepAwake;
    private bool _ecoMode;
    private bool _isIslandEnabled = true;

    private Storyboard? _eqStoryboard;
    private IntPtr _hwnd;
    private MediaSnapshot _lastMedia = MediaSnapshot.Empty;
    private IReadOnlyList<BluetoothDeviceSnapshot> _lastBtDevices = Array.Empty<BluetoothDeviceSnapshot>();
    private int _lastVolume = -1;
    private bool _lastMuted;
    private bool _lastCharging;
    private int _lastBtConnectedCount = -1;
    private bool _suppressVolumeChange;
    private bool _isDraggingOut;
    private bool _isPollingAudio;
    private bool _isPollingMedia;
    private bool _isPollingBt;
    private int _activePresetMinutes = 25;
    private WpfPoint _dragStartPoint;
    private bool _autoHideFullscreen = true;
    private bool _hoverToExpand;
    private double _horizontalOffsetPx;
    private AmbientTheme _initialTheme = AmbientTheme.CloudWaves;
    private BorderAnimationStyle _initialBorderStyle = BorderAnimationStyle.AuroraFlow;
    private WpfColor _currentAccent = MediaSnapshot.DefaultAccent;
    private bool _accentInitialized;
    private bool _isPillPointerDown;
    private bool _isDraggingPill;
    private double _pillDragStartScreenX;
    private double _pillDragStartLeft;
    private DateTime? _tempHideUntilUtc;

    public bool AutoHideFullscreen
    {
        get => _autoHideFullscreen;
        set
        {
            if (_autoHideFullscreen == value) return;
            _autoHideFullscreen = value;
            SaveSettings();
        }
    }

    public bool HoverToExpand
    {
        get => _hoverToExpand;
        set
        {
            if (_hoverToExpand == value) return;
            _hoverToExpand = value;
            SaveSettings();
        }
    }

    public bool EcoMode
    {
        get => _ecoMode;
        set
        {
            if (_ecoMode == value) return;
            _ecoMode = value;
            SaveSettings();
            SyncRenderLoop();
            EcoModeChanged?.Invoke(value);
        }
    }

    public bool IsKeepAwakeEnabled => _isKeepAwake;
    public bool IsIslandEnabled => _isIslandEnabled;

    public AmbientTheme CurrentTheme => AmbientOverlay.CurrentTheme;
    public BorderAnimationStyle CurrentBorderStyle => BorderOverlay.CurrentStyle;
    public event Action<AmbientTheme>? ThemeChanged;
    public event Action<BorderAnimationStyle>? BorderStyleChanged;
    public event Action<bool>? KeepAwakeChanged;
    public event Action<bool>? EcoModeChanged;
    public event Action<bool>? PowerStateChanged;
    public event Action? ContextMenuRequested;

    public MainWindow(string dataDir, bool forceWakeOnLaunch = false)
    {
        InitializeComponent();

        _dataDir = dataDir;
        _shelfJsonPath = WpfPath.Combine(dataDir, "shelf.json");
        _settingsJsonPath = WpfPath.Combine(dataDir, "settings.json");
        _notePath = WpfPath.Combine(dataDir, "note.txt");
        _shelf.LoadFromFile(_shelfJsonPath);

        var settings = IslandSettingsStore.Load(_settingsJsonPath);
        _autoHideFullscreen = settings.AutoHideFullscreen;
        _hoverToExpand = settings.HoverToExpand;
        _horizontalOffsetPx = settings.HorizontalOffsetPx;
        _ecoMode = settings.EcoMode;
        _initialTheme = settings.Theme;
        _initialBorderStyle = settings.BorderStyle;
        _isIslandEnabled = forceWakeOnLaunch || settings.IsIslandEnabled;
        InitV2FromSettings(settings);

        _hoverExpandTimer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(180) };
        _hoverExpandTimer.Tick += (_, _) =>
        {
            _hoverExpandTimer.Stop();
            if (!_state.IsFullscreenHidden && IslandPill.IsMouseOver && _state.Mode != IslandMode.Expanded)
            {
                _state.Expand();
                ApplyModeVisuals();
            }
        };

        _hoverLeaveTimer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(360) };
        _hoverLeaveTimer.Tick += (_, _) =>
        {
            _hoverLeaveTimer.Stop();
            if (!_isDraggingOut && !QuickNoteBox.IsKeyboardFocusWithin && !IslandPill.IsMouseOver && _state.Mode == IslandMode.Expanded)
            {
                _state.Collapse();
                ApplyModeVisuals();
            }
        };

        _fastTimer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(220) };
        _fastTimer.Tick += FastTimer_Tick;

        _secondTimer = new DispatcherTimer { Interval = TimeSpan.FromSeconds(1) };
        _secondTimer.Tick += SecondTimer_Tick;

        _btTimer = new DispatcherTimer { Interval = TimeSpan.FromSeconds(45) };
        _btTimer.Tick += async (_, _) => await RefreshBluetoothAsync(allowHud: true);

        _noteSaveTimer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(800) };
        _noteSaveTimer.Tick += (_, _) =>
        {
            _noteSaveTimer.Stop();
            QuickNoteStore.Save(_notePath, QuickNoteBox.Text);
        };

        _startupTrimTimer = new DispatcherTimer { Interval = TimeSpan.FromSeconds(4) };
        _startupTrimTimer.Tick += (_, _) =>
        {
            _startupTrimTimer.Stop();
            GC.Collect(2, GCCollectionMode.Optimized, blocking: false);
            Win32Interop.TrimWorkingSet();
        };

        SourceInitialized += OnSourceInitialized;
        Loaded += OnLoaded;
        SystemEvents.DisplaySettingsChanged += OnDisplaySettingsChanged;
    }

    private void OnSourceInitialized(object? sender, EventArgs e)
    {
        _hwnd = new WindowInteropHelper(this).Handle;
        Win32Interop.ApplyIslandWindowStyles(_hwnd);
        ApplyWindowPosition();
    }

    private async void OnLoaded(object sender, RoutedEventArgs e)
    {
        _eqStoryboard = TryFindResource("EqualizerStoryboard") as Storyboard;

        var bat = Win32Interop.GetBatteryInfo();
        _lastCharging = bat.IsCharging;

        var (initVol, initMute) = await Task.Run(() => _audio.ReadState());
        _lastVolume = initVol;
        _lastMuted = initMute;

        UpdateVolumeUi(_lastVolume, _lastMuted);
        RebuildShelfUi();
        RebuildClipboardUi();
        LoadQuickNote();
        UpdateKeepAwakeUi();
        UpdateQuickLaunchButtonsUi();
        UpdatePomodoroUi();
        UpdateClockAndBatteryUi();
        UpdateTabHighlight();
        ApplyExactInnerClip(IslandPill.Width, IslandPill.Height, IslandPill.CornerRadius.TopLeft);
        UpdateAmbientGlow();
        SetAmbientTheme(_initialTheme, persist: false);
        SetBorderStyle(_initialBorderStyle, persist: false);
        OnLoadedV2();

        _lastClipSeq = Win32Interop.GetClipboardSequenceNumber();
        _startupTrimTimer.Start();

        if (!_isIslandEnabled)
        {
            SetIslandPower(false, persist: false);
            return;
        }

        if (_isIslandEnabled != IslandSettingsStore.Load(_settingsJsonPath).IsIslandEnabled)
        {
            SaveSettings();
        }

        _fastTimer.Start();
        _secondTimer.Start();
        _btTimer.Start();
        SyncRenderLoop();

        await RefreshMediaAsync();
        await RefreshBluetoothAsync(allowHud: false);
    }

    private void OnDisplaySettingsChanged(object? sender, EventArgs e)
    {
        Dispatcher.Invoke(ApplyWindowPosition);
    }

    private void ApplyWindowPosition()
    {
        var screenW = SystemParameters.PrimaryScreenWidth;
        var maxOffset = Math.Max(0.0, (screenW - EffectiveExpandedW) / 2.0 - 8.0);
        _horizontalOffsetPx = Math.Clamp(_horizontalOffsetPx, -maxOffset, maxOffset);
        Left = Math.Round((screenW - Width) / 2.0 + _horizontalOffsetPx);
        Top = 0;
    }

    public void SnapToCenter()
    {
        _horizontalOffsetPx = 0.0;
        ApplyWindowPosition();
        SaveSettings();
    }

    public void SnapToRightClearance()
    {
        _horizontalOffsetPx = Math.Round(SystemParameters.PrimaryScreenWidth * 0.22);
        ApplyWindowPosition();
        SaveSettings();
    }

    public void TemporaryHide(int seconds = 10)
    {
        _hoverExpandTimer.Stop();
        _hoverLeaveTimer.Stop();
        _state.Collapse();
        _tempHideUntilUtc = DateTime.UtcNow.AddSeconds(Math.Max(1, seconds));
        Visibility = Visibility.Hidden;
        SyncRenderLoop();
    }

    public void ToggleFromTray()
    {
        if (!_isIslandEnabled)
        {
            SetIslandPower(true, persist: true, showWakeHud: false);
            _state.Expand();
            ApplyModeVisuals();
            return;
        }

        _tempHideUntilUtc = null;
        if (_state.IsFullscreenHidden)
        {
            _state.SetFullscreen(false);
        }
        if (Visibility != Visibility.Visible)
        {
            Visibility = Visibility.Visible;
            ApplyWindowPosition();
        }
        _state.ToggleExpand();
        ApplyModeVisuals();
        SyncRenderLoop();
    }

    public void OpenShelfFromTray()
    {
        if (!_isIslandEnabled)
        {
            SetIslandPower(true, persist: true, showWakeHud: false);
        }
        _tempHideUntilUtc = null;
        if (_state.IsFullscreenHidden)
        {
            _state.SetFullscreen(false);
        }
        if (Visibility != Visibility.Visible)
        {
            Visibility = Visibility.Visible;
            ApplyWindowPosition();
        }
        _state.Expand(ExpandedTab.Shelf);
        ApplyModeVisuals();
        SyncRenderLoop();
    }

    public void SetAmbientTheme(AmbientTheme theme, bool persist = true)
    {
        AmbientOverlay.SetTheme(theme);
        ThemeCycleText.Text = AmbientSceneEngine.GetShortLabel(theme);
        ThemeCycleBtn.ToolTip = $"Hiệu ứng nền: {AmbientSceneEngine.GetDisplayName(theme)} (bấm để đổi)";
        var strokeColor = theme switch
        {
            AmbientTheme.CloudWaves => WpfColor.FromRgb(125, 211, 252),
            AmbientTheme.Snow => WpfColor.FromRgb(224, 242, 254),
            AmbientTheme.Sakura => WpfColor.FromRgb(249, 168, 212),
            AmbientTheme.AutumnLeaves => WpfColor.FromRgb(251, 191, 36),
            AmbientTheme.Sunbeams => WpfColor.FromRgb(253, 230, 138),
            _ => WpfColor.FromRgb(148, 163, 184)
        };
        ThemeCycleIcon.Stroke = new SolidColorBrush(strokeColor);
        ApplyBorderPalette();
        UpdateCompactSummary();
        SyncRenderLoop();
        if (persist)
        {
            SaveSettings();
        }
        ThemeChanged?.Invoke(theme);
    }

    public void SetBorderStyle(BorderAnimationStyle style, bool persist = true)
    {
        BorderOverlay.SetStyle(style);
        BorderCycleBtn.ToolTip = $"Viền động: {BorderAnimationEngine.GetDisplayName(style)} (bấm để đổi)";
        var strokeColor = style switch
        {
            BorderAnimationStyle.AuroraFlow => WpfColor.FromRgb(125, 211, 252),
            BorderAnimationStyle.CometSweep => WpfColor.FromRgb(253, 230, 138),
            BorderAnimationStyle.PulseBreath => WpfColor.FromRgb(196, 181, 253),
            _ => WpfColor.FromRgb(148, 163, 184)
        };
        BorderCycleIcon.Stroke = new SolidColorBrush(strokeColor);
        if (style == BorderAnimationStyle.Static)
        {
            PillBorderRotate.Angle = 0;
            InnerRimRotate.Angle = 180;
            PillBorderBrush.Opacity = 1.0;
            InnerRimGlow.Opacity = 0.0;
        }
        else
        {
            InnerRimGlow.Opacity = 0.22;
        }
        ApplyBorderPalette();
        SyncRenderLoop();
        if (persist)
        {
            SaveSettings();
        }
        BorderStyleChanged?.Invoke(style);
    }

    private void SyncRenderLoop()
    {
        var anyAnim = CurrentTheme != AmbientTheme.None
                      || CurrentBorderStyle != BorderAnimationStyle.Static
                      || (_lastMedia.HasMedia && _lastMedia.IsPlaying)
                      || RippleOverlay.HasActiveEffects;
        var shouldRun = _isIslandEnabled
                        && anyAnim
                        && Visibility == Visibility.Visible
                        && !_state.IsFullscreenHidden
                        && _tempHideUntilUtc is null;

        if (!shouldRun)
        {
            StopRenderLoop();
            return;
        }

        if (!_renderClock.IsRunning)
        {
            _renderClock.Restart();
            _lastRenderSec = 0.0;
            _lastFrameAdvanceSec = 0.0;
        }

        // Smooth VSync-driven loop for both Compact & Expanded/HUD (0.0135s floor avoids 60Hz VSync frame-skip aliasing!)
        if (!_isVsyncSubscribed)
        {
            _lastRenderingTime = TimeSpan.MinValue;
            _lastFrameAdvanceSec = _renderClock.Elapsed.TotalSeconds;
            CompositionTarget.Rendering += OnCompositionRender;
            _isVsyncSubscribed = true;
        }
    }

    private void StopRenderLoop()
    {
        if (_isVsyncSubscribed)
        {
            CompositionTarget.Rendering -= OnCompositionRender;
            _isVsyncSubscribed = false;
        }
        _renderClock.Stop();
    }

    private void OnCompositionRender(object? sender, EventArgs e)
    {
        if (e is RenderingEventArgs rArgs)
        {
            if (rArgs.RenderingTime == _lastRenderingTime) return;
            _lastRenderingTime = rArgs.RenderingTime;
        }

        if (!_isIslandEnabled || Visibility != Visibility.Visible || _state.IsFullscreenHidden || _tempHideUntilUtc is not null)
        {
            return;
        }

        var nowSec = _renderClock.Elapsed.TotalSeconds;
        // Full 60+ FPS (13.5ms floor) whenever Expanded, HUD, hovered, rippling, or morphing;
        // clean VSync-locked 30 FPS (30ms floor = every 2nd 60Hz VSync, zero timer jitter) when resting untouched in Compact!
        var highFpsActive = _state.Mode != IslandMode.Compact
                            || IslandPill.IsMouseOver
                            || RippleOverlay.HasActiveEffects
                            || nowSec < _boost60UntilSec;
        var minStep = _ecoMode
            ? 0.045
            : (highFpsActive ? 0.0135 : 0.0295);

        var elapsed = nowSec - _lastFrameAdvanceSec;
        if (elapsed < minStep)
        {
            return;
        }

        var dt = Math.Clamp(elapsed, 0.008, 0.08);
        _lastFrameAdvanceSec = nowSec;
        _lastRenderSec = nowSec;
        AdvanceVisualFrame(dt, nowSec);
    }

    private void AdvanceVisualFrame(double dt, double nowSec)
    {
        if (RippleOverlay.HasActiveEffects)
        {
            RippleOverlay.AdvanceFrame(dt);
            if (!RippleOverlay.HasActiveEffects)
            {
                SyncRenderLoop();
            }
        }

        if (_state.Mode == IslandMode.Expanded && _state.ActiveTab == ExpandedTab.Music)
        {
            MusicVisualizer.AdvanceFrame(dt);
        }

        if (CurrentTheme != AmbientTheme.None)
        {
            AmbientOverlay.AdvanceFrame(dt);
        }

        if (CurrentBorderStyle != BorderAnimationStyle.Static)
        {
            var speed = _state.Mode == IslandMode.Hud
                ? 1.7
                : (_lastMedia.HasMedia && _lastMedia.IsPlaying ? 1.35 : 1.0);
            BorderOverlay.AdvanceFrame(dt, speed);
            var angle = BorderOverlay.GradientAngleDeg;
            if (Math.Abs(angle - _lastAppliedBorderAngle) >= 3.5)
            {
                _lastAppliedBorderAngle = angle;
                PillBorderRotate.Angle = angle;
                InnerRimRotate.Angle = (angle + 180.0) % 360.0;
            }
            if (CurrentBorderStyle == BorderAnimationStyle.PulseBreath)
            {
                PillBorderBrush.Opacity = 0.55 + 0.45 * BorderOverlay.BreathFactor;
                InnerRimGlow.Opacity = 0.14 + 0.24 * BorderOverlay.BreathFactor;
            }
            else
            {
                PillBorderBrush.Opacity = 1.0;
                InnerRimGlow.Opacity = _lastMedia.HasMedia && _lastMedia.IsPlaying ? 0.30 : 0.20;
            }
        }

        if (_lastMedia.HasMedia && _lastMedia.IsPlaying)
        {
            if (CompactThumbCircle.Visibility == Visibility.Visible)
            {
                CompactThumbRotate.Angle = (CompactThumbRotate.Angle + dt * 42.0) % 360.0;
            }
            if (_state.Mode == IslandMode.Expanded && _state.ActiveTab == ExpandedTab.Music)
            {
                AlbumCoverAura.Opacity = 0.34 + 0.16 * Math.Sin(nowSec * 2.4);
            }
            else if (AlbumCoverAura.Opacity > 0.001)
            {
                AlbumCoverAura.Opacity = 0.0;
            }
        }
        else if (AlbumCoverAura.Opacity > 0.001)
        {
            AlbumCoverAura.Opacity = 0.0;
        }
    }

    private void SaveSettings()
    {
        try
        {
            IslandSettingsStore.Save(
                _settingsJsonPath,
                new IslandSettings(
                    CurrentTheme,
                    _autoHideFullscreen,
                    CurrentBorderStyle,
                    _horizontalOffsetPx,
                    _hoverToExpand,
                    _ecoMode,
                    _currentSkin,
                    _touchComfortMode,
                    _tactile.IsEnabled,
                    _isIslandEnabled));
        }
        catch { }
    }

    private void FastTimer_Tick(object? sender, EventArgs e)
    {
        if (!_isIslandEnabled) return;

        if (_state.Tick(0.22))
        {
            ApplyModeVisuals();
        }

        // Auto-expand to File Shelf when dragging a file toward top bezel near the pill
        if (_tempHideUntilUtc is null && !_state.IsFullscreenHidden && _state.Mode == IslandMode.Compact && !_isDraggingPill && Win32Interop.IsLeftMouseDown())
        {
            var pt = Win32Interop.GetCursorPoint();
            var dpiScale = VisualTreeHelper.GetDpi(this).DpiScaleX;
            var screenWpx = SystemParameters.PrimaryScreenWidth * dpiScale;
            var pillCenterX = screenWpx / 2.0 + _horizontalOffsetPx * dpiScale;
            if (pt.Y <= Math.Max(14, 14 * dpiScale) && Math.Abs(pt.X - pillCenterX) <= 165 * dpiScale)
            {
                _hoverExpandTimer.Stop();
                _state.Expand(ExpandedTab.Shelf);
                ApplyModeVisuals();
            }
        }

        // Poll external volume / mute changes off the UI thread so audiodg COM RPC never causes frame drops!
        if (!_suppressVolumeChange && !_isPollingAudio)
        {
            _ = PollAudioBackgroundAsync();
        }
    }

    private async Task PollAudioBackgroundAsync()
    {
        _isPollingAudio = true;
        try
        {
            var (curVol, curMuted) = await Task.Run(() => _audio.ReadState());
            if (!_isIslandEnabled || _suppressVolumeChange) return;

            if (curVol != _lastVolume || curMuted != _lastMuted)
            {
                _lastVolume = curVol;
                _lastMuted = curMuted;
                UpdateVolumeUi(curVol, curMuted);
                var label = curMuted ? "Đã tắt tiếng" : "Âm lượng";
                var valueText = curMuted ? "0%" : $"{curVol}%";
                if (_state.TriggerHud(HudKind.Volume, label, valueText, curMuted ? 0 : curVol / 100.0, 2.0))
                {
                    UpdateHudVisuals();
                    ApplyModeVisuals();
                }
                else if (_state.Mode == IslandMode.Hud)
                {
                    UpdateHudVisuals();
                }
            }
        }
        finally
        {
            _isPollingAudio = false;
        }
    }

    private async void SecondTimer_Tick(object? sender, EventArgs e)
    {
        if (!_isIslandEnabled) return;

        if (_tempHideUntilUtc is DateTime hideUntil)
        {
            if (DateTime.UtcNow < hideUntil)
            {
                return;
            }
            _tempHideUntilUtc = null;
            if (!_state.IsFullscreenHidden)
            {
                Visibility = Visibility.Visible;
                ApplyWindowPosition();
                ApplyModeVisuals();
                SyncRenderLoop();
            }
        }

        if (AutoHideFullscreen)
        {
            var isFs = Win32Interop.IsPrimaryMonitorFullscreen(_hwnd);
            if (_state.SetFullscreen(isFs))
            {
                if (isFs)
                {
                    _hoverExpandTimer.Stop();
                    _hoverLeaveTimer.Stop();
                    Visibility = Visibility.Hidden;
                    SyncRenderLoop();
                }
                else
                {
                    Visibility = Visibility.Visible;
                    ApplyWindowPosition();
                    ApplyModeVisuals();
                    SyncRenderLoop();
                }
            }
        }
        else if (_state.IsFullscreenHidden)
        {
            _state.SetFullscreen(false);
            Visibility = Visibility.Visible;
            ApplyWindowPosition();
            ApplyModeVisuals();
            SyncRenderLoop();
        }

        if (_pomodoro.TickOneSecond())
        {
            if (_state.TriggerHud(HudKind.Power, "Hoàn thành phiên", _pomodoro.PresetLabel, 1.0, 3.0))
            {
                UpdateHudVisuals();
                ApplyModeVisuals();
            }
            System.Media.SystemSounds.Asterisk.Play();
        }
        UpdatePomodoroUi();

        var bat = Win32Interop.GetBatteryInfo();
        if (bat.HasBattery && bat.IsCharging != _lastCharging)
        {
            _lastCharging = bat.IsCharging;
            var msg = bat.IsCharging ? "Đang sạc pin" : "Rút bộ sạc";
            if (_state.TriggerHud(HudKind.Power, msg, $"{bat.Percent}%", bat.Percent / 100.0, 2.2))
            {
                UpdateHudVisuals();
                ApplyModeVisuals();
            }
        }

        UpdateClockAndBatteryUi();
        PollClipboardSequence();

        _secondCounter++;
        if (_state.Mode == IslandMode.Expanded && _state.ActiveTab == ExpandedTab.Focus && _secondCounter % 2 == 0)
        {
            UpdateSystemStatsUi();
        }

        // Poll media every 1s when active/playing, every 2s when idle
        if (_lastMedia.IsPlaying || (_state.Mode == IslandMode.Expanded && _state.ActiveTab == ExpandedTab.Music) || _secondCounter % 2 == 0)
        {
            await RefreshMediaAsync();
        }
    }

    private void PollClipboardSequence()
    {
        var seq = Win32Interop.GetClipboardSequenceNumber();
        if (seq == _lastClipSeq || seq == 0)
        {
            return;
        }
        _lastClipSeq = seq;

        if (_suppressNextClipSeq)
        {
            _suppressNextClipSeq = false;
            return;
        }

        if (_clipboardStore.IsPaused) return;
        try
        {
            if (WpfClipboard.ContainsText())
            {
                var txt = WpfClipboard.GetText();
                if (_clipboardStore.TryPush(txt))
                {
                    RebuildClipboardUi();
                }
            }
        }
        catch
        {
            // Ignore clipboard lock conflicts with other apps.
        }
    }

    private void UpdateSystemStatsUi()
    {
        var stats = _sysMonitor.Sample();
        var trackCol = _isLightSkin
            ? WpfColor.FromArgb(0x24, 0x0F, 0x17, 0x2A)
            : WpfColor.FromArgb(0x28, 0xFF, 0xFF, 0xFF);
        var cpuCol = stats.CpuPercent >= 80
            ? WpfColor.FromRgb(0xFB, 0x71, 0x85)
            : stats.CpuPercent >= 50
                ? WpfColor.FromRgb(0xF5, 0x9E, 0x0B)
                : WpfColor.FromRgb(0x38, 0xBD, 0xF8);
        var ramCol = stats.MemoryPercent >= 85
            ? WpfColor.FromRgb(0xFB, 0x71, 0x85)
            : WpfColor.FromRgb(0x81, 0x8C, 0xF8);

        CpuMiniGauge.UpdateState(stats.CpuPercent / 100.0, cpuCol, trackCol, 2.6);
        RamMiniGauge.UpdateState(stats.MemoryPercent / 100.0, ramCol, trackCol, 2.6);

        var cpuTxt = $"{stats.CpuPercent}%";
        if (CpuGaugeText.Text != cpuTxt) CpuGaugeText.Text = cpuTxt;
        var ramTxt = $"{stats.MemoryPercent}%";
        if (RamGaugeText.Text != ramTxt) RamGaugeText.Text = ramTxt;
        var appTxt = $"{stats.AppPrivateMb:0} MB";
        if (AppRamText.Text != appTxt) AppRamText.Text = appTxt;
    }

    private async Task RefreshMediaAsync()
    {
        if (_isPollingMedia || !_isIslandEnabled) return;
        _isPollingMedia = true;
        try
        {
            var prevPlaying = _lastMedia.HasMedia && _lastMedia.IsPlaying;
            var snap = await Task.Run(() => _media.ReadSnapshotAsync());
            if (!_isIslandEnabled) return;

            _lastMedia = snap;
            var nowPlaying = _lastMedia.HasMedia && _lastMedia.IsPlaying;
            ApplyAccentColor(_lastMedia.HasMedia ? _lastMedia.AccentColor : MediaSnapshot.DefaultAccent);
            UpdateMediaUi();
            UpdateCompactSummary();
            UpdateAmbientGlow();
            if (prevPlaying != nowPlaying)
            {
                ApplyBorderPalette();
                SyncRenderLoop();
            }
        }
        finally
        {
            _isPollingMedia = false;
        }
    }

    private void ApplyAccentColor(WpfColor accent)
    {
        if (_accentInitialized && _currentAccent == accent)
        {
            return;
        }

        _accentInitialized = true;
        _currentAccent = accent;
        Resources["AccentBrush"] = new SolidColorBrush(accent);
        GlowColorStop.Color = accent;
        AlbumAuraStop.Color = accent;
        ApplyBorderPalette();
    }

    private void ApplyBorderPalette()
    {
        if (CurrentBorderStyle == BorderAnimationStyle.Static)
        {
            BorderStop0.Color = WpfColor.FromArgb(0x48, 0xFF, 0xFF, 0xFF);
            BorderStop1.Color = WpfColor.FromArgb(0x1B, 0xFF, 0xFF, 0xFF);
            BorderStop2.Color = WpfColor.FromArgb(0x28, 0xFF, 0xFF, 0xFF);
            BorderStop3.Color = WpfColor.FromArgb(0x14, 0xFF, 0xFF, 0xFF);
            BorderStop4.Color = WpfColor.FromArgb(0x0D, 0xFF, 0xFF, 0xFF);
            InnerRimStop0.Color = WpfColor.FromArgb(0x00, 0x00, 0x00, 0x00);
            InnerRimStop1.Color = WpfColor.FromArgb(0x00, 0x00, 0x00, 0x00);
            InnerRimStop2.Color = WpfColor.FromArgb(0x00, 0x00, 0x00, 0x00);
            BorderOverlay.SetPalette(WpfColor.FromRgb(148, 163, 184), WpfColor.FromRgb(100, 116, 139), WpfColor.FromRgb(226, 232, 240));
            return;
        }

        WpfColor primary, secondary, highlight;
        if (_state.Mode == IslandMode.Hud)
        {
            (primary, secondary, highlight) = _state.ActiveHudKind switch
            {
                HudKind.Bluetooth => (WpfColor.FromRgb(52, 211, 153), WpfColor.FromRgb(16, 185, 129), WpfColor.FromRgb(209, 250, 229)),
                HudKind.Power => (WpfColor.FromRgb(251, 191, 36), WpfColor.FromRgb(245, 158, 11), WpfColor.FromRgb(254, 243, 199)),
                HudKind.Tool when _customToolHudColor is WpfColor tc => (tc, tc, WpfColor.FromRgb(248, 250, 252)),
                HudKind.Tool => (WpfColor.FromRgb(56, 189, 248), WpfColor.FromRgb(129, 140, 248), WpfColor.FromRgb(224, 242, 254)),
                _ => (_currentAccent, WpfColor.FromRgb(56, 189, 248), WpfColor.FromRgb(224, 242, 254))
            };
        }
        else if (_pomodoro.IsRunning)
        {
            primary = WpfColor.FromRgb(245, 158, 11);
            secondary = WpfColor.FromRgb(251, 146, 60);
            highlight = WpfColor.FromRgb(254, 243, 199);
        }
        else
        {
            (primary, secondary, highlight) = CurrentTheme switch
            {
                AmbientTheme.Snow => (WpfColor.FromRgb(186, 230, 253), WpfColor.FromRgb(125, 211, 252), WpfColor.FromRgb(240, 249, 255)),
                AmbientTheme.Sakura => (WpfColor.FromRgb(244, 114, 182), WpfColor.FromRgb(249, 168, 212), WpfColor.FromRgb(253, 242, 248)),
                AmbientTheme.AutumnLeaves => (WpfColor.FromRgb(245, 158, 11), WpfColor.FromRgb(234, 88, 12), WpfColor.FromRgb(254, 243, 199)),
                AmbientTheme.Sunbeams => (WpfColor.FromRgb(253, 224, 71), WpfColor.FromRgb(245, 158, 11), WpfColor.FromRgb(254, 249, 195)),
                AmbientTheme.CloudWaves => _lastMedia.HasMedia && _lastMedia.IsPlaying
                    ? (_currentAccent, WpfColor.FromRgb(129, 140, 248), WpfColor.FromRgb(224, 242, 254))
                    : (WpfColor.FromRgb(56, 189, 248), WpfColor.FromRgb(129, 140, 248), WpfColor.FromRgb(224, 242, 254)),
                _ => _lastMedia.HasMedia && _lastMedia.IsPlaying
                    ? (_currentAccent, WpfColor.FromRgb(129, 140, 248), WpfColor.FromRgb(224, 242, 254))
                    : (WpfColor.FromRgb(148, 163, 184), WpfColor.FromRgb(56, 189, 248), WpfColor.FromRgb(241, 245, 249))
            };
        }

        BorderStop0.Color = WpfColor.FromArgb(0xB8, primary.R, primary.G, primary.B);
        BorderStop1.Color = WpfColor.FromArgb(0x34, secondary.R, secondary.G, secondary.B);
        BorderStop2.Color = WpfColor.FromArgb(0xCC, highlight.R, highlight.G, highlight.B);
        BorderStop3.Color = WpfColor.FromArgb(0x2E, primary.R, primary.G, primary.B);
        BorderStop4.Color = WpfColor.FromArgb(0x9C, secondary.R, secondary.G, secondary.B);

        InnerRimStop0.Color = WpfColor.FromArgb(0x66, primary.R, primary.G, primary.B);
        InnerRimStop1.Color = WpfColor.FromArgb(0x00, 0x00, 0x00, 0x00);
        InnerRimStop2.Color = WpfColor.FromArgb(0x55, secondary.R, secondary.G, secondary.B);

        BorderOverlay.SetPalette(primary, secondary, highlight);
    }

    private void UpdateAmbientGlow()
    {
        double targetOpacity;
        var glowColor = _currentAccent;

        if (_state.Mode == IslandMode.Expanded && _state.ActiveTab == ExpandedTab.Music && _lastMedia.HasMedia)
        {
            targetOpacity = _lastMedia.IsPlaying ? 0.25 : 0.14;
        }
        else if (_state.Mode == IslandMode.Expanded && _state.ActiveTab == ExpandedTab.Focus && _pomodoro.IsRunning)
        {
            glowColor = WpfColor.FromRgb(245, 158, 11);
            targetOpacity = 0.16;
        }
        else if (_state.Mode == IslandMode.Compact && _lastMedia.HasMedia && _lastMedia.IsPlaying)
        {
            targetOpacity = 0.18;
        }
        else
        {
            targetOpacity = 0.0;
        }

        if (_lastAmbientGlowColor != glowColor)
        {
            _lastAmbientGlowColor = glowColor;
            GlowColorStop.Color = glowColor;
        }

        if (Math.Abs(targetOpacity - _lastAmbientGlowOpacity) < 0.004)
        {
            return;
        }

        _lastAmbientGlowOpacity = targetOpacity;
        AmbientGlowRect.BeginAnimation(
            OpacityProperty,
            new DoubleAnimation(targetOpacity, TimeSpan.FromMilliseconds(220)));
    }

    private async Task RefreshBluetoothAsync(bool allowHud)
    {
        if (_isPollingBt || !_isIslandEnabled) return;
        _isPollingBt = true;
        try
        {
            var devices = await Task.Run(() => _bluetooth.ReadDevicesAsync());
            if (!_isIslandEnabled) return;
            var connectedCount = devices.Count(d => d.IsConnected);
            var primary = devices.FirstOrDefault(d => d.IsConnected && d.BatteryPercent.HasValue)
                          ?? devices.FirstOrDefault(d => d.IsConnected);

            if (allowHud && _lastBtConnectedCount >= 0 && connectedCount > _lastBtConnectedCount && primary is not null)
            {
                var pct = primary.BatteryPercent ?? 100;
                var valText = primary.BatteryPercent.HasValue ? $"{pct}%" : "Đã kết nối";
                if (_state.TriggerHud(HudKind.Bluetooth, primary.Name, valText, pct / 100.0, 2.5))
                {
                    UpdateHudVisuals();
                    ApplyModeVisuals();
                }
            }

            _lastBtConnectedCount = connectedCount;
            _lastBtDevices = devices;
            UpdateBluetoothListUi();
            UpdateClockAndBatteryUi();
            UpdateCompactSummary();
        }
        finally
        {
            _isPollingBt = false;
        }
    }

    private void ApplyModeVisuals()
    {
        double targetW, targetH, targetR, winW, winH;
        FrameworkElement activePanel;
        var prevH = IslandPill.Height;

        if (_state.Mode == IslandMode.Expanded)
        {
            targetW = EffectiveExpandedW;
            targetH = EffectiveExpandedH;
            targetR = EffectiveExpandedR;
            winW = EffectiveExpandedWinW;
            winH = EffectiveExpandedWinH;
            CompactView.Visibility = Visibility.Collapsed;
            HudView.Visibility = Visibility.Collapsed;
            ExpandedView.Visibility = Visibility.Visible;
            activePanel = ExpandedView;
            UpdateQuickLaunchButtonsUi();
            UpdateTabHighlight();
        }
        else if (_state.Mode == IslandMode.Hud)
        {
            targetW = HudW;
            targetH = HudH;
            targetR = HudR;
            winW = HudWinW;
            winH = HudWinH;
            CompactView.Visibility = Visibility.Collapsed;
            ExpandedView.Visibility = Visibility.Collapsed;
            HudView.Visibility = Visibility.Visible;
            activePanel = HudView;
        }
        else
        {
            targetW = EffectiveCompactW;
            targetH = EffectiveCompactH;
            targetR = EffectiveCompactR;
            winW = EffectiveCompactWinW;
            winH = EffectiveCompactWinH;
            ExpandedView.Visibility = Visibility.Collapsed;
            HudView.Visibility = Visibility.Collapsed;
            CompactView.Visibility = Visibility.Visible;
            activePanel = CompactView;
            UpdateCompactSummary();
        }

        // Snap geometry & window dimensions ONCE (zero per-frame Measure/Arrange layout thrashing!)
        if (Math.Abs(Width - winW) > 0.5 || Math.Abs(Height - winH) > 0.5)
        {
            Width = winW;
            Height = winH;
            ApplyWindowPosition();
        }

        IslandPill.Width = targetW;
        IslandPill.Height = targetH;
        IslandPill.CornerRadius = new CornerRadius(targetR);
        ApplyExactInnerClip(targetW, targetH, targetR);

        // Lightweight transform-only spring morph (runs at locked 60 FPS with 0 layout passes)
        var isExpanding = targetH > prevH + 1.0;
        var isCollapsing = targetH < prevH - 1.0;
        if (isExpanding || isCollapsing)
        {
            _boost60UntilSec = _renderClock.Elapsed.TotalSeconds + 0.85;
            var fromScale = isExpanding ? 0.86 : 1.08;
            var dur = TimeSpan.FromMilliseconds(isExpanding ? 185 : 140);
            var ease = new CubicEase { EasingMode = EasingMode.EaseOut };

            PillMorphScale.BeginAnimation(
                ScaleTransform.ScaleXProperty,
                new DoubleAnimation(fromScale, 1.0, dur) { EasingFunction = ease });
            PillMorphScale.BeginAnimation(
                ScaleTransform.ScaleYProperty,
                new DoubleAnimation(fromScale, 1.0, dur) { EasingFunction = ease });

            activePanel.BeginAnimation(
                OpacityProperty,
                new DoubleAnimation(0.22, 1.0, TimeSpan.FromMilliseconds(145)) { EasingFunction = ease });
        }

        UpdateAmbientGlow();
        ApplyBorderPalette();
        SyncRenderLoop();
    }

    private void IslandPill_SizeChanged(object sender, SizeChangedEventArgs e)
    {
        ApplyExactInnerClip(e.NewSize.Width, e.NewSize.Height, IslandPill.CornerRadius.TopLeft);
    }

    private void PillInner_SizeChanged(object sender, SizeChangedEventArgs e)
    {
        // Handled cleanly once per mode snap via ApplyExactInnerClip.
    }

    private void ApplyExactInnerClip(double outerW, double outerH, double outerR)
    {
        var border = IslandPill.BorderThickness.Top;
        var innerW = Math.Max(0.0, outerW - border * 2.0);
        var innerH = Math.Max(0.0, outerH - border * 2.0);
        if (innerW <= 0 || innerH <= 0) return;

        var r = Math.Max(0.0, outerR - border);
        var clipGeo = new RectangleGeometry(new Rect(0, 0, innerW, innerH), r, r);
        clipGeo.Freeze();
        PillInner.Clip = clipGeo;
        BorderOverlay.CornerRadius = outerR;
        InnerRimGlow.CornerRadius = new CornerRadius(r);
        ShadowOuter.CornerRadius = new CornerRadius(outerR + 5);
        ShadowMid.CornerRadius = new CornerRadius(outerR + 3);
        ShadowNear.CornerRadius = new CornerRadius(outerR + 1);
    }

    private SolidColorBrush GetBatteryTextBrush(int percent, bool isCharging, bool hasBattery)
    {
        if (_isLightSkin)
        {
            if (!hasBattery) return BrushLightTextSky;
            if (isCharging) return BrushLightTextMint;
            if (percent <= 20) return BrushLightTextRose;
            return BrushLightTextPrimary;
        }

        if (!hasBattery) return BrushTextSky;
        if (isCharging) return BrushTextMint;
        if (percent <= 20) return BrushTextRose;
        return BrushTextWhite;
    }

    private void ApplyCompactOrbStyle(string key, WpfColor tint, string glyphData)
    {
        if (_lastOrbKey == key) return;
        _lastOrbKey = key;

        CompactOrbBg.Fill = FreezeBrush(WpfColor.FromArgb(0x26, tint.R, tint.G, tint.B));
        CompactOrbBg.Stroke = FreezeBrush(WpfColor.FromArgb(0x78, tint.R, tint.G, tint.B));
        CompactOrbGlyph.Stroke = FreezeBrush(WpfColor.FromRgb(
            (byte)Math.Min(255, tint.R + 40),
            (byte)Math.Min(255, tint.G + 40),
            (byte)Math.Min(255, tint.B + 40)));
        CompactOrbGlyph.Data = Geometry.Parse(glyphData);
    }

    private void UpdateCompactSummary()
    {
        var playing = _lastMedia.HasMedia && _lastMedia.IsPlaying;
        if (playing)
        {
            if (CompactTitleText.Text != _lastMedia.Title) CompactTitleText.Text = _lastMedia.Title;
            CompactRightEq.Visibility = Visibility.Visible;
            CompactRightBadge.Visibility = Visibility.Collapsed;
            if (_lastMedia.Thumbnail is not null)
            {
                CompactThumbBrush.ImageSource = _lastMedia.Thumbnail;
                CompactThumbCircle.Visibility = Visibility.Visible;
                CompactVinylPin.Visibility = Visibility.Visible;
                CompactOrb.Visibility = Visibility.Collapsed;
            }
            else
            {
                CompactThumbCircle.Visibility = Visibility.Collapsed;
                CompactVinylPin.Visibility = Visibility.Collapsed;
                CompactThumbRotate.Angle = 0;
                CompactOrb.Visibility = Visibility.Visible;
                ApplyCompactOrbStyle(
                    $"music_{_lastMedia.AccentColor}",
                    _lastMedia.AccentColor,
                    "M6,10.5 L6,3 L12,1.8 L12,9 M4,10.5 A2,2 0 1,1 4,10.49 M10,9 A2,2 0 1,1 10,8.99");
            }
            if (!_isEqRunning)
            {
                _eqStoryboard?.Begin(this, true);
                _isEqRunning = true;
            }
            return;
        }

        if (_isEqRunning)
        {
            _eqStoryboard?.Stop(this);
            _isEqRunning = false;
        }
        CompactRightEq.Visibility = Visibility.Collapsed;
        CompactRightBadge.Visibility = Visibility.Visible;
        CompactThumbCircle.Visibility = Visibility.Collapsed;
        CompactVinylPin.Visibility = Visibility.Collapsed;
        CompactOrb.Visibility = Visibility.Visible;

        if (_pomodoro.IsRunning)
        {
            ApplyCompactOrbStyle(
                "pomo",
                WpfColor.FromRgb(245, 158, 11),
                "M7,1.5 A5.5,5.5 0 1,1 6.99,1.5 M7,4 L7,7.2 L9.4,8.8");
            var pomoTitle = $"{_pomodoro.FormattedTime} · Tập trung";
            if (CompactTitleText.Text != pomoTitle) CompactTitleText.Text = pomoTitle;
            CompactBadgeIcon.Visibility = Visibility.Visible;
            CompactBatteryGauge.Visibility = Visibility.Collapsed;
            CompactBadgeIcon.Data = GeoPomoBadge;
            CompactBadgeIcon.Fill = BrushTextAmber;
            CompactBadgeText.Foreground = BrushTextAmber;
            var labelTxt = _pomodoro.PresetLabel.Contains(' ')
                ? _pomodoro.PresetLabel.Split(' ')[1]
                : _pomodoro.PresetLabel;
            if (CompactBadgeText.Text != labelTxt) CompactBadgeText.Text = labelTxt;
            return;
        }

        // Sleek theme-matched status glyph replaces the flat green-blue circle
        var (orbTint, orbGlyph) = CurrentTheme switch
        {
            AmbientTheme.Snow => (WpfColor.FromRgb(125, 211, 252), "M7,1 L7,13 M1.8,4 L12.2,10 M12.2,4 L1.8,10"),
            AmbientTheme.Sakura => (WpfColor.FromRgb(244, 114, 182), "M7,1.8 C5.1,3.5 5.1,5.8 7,6.8 C8.9,5.8 8.9,3.5 7,1.8 Z M12,5.6 C9.8,5.1 7.9,6.2 7.6,7.9 C9.4,8.7 11.4,7.7 12,5.6 Z M2,5.6 C4.2,5.1 6.1,6.2 6.4,7.9 C4.6,8.7 2.6,7.7 2,5.6 Z M9.6,11.6 C9.4,9.4 8,7.9 6.9,8.2 C6.1,9.7 7.1,11.6 9.6,11.6 Z M4.4,11.6 C4.6,9.4 6,7.9 7.1,8.2 C7.9,9.7 6.9,11.6 4.4,11.6 Z"),
            AmbientTheme.AutumnLeaves => (WpfColor.FromRgb(245, 158, 11), "M7,1.2 L8.3,4.8 L11.8,4.2 L9.8,7.2 L11.5,9.5 L8,9.2 L7,12.5 L6,9.2 L2.5,9.5 L4.2,7.2 L2.2,4.2 L5.7,4.8 Z"),
            AmbientTheme.Sunbeams => (WpfColor.FromRgb(251, 191, 36), "M7,4.2 A2.8,2.8 0 1,1 6.99,4.2 M7,1.2 L7,2.4 M7,11.6 L7,12.8 M1.2,7 L2.4,7 M11.6,7 L12.8,7 M2.9,2.9 L3.8,3.8 M10.2,10.2 L11.1,11.1 M11.1,2.9 L10.2,3.8 M3.8,10.2 L2.9,11.1"),
            AmbientTheme.None => (WpfColor.FromRgb(148, 163, 184), "M7,1.5 L8.3,5.2 L12,6.5 L8.3,7.8 L7,11.5 L5.7,7.8 L2,6.5 L5.7,5.2 Z"),
            _ => (WpfColor.FromRgb(56, 189, 248), "M3.5,11.5 L11,11.5 C12.4,11.5 13.5,10.5 13.5,9.2 C13.5,8.0 12.6,7.0 11.4,6.9 C11.0,4.7 9.1,3.2 6.9,3.2 C4.5,3.2 2.6,5.1 2.6,7.5 C1.7,7.9 1.2,8.7 1.2,9.6 C1.2,10.7 2.2,11.5 3.5,11.5 Z")
        };
        ApplyCompactOrbStyle($"theme_{CurrentTheme}", orbTint, orbGlyph);
        var clockNow = DateTime.Now.ToString("HH:mm");
        if (CompactTitleText.Text != clockNow) CompactTitleText.Text = clockNow;

        var btWithBat = _lastBtDevices.FirstOrDefault(d => d.IsConnected && d.BatteryPercent.HasValue);
        if (btWithBat?.BatteryPercent is int btPct)
        {
            CompactBadgeIcon.Visibility = Visibility.Visible;
            CompactBadgeIcon.Data = GeoHeadphone;
            CompactBadgeIcon.Fill = BrushBtBadge;
            CompactBatteryGauge.Visibility = Visibility.Visible;
            CompactBatteryGauge.UpdateState(btPct, false, true);
            CompactBadgeText.Foreground = GetBatteryTextBrush(btPct, false, true);
            var btStr = $"{btPct}%";
            if (CompactBadgeText.Text != btStr) CompactBadgeText.Text = btStr;
        }
        else
        {
            var bat = Win32Interop.GetBatteryInfo();
            CompactBadgeIcon.Visibility = Visibility.Collapsed;
            CompactBatteryGauge.Visibility = Visibility.Visible;
            CompactBatteryGauge.UpdateState(bat.Percent, bat.IsCharging, bat.HasBattery);
            CompactBadgeText.Foreground = GetBatteryTextBrush(bat.Percent, bat.IsCharging, bat.HasBattery);
            var batStr = bat.HasBattery ? $"{bat.Percent}%" : "AC";
            if (CompactBadgeText.Text != batStr) CompactBadgeText.Text = batStr;
        }
    }

    private void UpdateMediaUi()
    {
        if (_lastMedia.HasMedia)
        {
            MusicTitleText.Text = _lastMedia.Title;
            MusicArtistText.Text = string.IsNullOrWhiteSpace(_lastMedia.Artist)
                ? _lastMedia.SourceApp
                : $"{_lastMedia.Artist} · {_lastMedia.SourceApp}";
            MusicPosText.Text = _lastMedia.PositionText;
            MusicDurText.Text = _lastMedia.DurationText;

            if (!_isScrubbingMedia)
            {
                SyncScrubThumbPosition(_lastMedia.Progress);
            }

            if (_lastMedia.IsPlaying)
            {
                PlayPauseIcon.Margin = new Thickness(0);
                PlayPauseIcon.Data = GeoPause;
            }
            else
            {
                PlayPauseIcon.Margin = new Thickness(1.5, 0, 0, 0);
                PlayPauseIcon.Data = GeoPlay;
            }

            if (_lastMedia.Thumbnail is not null)
            {
                MusicThumbBrush.ImageSource = _lastMedia.Thumbnail;
                MusicThumbRect.Visibility = Visibility.Visible;
                MusicFallbackArt.Visibility = Visibility.Collapsed;
            }
            else
            {
                MusicThumbRect.Visibility = Visibility.Collapsed;
                MusicFallbackArt.Visibility = Visibility.Visible;
            }
        }
        else
        {
            MusicTitleText.Text = "Chưa có nhạc đang phát";
            MusicArtistText.Text = "Mở YouTube, Chrome hoặc Spotify";
            MusicPosText.Text = "00:00";
            MusicDurText.Text = "00:00";
            if (!_isScrubbingMedia)
            {
                SyncScrubThumbPosition(0.0);
            }
            PlayPauseIcon.Margin = new Thickness(1.5, 0, 0, 0);
            PlayPauseIcon.Data = GeoPlay;
            MusicThumbRect.Visibility = Visibility.Collapsed;
            MusicFallbackArt.Visibility = Visibility.Visible;
        }

        var isPlayingNow = _lastMedia.HasMedia && _lastMedia.IsPlaying;
        MusicVisualizer.SetState(isPlayingNow, _lastMedia.HasMedia ? _lastMedia.AccentColor : MediaSnapshot.DefaultAccent);
        if (isPlayingNow != _lastScalePlaying)
        {
            _lastScalePlaying = isPlayingNow;
            var targetScale = isPlayingNow ? 1.0 : 0.93;
            var anim = new DoubleAnimation(targetScale, TimeSpan.FromMilliseconds(260))
            {
                EasingFunction = new CubicEase { EasingMode = EasingMode.EaseOut }
            };
            AlbumCoverScale.BeginAnimation(ScaleTransform.ScaleXProperty, anim);
            AlbumCoverScale.BeginAnimation(ScaleTransform.ScaleYProperty, anim);
        }
    }

    private void UpdateVolumeUi(int vol, bool muted)
    {
        _suppressVolumeChange = true;
        try
        {
            VolumeSlider.Value = muted ? 0 : vol;
            VolumePctText.Text = muted ? "Tắt" : $"{vol}%";
            MuteIconPath.Data = muted ? GeoVolMuted : GeoVolActive;
        }
        finally
        {
            _suppressVolumeChange = false;
        }
    }

    private void UpdateHudVisuals()
    {
        HudTitleText.Text = _state.HudTitle;
        HudValueText.Text = _state.HudValueText;
        HudProgressBar.Width = Math.Round(Math.Clamp(_state.HudProgress, 0, 1) * 116.0);

        if (_state.ActiveHudKind == HudKind.Bluetooth)
        {
            var btBrush = FreezeBrush(WpfColor.FromRgb(52, 211, 153));
            HudIconPath.Stroke = btBrush;
            HudProgressBar.Background = btBrush;
            HudIconPath.Data = GeoHudBt;
        }
        else if (_state.ActiveHudKind == HudKind.Power)
        {
            HudIconPath.Stroke = BrushTextAmber;
            HudProgressBar.Background = BrushTextAmber;
            HudIconPath.Data = GeoHudPower;
        }
        else if (_state.ActiveHudKind == HudKind.Tool)
        {
            var toolBrush = _customToolHudColor is WpfColor tc
                ? FreezeBrush(tc)
                : (SolidColorBrush)Resources["AccentBrush"];
            HudIconPath.Stroke = toolBrush;
            HudProgressBar.Background = toolBrush;
            HudIconPath.Data = GeoHudTool;
        }
        else
        {
            HudIconPath.Stroke = (SolidColorBrush)Resources["AccentBrush"];
            HudProgressBar.Background = (SolidColorBrush)Resources["AccentBrush"];
            HudIconPath.Data = GeoHudVol;
        }
        ApplyBorderPalette();
    }

    private void UpdateClockAndBatteryUi()
    {
        var clockNow = DateTime.Now.ToString("HH:mm");
        if (ExpandedClockText.Text != clockNow) ExpandedClockText.Text = clockNow;
        var bat = Win32Interop.GetBatteryInfo();
        var chargeTxt = bat.IsCharging ? " (Sạc)" : string.Empty;
        FocusBatteryGauge.UpdateState(bat.Percent, bat.IsCharging, bat.HasBattery);
        LaptopBatteryText.Foreground = GetBatteryTextBrush(bat.Percent, bat.IsCharging, bat.HasBattery);
        var laptopTxt = bat.HasBattery ? $"{bat.Percent}%{chargeTxt}" : "AC";
        if (LaptopBatteryText.Text != laptopTxt) LaptopBatteryText.Text = laptopTxt;

        var btWithBat = _lastBtDevices.FirstOrDefault(d => d.IsConnected && d.BatteryPercent.HasValue);
        if (btWithBat?.BatteryPercent is int btPct)
        {
            MusicBtBadgeIcon.Visibility = Visibility.Visible;
            MusicBatteryGauge.UpdateState(btPct, false, true);
            MusicBatteryChip.Foreground = GetBatteryTextBrush(btPct, false, true);
            var btStr = $"{btPct}%";
            if (MusicBatteryChip.Text != btStr) MusicBatteryChip.Text = btStr;
            MusicBatteryBtn.ToolTip = $"{btWithBat.Name}: {btPct}% • Bấm để xem Thiết bị & Pin";
        }
        else
        {
            MusicBtBadgeIcon.Visibility = Visibility.Collapsed;
            MusicBatteryGauge.UpdateState(bat.Percent, bat.IsCharging, bat.HasBattery);
            MusicBatteryChip.Foreground = GetBatteryTextBrush(bat.Percent, bat.IsCharging, bat.HasBattery);
            var batStr = bat.HasBattery ? $"{bat.Percent}%" : "AC";
            if (MusicBatteryChip.Text != batStr) MusicBatteryChip.Text = batStr;
            var desc = bat.HasBattery
                ? (bat.IsCharging ? $"Pin máy: {bat.Percent}% (Đang sạc)" : $"Pin máy: {bat.Percent}%")
                : "Đang cắm nguồn AC";
            MusicBatteryBtn.ToolTip = $"{desc} • Bấm để xem Thiết bị & Pin";
        }
    }

    private void UpdateBluetoothListUi()
    {
        BtDevicesPanel.Children.Clear();
        var primaryFg = ResBrush("PrimaryTextBrush", WpfBrushes.White);
        var mutedFg = ResBrush("MutedTextBrush", BrushTextMuted);

        if (_lastBtDevices.Count == 0)
        {
            BtDevicesPanel.Children.Add(new TextBlock
            {
                Text = "Chưa có thiết bị Bluetooth ghép nối",
                Foreground = mutedFg,
                FontSize = 10,
                TextWrapping = TextWrapping.Wrap,
                Margin = new Thickness(0, 2, 0, 0)
            });
            return;
        }

        foreach (var dev in _lastBtDevices.Take(2))
        {
            var row = new Grid { Margin = new Thickness(0, 1.5, 0, 1.5) };
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            row.Children.Add(new TextBlock
            {
                Text = dev.Name,
                Foreground = dev.IsConnected ? primaryFg : mutedFg,
                FontSize = 10.5,
                TextTrimming = TextTrimming.CharacterEllipsis
            });

            var status = dev.BatteryPercent.HasValue
                ? $"{dev.BatteryPercent}%"
                : dev.IsConnected ? "Nối" : "Ngắt";
            var badge = new TextBlock
            {
                Text = status,
                Foreground = dev.BatteryPercent.HasValue
                    ? (_isLightSkin ? BrushLightTextMint : BrushTextMint)
                    : mutedFg,
                FontSize = 10,
                FontWeight = FontWeights.SemiBold,
                Margin = new Thickness(6, 0, 0, 0)
            };
            Grid.SetColumn(badge, 1);
            row.Children.Add(badge);
            BtDevicesPanel.Children.Add(row);
        }
    }

    private void UpdatePomodoroUi()
    {
        PomoTimeText.Text = _pomodoro.FormattedTime;
        PomoSubLabelText.Text = _pomodoro.PresetLabel;
        var trackCol = _isLightSkin
            ? WpfColor.FromArgb(0x24, 0x0F, 0x17, 0x2A)
            : WpfColor.FromArgb(0x28, 0xFF, 0xFF, 0xFF);
        PomoRingGauge.UpdateState(_pomodoro.Progress, WpfColor.FromRgb(0xF5, 0x9E, 0x0B), trackCol, 4.2);
        PomoStartBtn.Content = _pomodoro.IsRunning ? "Tạm dừng" : "Bắt đầu";
        HighlightPresetBtn(Pomo25Btn, _activePresetMinutes == 25);
        HighlightPresetBtn(Pomo45Btn, _activePresetMinutes == 45);
        HighlightPresetBtn(Pomo5Btn, _activePresetMinutes == 5);
        if (_state.Mode == IslandMode.Compact)
        {
            UpdateCompactSummary();
        }
    }

    private void HighlightPresetBtn(WpfButton btn, bool active)
    {
        btn.Background = active ? BrushAmberBg : ResBrush("CardFillBrush", BrushChipBg);
        btn.BorderBrush = active ? BrushAmberBorder : ResBrush("CardBorderBrush", BrushChipBorder);
        btn.Foreground = active
            ? (_isLightSkin ? BrushLightAmberText : BrushAmberText)
            : ResBrush("SecondaryTextBrush", BrushChipText);
    }

    private void UpdateTabHighlight(int slideDir = 0)
    {
        MusicTabContent.Visibility = _state.ActiveTab == ExpandedTab.Music ? Visibility.Visible : Visibility.Collapsed;
        ShelfTabContent.Visibility = _state.ActiveTab == ExpandedTab.Shelf ? Visibility.Visible : Visibility.Collapsed;
        FocusTabContent.Visibility = _state.ActiveTab == ExpandedTab.Focus ? Visibility.Visible : Visibility.Collapsed;
        ToolsTabContent.Visibility = _state.ActiveTab == ExpandedTab.Tools ? Visibility.Visible : Visibility.Collapsed;

        SetTabBtnStyle(TabMusicBtn, _state.ActiveTab == ExpandedTab.Music);
        SetTabBtnStyle(TabShelfBtn, _state.ActiveTab == ExpandedTab.Shelf);
        SetTabBtnStyle(TabFocusBtn, _state.ActiveTab == ExpandedTab.Focus);
        SetTabBtnStyle(TabToolsBtn, _state.ActiveTab == ExpandedTab.Tools);

        UpdateSlidingTabIndicator(animate: true);

        var shown = _state.ActiveTab switch
        {
            ExpandedTab.Music => (FrameworkElement)MusicTabContent,
            ExpandedTab.Shelf => ShelfTabContent,
            ExpandedTab.Focus => FocusTabContent,
            _ => ToolsTabContent
        };
        var ease = new CubicEase { EasingMode = EasingMode.EaseOut };
        shown.BeginAnimation(
            OpacityProperty,
            new DoubleAnimation(0.0, 1.0, TimeSpan.FromMilliseconds(165))
            {
                EasingFunction = ease
            });

        if (slideDir != 0)
        {
            TabSlideTransform.BeginAnimation(
                TranslateTransform.XProperty,
                new DoubleAnimation(slideDir * 18.0, 0.0, TimeSpan.FromMilliseconds(185))
                {
                    EasingFunction = ease
                });
        }
        else
        {
            TabSlideTransform.BeginAnimation(TranslateTransform.XProperty, null);
            TabSlideTransform.X = 0.0;
        }

        UpdateAmbientGlow();
    }

    private void SetTabBtnStyle(WpfButton btn, bool active)
    {
        btn.Background = WpfBrushes.Transparent;
        btn.BorderBrush = WpfBrushes.Transparent;
        btn.Foreground = active
            ? ResBrush("PrimaryTextBrush", WpfBrushes.White)
            : ResBrush("MutedTextBrush", BrushTabInactiveFg);
    }

    private void RebuildShelfUi()
    {
        ShelfItemsPanel.Children.Clear();
        var items = _shelf.Items;
        ShelfCountText.Text = $"{items.Count}/{FileShelfStore.MaxItems} tệp đang giữ";

        if (items.Count == 0)
        {
            ShelfEmptyHint.Visibility = Visibility.Visible;
            ShelfScroll.Visibility = Visibility.Collapsed;
            return;
        }

        ShelfEmptyHint.Visibility = Visibility.Collapsed;
        ShelfScroll.Visibility = Visibility.Visible;

        var cardFill = ResBrush("CardFillBrush", BrushChipBg);
        var cardBorder = ResBrush("CardBorderBrush", BrushChipBorder);
        var hoverBorder = ResBrush("HoverBorderBrush", BrushTabActiveBorder);
        var primaryFg = ResBrush("PrimaryTextBrush", WpfBrushes.White);
        var secondaryFg = ResBrush("SecondaryTextBrush", BrushChipText);
        var mutedFg = ResBrush("MutedTextBrush", BrushTextMuted);

        foreach (var item in items)
        {
            var card = new Border
            {
                Width = _touchComfortMode ? 116 : 108,
                Height = _touchComfortMode ? 94 : 86,
                Background = cardFill,
                BorderBrush = cardBorder,
                BorderThickness = new Thickness(1),
                CornerRadius = new CornerRadius(12),
                Padding = new Thickness(8, 6, 8, 6),
                Margin = new Thickness(0, 0, 7, 0),
                Cursor = WpfCursors.Hand,
                Tag = item.FullPath,
                ToolTip = $"{item.FileName} ({item.FormattedSize})\nBấm 'Mở' 1 chạm • Kéo ra Zalo/Word/Chrome"
            };

            card.MouseEnter += (_, _) => card.BorderBrush = hoverBorder;
            card.MouseLeave += (_, _) => card.BorderBrush = cardBorder;

            var root = new Grid();
            root.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
            root.RowDefinitions.Add(new RowDefinition { Height = new GridLength(1, GridUnitType.Star) });
            root.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });

            var top = new Grid();
            var extColor = item.Extension switch
            {
                "pdf" => WpfColor.FromRgb(248, 113, 113),
                "png" or "jpg" or "jpeg" or "webp" => WpfColor.FromRgb(16, 185, 129),
                "doc" or "docx" => WpfColor.FromRgb(59, 130, 246),
                "xls" or "xlsx" or "csv" => WpfColor.FromRgb(34, 197, 94),
                "ppt" or "pptx" => WpfColor.FromRgb(245, 158, 11),
                "zip" or "rar" or "7z" => WpfColor.FromRgb(168, 85, 247),
                _ => WpfColor.FromRgb(100, 116, 139)
            };

            top.Children.Add(new Border
            {
                Background = new SolidColorBrush(WpfColor.FromArgb(46, extColor.R, extColor.G, extColor.B)),
                CornerRadius = new CornerRadius(5.5),
                Padding = new Thickness(5, 1.5, 5, 1.5),
                HorizontalAlignment = System.Windows.HorizontalAlignment.Left,
                Child = new TextBlock
                {
                    Text = string.IsNullOrEmpty(item.Extension) ? "FILE" : item.Extension.ToUpperInvariant(),
                    Foreground = new SolidColorBrush(extColor),
                    FontSize = 8.5,
                    FontWeight = FontWeights.Bold
                }
            });

            var actionStack = new StackPanel
            {
                Orientation = Orientation.Horizontal,
                HorizontalAlignment = System.Windows.HorizontalAlignment.Right
            };

            var openBtn = new WpfButton
            {
                Style = (Style)Resources["ChipBtn"],
                Content = "Mở",
                FontSize = 9,
                Padding = new Thickness(5.5, 1, 5.5, 1),
                Margin = new Thickness(0, 0, 3.5, 0),
                ToolTip = "Mở tệp 1 chạm",
                Tag = item.FullPath
            };
            openBtn.Click += (_, ev) =>
            {
                ev.Handled = true;
                _tactile.Play(TactileCue.Tap);
                if (openBtn.Tag is string p && File.Exists(p))
                {
                    try { Process.Start(new ProcessStartInfo(p) { UseShellExecute = true }); } catch { }
                }
            };
            actionStack.Children.Add(openBtn);

            var removeBtn = new WpfButton
            {
                Width = 18,
                Height = 18,
                Background = cardFill,
                BorderBrush = cardBorder,
                BorderThickness = new Thickness(1),
                Cursor = WpfCursors.Hand,
                ToolTip = "Bỏ khỏi khay",
                Tag = item.FullPath,
                Content = new WpfShapePath
                {
                    Width = 6.5,
                    Height = 6.5,
                    Stretch = System.Windows.Media.Stretch.Uniform,
                    Stroke = secondaryFg,
                    StrokeThickness = 1.7,
                    StrokeStartLineCap = PenLineCap.Round,
                    StrokeEndLineCap = PenLineCap.Round,
                    Data = Geometry.Parse("M1,1 L7,7 M7,1 L1,7")
                }
            };
            removeBtn.Click += (_, ev) =>
            {
                ev.Handled = true;
                _tactile.Play(TactileCue.Tap);
                if (removeBtn.Tag is string p)
                {
                    _shelf.Remove(p);
                    _shelf.SaveToFile(_shelfJsonPath);
                    RebuildShelfUi();
                }
            };
            actionStack.Children.Add(removeBtn);
            top.Children.Add(actionStack);
            root.Children.Add(top);

            var nameTxt = new TextBlock
            {
                Text = item.FileName,
                Foreground = primaryFg,
                FontSize = 10.5,
                FontWeight = FontWeights.SemiBold,
                TextWrapping = TextWrapping.Wrap,
                TextTrimming = TextTrimming.CharacterEllipsis,
                MaxHeight = 30,
                VerticalAlignment = VerticalAlignment.Center
            };
            Grid.SetRow(nameTxt, 1);
            root.Children.Add(nameTxt);

            var sizeTxt = new TextBlock
            {
                Text = item.FormattedSize,
                Foreground = mutedFg,
                FontSize = 9.5,
                FontWeight = FontWeights.Medium
            };
            Grid.SetRow(sizeTxt, 2);
            root.Children.Add(sizeTxt);

            card.Child = root;
            card.PreviewMouseLeftButtonDown += (_, ev) => { _dragStartPoint = ev.GetPosition(null); };
            card.MouseMove += (s, ev) =>
            {
                if (ev.LeftButton != MouseButtonState.Pressed || _isDraggingOut) return;
                var pos = ev.GetPosition(null);
                if (Math.Abs(pos.X - _dragStartPoint.X) < SystemParameters.MinimumHorizontalDragDistance &&
                    Math.Abs(pos.Y - _dragStartPoint.Y) < SystemParameters.MinimumVerticalDragDistance)
                {
                    return;
                }
                if (s is Border b && b.Tag is string filePath && File.Exists(filePath))
                {
                    _isDraggingOut = true;
                    _hoverLeaveTimer.Stop();
                    try
                    {
                        var data = new WpfDataObject(System.Windows.DataFormats.FileDrop, new[] { filePath });
                        WpfDragDrop.DoDragDrop(b, data, WpfDragDropEffects.Copy);
                    }
                    catch { }
                    finally
                    {
                        _isDraggingOut = false;
                    }
                }
            };
            card.MouseLeftButtonDown += (s, ev) =>
            {
                if (ev.ClickCount == 2 && s is Border b && b.Tag is string path && File.Exists(path))
                {
                    try { Process.Start(new ProcessStartInfo(path) { UseShellExecute = true }); } catch { }
                }
            };

            ShelfItemsPanel.Children.Add(card);
        }
    }

    private bool IsInteractiveControl(DependencyObject? source, DependencyObject stopAt)
    {
        var cur = source;
        while (cur is not null && cur != stopAt)
        {
            if (cur == MusicScrubHitBar || cur == GestureHandleHitZone)
            {
                return true;
            }
            if (cur is System.Windows.Controls.Primitives.ButtonBase || cur is System.Windows.Controls.Slider || cur is Thumb || cur is WpfTextBox)
            {
                return true;
            }
            if (cur is Border b && b.Tag is string)
            {
                return true;
            }
            cur = VisualTreeHelper.GetParent(cur);
        }
        return false;
    }

    private void IslandPill_MouseEnter(object sender, System.Windows.Input.MouseEventArgs e)
    {
        _hoverLeaveTimer.Stop();
        if (_hoverToExpand && !_isDraggingPill && _state.Mode != IslandMode.Expanded && !_state.IsFullscreenHidden)
        {
            _hoverExpandTimer.Start();
        }
    }

    private void IslandPill_MouseLeave(object sender, System.Windows.Input.MouseEventArgs e)
    {
        _hoverExpandTimer.Stop();
        if (!_isDraggingOut && !_isDraggingPill && !QuickNoteBox.IsKeyboardFocusWithin && _state.Mode == IslandMode.Expanded)
        {
            _hoverLeaveTimer.Start();
        }
    }

    private void IslandPill_PreviewMouseLeftButtonDown(object sender, MouseButtonEventArgs e)
    {
        if (Environment.TickCount64 - _lastTouchEventTick < 180) return;
        if (IsInteractiveControl(e.OriginalSource as DependencyObject, IslandPill))
        {
            _isPillPointerDown = false;
            return;
        }
        BeginUnifiedPointerGesture(e.GetPosition(PillInner));
    }

    private void IslandPill_MouseMove(object sender, System.Windows.Input.MouseEventArgs e)
    {
        if (Environment.TickCount64 - _lastTouchEventTick < 180) return;
        if (!_isPillPointerDown) return;

        if (e.LeftButton != MouseButtonState.Pressed)
        {
            _longPressTimer?.Stop();
            if (_isDraggingPill)
            {
                if (IslandPill.IsMouseCaptured) IslandPill.ReleaseMouseCapture();
                _isDraggingPill = false;
                var screenW = SystemParameters.PrimaryScreenWidth;
                Left = Math.Round((screenW - Width) / 2.0 + _horizontalOffsetPx);
                SaveSettings();
            }
            _isPillPointerDown = false;
            return;
        }

        UpdateUnifiedPointerGesture();
    }

    private void IslandPill_MouseLeftButtonUp(object sender, MouseButtonEventArgs e)
    {
        if (Environment.TickCount64 - _lastTouchEventTick < 180) return;
        if (CompleteUnifiedPointerGesture(e.GetPosition(PillInner)))
        {
            e.Handled = true;
        }
    }

    private void IslandPill_MouseRightButtonUp(object sender, MouseButtonEventArgs e)
    {
        _hoverExpandTimer.Stop();
        e.Handled = true;
        ContextMenuRequested?.Invoke();
    }

    private void IslandPill_DragEnter(object sender, WpfDragEventArgs e)
    {
        if (e.Data.GetDataPresent(System.Windows.DataFormats.FileDrop))
        {
            e.Effects = WpfDragDropEffects.Copy;
            _hoverExpandTimer.Stop();
            _hoverLeaveTimer.Stop();
            _state.Expand(ExpandedTab.Shelf);
            ApplyModeVisuals();
        }
        else
        {
            e.Effects = WpfDragDropEffects.None;
        }
        e.Handled = true;
    }

    private void IslandPill_DragOver(object sender, WpfDragEventArgs e)
    {
        e.Effects = e.Data.GetDataPresent(System.Windows.DataFormats.FileDrop)
            ? WpfDragDropEffects.Copy
            : WpfDragDropEffects.None;
        e.Handled = true;
    }

    private void IslandPill_Drop(object sender, WpfDragEventArgs e)
    {
        if (!e.Data.GetDataPresent(System.Windows.DataFormats.FileDrop)) return;
        if (e.Data.GetData(System.Windows.DataFormats.FileDrop) is string[] files && files.Length > 0)
        {
            var added = _shelf.AddFiles(files);
            if (added > 0)
            {
                _shelf.SaveToFile(_shelfJsonPath);
                RebuildShelfUi();
            }
            _state.Expand(ExpandedTab.Shelf);
            ApplyModeVisuals();
        }
        e.Handled = true;
    }

    private void BorderCycleBtn_Click(object sender, RoutedEventArgs e)
    {
        _tactile.Play(TactileCue.Toggle);
        RippleOverlay.TriggerRipple(e.OriginalSource is UIElement el ? el.TranslatePoint(new WpfPoint(12, 11), PillInner) : new WpfPoint(320, 20), _currentAccent, 42);
        SetBorderStyle(BorderAnimationEngine.NextStyle(CurrentBorderStyle));
    }

    private void ThemeCycleBtn_Click(object sender, RoutedEventArgs e)
    {
        _tactile.Play(TactileCue.Toggle);
        RippleOverlay.TriggerRipple(e.OriginalSource is UIElement el ? el.TranslatePoint(new WpfPoint(20, 11), PillInner) : new WpfPoint(360, 20), _currentAccent, 42);
        SetAmbientTheme(AmbientSceneEngine.NextTheme(CurrentTheme));
    }

    private void CollapseBtn_Click(object sender, RoutedEventArgs e)
    {
        _tactile.Play(TactileCue.Collapse);
        _hoverExpandTimer.Stop();
        ReleaseNoteFocus();
        _state.Collapse();
        ApplyModeVisuals();
    }

    private void QuitBtn_Click(object sender, RoutedEventArgs e)
    {
        // Enters 0.0% CPU Standby OFF (press Ctrl+Shift+D, click Tray icon, or re-open shortcut to turn ON instantly!)
        SetIslandPower(false);
    }

    private void TabMusicBtn_Click(object sender, RoutedEventArgs e)
    {
        _tactile.Play(TactileCue.SwipeTab);
        ReleaseNoteFocus();
        _state.SelectTab(ExpandedTab.Music);
        UpdateTabHighlight();
    }

    private void TabShelfBtn_Click(object sender, RoutedEventArgs e)
    {
        _tactile.Play(TactileCue.SwipeTab);
        ReleaseNoteFocus();
        _shelf.PruneMissing();
        _shelf.SaveToFile(_shelfJsonPath);
        RebuildShelfUi();
        _state.SelectTab(ExpandedTab.Shelf);
        UpdateTabHighlight();
    }

    private async void TabFocusBtn_Click(object sender, RoutedEventArgs e)
    {
        _tactile.Play(TactileCue.SwipeTab);
        ReleaseNoteFocus();
        _state.SelectTab(ExpandedTab.Focus);
        UpdateTabHighlight();
        UpdateSystemStatsUi();
        await RefreshBluetoothAsync(allowHud: false);
    }

    private void TabToolsBtn_Click(object sender, RoutedEventArgs e)
    {
        _tactile.Play(TactileCue.SwipeTab);
        ReleaseNoteFocus();
        UpdateQuickLaunchButtonsUi();
        _state.SelectTab(ExpandedTab.Tools);
        UpdateTabHighlight();
    }

    private async void MusicBatteryBtn_Click(object sender, RoutedEventArgs e)
    {
        ReleaseNoteFocus();
        _state.SelectTab(ExpandedTab.Focus);
        UpdateTabHighlight();
        UpdateSystemStatsUi();
        await RefreshBluetoothAsync(allowHud: false);
    }

    private async void PrevTrack_Click(object sender, RoutedEventArgs e)
    {
        await _media.PreviousAsync();
        await RefreshMediaAsync();
    }

    private async void PlayPause_Click(object sender, RoutedEventArgs e)
    {
        await _media.TogglePlayPauseAsync();
        await RefreshMediaAsync();
    }

    private async void NextTrack_Click(object sender, RoutedEventArgs e)
    {
        await _media.NextAsync();
        await RefreshMediaAsync();
    }

    private void VolumeSlider_ValueChanged(object sender, RoutedPropertyChangedEventArgs<double> e)
    {
        if (_suppressVolumeChange || !IsLoaded) return;
        var val = (int)Math.Round(e.NewValue);
        _suppressVolumeChange = true;
        try
        {
            _lastVolume = val;
            _lastMuted = false;
            VolumePctText.Text = $"{val}%";
            MuteIconPath.Data = GeoVolActive;
            _ = Task.Run(() => _audio.SetVolumePercent(val));
        }
        finally
        {
            _suppressVolumeChange = false;
        }
    }

    private async void MuteToggle_Click(object sender, RoutedEventArgs e)
    {
        var muted = await Task.Run(() => _audio.ToggleMute());
        var vol = _lastVolume >= 0 ? _lastVolume : await Task.Run(() => _audio.GetVolumePercent());
        _lastMuted = muted;
        _lastVolume = vol;
        UpdateVolumeUi(vol, muted);
    }

    private void CopyAllShelf_Click(object sender, RoutedEventArgs e)
    {
        if (_shelf.Items.Count == 0) return;
        try
        {
            var col = new StringCollection();
            foreach (var item in _shelf.Items)
            {
                if (File.Exists(item.FullPath)) col.Add(item.FullPath);
            }
            if (col.Count > 0) WpfClipboard.SetFileDropList(col);
        }
        catch { }
    }

    private void ClearShelf_Click(object sender, RoutedEventArgs e)
    {
        _shelf.Clear();
        _shelf.SaveToFile(_shelfJsonPath);
        RebuildShelfUi();
    }

    private void Pomo25_Click(object sender, RoutedEventArgs e) { _activePresetMinutes = 25; _pomodoro.SetPreset(25, "Học 25p", false); UpdatePomodoroUi(); UpdateAmbientGlow(); ApplyBorderPalette(); }
    private void Pomo45_Click(object sender, RoutedEventArgs e) { _activePresetMinutes = 45; _pomodoro.SetPreset(45, "Sâu 45p", false); UpdatePomodoroUi(); UpdateAmbientGlow(); ApplyBorderPalette(); }
    private void Pomo5_Click(object sender, RoutedEventArgs e) { _activePresetMinutes = 5; _pomodoro.SetPreset(5, "Nghỉ 5p", true); UpdatePomodoroUi(); UpdateAmbientGlow(); ApplyBorderPalette(); }
    private void PomoToggle_Click(object sender, RoutedEventArgs e) { _pomodoro.Toggle(); UpdatePomodoroUi(); UpdateAmbientGlow(); ApplyBorderPalette(); }
    private void PomoReset_Click(object sender, RoutedEventArgs e) { _pomodoro.Reset(); UpdatePomodoroUi(); UpdateAmbientGlow(); ApplyBorderPalette(); }
    private void SnipBtn_Click(object sender, RoutedEventArgs e) { _state.Collapse(); ApplyModeVisuals(); Win32Interop.LaunchScreenSnip(); }
    private void BtSettingsBtn_Click(object sender, RoutedEventArgs e) { Win32Interop.OpenBluetoothSettings(); }

    // --- UTILITIES: Clipboard History, Quick Note, Keep Awake, Color Picker ---
    private void RebuildClipboardUi()
    {
        var cardFill = ResBrush("CardFillBrush", BrushChipBg);
        var cardBorder = ResBrush("CardBorderBrush", BrushChipBorder);
        var hoverBorder = ResBrush("HoverBorderBrush", BrushTabActiveBorder);
        var primaryFg = ResBrush("PrimaryTextBrush", BrushTextWhite);
        var mutedFg = ResBrush("MutedTextBrush", BrushTextMuted);

        ClipItemsPanel.Children.Clear();
        var items = _clipboardStore.Items;
        ClipPauseBtn.Content = _clipboardStore.IsPaused ? "Tiếp" : "Dừng";
        ClipPauseBtn.Background = _clipboardStore.IsPaused ? BrushAmberBg : cardFill;
        ClipPauseBtn.BorderBrush = _clipboardStore.IsPaused ? BrushAmberBorder : cardBorder;

        if (items.Count == 0)
        {
            ClipEmptyHint.Visibility = Visibility.Visible;
            ClipScroll.Visibility = Visibility.Collapsed;
            return;
        }

        ClipEmptyHint.Visibility = Visibility.Collapsed;
        ClipScroll.Visibility = Visibility.Visible;

        for (var i = 0; i < items.Count; i++)
        {
            var idx = i;
            var fullText = items[i];
            var preview = fullText.Replace("\r\n", " ").Replace('\n', ' ').Replace('\r', ' ');
            if (preview.Length > 48) preview = preview[..48] + "...";

            var row = new Border
            {
                MinHeight = _touchComfortMode ? 31 : 27,
                Background = cardFill,
                BorderBrush = cardBorder,
                BorderThickness = new Thickness(1),
                CornerRadius = new CornerRadius(8),
                Padding = new Thickness(8, 4, 6, 4),
                Margin = new Thickness(0, 0, 0, 4),
                Cursor = WpfCursors.Hand,
                ToolTip = $"{fullText}\n(Bấm để copy lại)"
            };
            row.MouseEnter += (_, _) => row.BorderBrush = hoverBorder;
            row.MouseLeave += (_, _) => row.BorderBrush = cardBorder;

            var grid = new Grid();
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            var txt = new TextBlock
            {
                Text = preview,
                Foreground = primaryFg,
                FontSize = 10,
                TextTrimming = TextTrimming.CharacterEllipsis,
                VerticalAlignment = VerticalAlignment.Center
            };
            grid.Children.Add(txt);

            var delBtn = new WpfButton
            {
                Width = 18,
                Height = 18,
                Background = WpfBrushes.Transparent,
                BorderThickness = new Thickness(0),
                Cursor = WpfCursors.Hand,
                Margin = new Thickness(4, 0, 0, 0),
                ToolTip = "Bỏ mục này",
                Content = new WpfShapePath
                {
                    Width = 6.5,
                    Height = 6.5,
                    Stretch = Stretch.Uniform,
                    Stroke = mutedFg,
                    StrokeThickness = 1.6,
                    Data = Geometry.Parse("M1,1 L6,6 M6,1 L1,6")
                }
            };
            delBtn.Click += (_, ev) =>
            {
                ev.Handled = true;
                _tactile.Play(TactileCue.Tap);
                _clipboardStore.RemoveAt(idx);
                RebuildClipboardUi();
            };
            Grid.SetColumn(delBtn, 1);
            grid.Children.Add(delBtn);

            row.Child = grid;
            row.MouseLeftButtonUp += (_, ev) =>
            {
                ev.Handled = true;
                _tactile.Play(TactileCue.Tap);
                try
                {
                    _suppressNextClipSeq = true;
                    WpfClipboard.SetText(fullText);
                    txt.Text = "Đã copy!";
                    txt.Foreground = _isLightSkin ? BrushLightTextMint : BrushTextMint;
                    var resetTimer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(850) };
                    resetTimer.Tick += (_, _) =>
                    {
                        resetTimer.Stop();
                        txt.Text = preview;
                        txt.Foreground = ResBrush("PrimaryTextBrush", BrushTextWhite);
                    };
                    resetTimer.Start();
                }
                catch { }
            };

            ClipItemsPanel.Children.Add(row);
        }
    }

    private void ClipPauseBtn_Click(object sender, RoutedEventArgs e)
    {
        _clipboardStore.IsPaused = !_clipboardStore.IsPaused;
        RebuildClipboardUi();
    }

    private void ClipClearBtn_Click(object sender, RoutedEventArgs e)
    {
        _clipboardStore.Clear();
        RebuildClipboardUi();
    }

    private void LoadQuickNote()
    {
        _suppressNoteChange = true;
        try
        {
            QuickNoteBox.Text = QuickNoteStore.Load(_notePath);
            QuickNotePlaceholder.Visibility = string.IsNullOrEmpty(QuickNoteBox.Text)
                ? Visibility.Visible
                : Visibility.Collapsed;
        }
        finally
        {
            _suppressNoteChange = false;
        }
    }

    private void QuickNoteBox_PreviewMouseDown(object sender, MouseButtonEventArgs e)
    {
        Focusable = true;
        Win32Interop.SetWindowActivatable(_hwnd, true);
        QuickNoteBox.Focus();
    }

    private void QuickNoteBox_GotKeyboardFocus(object sender, KeyboardFocusChangedEventArgs e)
    {
        _hoverLeaveTimer.Stop();
    }

    private void QuickNoteBox_LostKeyboardFocus(object sender, KeyboardFocusChangedEventArgs e)
    {
        ReleaseNoteFocus();
    }

    private void ReleaseNoteFocus()
    {
        if (QuickNoteBox.IsKeyboardFocusWithin)
        {
            Keyboard.ClearFocus();
        }
        Focusable = false;
        Win32Interop.SetWindowActivatable(_hwnd, false);
    }

    private void QuickNoteBox_TextChanged(object sender, TextChangedEventArgs e)
    {
        QuickNotePlaceholder.Visibility = string.IsNullOrEmpty(QuickNoteBox.Text)
            ? Visibility.Visible
            : Visibility.Collapsed;
        if (_suppressNoteChange) return;
        _noteSaveTimer.Stop();
        _noteSaveTimer.Start();
    }

    public void ToggleKeepAwake()
    {
        _isKeepAwake = !_isKeepAwake;
        Win32Interop.SetKeepAwake(_isKeepAwake);
        UpdateKeepAwakeUi();
        KeepAwakeChanged?.Invoke(_isKeepAwake);

        _customToolHudColor = _isKeepAwake ? WpfColor.FromRgb(251, 191, 36) : null;
        var label = _isKeepAwake ? "Giữ sáng: BẬT" : "Giữ sáng: TẮT";
        var sub = _isKeepAwake ? "Không ngủ" : "Mặc định";
        if (_state.TriggerHud(HudKind.Tool, label, sub, _isKeepAwake ? 1.0 : 0.0, 2.0))
        {
            UpdateHudVisuals();
            ApplyModeVisuals();
        }
    }

    private void UpdateKeepAwakeUi()
    {
        var secondaryFg = ResBrush("SecondaryTextBrush", BrushChipText);
        KeepAwakeBtn.Background = _isKeepAwake ? BrushAmberBg : ResBrush("CardFillBrush", BrushChipBg);
        KeepAwakeBtn.BorderBrush = _isKeepAwake ? BrushAmberBorder : ResBrush("CardBorderBrush", BrushChipBorder);
        KeepAwakeText.Foreground = _isKeepAwake
            ? (_isLightSkin ? BrushLightAmberText : BrushAmberText)
            : secondaryFg;
        KeepAwakeIcon.Stroke = _isKeepAwake ? BrushTextAmber : secondaryFg;
        KeepAwakeText.Text = _isKeepAwake ? "Đang giữ" : "Giữ sáng";
    }

    private void KeepAwakeBtn_Click(object sender, RoutedEventArgs e)
    {
        ToggleKeepAwake();
    }

    private void ColorPickBtn_Click(object sender, RoutedEventArgs e)
    {
        ReleaseNoteFocus();
        _state.Collapse();
        ApplyModeVisuals();

        var picker = new ColorPickerOverlay(picked =>
        {
            if (picked is WpfColor c)
            {
                var hex = $"#{c.R:X2}{c.G:X2}{c.B:X2}";
                try
                {
                    _suppressNextClipSeq = true;
                    WpfClipboard.SetText(hex);
                }
                catch { }

                _customToolHudColor = c;
                if (_state.TriggerHud(HudKind.Tool, "Đã chấm màu", hex, 1.0, 2.4))
                {
                    UpdateHudVisuals();
                    ApplyModeVisuals();
                }
            }
        });
        picker.Show();
    }

    public void DisposeServices()
    {
        SystemEvents.DisplaySettingsChanged -= OnDisplaySettingsChanged;
        _hoverExpandTimer.Stop();
        _hoverLeaveTimer.Stop();
        _fastTimer.Stop();
        _secondTimer.Stop();
        _btTimer.Stop();
        _startupTrimTimer.Stop();
        if (_noteSaveTimer.IsEnabled)
        {
            _noteSaveTimer.Stop();
            QuickNoteStore.Save(_notePath, QuickNoteBox.Text);
        }
        StopRenderLoop();
        DisposeV2();
        Win32Interop.SetKeepAwake(false);
        Win32Interop.SetWindowActivatable(_hwnd, false);
        if (_isEqRunning)
        {
            _eqStoryboard?.Stop(this);
            _isEqRunning = false;
        }
        _audio.Dispose();
    }
}
