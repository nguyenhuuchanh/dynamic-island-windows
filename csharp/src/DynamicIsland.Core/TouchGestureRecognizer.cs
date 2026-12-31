namespace DynamicIsland.Core;

public enum IslandGesture
{
    None,
    Tap,
    LongPress,
    SwipeDown,
    SwipeUp,
    SwipeLeft,
    SwipeRight,
    HorizontalDrag
}

public static class TouchGestureRecognizer
{
    public const int LongPressThresholdMs = 520;

    public static IslandGesture Classify(double dxDip, double dyDip, double durationMs, bool isCompactMode)
    {
        if (!double.IsFinite(dxDip) || !double.IsFinite(dyDip) || !double.IsFinite(durationMs))
        {
            return IslandGesture.None;
        }

        var dist = Math.Sqrt(dxDip * dxDip + dyDip * dyDip);
        if (!double.IsFinite(dist))
        {
            return IslandGesture.None;
        }

        if (dist < 9.0)
        {
            return durationMs >= LongPressThresholdMs ? IslandGesture.LongPress : IslandGesture.Tap;
        }

        var absDx = Math.Abs(dxDip);
        var absDy = Math.Abs(dyDip);

        if (isCompactMode)
        {
            if (dyDip >= 18.0 && absDy > absDx * 1.15)
            {
                return IslandGesture.SwipeDown;
            }

            if (absDx >= 8.0 && absDx >= absDy)
            {
                return IslandGesture.HorizontalDrag;
            }

            return IslandGesture.None;
        }

        if (dyDip <= -22.0 && absDy > absDx * 1.15)
        {
            return IslandGesture.SwipeUp;
        }

        if (absDx >= 32.0 && absDx > absDy * 1.25)
        {
            return dxDip < 0 ? IslandGesture.SwipeLeft : IslandGesture.SwipeRight;
        }

        return IslandGesture.None;
    }
}
