using System.Windows;
using System.Windows.Media;

namespace DynamicIsland.App.Controls;

public sealed class TouchRippleOverlay : FrameworkElement
{
    private const int MaxRipples = 4;
    private const int MaxStreaks = 2;
    private const int StreakSegments = 5;
    private const double RippleLifetimeSec = 0.34;
    private const double StreakLifetimeSec = 0.28;

    private struct RippleSlot
    {
        public bool Active;
        public Point Center;
        public double ElapsedSec;
        public double MaxRadius;
    }

    private struct StreakSlot
    {
        public bool Active;
        public Point From;
        public Point To;
        public double ElapsedSec;
    }

    private readonly RippleSlot[] _ripples = new RippleSlot[MaxRipples];
    private readonly StreakSlot[] _streaks = new StreakSlot[MaxStreaks];
    private readonly Pen[] _streakPens = new Pen[StreakSegments];

    private Brush _rippleFillBrush = Brushes.Transparent;
    private Pen _rippleRingPen;
    private Brush _streakHeadHaloBrush = Brushes.Transparent;
    private Brush _streakHeadCoreBrush = Brushes.Transparent;

    private Color _rippleAccent = Color.FromRgb(0x38, 0xBD, 0xF8);
    private Color _streakAccent = Color.FromRgb(0x38, 0xBD, 0xF8);
    private bool _rippleResourcesBuilt;
    private bool _streakResourcesBuilt;

    public bool HasActiveEffects { get; private set; }

    public TouchRippleOverlay()
    {
        IsHitTestVisible = false;
        SnapsToDevicePixels = false;

        _rippleRingPen = FreezePen(_rippleAccent, 1.35);
        RebuildRippleResources(_rippleAccent);
        RebuildStreakResources(_streakAccent);
    }

    public void TriggerRipple(Point center, Color accent, double maxRadius = 48.0)
    {
        if (!IsFinitePoint(center) || double.IsNaN(maxRadius) || double.IsInfinity(maxRadius))
        {
            return;
        }

        if (!_rippleResourcesBuilt || _rippleAccent != accent)
        {
            RebuildRippleResources(accent);
        }

        var clampedRadius = Math.Clamp(maxRadius, 8.0, 320.0);
        var targetIndex = 0;
        var oldestElapsed = -1.0;

        for (var i = 0; i < MaxRipples; i++)
        {
            if (!_ripples[i].Active)
            {
                targetIndex = i;
                break;
            }

            if (_ripples[i].ElapsedSec > oldestElapsed)
            {
                oldestElapsed = _ripples[i].ElapsedSec;
                targetIndex = i;
            }
        }

        _ripples[targetIndex] = new RippleSlot
        {
            Active = true,
            Center = center,
            ElapsedSec = 0.0,
            MaxRadius = clampedRadius
        };

        HasActiveEffects = true;
        InvalidateVisual();
    }

    public void TriggerSwipeStreak(Point from, Point to, Color accent)
    {
        if (!IsFinitePoint(from) || !IsFinitePoint(to))
        {
            return;
        }

        var dx = to.X - from.X;
        var dy = to.Y - from.Y;
        if (dx * dx + dy * dy < 1.0)
        {
            return;
        }

        if (!_streakResourcesBuilt || _streakAccent != accent)
        {
            RebuildStreakResources(accent);
        }

        var targetIndex = 0;
        var oldestElapsed = -1.0;

        for (var i = 0; i < MaxStreaks; i++)
        {
            if (!_streaks[i].Active)
            {
                targetIndex = i;
                break;
            }

            if (_streaks[i].ElapsedSec > oldestElapsed)
            {
                oldestElapsed = _streaks[i].ElapsedSec;
                targetIndex = i;
            }
        }

        _streaks[targetIndex] = new StreakSlot
        {
            Active = true,
            From = from,
            To = to,
            ElapsedSec = 0.0
        };

        HasActiveEffects = true;
        InvalidateVisual();
    }

    public void AdvanceFrame(double dtSec)
    {
        if (double.IsNaN(dtSec) || double.IsInfinity(dtSec) || dtSec < 0.0)
        {
            dtSec = 0.0;
        }

        var anyActive = false;

        for (var i = 0; i < MaxRipples; i++)
        {
            if (!_ripples[i].Active)
            {
                continue;
            }

            _ripples[i].ElapsedSec += dtSec;
            if (_ripples[i].ElapsedSec >= RippleLifetimeSec)
            {
                _ripples[i].Active = false;
            }
            else
            {
                anyActive = true;
            }
        }

        for (var i = 0; i < MaxStreaks; i++)
        {
            if (!_streaks[i].Active)
            {
                continue;
            }

            _streaks[i].ElapsedSec += dtSec;
            if (_streaks[i].ElapsedSec >= StreakLifetimeSec)
            {
                _streaks[i].Active = false;
            }
            else
            {
                anyActive = true;
            }
        }

        HasActiveEffects = anyActive;
        InvalidateVisual();
    }

    protected override void OnRender(DrawingContext dc)
    {
        if (!HasActiveEffects)
        {
            return;
        }

        for (var i = 0; i < MaxRipples; i++)
        {
            if (!_ripples[i].Active)
            {
                continue;
            }

            ref readonly var slot = ref _ripples[i];
            var t = Math.Clamp(slot.ElapsedSec / RippleLifetimeSec, 0.0, 1.0);
            var inv = 1.0 - t;
            var ease = 1.0 - (inv * inv * inv);
            var minSeed = Math.Min(6.0, slot.MaxRadius * 0.15);
            var radius = minSeed + (slot.MaxRadius - minSeed) * ease;
            var opacity = Math.Pow(inv, 1.6);

            if (opacity <= 0.005 || radius <= 0.5)
            {
                continue;
            }

            dc.PushOpacity(opacity);
            dc.DrawEllipse(_rippleFillBrush, _rippleRingPen, slot.Center, radius, radius);
            dc.Pop();
        }

        for (var i = 0; i < MaxStreaks; i++)
        {
            if (!_streaks[i].Active)
            {
                continue;
            }

            ref readonly var slot = ref _streaks[i];
            var t = Math.Clamp(slot.ElapsedSec / StreakLifetimeSec, 0.0, 1.0);
            var inv = 1.0 - t;
            var ease = 1.0 - (inv * inv * inv);
            var headU = 0.18 + 0.82 * ease;
            var tailSpan = 0.52 * (0.42 + 0.58 * inv);
            var tailU = Math.Max(0.0, headU - tailSpan);
            var opacity = Math.Pow(inv, 1.35);

            if (opacity <= 0.005)
            {
                continue;
            }

            var dx = slot.To.X - slot.From.X;
            var dy = slot.To.Y - slot.From.Y;

            dc.PushOpacity(opacity);

            var prev = new Point(slot.From.X + dx * tailU, slot.From.Y + dy * tailU);
            for (var seg = 0; seg < StreakSegments; seg++)
            {
                var segRatio = (seg + 1) / (double)StreakSegments;
                var u = tailU + (headU - tailU) * segRatio;
                var cur = new Point(slot.From.X + dx * u, slot.From.Y + dy * u);
                dc.DrawLine(_streakPens[seg], prev, cur);
                prev = cur;
            }

            dc.DrawEllipse(_streakHeadHaloBrush, null, prev, 6.2, 6.2);
            dc.DrawEllipse(_streakHeadCoreBrush, null, prev, 1.55, 1.55);

            dc.Pop();
        }
    }

    private void RebuildRippleResources(Color accent)
    {
        var highlight = LerpColor(accent, Colors.White, 0.50);

        var fillColor = LerpColor(accent, Colors.White, 0.38);
        fillColor.A = 0x24;
        var fill = new SolidColorBrush(fillColor);
        fill.Freeze();
        _rippleFillBrush = fill;

        var ringColor = LerpColor(accent, Colors.White, 0.58);
        ringColor.A = 0xA4;
        _rippleRingPen = FreezePen(ringColor, 1.35);

        _rippleAccent = accent;
        _rippleResourcesBuilt = true;
    }

    private void RebuildStreakResources(Color accent)
    {
        var highlight = LerpColor(accent, Colors.White, 0.65);
        double[] widths = { 0.9, 1.35, 1.85, 2.4, 3.0 };
        byte[] alphas = { 0x22, 0x4C, 0x82, 0xBC, 0xEE };

        for (var i = 0; i < StreakSegments; i++)
        {
            var mix = i / (double)(StreakSegments - 1);
            var segColor = LerpColor(accent, highlight, mix * 0.85);
            segColor.A = alphas[i];
            _streakPens[i] = FreezePen(segColor, widths[i]);
        }

        var haloColor = LerpColor(accent, highlight, 0.45);
        haloColor.A = 0x38;
        var halo = new SolidColorBrush(haloColor);
        halo.Freeze();
        _streakHeadHaloBrush = halo;

        var coreColor = LerpColor(accent, Colors.White, 0.82);
        coreColor.A = 0xF0;
        var core = new SolidColorBrush(coreColor);
        core.Freeze();
        _streakHeadCoreBrush = core;

        _streakAccent = accent;
        _streakResourcesBuilt = true;
    }

    private static bool IsFinitePoint(Point pt)
    {
        return !double.IsNaN(pt.X) && !double.IsInfinity(pt.X)
            && !double.IsNaN(pt.Y) && !double.IsInfinity(pt.Y);
    }

    private static Pen FreezePen(Color color, double thickness)
    {
        var brush = new SolidColorBrush(color);
        brush.Freeze();
        var pen = new Pen(brush, thickness)
        {
            StartLineCap = PenLineCap.Round,
            EndLineCap = PenLineCap.Round,
            LineJoin = PenLineJoin.Round
        };
        pen.Freeze();
        return pen;
    }

    private static Color LerpColor(Color a, Color b, double t)
    {
        var k = Math.Clamp(t, 0.0, 1.0);
        return Color.FromRgb(
            (byte)Math.Round(a.R + (b.R - a.R) * k),
            (byte)Math.Round(a.G + (b.G - a.G) * k),
            (byte)Math.Round(a.B + (b.B - a.B) * k));
    }
}
