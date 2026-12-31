namespace DynamicIsland.Core;

public enum BorderAnimationStyle
{
    AuroraFlow,
    CometSweep,
    PulseBreath,
    Static
}

public readonly record struct PerimeterPoint(double X, double Y);

public sealed class BorderAnimationEngine
{
    private double _timeSec;

    public BorderAnimationStyle Style { get; private set; } = BorderAnimationStyle.AuroraFlow;
    public double Phase { get; private set; }
    public double GradientAngleDeg { get; private set; }
    public double BreathFactor { get; private set; } = 1.0;

    public static IReadOnlyList<BorderAnimationStyle> AllStyles { get; } = new[]
    {
        BorderAnimationStyle.AuroraFlow,
        BorderAnimationStyle.CometSweep,
        BorderAnimationStyle.PulseBreath,
        BorderAnimationStyle.Static
    };

    public static string GetDisplayName(BorderAnimationStyle style) => style switch
    {
        BorderAnimationStyle.AuroraFlow => "Cực quang",
        BorderAnimationStyle.CometSweep => "Sao băng",
        BorderAnimationStyle.PulseBreath => "Nhịp thở",
        BorderAnimationStyle.Static => "Tĩnh",
        _ => "Cực quang"
    };

    public static string GetShortLabel(BorderAnimationStyle style) => GetDisplayName(style);

    public static BorderAnimationStyle NextStyle(BorderAnimationStyle current) => current switch
    {
        BorderAnimationStyle.AuroraFlow => BorderAnimationStyle.CometSweep,
        BorderAnimationStyle.CometSweep => BorderAnimationStyle.PulseBreath,
        BorderAnimationStyle.PulseBreath => BorderAnimationStyle.Static,
        BorderAnimationStyle.Static => BorderAnimationStyle.AuroraFlow,
        _ => BorderAnimationStyle.AuroraFlow
    };

    public void SetStyle(BorderAnimationStyle style)
    {
        Style = style;
        if (style == BorderAnimationStyle.Static)
        {
            BreathFactor = 1.0;
        }
    }

    public void Step(double dtSec, double speedMultiplier = 1.0)
    {
        var dt = double.IsNaN(dtSec) || double.IsInfinity(dtSec)
            ? 0.0
            : Math.Clamp(dtSec, 0.0, 0.1);

        if (Style == BorderAnimationStyle.Static || dt <= 0.0)
        {
            return;
        }

        var speed = double.IsNaN(speedMultiplier) || double.IsInfinity(speedMultiplier)
            ? 1.0
            : Math.Clamp(speedMultiplier, 0.25, 3.0);

        _timeSec += dt * speed;

        switch (Style)
        {
            case BorderAnimationStyle.AuroraFlow:
                Phase = WrapUnit(Phase + dt * 0.13 * speed);
                GradientAngleDeg = NormalizeDeg(GradientAngleDeg + dt * 52.0 * speed);
                BreathFactor = 0.78 + 0.22 * Math.Sin(_timeSec * 1.9);
                break;

            case BorderAnimationStyle.CometSweep:
                Phase = WrapUnit(Phase + dt * 0.34 * speed);
                GradientAngleDeg = NormalizeDeg(GradientAngleDeg + dt * 115.0 * speed);
                BreathFactor = 0.85 + 0.15 * Math.Sin(_timeSec * 3.1);
                break;

            case BorderAnimationStyle.PulseBreath:
                Phase = WrapUnit(Phase + dt * 0.05 * speed);
                GradientAngleDeg = NormalizeDeg(GradientAngleDeg + dt * 22.0 * speed);
                BreathFactor = 0.48 + 0.52 * (0.5 + 0.5 * Math.Sin(_timeSec * 2.1));
                break;
        }
    }

    public static PerimeterPoint SampleRoundedRectPerimeter(double u, double width, double height, double radius)
    {
        if (double.IsNaN(u) || double.IsInfinity(u) ||
            double.IsNaN(width) || double.IsInfinity(width) ||
            double.IsNaN(height) || double.IsInfinity(height) ||
            width <= 0.0 || height <= 0.0)
        {
            return new PerimeterPoint(0.0, 0.0);
        }

        var r = double.IsNaN(radius) || double.IsInfinity(radius)
            ? 0.0
            : Math.Clamp(radius, 0.0, Math.Min(width, height) / 2.0);

        var straightW = Math.Max(0.0, width - 2.0 * r);
        var straightH = Math.Max(0.0, height - 2.0 * r);
        var arcLen = 0.5 * Math.PI * r;
        var total = 2.0 * straightW + 2.0 * straightH + 4.0 * arcLen;
        if (total <= 0.0)
        {
            return new PerimeterPoint(0.0, 0.0);
        }

        var d = WrapUnit(u) * total;
        double x, y;

        if (d < straightW)
        {
            x = r + d;
            y = 0.0;
        }
        else if ((d -= straightW) < arcLen)
        {
            var angle = -Math.PI / 2.0 + (r > 0 ? d / r : 0.0);
            x = (width - r) + Math.Cos(angle) * r;
            y = r + Math.Sin(angle) * r;
        }
        else if ((d -= arcLen) < straightH)
        {
            x = width;
            y = r + d;
        }
        else if ((d -= straightH) < arcLen)
        {
            var angle = r > 0 ? d / r : 0.0;
            x = (width - r) + Math.Cos(angle) * r;
            y = (height - r) + Math.Sin(angle) * r;
        }
        else if ((d -= arcLen) < straightW)
        {
            x = (width - r) - d;
            y = height;
        }
        else if ((d -= straightW) < arcLen)
        {
            var angle = Math.PI / 2.0 + (r > 0 ? d / r : 0.0);
            x = r + Math.Cos(angle) * r;
            y = (height - r) + Math.Sin(angle) * r;
        }
        else if ((d -= arcLen) < straightH)
        {
            x = 0.0;
            y = (height - r) - d;
        }
        else
        {
            d -= straightH;
            var angle = Math.PI + (r > 0 ? Math.Min(d / r, Math.PI / 2.0) : 0.0);
            x = r + Math.Cos(angle) * r;
            y = r + Math.Sin(angle) * r;
        }

        return new PerimeterPoint(Math.Clamp(x, 0.0, width), Math.Clamp(y, 0.0, height));
    }

    private static double WrapUnit(double value)
    {
        var mod = value % 1.0;
        return mod < 0.0 ? mod + 1.0 : mod;
    }

    private static double NormalizeDeg(double deg)
    {
        var mod = deg % 360.0;
        return mod < 0.0 ? mod + 360.0 : mod;
    }
}
