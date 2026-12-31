namespace DynamicIsland.Core;

public readonly record struct RectBounds(int Left, int Top, int Right, int Bottom)
{
    public int Width => Right - Left;
    public int Height => Bottom - Top;
}

public static class FullscreenGeometry
{
    private static readonly HashSet<string> IgnoredClasses = new(StringComparer.OrdinalIgnoreCase)
    {
        "Progman",
        "WorkerW",
        "Shell_TrayWnd",
        "Shell_SecondaryTrayWnd"
    };

    public static bool IsFullscreenOnMonitor(
        RectBounds windowRect,
        RectBounds monitorRect,
        string? className,
        int tolerancePx = 2)
    {
        if (!string.IsNullOrWhiteSpace(className) && IgnoredClasses.Contains(className.Trim()))
        {
            return false;
        }

        if (windowRect.Width <= 0 || windowRect.Height <= 0 || monitorRect.Width <= 0 || monitorRect.Height <= 0)
        {
            return false;
        }

        if (windowRect.Left <= -10000 || windowRect.Top <= -10000)
        {
            return false;
        }

        var tol = Math.Max(0, tolerancePx);
        return windowRect.Left <= monitorRect.Left + tol
               && windowRect.Top <= monitorRect.Top + tol
               && windowRect.Right >= monitorRect.Right - tol
               && windowRect.Bottom >= monitorRect.Bottom - tol;
    }
}
