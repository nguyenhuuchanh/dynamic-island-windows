using System.Windows;
using System.Windows.Media;

namespace DynamicIsland.App.Controls;

public sealed class AudioVisualizerBar : FrameworkElement
{
    private const int BarCount = 12;
    private const double CalmDotHeight = 2.2;

    private static readonly double[] BarEnvelope =
    {
        0.46, 0.68, 0.88, 0.76, 0.96, 1.00,
        0.92, 0.82, 0.94, 0.74, 0.58, 0.42
    };

    private readonly double[] _barHeights;

    private bool _isPlaying;
    private double _phase;
    private Color _accent = Color.FromRgb(0x38, 0xBD, 0xF8);
    private bool _brushesBuilt;
    private Brush _primaryBrush = Brushes.Transparent;
    private Brush _secondaryBrush = Brushes.Transparent;

    public bool IsPlaying => _isPlaying;

    public AudioVisualizerBar()
    {
        IsHitTestVisible = false;
        SnapsToDevicePixels = true;

        _barHeights = new double[BarCount];
        RebuildFrozenBrushes(_accent);
    }

    public void SetState(bool isPlaying, Color accent)
    {
        var changed = _isPlaying != isPlaying;
        _isPlaying = isPlaying;

        if (!_brushesBuilt || _accent != accent)
        {
            RebuildFrozenBrushes(accent);
            changed = true;
        }

        if (changed)
        {
            InvalidateVisual();
        }
    }

    public void AdvanceFrame(double dtSec)
    {
        if (double.IsNaN(dtSec) || double.IsInfinity(dtSec) || dtSec < 0.0)
        {
            dtSec = 0.0;
        }

        var dt = Math.Min(dtSec, 0.1);

        if (_isPlaying)
        {
            _phase += dt * 6.4;
            if (_phase > 10000.0)
            {
                _phase -= 10000.0;
            }

            var attack = 1.0 - Math.Exp(-dt * 18.0);
            for (var i = 0; i < BarCount; i++)
            {
                var h1 = Math.Sin(_phase * 1.15 + i * 0.68);
                var h2 = Math.Sin(_phase * 1.93 - i * 1.12 + 0.7);
                var h3 = Math.Cos(_phase * 2.87 + i * 1.65);
                var wave = 0.50 + 0.24 * h1 + 0.16 * h2 + 0.10 * h3;
                var target = Math.Clamp((0.18 + 0.86 * wave) * BarEnvelope[i], 0.12, 1.0);
                _barHeights[i] = Lerp(_barHeights[i], target, attack);
            }
        }
        else
        {
            var decay = 1.0 - Math.Exp(-dt * 11.5);
            for (var i = 0; i < BarCount; i++)
            {
                var next = Lerp(_barHeights[i], 0.0, decay);
                _barHeights[i] = next < 0.002 ? 0.0 : next;
            }
        }

        InvalidateVisual();
    }

    protected override void OnRender(DrawingContext dc)
    {
        var w = ActualWidth;
        var h = ActualHeight;
        if (w < 8.0 || h < CalmDotHeight)
        {
            return;
        }

        const double totalSlotUnits = BarCount + (BarCount - 1) * 0.62;
        var barW = Math.Clamp(w / totalSlotUnits, 1.1, 5.0);
        var step = (w - barW) / (BarCount - 1);
        if (step < barW)
        {
            barW = w / BarCount;
            step = barW;
        }

        var minH = Math.Min(CalmDotHeight, h);
        var maxH = Math.Max(minH, h - 0.8);
        var radius = barW * 0.5;

        for (var i = 0; i < BarCount; i++)
        {
            var level = Math.Clamp(_barHeights[i], 0.0, 1.0);
            var barH = minH + (maxH - minH) * level;
            var x = i * step;
            var y = (h - barH) * 0.5;
            var brush = !_isPlaying && level < 0.04
                ? _secondaryBrush
                : (i & 1) == 0 ? _primaryBrush : _secondaryBrush;

            dc.DrawRoundedRectangle(brush, null, new Rect(x, y, barW, barH), radius, radius);
        }
    }

    private void RebuildFrozenBrushes(Color accent)
    {
        var primaryTop = LerpColor(accent, Colors.White, 0.38);
        primaryTop.A = 0xFA;
        var primaryBottom = accent;
        primaryBottom.A = 0xD2;

        var primary = new LinearGradientBrush(
            primaryTop,
            primaryBottom,
            new Point(0.5, 0.0),
            new Point(0.5, 1.0));
        primary.Freeze();
        _primaryBrush = primary;

        var secondaryTop = LerpColor(accent, Colors.White, 0.16);
        secondaryTop.A = 0xCE;
        var secondaryBottom = LerpColor(accent, Color.FromRgb(0x63, 0x66, 0xF1), 0.28);
        secondaryBottom.A = 0x94;

        var secondary = new LinearGradientBrush(
            secondaryTop,
            secondaryBottom,
            new Point(0.5, 0.0),
            new Point(0.5, 1.0));
        secondary.Freeze();
        _secondaryBrush = secondary;

        _accent = accent;
        _brushesBuilt = true;
    }

    private static double Lerp(double a, double b, double t)
    {
        return a + (b - a) * Math.Clamp(t, 0.0, 1.0);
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
