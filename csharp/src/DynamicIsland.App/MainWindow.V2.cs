using System.Diagnostics;
using System.IO;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Threading;
using DynamicIsland.App.Native;
using DynamicIsland.App.Services;
using DynamicIsland.Core;
using WpfBrush = System.Windows.Media.Brush;
using WpfBrushes = System.Windows.Media.Brushes;
using WpfButton = System.Windows.Controls.Button;
using WpfColor = System.Windows.Media.Color;
using WpfPoint = System.Windows.Point;

namespace DynamicIsland.App;

public partial class MainWindow
{
    private readonly TactileFeedbackService _tactile = new();
    private DispatcherTimer? _longPressTimer;

    private GlassSkin _currentSkin = GlassSkin.Obsidian;
    private GlassSkin _initialSkin = GlassSkin.Obsidian;
    private bool _touchComfortMode;
    private bool _isLightSkin;

    // Unified pointer / touch gesture state
    private double _gestureStartScreenX;
    private double _gestureStartScreenY;
    private WpfPoint _gestureStartLocalPt;
    private long _gestureDownTickMs;
    private bool _longPressFired;
    private long _lastTouchEventTick;

    // Media touch-scrubbing state
    private bool _isScrubbingMedia;
    private double _scrubRatio;

    public GlassSkin CurrentSkin => _currentSkin;
    public bool IsLightSkin => _isLightSkin;

    public bool TouchComfortMode
    {
        get => _touchComfortMode;
        set
        {
            if (_touchComfortMode == value) return;
            _touchComfortMode = value;
            ApplyTouchComfortMetrics();
            SaveSettings();
        }
    }

    public bool TactileSoundEnabled
    {
        get => _tactile.IsEnabled;
        set
        {
            if (_tactile.IsEnabled == value) return;
            _tactile.IsEnabled = value;
            if (value) _tactile.Play(TactileCue.Toggle);
            SaveSettings();
        }
    }

    private double EffectiveCompactW => _touchComfortMode ? 232 : 204;
    private double EffectiveCompactH => _touchComfortMode ? 36 : 28;
    private double EffectiveCompactR => _touchComfortMode ? 18 : 14;
    private double EffectiveCompactWinW => _touchComfortMode ? 260 : 232;
    private double EffectiveCompactWinH => _touchComfortMode ? 56 : 48;

    private double EffectiveExpandedW => _touchComfortMode ? 536 : 500;
    private double EffectiveExpandedH => _touchComfortMode ? 222 : 196;
    private double EffectiveExpandedR => _touchComfortMode ? 28 : 26;
    private double EffectiveExpandedWinW => _touchComfortMode ? 564 : 528;
    private double EffectiveExpandedWinH => _touchComfortMode ? 242 : 216;

    private void InitV2FromSettings(IslandSettings settings)
    {
        _initialSkin = settings.Skin;
        _touchComfortMode = settings.TouchComfortMode;
        _tactile.IsEnabled = settings.TactileSoundEnabled;

        _longPressTimer = new DispatcherTimer
        {
            Interval = TimeSpan.FromMilliseconds(TouchGestureRecognizer.LongPressThresholdMs)
        };
        _longPressTimer.Tick += LongPressTimer_Tick;
    }

    private void OnLoadedV2()
    {
        SetGlassSkin(_initialSkin, persist: false);
        ApplyTouchComfortMetrics(animate: false);
        UpdateSlidingTabIndicator(animate: false);
    }

    private void DisposeV2()
    {
        _longPressTimer?.Stop();
        _tactile.Dispose();
    }

    public void TriggerHotkeyToggle()
    {
        if (!_isIslandEnabled)
        {
            SetIslandPower(true, persist: true, showWakeHud: false);
            _state.Expand();
            ApplyModeVisuals();
            return;
        }

        var expanding = _state.Mode != IslandMode.Expanded || _state.IsFullscreenHidden || _tempHideUntilUtc is not null;
        _tactile.Play(expanding ? TactileCue.Expand : TactileCue.Collapse);
        ToggleFromTray();
    }

    public void HandleTrayClick()
    {
        if (!_isIslandEnabled)
        {
            SetIslandPower(true, persist: true, showWakeHud: true);
            return;
        }
        TriggerHotkeyToggle();
    }

    public void ToggleIslandPower()
    {
        SetIslandPower(!_isIslandEnabled, persist: true, showWakeHud: !_isIslandEnabled);
    }

    public void SetIslandPower(bool enabled, bool persist = true, bool showWakeHud = false)
    {
        _isIslandEnabled = enabled;

        if (!enabled)
        {
            _tactile.Play(TactileCue.Collapse);
            _hoverExpandTimer.Stop();
            _hoverLeaveTimer.Stop();
            _fastTimer.Stop();
            _secondTimer.Stop();
            _btTimer.Stop();
            _longPressTimer?.Stop();
            StopRenderLoop();
            if (_isEqRunning)
            {
                _eqStoryboard?.Stop(this);
                _isEqRunning = false;
            }
            ReleaseNoteFocus();
            _state.Collapse();
            Visibility = Visibility.Collapsed;
            if (persist)
            {
                SaveSettings();
            }
            PowerStateChanged?.Invoke(false);
            Win32Interop.TrimWorkingSet();
            return;
        }

        _tempHideUntilUtc = null;
        _state.SetFullscreen(false);
        _tactile.Play(TactileCue.Expand);
        Visibility = Visibility.Visible;

        if (showWakeHud)
        {
            _customToolHudColor = WpfColor.FromRgb(52, 211, 153);
            if (_state.TriggerHud(HudKind.Tool, "Đã BẬT Dynamic Island", "Ctrl+Shift+D để tắt", 1.0, 1.7))
            {
                UpdateHudVisuals();
            }
        }
        else
        {
            _state.Collapse();
        }

        ApplyWindowPosition();
        ApplyModeVisuals();
        UpdateClockAndBatteryUi();
        _lastClipSeq = Win32Interop.GetClipboardSequenceNumber();

        _fastTimer.Start();
        _secondTimer.Start();
        _btTimer.Start();
        SyncRenderLoop();

        if (persist)
        {
            SaveSettings();
        }
        PowerStateChanged?.Invoke(true);

        _ = RefreshMediaAsync();
        _ = RefreshBluetoothAsync(allowHud: false);
    }

    public void ToggleStartupWithWindows()
    {
        _tactile.Play(TactileCue.Toggle);
        var exePath = Environment.ProcessPath ?? Path.Combine(AppContext.BaseDirectory, "DynamicIsland.exe");
        var next = !StartupRegistryService.IsEnabled();
        StartupRegistryService.SetEnabled(next, exePath);
        UpdateQuickLaunchButtonsUi();

        if (_state.Mode != IslandMode.Expanded)
        {
            _customToolHudColor = next ? WpfColor.FromRgb(52, 211, 153) : null;
            if (_state.TriggerHud(HudKind.Tool, next ? "Tự mở cùng máy: BẬT" : "Tự mở cùng máy: TẮT", next ? "Windows" : "Thủ công", next ? 1.0 : 0.0, 1.8))
            {
                UpdateHudVisuals();
                ApplyModeVisuals();
            }
        }
    }

    public void ToggleDesktopShortcut()
    {
        _tactile.Play(TactileCue.Toggle);
        var exePath = Environment.ProcessPath ?? Path.Combine(AppContext.BaseDirectory, "DynamicIsland.exe");
        var next = !ShortcutService.HasDesktopShortcut();
        ShortcutService.SetDesktopAndStartShortcuts(next, exePath, _dataDir);
        UpdateQuickLaunchButtonsUi();

        if (_state.Mode != IslandMode.Expanded)
        {
            _customToolHudColor = next ? WpfColor.FromRgb(56, 189, 248) : null;
            if (_state.TriggerHud(HudKind.Tool, next ? "Đã tạo nút Bật/Tắt" : "Đã gỡ nút Màn hình", next ? "Desktop" : "Đã xóa", next ? 1.0 : 0.0, 2.0))
            {
                UpdateHudVisuals();
                ApplyModeVisuals();
            }
        }
    }

    private void UpdateQuickLaunchButtonsUi()
    {
        var secondaryFg = ResBrush("SecondaryTextBrush", BrushChipText);
        var cardFill = ResBrush("CardFillBrush", BrushChipBg);
        var cardBorder = ResBrush("CardBorderBrush", BrushChipBorder);

        var startupOn = StartupRegistryService.IsEnabled();
        StartupToggleBtn.Background = startupOn ? BrushMintBg : cardFill;
        StartupToggleBtn.BorderBrush = startupOn ? BrushMintBorder : cardBorder;
        StartupToggleText.Foreground = startupOn
            ? (_isLightSkin ? BrushLightTextMint : BrushTextMint)
            : secondaryFg;
        StartupToggleIcon.Stroke = startupOn
            ? (_isLightSkin ? BrushLightTextMint : BrushTextMint)
            : secondaryFg;
        StartupToggleText.Text = startupOn ? "Tự mở: BẬT" : "Mở cùng máy";

        var shortcutOn = ShortcutService.HasDesktopShortcut();
        DesktopShortcutBtn.Background = shortcutOn ? BrushSkyBg : cardFill;
        DesktopShortcutBtn.BorderBrush = shortcutOn ? BrushSkyBorder : cardBorder;
        DesktopShortcutText.Foreground = shortcutOn
            ? (_isLightSkin ? BrushLightTextSky : BrushTextSky)
            : secondaryFg;
        DesktopShortcutIcon.Stroke = shortcutOn
            ? (_isLightSkin ? BrushLightTextSky : BrushTextSky)
            : FreezeBrush(WpfColor.FromRgb(56, 189, 248));
        DesktopShortcutText.Text = shortcutOn ? "Đã ra màn" : "Nút Bật/Tắt";
    }

    private void StartupToggleBtn_Click(object sender, RoutedEventArgs e)
    {
        ToggleStartupWithWindows();
    }

    private void DesktopShortcutBtn_Click(object sender, RoutedEventArgs e)
    {
        ToggleDesktopShortcut();
    }

    public void SetGlassSkin(GlassSkin skin, bool persist = true)
    {
        _currentSkin = skin;
        var pal = GlassSkinCatalog.GetPalette(skin);
        _isLightSkin = pal.IsLight;

        var pillBg = new LinearGradientBrush(
            ArgbToColor(pal.PillTopArgb),
            ArgbToColor(pal.PillBottomArgb),
            new WpfPoint(0, 0),
            new WpfPoint(0, 1));
        pillBg.Freeze();
        Resources["PillBgBrush"] = pillBg;

        var rimTop = ArgbToColor(pal.RimHighlightArgb);
        var rimSheen = new LinearGradientBrush(
            rimTop,
            WpfColor.FromArgb(0, rimTop.R, rimTop.G, rimTop.B),
            new WpfPoint(0, 0),
            new WpfPoint(0, 1));
        rimSheen.Freeze();
        Resources["RimSheenBrush"] = rimSheen;

        Resources["CardFillBrush"] = FreezeBrush(ArgbToColor(pal.CardFillArgb));
        Resources["CardBorderBrush"] = FreezeBrush(ArgbToColor(pal.CardBorderArgb));
        Resources["PrimaryTextBrush"] = FreezeBrush(ArgbToColor(pal.PrimaryTextArgb));
        Resources["SecondaryTextBrush"] = FreezeBrush(ArgbToColor(pal.SecondaryTextArgb));
        Resources["MutedTextBrush"] = FreezeBrush(ArgbToColor(pal.MutedTextArgb));

        if (pal.IsLight)
        {
            Resources["HoverFillBrush"] = FreezeBrush(WpfColor.FromArgb(0x1E, 0x0F, 0x17, 0x2A));
            Resources["HoverBorderBrush"] = FreezeBrush(WpfColor.FromArgb(0x36, 0x0F, 0x17, 0x2A));
            Resources["TrackWellBrush"] = FreezeBrush(WpfColor.FromArgb(0x28, 0x0F, 0x17, 0x2A));
            Resources["TabActiveFillBrush"] = FreezeBrush(WpfColor.FromArgb(0xE8, 0xFF, 0xFF, 0xFF));
            Resources["TabActiveBorderBrush"] = FreezeBrush(WpfColor.FromArgb(0x32, 0x0F, 0x17, 0x2A));
            Resources["HeroFillBrush"] = FreezeBrush(WpfColor.FromRgb(0x0F, 0x17, 0x2A));
            Resources["HeroHoverBrush"] = FreezeBrush(WpfColor.FromRgb(0x1E, 0x29, 0x3B));
            Resources["HeroBorderBrush"] = FreezeBrush(WpfColor.FromArgb(0x40, 0x0F, 0x17, 0x2A));
            Resources["HeroGlyphBrush"] = FreezeBrush(WpfColor.FromRgb(0xF8, 0xFA, 0xFC));
            Resources["GestureBarBrush"] = FreezeBrush(WpfColor.FromArgb(0x55, 0x33, 0x41, 0x55));
        }
        else
        {
            Resources["HoverFillBrush"] = FreezeBrush(WpfColor.FromArgb(0x26, 0xFF, 0xFF, 0xFF));
            Resources["HoverBorderBrush"] = FreezeBrush(WpfColor.FromArgb(0x38, 0xFF, 0xFF, 0xFF));
            Resources["TrackWellBrush"] = FreezeBrush(WpfColor.FromArgb(0x26, 0xFF, 0xFF, 0xFF));
            Resources["TabActiveFillBrush"] = FreezeBrush(WpfColor.FromArgb(0x2C, 0xFF, 0xFF, 0xFF));
            Resources["TabActiveBorderBrush"] = FreezeBrush(WpfColor.FromArgb(0x3A, 0xFF, 0xFF, 0xFF));
            Resources["HeroFillBrush"] = FreezeBrush(WpfColor.FromRgb(0xF8, 0xFA, 0xFC));
            Resources["HeroHoverBrush"] = FreezeBrush(WpfColor.FromRgb(0xE2, 0xE8, 0xF0));
            Resources["HeroBorderBrush"] = FreezeBrush(WpfColor.FromArgb(0x40, 0xFF, 0xFF, 0xFF));
            Resources["HeroGlyphBrush"] = FreezeBrush(WpfColor.FromRgb(0x09, 0x0D, 0x16));
            Resources["GestureBarBrush"] = FreezeBrush(WpfColor.FromArgb(0x50, 0xFF, 0xFF, 0xFF));
        }

        CompactBatteryGauge.SetLightMode(pal.IsLight);
        MusicBatteryGauge.SetLightMode(pal.IsLight);
        FocusBatteryGauge.SetLightMode(pal.IsLight);

        SkinCycleBtn.ToolTip = $"Giao diện vỏ: {GlassSkinCatalog.GetDisplayName(skin)} (bấm để đổi)";
        SkinCycleIcon.Stroke = FreezeBrush(skin switch
        {
            GlassSkin.Obsidian => WpfColor.FromRgb(56, 189, 248),
            GlassSkin.FrostedGraphite => WpfColor.FromRgb(203, 213, 225),
            GlassSkin.AuroraMidnight => WpfColor.FromRgb(165, 180, 252),
            GlassSkin.CrystalDaylight => WpfColor.FromRgb(2, 132, 199),
            _ => WpfColor.FromRgb(56, 189, 248)
        });

        _lastOrbKey = string.Empty;
        ApplyBorderPalette();
        UpdateCompactSummary();
        UpdateClockAndBatteryUi();
        UpdateBluetoothListUi();
        UpdatePomodoroUi();
        RebuildShelfUi();
        RebuildClipboardUi();
        UpdateKeepAwakeUi();
        UpdateQuickLaunchButtonsUi();
        UpdateTabHighlight();
        if (_state.Mode == IslandMode.Expanded && _state.ActiveTab == ExpandedTab.Focus)
        {
            UpdateSystemStatsUi();
        }

        if (persist)
        {
            SaveSettings();
        }
    }

    private void ApplyTouchComfortMetrics(bool animate = true)
    {
        var comfort = _touchComfortMode;
        var orbSize = comfort ? 23.0 : 19.0;
        CompactOrbHost.Width = orbSize;
        CompactOrbHost.Height = orbSize;
        CompactOrb.Width = orbSize;
        CompactOrb.Height = orbSize;
        CompactThumbCircle.Width = orbSize;
        CompactThumbCircle.Height = orbSize;
        CompactTitleText.FontSize = comfort ? 12.5 : 11.5;

        HeroPlayPauseBtn.Width = comfort ? 44 : 38;
        HeroPlayPauseBtn.Height = comfort ? 44 : 38;
        PrevTrackBtn.Width = comfort ? 36 : 32;
        PrevTrackBtn.Height = comfort ? 36 : 32;
        NextTrackBtn.Width = comfort ? 36 : 32;
        NextTrackBtn.Height = comfort ? 36 : 32;

        HeaderCollapseBtn.Width = comfort ? 27 : 23;
        HeaderCollapseBtn.Height = comfort ? 27 : 23;
        QuitBtn.Width = comfort ? 27 : 23;
        QuitBtn.Height = comfort ? 27 : 23;
        SkinCycleBtn.Width = comfort ? 29 : 25;
        SkinCycleBtn.Height = comfort ? 26 : 23;
        BorderCycleBtn.Width = comfort ? 29 : 25;
        BorderCycleBtn.Height = comfort ? 26 : 23;

        KeepAwakeBtn.Height = comfort ? 30 : 26;
        ColorPickBtn.Height = comfort ? 30 : 26;
        StartupToggleBtn.Height = comfort ? 30 : 26;
        DesktopShortcutBtn.Height = comfort ? 30 : 26;
        FocusSnipBtn.Height = comfort ? 34 : 29;
        FocusBtBtn.Height = comfort ? 34 : 29;

        if (!animate)
        {
            Width = _state.Mode == IslandMode.Expanded ? EffectiveExpandedWinW : EffectiveCompactWinW;
            Height = _state.Mode == IslandMode.Expanded ? EffectiveExpandedWinH : EffectiveCompactWinH;
            IslandPill.Width = _state.Mode == IslandMode.Expanded ? EffectiveExpandedW : EffectiveCompactW;
            IslandPill.Height = _state.Mode == IslandMode.Expanded ? EffectiveExpandedH : EffectiveCompactH;
            var r = _state.Mode == IslandMode.Expanded ? EffectiveExpandedR : EffectiveCompactR;
            IslandPill.CornerRadius = new CornerRadius(r);
            ApplyWindowPosition();
            ApplyExactInnerClip(IslandPill.Width, IslandPill.Height, r);
        }
        else
        {
            ApplyModeVisuals();
        }

        UpdateSlidingTabIndicator(animate);
    }

    private void UpdateSlidingTabIndicator(bool animate = true)
    {
        var targetBtn = _state.ActiveTab switch
        {
            ExpandedTab.Music => TabMusicBtn,
            ExpandedTab.Shelf => TabShelfBtn,
            ExpandedTab.Focus => TabFocusBtn,
            _ => TabToolsBtn
        };

        void ApplyCapsule()
        {
            if (targetBtn.ActualWidth <= 1 || TabButtonsPanel.ActualWidth <= 1) return;
            var offset = targetBtn.TranslatePoint(new WpfPoint(0, 0), TabButtonsPanel).X;
            var width = targetBtn.ActualWidth;

            if (!animate || _state.Mode != IslandMode.Expanded)
            {
                TabIndicatorTranslate.BeginAnimation(TranslateTransform.XProperty, null);
                TabIndicatorTranslate.X = offset;
                TabIndicatorCapsule.Width = width;
                return;
            }

            // Snap capsule width directly and animate TranslateTransform.X only (zero layout invalidation!)
            TabIndicatorCapsule.Width = width;
            var ease = new CubicEase { EasingMode = EasingMode.EaseOut };
            var dur = TimeSpan.FromMilliseconds(165);
            TabIndicatorTranslate.BeginAnimation(TranslateTransform.XProperty, new DoubleAnimation(offset, dur) { EasingFunction = ease });
        }

        if (targetBtn.ActualWidth <= 1)
        {
            Dispatcher.InvokeAsync(ApplyCapsule, DispatcherPriority.Loaded);
        }
        else
        {
            ApplyCapsule();
        }
    }

    private void SkinCycleBtn_Click(object sender, RoutedEventArgs e)
    {
        _tactile.Play(TactileCue.Toggle);
        RippleOverlay.TriggerRipple(SkinCycleBtn.TranslatePoint(new WpfPoint(12, 11), PillInner), _currentAccent, 42);
        SetGlassSkin(GlassSkinCatalog.NextSkin(_currentSkin));
        SyncRenderLoop();
    }

    private void GestureHandleHitZone_MouseLeftButtonUp(object sender, MouseButtonEventArgs e)
    {
        e.Handled = true;
        _tactile.Play(TactileCue.Collapse);
        RippleOverlay.TriggerRipple(e.GetPosition(PillInner), _currentAccent, 40);
        _hoverExpandTimer.Stop();
        ReleaseNoteFocus();
        _state.Collapse();
        ApplyModeVisuals();
    }

    // --- Interactive Media Touch-Scrubbing Bar ---
    private void MusicScrubHitBar_MouseEnter(object sender, MouseEventArgs e)
    {
        if (!_lastMedia.HasMedia) return;
        MusicTrackHost.Height = 6.5;
        MusicTrackWell.CornerRadius = new CornerRadius(3.25);
        MusicProgressBar.CornerRadius = new CornerRadius(3.25);
        MusicScrubThumb.Opacity = 1.0;
        SyncScrubThumbPosition(_isScrubbingMedia ? _scrubRatio : _lastMedia.Progress);
    }

    private void MusicScrubHitBar_MouseLeave(object sender, MouseEventArgs e)
    {
        if (_isScrubbingMedia) return;
        ResetScrubBarVisual();
    }

    private void MusicScrubHitBar_MouseLeftButtonDown(object sender, MouseButtonEventArgs e)
    {
        if (!_lastMedia.HasMedia || !_lastMedia.CanSeek) return;
        e.Handled = true;
        _isScrubbingMedia = true;
        MusicScrubHitBar.CaptureMouse();
        _tactile.Play(TactileCue.Tap);
        UpdateScrubFromPoint(e.GetPosition(MusicScrubHitBar).X);
    }

    private void MusicScrubHitBar_MouseMove(object sender, MouseEventArgs e)
    {
        if (!_isScrubbingMedia) return;
        if (e.LeftButton != MouseButtonState.Pressed)
        {
            _isScrubbingMedia = false;
            MusicScrubHitBar.ReleaseMouseCapture();
            ResetScrubBarVisual();
            return;
        }
        UpdateScrubFromPoint(e.GetPosition(MusicScrubHitBar).X);
    }

    private async void MusicScrubHitBar_MouseLeftButtonUp(object sender, MouseButtonEventArgs e)
    {
        if (!_isScrubbingMedia) return;
        e.Handled = true;
        UpdateScrubFromPoint(e.GetPosition(MusicScrubHitBar).X);
        var targetRatio = _scrubRatio;
        _isScrubbingMedia = false;
        MusicScrubHitBar.ReleaseMouseCapture();
        if (!MusicScrubHitBar.IsMouseOver)
        {
            ResetScrubBarVisual();
        }

        _ = await _media.SeekToRatioAsync(targetRatio);
        await RefreshMediaAsync();
    }

    private void MusicScrubHitBar_SizeChanged(object sender, SizeChangedEventArgs e)
    {
        if (!_isScrubbingMedia)
        {
            SyncScrubThumbPosition(_lastMedia.Progress);
        }
    }

    private void UpdateScrubFromPoint(double localX)
    {
        var trackW = Math.Max(1.0, MusicScrubHitBar.ActualWidth);
        _scrubRatio = Math.Clamp(localX / trackW, 0.0, 1.0);
        MusicProgressBar.Width = Math.Round(_scrubRatio * trackW);
        SyncScrubThumbPosition(_scrubRatio);
    }

    private void SyncScrubThumbPosition(double ratio01)
    {
        var trackW = MusicTrackHost.ActualWidth > 10 ? MusicTrackHost.ActualWidth : 292.0;
        var clamped = Math.Clamp(ratio01, 0.0, 1.0);
        if (!_isScrubbingMedia)
        {
            MusicProgressBar.Width = Math.Round(clamped * trackW);
        }
        Canvas.SetLeft(MusicScrubThumb, clamped * trackW - 5.5);
    }

    private void ResetScrubBarVisual()
    {
        MusicTrackHost.Height = 4.5;
        MusicTrackWell.CornerRadius = new CornerRadius(2.25);
        MusicProgressBar.CornerRadius = new CornerRadius(2.25);
        MusicScrubThumb.Opacity = 0.0;
    }

    // --- Unified Multi-Gesture Engine (Touch, Pen, Mouse Swipe, Long-Press & Wheel) ---
    private void LongPressTimer_Tick(object? sender, EventArgs e)
    {
        _longPressTimer?.Stop();
        if (!_isPillPointerDown || _isDraggingPill) return;

        _longPressFired = true;
        _isPillPointerDown = false;
        if (IslandPill.IsMouseCaptured) IslandPill.ReleaseMouseCapture();

        _tactile.Play(TactileCue.Toggle);
        RippleOverlay.TriggerRipple(_gestureStartLocalPt, _currentAccent, 56);
        SyncRenderLoop();
        ContextMenuRequested?.Invoke();
    }

    private void BeginUnifiedPointerGesture(WpfPoint localPt)
    {
        var dpi = VisualTreeHelper.GetDpi(this);
        var screenPt = Win32Interop.GetCursorPoint();
        _gestureStartScreenX = screenPt.X / dpi.DpiScaleX;
        _gestureStartScreenY = screenPt.Y / dpi.DpiScaleY;
        _pillDragStartScreenX = _gestureStartScreenX;
        _pillDragStartLeft = Left;
        _gestureStartLocalPt = localPt;
        _gestureDownTickMs = Environment.TickCount64;
        _isPillPointerDown = true;
        _isDraggingPill = false;
        _longPressFired = false;

        _longPressTimer?.Stop();
        _longPressTimer?.Start();
    }

    private void UpdateUnifiedPointerGesture()
    {
        if (!_isPillPointerDown) return;

        var dpi = VisualTreeHelper.GetDpi(this);
        var screenPt = Win32Interop.GetCursorPoint();
        var dxDip = screenPt.X / dpi.DpiScaleX - _gestureStartScreenX;
        var dyDip = screenPt.Y / dpi.DpiScaleY - _gestureStartScreenY;

        if (dxDip * dxDip + dyDip * dyDip >= 81.0)
        {
            _longPressTimer?.Stop();
        }

        if (_state.Mode == IslandMode.Compact && !_isDraggingPill && Math.Abs(dxDip) >= 8.0 && Math.Abs(dxDip) >= Math.Abs(dyDip))
        {
            _isDraggingPill = true;
            _longPressTimer?.Stop();
            _hoverExpandTimer.Stop();
            IslandPill.CaptureMouse();
        }

        if (_isDraggingPill)
        {
            var screenW = SystemParameters.PrimaryScreenWidth;
            var maxOffset = Math.Max(0.0, (screenW - EffectiveExpandedW) / 2.0 - 8.0);
            var targetLeft = _pillDragStartLeft + dxDip;
            _horizontalOffsetPx = Math.Clamp(targetLeft - (screenW - Width) / 2.0, -maxOffset, maxOffset);
            var newLeftDip = Math.Round((screenW - Width) / 2.0 + _horizontalOffsetPx);
            Win32Interop.MoveWindowFast(_hwnd, (int)Math.Round(newLeftDip * dpi.DpiScaleX), 0);
        }
    }

    private bool CompleteUnifiedPointerGesture(WpfPoint releaseLocalPt)
    {
        _longPressTimer?.Stop();

        if (_longPressFired)
        {
            _longPressFired = false;
            _isPillPointerDown = false;
            return true;
        }

        if (_isDraggingPill)
        {
            if (IslandPill.IsMouseCaptured) IslandPill.ReleaseMouseCapture();
            _isDraggingPill = false;
            _isPillPointerDown = false;
            var screenW = SystemParameters.PrimaryScreenWidth;
            Left = Math.Round((screenW - Width) / 2.0 + _horizontalOffsetPx);
            SaveSettings();
            return true;
        }

        if (!_isPillPointerDown) return false;
        _isPillPointerDown = false;

        var dpi = VisualTreeHelper.GetDpi(this);
        var screenPt = Win32Interop.GetCursorPoint();
        var dxDip = screenPt.X / dpi.DpiScaleX - _gestureStartScreenX;
        var dyDip = screenPt.Y / dpi.DpiScaleY - _gestureStartScreenY;
        var elapsedMs = Math.Max(1.0, Environment.TickCount64 - _gestureDownTickMs);

        var gesture = TouchGestureRecognizer.Classify(
            dxDip,
            dyDip,
            elapsedMs,
            isCompactMode: _state.Mode == IslandMode.Compact);

        switch (gesture)
        {
            case IslandGesture.LongPress:
                _tactile.Play(TactileCue.Toggle);
                RippleOverlay.TriggerRipple(releaseLocalPt, _currentAccent, 56);
                SyncRenderLoop();
                ContextMenuRequested?.Invoke();
                return true;

            case IslandGesture.Tap:
            case IslandGesture.SwipeDown:
                if (_state.Mode != IslandMode.Expanded && !_state.IsFullscreenHidden)
                {
                    _hoverExpandTimer.Stop();
                    _tactile.Play(TactileCue.Expand);
                    RippleOverlay.TriggerRipple(releaseLocalPt, _currentAccent, 54);
                    _state.Expand();
                    ApplyModeVisuals();
                    return true;
                }
                break;

            case IslandGesture.SwipeUp:
                if (_state.Mode == IslandMode.Expanded)
                {
                    _hoverExpandTimer.Stop();
                    ReleaseNoteFocus();
                    _tactile.Play(TactileCue.Collapse);
                    RippleOverlay.TriggerSwipeStreak(_gestureStartLocalPt, releaseLocalPt, _currentAccent);
                    _state.Collapse();
                    ApplyModeVisuals();
                    return true;
                }
                break;

            case IslandGesture.SwipeLeft:
                if (_state.Mode == IslandMode.Expanded)
                {
                    ReleaseNoteFocus();
                    _tactile.Play(TactileCue.SwipeTab);
                    RippleOverlay.TriggerSwipeStreak(_gestureStartLocalPt, releaseLocalPt, _currentAccent);
                    var next = _state.NextTab();
                    OnSwipedToTab(next, slideDir: 1);
                    SyncRenderLoop();
                    return true;
                }
                break;

            case IslandGesture.SwipeRight:
                if (_state.Mode == IslandMode.Expanded)
                {
                    ReleaseNoteFocus();
                    _tactile.Play(TactileCue.SwipeTab);
                    RippleOverlay.TriggerSwipeStreak(_gestureStartLocalPt, releaseLocalPt, _currentAccent);
                    var prev = _state.PreviousTab();
                    OnSwipedToTab(prev, slideDir: -1);
                    SyncRenderLoop();
                    return true;
                }
                break;
        }

        return false;
    }

    private async void OnSwipedToTab(ExpandedTab tab, int slideDir)
    {
        if (tab == ExpandedTab.Shelf)
        {
            _shelf.PruneMissing();
            _shelf.SaveToFile(_shelfJsonPath);
            RebuildShelfUi();
        }
        if (tab == ExpandedTab.Tools)
        {
            UpdateQuickLaunchButtonsUi();
        }
        UpdateTabHighlight(slideDir);
        if (tab == ExpandedTab.Focus)
        {
            UpdateSystemStatsUi();
            await RefreshBluetoothAsync(allowHud: false);
        }
    }

    private void IslandPill_PreviewTouchDown(object sender, TouchEventArgs e)
    {
        _lastTouchEventTick = Environment.TickCount64;
        if (IsInteractiveControl(e.OriginalSource as DependencyObject, IslandPill))
        {
            _isPillPointerDown = false;
            return;
        }
        BeginUnifiedPointerGesture(e.GetTouchPoint(PillInner).Position);
    }

    private void IslandPill_PreviewTouchMove(object sender, TouchEventArgs e)
    {
        _lastTouchEventTick = Environment.TickCount64;
        if (!_isPillPointerDown) return;
        UpdateUnifiedPointerGesture();
    }

    private void IslandPill_PreviewTouchUp(object sender, TouchEventArgs e)
    {
        _lastTouchEventTick = Environment.TickCount64;
        if (CompleteUnifiedPointerGesture(e.GetTouchPoint(PillInner).Position))
        {
            e.Handled = true;
        }
    }

    private void IslandPill_PreviewMouseWheel(object sender, MouseWheelEventArgs e)
    {
        if (e.Delta == 0) return;

        // Let scrollable lists & QuickNoteBox handle normal wheel scroll
        if (QuickNoteBox.IsKeyboardFocusWithin && QuickNoteBox.IsMouseOver) return;
        if (_state.Mode == IslandMode.Expanded && _state.ActiveTab == ExpandedTab.Shelf && ShelfScroll.Visibility == Visibility.Visible && ShelfScroll.IsMouseOver) return;
        if (_state.Mode == IslandMode.Expanded && _state.ActiveTab == ExpandedTab.Tools && ClipScroll.Visibility == Visibility.Visible && ClipScroll.IsMouseOver) return;

        // Shift + Wheel in Expanded mode switches tabs
        if (_state.Mode == IslandMode.Expanded && (Keyboard.Modifiers & ModifierKeys.Shift) != 0)
        {
            e.Handled = true;
            ReleaseNoteFocus();
            _tactile.Play(TactileCue.SwipeTab);
            var tab = e.Delta < 0 ? _state.NextTab() : _state.PreviousTab();
            OnSwipedToTab(tab, e.Delta < 0 ? 1 : -1);
            return;
        }

        // Wheel over Compact pill, HUD, or Music tab adjusts system volume +/-4% with zero UI-thread COM block
        if (_state.Mode == IslandMode.Compact || _state.Mode == IslandMode.Hud || _state.ActiveTab == ExpandedTab.Music)
        {
            e.Handled = true;
            var cur = _lastVolume >= 0 ? _lastVolume : 50;
            var next = Math.Clamp(cur + (e.Delta > 0 ? 4 : -4), 0, 100);
            _lastVolume = next;
            _lastMuted = false;
            UpdateVolumeUi(next, false);
            _ = Task.Run(() => _audio.SetVolumePercent(next));

            if (_state.Mode != IslandMode.Expanded)
            {
                var valTxt = $"{next}%";
                if (_state.TriggerHud(HudKind.Volume, "Âm lượng", valTxt, next / 100.0, 1.6))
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
    }

    private WpfBrush ResBrush(string key, WpfBrush fallback)
        => Resources[key] as WpfBrush ?? fallback;

    private static WpfColor ArgbToColor(uint argb)
        => WpfColor.FromArgb(
            (byte)((argb >> 24) & 0xFF),
            (byte)((argb >> 16) & 0xFF),
            (byte)((argb >> 8) & 0xFF),
            (byte)(argb & 0xFF));
}
