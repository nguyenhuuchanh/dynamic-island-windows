namespace DynamicIsland.Core;

public enum IslandMode
{
    Compact,
    Expanded,
    Hud
}

public enum ExpandedTab
{
    Music,
    Shelf,
    Focus,
    Tools
}

public enum HudKind
{
    Volume,
    Bluetooth,
    Power,
    Tool
}

public sealed class IslandStateMachine
{
    public IslandMode Mode { get; private set; } = IslandMode.Compact;
    public ExpandedTab ActiveTab { get; private set; } = ExpandedTab.Music;
    public HudKind ActiveHudKind { get; private set; } = HudKind.Volume;
    public string HudTitle { get; private set; } = string.Empty;
    public string HudValueText { get; private set; } = string.Empty;
    public double HudProgress { get; private set; }
    public double HudSecondsRemaining { get; private set; }
    public bool IsFullscreenHidden { get; private set; }

    public void Expand(ExpandedTab? tab = null)
    {
        if (IsFullscreenHidden)
        {
            return;
        }
        if (tab.HasValue)
        {
            ActiveTab = tab.Value;
        }
        HudSecondsRemaining = 0;
        Mode = IslandMode.Expanded;
    }

    public void Collapse()
    {
        HudSecondsRemaining = 0;
        Mode = IslandMode.Compact;
    }

    public void ToggleExpand()
    {
        if (Mode == IslandMode.Expanded)
        {
            Collapse();
        }
        else
        {
            Expand();
        }
    }

    public void SelectTab(ExpandedTab tab)
    {
        ActiveTab = tab;
        if (!IsFullscreenHidden)
        {
            HudSecondsRemaining = 0;
            Mode = IslandMode.Expanded;
        }
    }

    public ExpandedTab NextTab()
    {
        var next = ActiveTab switch
        {
            ExpandedTab.Music => ExpandedTab.Shelf,
            ExpandedTab.Shelf => ExpandedTab.Focus,
            ExpandedTab.Focus => ExpandedTab.Tools,
            ExpandedTab.Tools => ExpandedTab.Music,
            _ => ExpandedTab.Music
        };
        SelectTab(next);
        return ActiveTab;
    }

    public ExpandedTab PreviousTab()
    {
        var prev = ActiveTab switch
        {
            ExpandedTab.Music => ExpandedTab.Tools,
            ExpandedTab.Tools => ExpandedTab.Focus,
            ExpandedTab.Focus => ExpandedTab.Shelf,
            ExpandedTab.Shelf => ExpandedTab.Music,
            _ => ExpandedTab.Music
        };
        SelectTab(prev);
        return ActiveTab;
    }

    public bool TriggerHud(HudKind kind, string title, string valueText, double progress, double durationSec = 2.2)
    {
        if (IsFullscreenHidden || Mode == IslandMode.Expanded)
        {
            return false;
        }

        ActiveHudKind = kind;
        HudTitle = title ?? string.Empty;
        HudValueText = valueText ?? string.Empty;
        HudProgress = Math.Clamp(progress, 0.0, 1.0);
        HudSecondsRemaining = Math.Max(0.4, durationSec);
        Mode = IslandMode.Hud;
        return true;
    }

    public bool Tick(double dtSec)
    {
        if (Mode != IslandMode.Hud || dtSec <= 0)
        {
            return false;
        }

        HudSecondsRemaining -= dtSec;
        if (HudSecondsRemaining <= 0)
        {
            HudSecondsRemaining = 0;
            Mode = IslandMode.Compact;
            return true;
        }
        return false;
    }

    public bool SetFullscreen(bool fullscreen)
    {
        if (IsFullscreenHidden == fullscreen)
        {
            return false;
        }

        IsFullscreenHidden = fullscreen;
        HudSecondsRemaining = 0;
        Mode = IslandMode.Compact;
        return true;
    }
}
