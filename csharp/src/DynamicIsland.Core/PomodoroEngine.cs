namespace DynamicIsland.Core;

public sealed class PomodoroEngine
{
    private bool _isBreakPreset;

    public int TotalSeconds { get; private set; }
    public int RemainingSeconds { get; private set; }
    public bool IsRunning { get; private set; }
    public int SessionCount { get; private set; }
    public string PresetLabel { get; private set; }

    public PomodoroEngine(int defaultMinutes = 25, string defaultLabel = "Học 25p")
    {
        var safeMinutes = Math.Clamp(defaultMinutes, 1, 180);
        TotalSeconds = safeMinutes * 60;
        RemainingSeconds = TotalSeconds;
        PresetLabel = defaultLabel;
        _isBreakPreset = false;
    }

    public double Progress => TotalSeconds <= 0
        ? 0.0
        : Math.Clamp((double)(TotalSeconds - RemainingSeconds) / TotalSeconds, 0.0, 1.0);

    public string FormattedTime
    {
        get
        {
            var clamped = Math.Max(0, RemainingSeconds);
            var mins = clamped / 60;
            var secs = clamped % 60;
            return $"{mins:D2}:{secs:D2}";
        }
    }

    public void SetPreset(int minutes, string label, bool isBreak = false)
    {
        var safeMinutes = Math.Clamp(minutes, 1, 180);
        TotalSeconds = safeMinutes * 60;
        RemainingSeconds = TotalSeconds;
        PresetLabel = string.IsNullOrWhiteSpace(label) ? $"{safeMinutes}p" : label.Trim();
        _isBreakPreset = isBreak;
        IsRunning = false;
    }

    public void Start()
    {
        if (RemainingSeconds <= 0)
        {
            RemainingSeconds = TotalSeconds;
        }
        IsRunning = true;
    }

    public void Pause()
    {
        IsRunning = false;
    }

    public void Toggle()
    {
        if (IsRunning)
        {
            Pause();
        }
        else
        {
            Start();
        }
    }

    public void Reset()
    {
        IsRunning = false;
        RemainingSeconds = TotalSeconds;
    }

    public bool TickOneSecond()
    {
        if (!IsRunning || RemainingSeconds <= 0)
        {
            return false;
        }

        RemainingSeconds--;
        if (RemainingSeconds > 0)
        {
            return false;
        }

        IsRunning = false;
        if (!_isBreakPreset)
        {
            SessionCount++;
        }
        return true;
    }
}
