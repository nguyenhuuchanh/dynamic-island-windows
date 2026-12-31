using DynamicIsland.Core;

var passed = 0;
var failed = 0;

void Assert(bool condition, string name)
{
    if (condition)
    {
        passed++;
        Console.WriteLine($"[PASS] {name}");
    }
    else
    {
        failed++;
        Console.Error.WriteLine($"[FAIL] {name}");
    }
}

// 1. PomodoroEngine tests
{
    var p = new PomodoroEngine(25, "Học 25p");
    Assert(p.TotalSeconds == 1500 && p.RemainingSeconds == 1500, "Pomodoro default 25m");
    Assert(p.FormattedTime == "25:00" && !p.IsRunning, "Pomodoro initial format & paused");
    Assert(!p.TickOneSecond(), "Pomodoro ignores tick when paused");

    p.SetPreset(1, "Nhanh 1p", isBreak: false);
    Assert(p.FormattedTime == "01:00" && p.PresetLabel == "Nhanh 1p", "Pomodoro SetPreset");
    p.Start();
    for (var i = 0; i < 59; i++)
    {
        Assert(!p.TickOneSecond(), $"Pomodoro does not finish at tick {i + 1}");
    }
    Assert(p.FormattedTime == "00:01" && p.Progress > 0.98, "Pomodoro progress near end");
    Assert(p.TickOneSecond(), "Pomodoro returns true on exact completion");
    Assert(!p.IsRunning && p.RemainingSeconds == 0 && p.SessionCount == 1, "Pomodoro increments session count");

    p.SetPreset(1, "Nghỉ 1p", isBreak: true);
    p.Start();
    for (var i = 0; i < 60; i++) p.TickOneSecond();
    Assert(p.SessionCount == 1, "Pomodoro break preset does not increment session count");

    p.Reset();
    Assert(p.RemainingSeconds == 60 && !p.IsRunning, "Pomodoro Reset restores duration");
    p.Toggle();
    Assert(p.IsRunning, "Pomodoro Toggle starts");
    p.Toggle();
    Assert(!p.IsRunning, "Pomodoro Toggle pauses");
}

// 2. FileShelfStore tests
{
    var store = new FileShelfStore();
    var existing = new HashSet<string>(StringComparer.OrdinalIgnoreCase)
    {
        @"C:\tmp\a.pdf", @"C:\tmp\b.png", @"C:\tmp\c.docx", @"C:\tmp\d.txt",
        @"C:\tmp\e.zip", @"C:\tmp\f.pptx", @"C:\tmp\g.xlsx", @"C:\tmp\h.mp3", @"C:\tmp\i.wav"
    };
    bool Exists(string path) => existing.Contains(path);
    long Size(string path) => 2048;

    var added = store.AddFiles(new[]
    {
        @"C:\tmp\a.pdf",
        @"C:\tmp\A.PDF", // case-insensitive dup
        @"C:\tmp\missing.pdf",
        @"   ",
        @"C:\tmp\b.png"
    }, Exists, Size);
    Assert(added == 2 && store.Items.Count == 2, "FileShelf deduplicates case-insensitively and ignores missing/blank");
    Assert(store.Items[0].Extension == "pdf" && store.Items[0].FormattedSize == "2 KB", "FileShelf metadata & size");

    var moreAdded = store.AddFiles(new[]
    {
        @"C:\tmp\c.docx", @"C:\tmp\d.txt", @"C:\tmp\e.zip",
        @"C:\tmp\f.pptx", @"C:\tmp\g.xlsx", @"C:\tmp\h.mp3", @"C:\tmp\i.wav"
    }, Exists, Size);
    Assert(moreAdded == 6 && store.Items.Count == FileShelfStore.MaxItems, "FileShelf caps strictly at 8 items");

    var tempDir = Path.Combine(Path.GetTempPath(), "di_shelf_test_" + Guid.NewGuid().ToString("N"));
    Directory.CreateDirectory(tempDir);
    var jsonPath = Path.Combine(tempDir, "shelf.json");
    try
    {
        store.SaveToFile(jsonPath);
        existing.Remove(@"C:\tmp\b.png"); // simulate user deleting file
        var reloaded = new FileShelfStore();
        reloaded.LoadFromFile(jsonPath, Exists);
        Assert(reloaded.Items.Count == 7 && reloaded.Items.All(i => !i.FileName.Equals("b.png", StringComparison.OrdinalIgnoreCase)),
            "FileShelf prunes missing files on reload");

        File.WriteAllText(jsonPath, "{not-valid-json!!");
        reloaded.LoadFromFile(jsonPath, Exists);
        Assert(reloaded.Items.Count == 0, "FileShelf recovers cleanly from corrupt JSON");
    }
    finally
    {
        try { Directory.Delete(tempDir, recursive: true); } catch { }
    }

    Assert(store.Remove(@"C:\tmp\A.PDF") && store.Items.Count == 7, "FileShelf Remove is case-insensitive");
    store.Clear();
    Assert(store.Items.Count == 0, "FileShelf Clear empties store");
}

// 3. IslandStateMachine tests
{
    var sm = new IslandStateMachine();
    Assert(sm.Mode == IslandMode.Compact && sm.ActiveTab == ExpandedTab.Music, "StateMachine initial Compact/Music");

    Assert(sm.TriggerHud(HudKind.Volume, "Âm lượng", "70%", 0.7, 2.0), "HUD opens from Compact");
    Assert(sm.Mode == IslandMode.Hud && sm.ActiveHudKind == HudKind.Volume, "StateMachine enters Hud");
    Assert(!sm.Tick(1.0), "HUD stays visible before timeout");
    Assert(sm.Tick(1.0) && sm.Mode == IslandMode.Compact, "HUD auto-collapses to Compact after timeout");

    sm.Expand(ExpandedTab.Shelf);
    Assert(sm.Mode == IslandMode.Expanded && sm.ActiveTab == ExpandedTab.Shelf, "Expand switches to Shelf");
    Assert(!sm.TriggerHud(HudKind.Bluetooth, "L80", "88%", 0.88), "HUD does NOT override Expanded mode");
    Assert(sm.Mode == IslandMode.Expanded, "Mode remains Expanded");

    sm.SelectTab(ExpandedTab.Focus);
    Assert(sm.ActiveTab == ExpandedTab.Focus, "SelectTab updates tab");

    sm.SelectTab(ExpandedTab.Tools);
    Assert(sm.ActiveTab == ExpandedTab.Tools, "SelectTab updates to Tools");

    sm.SetFullscreen(true);
    Assert(sm.IsFullscreenHidden && sm.Mode == IslandMode.Compact, "Fullscreen hides and collapses");
    sm.Expand(ExpandedTab.Music);
    Assert(sm.Mode == IslandMode.Compact, "Expand ignored while fullscreen hidden");
    Assert(!sm.TriggerHud(HudKind.Power, "Sạc", "50%", 0.5), "HUD ignored while fullscreen hidden");

    sm.SetFullscreen(false);
    Assert(!sm.IsFullscreenHidden && sm.Mode == IslandMode.Compact, "Exiting fullscreen restores Compact");
    Assert(sm.TriggerHud(HudKind.Tool, "Đã chấm màu", "#38BDF8", 1.0, 2.0), "HUD accepts HudKind.Tool");
    Assert(sm.ActiveHudKind == HudKind.Tool, "ActiveHudKind equals Tool");
    sm.Collapse();
    sm.ToggleExpand();
    Assert(sm.Mode == IslandMode.Expanded, "ToggleExpand expands");
    sm.ToggleExpand();
    Assert(sm.Mode == IslandMode.Compact, "ToggleExpand collapses");

    sm.SelectTab(ExpandedTab.Music);
    Assert(sm.NextTab() == ExpandedTab.Shelf && sm.Mode == IslandMode.Expanded, "NextTab Music -> Shelf");
    Assert(sm.NextTab() == ExpandedTab.Focus, "NextTab Shelf -> Focus");
    Assert(sm.NextTab() == ExpandedTab.Tools, "NextTab Focus -> Tools");
    Assert(sm.NextTab() == ExpandedTab.Music, "NextTab Tools -> Music");

    Assert(sm.PreviousTab() == ExpandedTab.Tools, "PreviousTab Music -> Tools");
    Assert(sm.PreviousTab() == ExpandedTab.Focus, "PreviousTab Tools -> Focus");
    Assert(sm.PreviousTab() == ExpandedTab.Shelf, "PreviousTab Focus -> Shelf");
    Assert(sm.PreviousTab() == ExpandedTab.Music, "PreviousTab Shelf -> Music");
}

// 4. FullscreenGeometry tests
{
    var monitor = new RectBounds(0, 0, 1920, 1080);
    var maximizedChrome = new RectBounds(-8, -8, 1928, 1032); // stops above 48px taskbar
    var fullscreenVideo = new RectBounds(0, 0, 1920, 1080);
    var nearFullscreen = new RectBounds(1, 0, 1919, 1079);
    var minimized = new RectBounds(-32000, -32000, -31840, -31972);

    Assert(!FullscreenGeometry.IsFullscreenOnMonitor(maximizedChrome, monitor, "Chrome_WidgetWin_1"),
        "Maximized Chrome above taskbar is NOT fullscreen");
    Assert(FullscreenGeometry.IsFullscreenOnMonitor(fullscreenVideo, monitor, "Chrome_WidgetWin_1"),
        "True fullscreen YouTube IS detected");
    Assert(FullscreenGeometry.IsFullscreenOnMonitor(nearFullscreen, monitor, "UnityWndClass"),
        "Borderless game within 2px tolerance IS detected");
    Assert(!FullscreenGeometry.IsFullscreenOnMonitor(fullscreenVideo, monitor, "Progman"),
        "Desktop Progman ignored");
    Assert(!FullscreenGeometry.IsFullscreenOnMonitor(fullscreenVideo, monitor, "WorkerW"),
        "Desktop WorkerW ignored");
    Assert(!FullscreenGeometry.IsFullscreenOnMonitor(fullscreenVideo, monitor, "Shell_TrayWnd"),
        "Taskbar Shell_TrayWnd ignored");
    Assert(!FullscreenGeometry.IsFullscreenOnMonitor(minimized, monitor, "Chrome_WidgetWin_1"),
        "Minimized window ignored");
}

// 5. AmbientSceneEngine tests
{
    var expectedCycle = new[]
    {
        AmbientTheme.CloudWaves,
        AmbientTheme.Snow,
        AmbientTheme.Sakura,
        AmbientTheme.AutumnLeaves,
        AmbientTheme.Sunbeams,
        AmbientTheme.None
    };

    var cur = AmbientTheme.CloudWaves;
    for (var i = 0; i < expectedCycle.Length; i++)
    {
        Assert(cur == expectedCycle[i], $"AmbientTheme cycle step {i} is {expectedCycle[i]}");
        Assert(!string.IsNullOrWhiteSpace(AmbientSceneEngine.GetDisplayName(cur)), $"AmbientTheme {cur} has display name");
        Assert(!string.IsNullOrWhiteSpace(AmbientSceneEngine.GetShortLabel(cur)), $"AmbientTheme {cur} has short label");
        cur = AmbientSceneEngine.NextTheme(cur);
    }
    Assert(cur == AmbientTheme.CloudWaves, "AmbientTheme wraps back to CloudWaves after None");

    var engine = new AmbientSceneEngine();
    var expectedCounts = new Dictionary<AmbientTheme, int>
    {
        [AmbientTheme.CloudWaves] = 10,
        [AmbientTheme.Snow] = 24,
        [AmbientTheme.Sakura] = 18,
        [AmbientTheme.AutumnLeaves] = 16,
        [AmbientTheme.Sunbeams] = 18,
        [AmbientTheme.None] = 0
    };

    foreach (var (theme, expectedCount) in expectedCounts)
    {
        engine.SetTheme(theme, 198, 30);
        Assert(engine.Theme == theme && engine.Particles.Count == expectedCount,
            $"AmbientSceneEngine {theme} spawns {expectedCount} particles");

        var boundsOk = true;
        for (var f = 0; f < 100; f++)
        {
            engine.Step(0.033, 198, 30);
            foreach (var p in engine.Particles)
            {
                if (double.IsNaN(p.X) || double.IsInfinity(p.X) || p.X < 0 || p.X > 198 ||
                    double.IsNaN(p.Y) || double.IsInfinity(p.Y) || p.Y < 0 || p.Y > 30 ||
                    double.IsNaN(p.RotationDeg) || double.IsInfinity(p.RotationDeg))
                {
                    boundsOk = false;
                }
            }
        }
        Assert(boundsOk, $"AmbientSceneEngine {theme} 100 frames at 198x30 stay finite and in bounds");

        boundsOk = true;
        for (var f = 0; f < 100; f++)
        {
            engine.Step(0.033, 424, 182);
            foreach (var p in engine.Particles)
            {
                if (double.IsNaN(p.X) || double.IsInfinity(p.X) || p.X < 0 || p.X > 424 ||
                    double.IsNaN(p.Y) || double.IsInfinity(p.Y) || p.Y < 0 || p.Y > 182 ||
                    double.IsNaN(p.RotationDeg) || double.IsInfinity(p.RotationDeg))
                {
                    boundsOk = false;
                }
            }
        }
        Assert(boundsOk, $"AmbientSceneEngine {theme} 100 frames at 424x182 stay finite and in bounds");
    }
}

// 6. IslandSettingsStore tests
{
    var tempDir = Path.Combine(Path.GetTempPath(), "di_settings_test_" + Guid.NewGuid().ToString("N"));
    Directory.CreateDirectory(tempDir);
    var settingsPath = Path.Combine(tempDir, "settings.json");
    try
    {
        var missing = IslandSettingsStore.Load(settingsPath);
        Assert(missing.Theme == AmbientTheme.CloudWaves &&
               missing.AutoHideFullscreen &&
               missing.BorderStyle == BorderAnimationStyle.AuroraFlow &&
               missing.HorizontalOffsetPx == 0.0 &&
               !missing.HoverToExpand &&
               !missing.EcoMode &&
               missing.Skin == GlassSkin.Obsidian &&
               !missing.TouchComfortMode &&
               missing.TactileSoundEnabled,
            "IslandSettingsStore defaults on missing file");

        var saved = new IslandSettings(AmbientTheme.Sakura, false, BorderAnimationStyle.CometSweep, 280.5, true, true);
        IslandSettingsStore.Save(settingsPath, saved);
        var raw = File.ReadAllText(settingsPath);
        Assert(raw.Contains("\"Sakura\"", StringComparison.Ordinal) &&
               raw.Contains("\"CometSweep\"", StringComparison.Ordinal) &&
               raw.Contains("\"EcoMode\": true", StringComparison.Ordinal),
            "IslandSettingsStore serializes enums and EcoMode");

        var loaded = IslandSettingsStore.Load(settingsPath);
        Assert(loaded == saved, "IslandSettingsStore round-trips 6-arg constructor settings accurately");

        var saved9 = new IslandSettings(
            AmbientTheme.Snow,
            false,
            BorderAnimationStyle.PulseBreath,
            -144.25,
            true,
            true,
            GlassSkin.CrystalDaylight,
            true,
            false);
        IslandSettingsStore.Save(settingsPath, saved9);
        var raw9 = File.ReadAllText(settingsPath);
        Assert(raw9.Contains("\"CrystalDaylight\"", StringComparison.Ordinal) &&
               raw9.Contains("\"TouchComfortMode\": true", StringComparison.Ordinal) &&
               raw9.Contains("\"TactileSoundEnabled\": false", StringComparison.Ordinal),
            "IslandSettingsStore serializes v2 Skin, TouchComfortMode and TactileSoundEnabled");
        var loaded9 = IslandSettingsStore.Load(settingsPath);
        Assert(loaded9 == saved9, "IslandSettingsStore round-trips all 9 settings accurately");

        File.WriteAllText(settingsPath, "{\"Theme\":\"Sakura\",\"AutoHideFullscreen\":false}");
        var legacy = IslandSettingsStore.Load(settingsPath);
        Assert(legacy.Theme == AmbientTheme.Sakura &&
               !legacy.AutoHideFullscreen &&
               legacy.BorderStyle == BorderAnimationStyle.AuroraFlow &&
               legacy.HorizontalOffsetPx == 0.0 &&
               !legacy.HoverToExpand &&
               !legacy.EcoMode &&
               legacy.Skin == GlassSkin.Obsidian &&
               !legacy.TouchComfortMode &&
               legacy.TactileSoundEnabled,
            "IslandSettingsStore upgrades legacy 2-field JSON cleanly");

        File.WriteAllText(settingsPath,
            "{\"Theme\":\"AutumnLeaves\",\"AutoHideFullscreen\":false,\"BorderStyle\":\"Static\",\"HorizontalOffsetPx\":64.0,\"HoverToExpand\":true,\"EcoMode\":true}");
        var legacy6 = IslandSettingsStore.Load(settingsPath);
        Assert(legacy6.Theme == AmbientTheme.AutumnLeaves &&
               !legacy6.AutoHideFullscreen &&
               legacy6.BorderStyle == BorderAnimationStyle.Static &&
               legacy6.HorizontalOffsetPx == 64.0 &&
               legacy6.HoverToExpand &&
               legacy6.EcoMode &&
               legacy6.Skin == GlassSkin.Obsidian &&
               !legacy6.TouchComfortMode &&
               legacy6.TactileSoundEnabled,
            "IslandSettingsStore upgrades legacy 6-field JSON cleanly");

        File.WriteAllText(settingsPath, "{broken-json!!!");
        var recovered = IslandSettingsStore.Load(settingsPath);
        Assert(recovered.Theme == AmbientTheme.CloudWaves &&
               recovered.AutoHideFullscreen &&
               recovered.BorderStyle == BorderAnimationStyle.AuroraFlow,
            "IslandSettingsStore recovers defaults on corrupt JSON");

        File.WriteAllText(settingsPath, "{\"Theme\":\"NoSuchTheme\",\"AutoHideFullscreen\":false}");
        var invalidEnum = IslandSettingsStore.Load(settingsPath);
        Assert(invalidEnum.Theme == AmbientTheme.CloudWaves && invalidEnum.AutoHideFullscreen,
            "IslandSettingsStore recovers defaults on invalid theme enum");

        File.WriteAllText(settingsPath, "{\"Theme\":\"Snow\",\"AutoHideFullscreen\":true,\"BorderStyle\":\"InvalidBorder\"}");
        var invalidBorder = IslandSettingsStore.Load(settingsPath);
        Assert(invalidBorder.Theme == AmbientTheme.CloudWaves &&
               invalidBorder.BorderStyle == BorderAnimationStyle.AuroraFlow,
            "IslandSettingsStore recovers defaults on invalid border enum");

        File.WriteAllText(settingsPath, "{\"Theme\":\"Snow\",\"AutoHideFullscreen\":true,\"BorderStyle\":\"AuroraFlow\",\"Skin\":999}");
        var invalidSkin = IslandSettingsStore.Load(settingsPath);
        Assert(invalidSkin.Theme == AmbientTheme.CloudWaves &&
               invalidSkin.Skin == GlassSkin.Obsidian,
            "IslandSettingsStore recovers defaults on invalid skin enum");
    }
    finally
    {
        try { Directory.Delete(tempDir, recursive: true); } catch { }
    }
}

// 7. BorderAnimationEngine tests
{
    var expectedBorderCycle = new[]
    {
        BorderAnimationStyle.AuroraFlow,
        BorderAnimationStyle.CometSweep,
        BorderAnimationStyle.PulseBreath,
        BorderAnimationStyle.Static
    };

    var curStyle = BorderAnimationStyle.AuroraFlow;
    for (var i = 0; i < expectedBorderCycle.Length; i++)
    {
        Assert(curStyle == expectedBorderCycle[i], $"BorderAnimationStyle cycle step {i} is {expectedBorderCycle[i]}");
        Assert(!string.IsNullOrWhiteSpace(BorderAnimationEngine.GetDisplayName(curStyle)), $"BorderAnimationStyle {curStyle} has display name");
        Assert(!string.IsNullOrWhiteSpace(BorderAnimationEngine.GetShortLabel(curStyle)), $"BorderAnimationStyle {curStyle} has short label");
        curStyle = BorderAnimationEngine.NextStyle(curStyle);
    }
    Assert(curStyle == BorderAnimationStyle.AuroraFlow, "BorderAnimationStyle wraps back to AuroraFlow after Static");

    var borderEngine = new BorderAnimationEngine();
    borderEngine.SetStyle(BorderAnimationStyle.Static);
    var p0 = borderEngine.Phase;
    var a0 = borderEngine.GradientAngleDeg;
    borderEngine.Step(0.033, 1.5);
    Assert(borderEngine.Phase == p0 && borderEngine.GradientAngleDeg == a0 && borderEngine.BreathFactor == 1.0,
        "BorderAnimationEngine Static freezes phase, angle and breath");

    foreach (var style in new[] { BorderAnimationStyle.AuroraFlow, BorderAnimationStyle.CometSweep, BorderAnimationStyle.PulseBreath })
    {
        borderEngine.SetStyle(style);
        var stateOk = true;
        for (var f = 0; f < 120; f++)
        {
            borderEngine.Step(0.033, 1.35);
            if (double.IsNaN(borderEngine.Phase) || double.IsInfinity(borderEngine.Phase) || borderEngine.Phase < 0 || borderEngine.Phase >= 1 ||
                double.IsNaN(borderEngine.GradientAngleDeg) || double.IsInfinity(borderEngine.GradientAngleDeg) || borderEngine.GradientAngleDeg < 0 || borderEngine.GradientAngleDeg >= 360 ||
                double.IsNaN(borderEngine.BreathFactor) || double.IsInfinity(borderEngine.BreathFactor) || borderEngine.BreathFactor < 0.45 || borderEngine.BreathFactor > 1.01)
            {
                stateOk = false;
            }
        }
        Assert(stateOk, $"BorderAnimationEngine {style} 120 frames stay finite and in range");
    }

    foreach (var (w, h, r) in new[] { (198.0, 26.0, 13.0), (440.0, 182.0, 26.0) })
    {
        var perimOk = true;
        for (var i = 0; i < 200; i++)
        {
            var pt = BorderAnimationEngine.SampleRoundedRectPerimeter(i / 200.0, w, h, r);
            if (double.IsNaN(pt.X) || double.IsInfinity(pt.X) || pt.X < 0 || pt.X > w ||
                double.IsNaN(pt.Y) || double.IsInfinity(pt.Y) || pt.Y < 0 || pt.Y > h)
            {
                perimOk = false;
            }
        }
        Assert(perimOk, $"SampleRoundedRectPerimeter {w}x{h} (r={r}) stays finite and inside bounds");

        var straightW = w - 2 * r;
        var straightH = h - 2 * r;
        var arcLen = 0.5 * Math.PI * r;
        var total = 2 * straightW + 2 * straightH + 4 * arcLen;
        var topMid = BorderAnimationEngine.SampleRoundedRectPerimeter((straightW / 2.0) / total, w, h, r);
        var botMid = BorderAnimationEngine.SampleRoundedRectPerimeter((straightW + 2 * arcLen + straightH + straightW / 2.0) / total, w, h, r);
        Assert(Math.Abs(topMid.Y) < 0.01 && Math.Abs(topMid.X - w / 2.0) < 0.01,
            $"SampleRoundedRectPerimeter {w}x{h} top midpoint accurate");
        Assert(Math.Abs(botMid.Y - h) < 0.01 && Math.Abs(botMid.X - w / 2.0) < 0.01,
            $"SampleRoundedRectPerimeter {w}x{h} bottom midpoint accurate");
    }

    // High-FPS time-invariance & 120 FPS stability checks
    var ambient120 = new AmbientSceneEngine();
    ambient120.SetTheme(AmbientTheme.Sakura, 440, 182);
    var fps120Ok = true;
    for (var f = 0; f < 120; f++)
    {
        ambient120.Step(1.0 / 120.0, 440, 182);
        foreach (var p in ambient120.Particles)
        {
            if (double.IsNaN(p.X) || double.IsInfinity(p.X) || p.X < 0 || p.X > 440 ||
                double.IsNaN(p.Y) || double.IsInfinity(p.Y) || p.Y < 0 || p.Y > 182)
            {
                fps120Ok = false;
            }
        }
    }
    Assert(fps120Ok && Math.Abs(ambient120.TimeSec - 1.0) < 0.001,
        "AmbientSceneEngine 120 FPS stepping advances exactly 1.0s and stays in bounds");

    var border120 = new BorderAnimationEngine();
    border120.SetStyle(BorderAnimationStyle.AuroraFlow);
    for (var f = 0; f < 120; f++) border120.Step(1.0 / 120.0, 1.0);

    var border60 = new BorderAnimationEngine();
    border60.SetStyle(BorderAnimationStyle.AuroraFlow);
    for (var f = 0; f < 60; f++) border60.Step(1.0 / 60.0, 1.0);

    Assert(Math.Abs(border120.Phase - border60.Phase) < 0.01 &&
           Math.Abs(border120.GradientAngleDeg - border60.GradientAngleDeg) < 0.01,
        "BorderAnimationEngine speed is FPS-invariant between 60 FPS and 120 FPS");
}

// 8. ClipboardHistoryStore tests
{
    var clip = new ClipboardHistoryStore();
    Assert(!clip.TryPush("   "), "Clipboard ignores blank text");
    Assert(!clip.TryPush("482910"), "Clipboard blocks 6-digit OTP code");
    Assert(!clip.TryPush("sk" + "-1234567890abcdef"), "Clipboard blocks sk- secret prefix");
    Assert(!clip.TryPush("ghp" + "_abcdef1234567890"), "Clipboard blocks ghp_ token prefix");
    Assert(!clip.TryPush("eyJ" + "hbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.abc.def"), "Clipboard blocks JWT prefix");
    Assert(!clip.TryPush("-----BEGIN " + "PRIVATE KEY-----\nMIIE..."), "Clipboard blocks PEM header");
    Assert(!clip.TryPush("aB9cD2eF4gH6iJ8kL0mN2oP4qR6sT8uV"), "Clipboard blocks long random secret token");
    Assert(clip.Items.Count == 0, "Clipboard remains empty after sensitive items");

    Assert(clip.TryPush("Ghi chú bài tập điện tử"), "Clipboard accepts Vietnamese note");
    Assert(clip.TryPush("https://developer.mozilla.org/en-US/docs/Web"), "Clipboard accepts normal URL");
    Assert(clip.TryPush("Ghi chú bài tập điện tử"), "Clipboard moves duplicate to top");
    Assert(clip.Items[0] == "Ghi chú bài tập điện tử" && clip.Items.Count == 2, "Clipboard dedup keeps order and count");

    for (var i = 0; i < 6; i++) clip.TryPush($"Dòng ghi chú số {i}");
    Assert(clip.Items.Count == ClipboardHistoryStore.MaxItems, "Clipboard caps strictly at 6 items");

    clip.IsPaused = true;
    Assert(!clip.TryPush("Mục bị bỏ qua khi tạm dừng"), "Clipboard ignores items when paused");
    clip.IsPaused = false;

    Assert(clip.RemoveAt(0) && clip.Items.Count == 5, "Clipboard RemoveAt works");
    clip.Clear();
    Assert(clip.Items.Count == 0, "Clipboard Clear empties history");
}

// 9. QuickNoteStore tests
{
    var tempDir = Path.Combine(Path.GetTempPath(), "di_note_test_" + Guid.NewGuid().ToString("N"));
    Directory.CreateDirectory(tempDir);
    var notePath = Path.Combine(tempDir, "note.txt");
    try
    {
        Assert(QuickNoteStore.Load(notePath) == string.Empty, "QuickNoteStore returns empty on missing file");

        const string sample = "Bài 3: Mạch khuếch đại thuật toán\nNộp thứ 5";
        QuickNoteStore.Save(notePath, sample);
        Assert(QuickNoteStore.Load(notePath) == sample, "QuickNoteStore round-trips UTF-8 text");

        var oversized = new string('x', QuickNoteStore.MaxLength + 500);
        QuickNoteStore.Save(notePath, oversized);
        Assert(QuickNoteStore.Load(notePath).Length == QuickNoteStore.MaxLength,
            "QuickNoteStore clamps content at MaxLength");
    }
    finally
    {
        try { Directory.Delete(tempDir, recursive: true); } catch { }
    }
}

// 10. GlassSkinCatalog tests
{
    Assert(GlassSkinCatalog.AllSkins.Count == 4 &&
           GlassSkinCatalog.AllSkins[0] == GlassSkin.Obsidian &&
           GlassSkinCatalog.AllSkins[1] == GlassSkin.FrostedGraphite &&
           GlassSkinCatalog.AllSkins[2] == GlassSkin.AuroraMidnight &&
           GlassSkinCatalog.AllSkins[3] == GlassSkin.CrystalDaylight,
        "GlassSkinCatalog.AllSkins lists all 4 skins in enum order");

    var curSkin = GlassSkin.Obsidian;
    for (var i = 0; i < GlassSkinCatalog.AllSkins.Count; i++)
    {
        Assert(curSkin == GlassSkinCatalog.AllSkins[i], $"GlassSkin cycle step {i} is {GlassSkinCatalog.AllSkins[i]}");
        curSkin = GlassSkinCatalog.NextSkin(curSkin);
    }
    Assert(curSkin == GlassSkin.Obsidian, "GlassSkin wraps back to Obsidian after CrystalDaylight");

    Assert(GlassSkinCatalog.GetDisplayName(GlassSkin.Obsidian) == "Đen Obsidian" &&
           GlassSkinCatalog.GetDisplayName(GlassSkin.FrostedGraphite) == "Khói Titan" &&
           GlassSkinCatalog.GetDisplayName(GlassSkin.AuroraMidnight) == "Đêm Cực Quang" &&
           GlassSkinCatalog.GetDisplayName(GlassSkin.CrystalDaylight) == "Kính Sáng",
        "GlassSkinCatalog Vietnamese display names match contract");

    Assert(GlassSkinCatalog.GetShortLabel(GlassSkin.Obsidian) == "Obsidian" &&
           GlassSkinCatalog.GetShortLabel(GlassSkin.FrostedGraphite) == "Titan" &&
           GlassSkinCatalog.GetShortLabel(GlassSkin.AuroraMidnight) == "Cực quang" &&
           GlassSkinCatalog.GetShortLabel(GlassSkin.CrystalDaylight) == "Kính sáng",
        "GlassSkinCatalog Vietnamese short labels match contract");

    Assert(!GlassSkinCatalog.GetPalette(GlassSkin.Obsidian).IsLight &&
           !GlassSkinCatalog.GetPalette(GlassSkin.FrostedGraphite).IsLight &&
           !GlassSkinCatalog.GetPalette(GlassSkin.AuroraMidnight).IsLight &&
           GlassSkinCatalog.GetPalette(GlassSkin.CrystalDaylight).IsLight,
        "GlassSkinCatalog light/dark flags accurate across all 4 skins");

    static double RelativeLuminance(uint argb)
    {
        static double Channel(uint c)
        {
            var s = c / 255.0;
            return s <= 0.03928 ? s / 12.92 : Math.Pow((s + 0.055) / 1.055, 2.4);
        }
        var r = Channel((argb >> 16) & 0xFF);
        var g = Channel((argb >> 8) & 0xFF);
        var b = Channel(argb & 0xFF);
        return 0.2126 * r + 0.7152 * g + 0.0722 * b;
    }

    var daylight = GlassSkinCatalog.GetPalette(GlassSkin.CrystalDaylight);
    var bgLum = Math.Min(RelativeLuminance(daylight.PillTopArgb), RelativeLuminance(daylight.PillBottomArgb));
    var fgPrimaryLum = RelativeLuminance(daylight.PrimaryTextArgb);
    var fgSecondaryLum = RelativeLuminance(daylight.SecondaryTextArgb);
    var primaryContrast = (bgLum + 0.05) / (fgPrimaryLum + 0.05);
    var secondaryContrast = (bgLum + 0.05) / (fgSecondaryLum + 0.05);
    Assert(primaryContrast >= 7.0 && secondaryContrast >= 7.0,
        "CrystalDaylight primary & secondary text exceed 7:1 WCAG AAA contrast on pearl glass");
}

// 11. TouchGestureRecognizer tests
{
    Assert(TouchGestureRecognizer.LongPressThresholdMs == 520, "TouchGestureRecognizer threshold is 520ms");

    // Compact mode
    Assert(TouchGestureRecognizer.Classify(2.0, -3.0, 120.0, isCompactMode: true) == IslandGesture.Tap,
        "Compact short static touch classifies as Tap");
    Assert(TouchGestureRecognizer.Classify(4.0, 4.0, 519.0, isCompactMode: true) == IslandGesture.Tap,
        "Compact 519ms static touch classifies as Tap");
    Assert(TouchGestureRecognizer.Classify(3.0, 4.0, 520.0, isCompactMode: true) == IslandGesture.LongPress,
        "Compact 520ms static touch classifies as LongPress");
    Assert(TouchGestureRecognizer.Classify(4.0, 24.0, 180.0, isCompactMode: true) == IslandGesture.SwipeDown,
        "Compact downward pull classifies as SwipeDown");
    Assert(TouchGestureRecognizer.Classify(0.0, -24.0, 180.0, isCompactMode: true) == IslandGesture.None,
        "Compact upward swipe returns None");
    Assert(TouchGestureRecognizer.Classify(14.0, 3.0, 220.0, isCompactMode: true) == IslandGesture.HorizontalDrag &&
           TouchGestureRecognizer.Classify(-28.0, 6.0, 300.0, isCompactMode: true) == IslandGesture.HorizontalDrag,
        "Compact horizontal slide classifies as HorizontalDrag");
    Assert(TouchGestureRecognizer.Classify(6.0, 10.0, 200.0, isCompactMode: true) == IslandGesture.None,
        "Compact sub-threshold diagonal movement returns None");

    // Expanded / HUD mode
    Assert(TouchGestureRecognizer.Classify(1.0, 2.0, 90.0, isCompactMode: false) == IslandGesture.Tap &&
           TouchGestureRecognizer.Classify(1.0, 2.0, 600.0, isCompactMode: false) == IslandGesture.LongPress,
        "Expanded static touch classifies Tap and LongPress");
    Assert(TouchGestureRecognizer.Classify(5.0, -28.0, 160.0, isCompactMode: false) == IslandGesture.SwipeUp,
        "Expanded upward flick classifies as SwipeUp");
    Assert(TouchGestureRecognizer.Classify(5.0, 28.0, 160.0, isCompactMode: false) == IslandGesture.None,
        "Expanded downward flick returns None");
    Assert(TouchGestureRecognizer.Classify(-42.0, 8.0, 170.0, isCompactMode: false) == IslandGesture.SwipeLeft,
        "Expanded leftward flick classifies as SwipeLeft");
    Assert(TouchGestureRecognizer.Classify(45.0, -10.0, 170.0, isCompactMode: false) == IslandGesture.SwipeRight,
        "Expanded rightward flick classifies as SwipeRight");
    Assert(TouchGestureRecognizer.Classify(20.0, 2.0, 150.0, isCompactMode: false) == IslandGesture.None &&
           TouchGestureRecognizer.Classify(40.0, 35.0, 150.0, isCompactMode: false) == IslandGesture.None,
        "Expanded short or steep diagonal drag returns None");

    // NaN / Infinity safety
    Assert(TouchGestureRecognizer.Classify(double.NaN, 0.0, 100.0, true) == IslandGesture.None &&
           TouchGestureRecognizer.Classify(0.0, double.NaN, 100.0, false) == IslandGesture.None &&
           TouchGestureRecognizer.Classify(0.0, 0.0, double.NaN, true) == IslandGesture.None &&
           TouchGestureRecognizer.Classify(double.PositiveInfinity, 0.0, 100.0, true) == IslandGesture.None &&
           TouchGestureRecognizer.Classify(0.0, double.NegativeInfinity, 100.0, false) == IslandGesture.None &&
           TouchGestureRecognizer.Classify(0.0, 0.0, double.PositiveInfinity, true) == IslandGesture.None,
        "TouchGestureRecognizer safely returns None for NaN and Infinity inputs");
}

// 12. Standby Power Mode (IsIslandEnabled) persistence & backward-compat tests
{
    var tempDir = Path.Combine(Path.GetTempPath(), "di_power_test_" + Guid.NewGuid().ToString("N"));
    Directory.CreateDirectory(tempDir);
    try
    {
        var defSettings = new IslandSettings();
        Assert(defSettings.IsIslandEnabled, "Default IslandSettings.IsIslandEnabled is true");

        var settingsPath = Path.Combine(tempDir, "settings.json");
        var standbyOff = new IslandSettings(
            AmbientTheme.Sakura,
            autoHideFullscreen: true,
            BorderAnimationStyle.CometSweep,
            horizontalOffsetPx: 42.0,
            hoverToExpand: false,
            ecoMode: true,
            GlassSkin.AuroraMidnight,
            touchComfortMode: false,
            tactileSoundEnabled: true,
            isIslandEnabled: false);
        IslandSettingsStore.Save(settingsPath, standbyOff);

        var reloaded = IslandSettingsStore.Load(settingsPath);
        Assert(!reloaded.IsIslandEnabled && reloaded.Skin == GlassSkin.AuroraMidnight,
            "IslandSettingsStore round-trips IsIslandEnabled=false accurately");

        var legacyJson = """
        {
          "Theme": "CloudWaves",
          "AutoHideFullscreen": true,
          "BorderStyle": "AuroraFlow",
          "HorizontalOffsetPx": 0
        }
        """;
        var legacyPath = Path.Combine(tempDir, "legacy.json");
        File.WriteAllText(legacyPath, legacyJson);
        var legacyLoaded = IslandSettingsStore.Load(legacyPath);
        Assert(legacyLoaded.IsIslandEnabled,
            "Legacy settings.json without IsIslandEnabled upgrades cleanly to IsIslandEnabled=true");
    }
    finally
    {
        try { Directory.Delete(tempDir, recursive: true); } catch { }
    }
}

Console.WriteLine($"TOTAL: {passed} passed, {failed} failed");
return failed == 0 ? 0 : 1;
