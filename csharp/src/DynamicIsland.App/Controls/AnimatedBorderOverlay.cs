using System.Windows;
using System.Windows.Media;
using DynamicIsland.Core;
using WpfBrush = System.Windows.Media.Brush;
using WpfBrushes = System.Windows.Media.Brushes;
using WpfColor = System.Windows.Media.Color;
using WpfPen = System.Windows.Media.Pen;
using WpfPoint = System.Windows.Point;

namespace DynamicIsland.App.Controls;

public sealed class AnimatedBorderOverlay : FrameworkElement
{
    private const int TierCount = 5;

    private readonly BorderAnimationEngine _engine = new();
    private readonly WpfPen[] _auroraPens = new WpfPen[TierCount];
    private readonly WpfPen[] _cometPens = new WpfPen[TierCount];
    private WpfBrush _headHaloOuterBrush = WpfBrushes.Transparent;
    private WpfBrush _headHaloMidBrush = WpfBrushes.Transparent;
    private WpfBrush _headCoreBrush = WpfBrushes.Transparent;

    private WpfColor _primary = WpfColor.FromRgb(56, 189, 248);
    private WpfColor _secondary = WpfColor.FromRgb(129, 140, 248);
    private WpfColor _highlight = WpfColor.FromRgb(224, 242, 254);
    private bool _paletteBuilt;

    public double CornerRadius { get; set; } = 13.0;
    public BorderAnimationStyle CurrentStyle => _engine.Style;
    public double GradientAngleDeg => _engine.GradientAngleDeg;
    public double BreathFactor => _engine.BreathFactor;

    public AnimatedBorderOverlay()
    {
        IsHitTestVisible = false;
        SnapsToDevicePixels = false;
        RebuildFrozenResources();
    }

    public void SetStyle(BorderAnimationStyle style)
    {
        _engine.SetStyle(style);
        InvalidateVisual();
    }

    public void SetPalette(WpfColor primary, WpfColor secondary, WpfColor highlight)
    {
        if (_paletteBuilt && _primary == primary && _secondary == secondary && _highlight == highlight)
        {
            return;
        }

        _primary = primary;
        _secondary = secondary;
        _highlight = highlight;
        RebuildFrozenResources();
        InvalidateVisual();
    }

    public void AdvanceFrame(double dtSec, double speedMultiplier = 1.0)
    {
        if (_engine.Style == BorderAnimationStyle.Static)
        {
            return;
        }

        _engine.Step(dtSec, speedMultiplier);
        InvalidateVisual();
    }

    protected override void OnRender(DrawingContext dc)
    {
        if (_engine.Style == BorderAnimationStyle.Static || ActualWidth <= 4.0 || ActualHeight <= 4.0)
        {
            return;
        }

        const double inset = 0.75;
        var w = ActualWidth - inset * 2.0;
        var h = ActualHeight - inset * 2.0;
        var r = Math.Max(0.0, CornerRadius - inset);
        if (w <= 2.0 || h <= 2.0) return;

        switch (_engine.Style)
        {
            case BorderAnimationStyle.AuroraFlow:
                dc.PushOpacity(_engine.BreathFactor);
                DrawTrail(dc, _engine.Phase, span: 0.15, segments: 10, _auroraPens, inset, w, h, r, drawHalo: true, haloRadius: 4.2, drawCore: false);
                DrawTrail(dc, _engine.Phase + 0.5, span: 0.15, segments: 10, _auroraPens, inset, w, h, r, drawHalo: true, haloRadius: 4.2, drawCore: false);
                dc.Pop();
                break;

            case BorderAnimationStyle.CometSweep:
                DrawTrail(dc, _engine.Phase, span: 0.22, segments: 14, _cometPens, inset, w, h, r, drawHalo: true, haloRadius: 5.2, drawCore: true);
                DrawTrail(dc, _engine.Phase + 0.5, span: 0.22, segments: 14, _cometPens, inset, w, h, r, drawHalo: true, haloRadius: 5.2, drawCore: true);
                break;

            case BorderAnimationStyle.PulseBreath:
                dc.PushOpacity(_engine.BreathFactor);
                DrawTrail(dc, _engine.Phase, span: 0.24, segments: 10, _auroraPens, inset, w, h, r, drawHalo: false, haloRadius: 0.0, drawCore: false);
                DrawTrail(dc, _engine.Phase + 0.5, span: 0.24, segments: 10, _auroraPens, inset, w, h, r, drawHalo: false, haloRadius: 0.0, drawCore: false);
                dc.Pop();
                break;
        }
    }

    private void DrawTrail(
        DrawingContext dc,
        double headPhase,
        double span,
        int segments,
        WpfPen[] pens,
        double inset,
        double w,
        double h,
        double r,
        bool drawHalo,
        double haloRadius,
        bool drawCore)
    {
        var prevPt = BorderAnimationEngine.SampleRoundedRectPerimeter(headPhase - span, w, h, r);
        var prev = new WpfPoint(prevPt.X + inset, prevPt.Y + inset);

        for (var i = 1; i <= segments; i++)
        {
            var t = (double)i / segments;
            var u = headPhase - span * (1.0 - t);
            var curPt = BorderAnimationEngine.SampleRoundedRectPerimeter(u, w, h, r);
            var cur = new WpfPoint(curPt.X + inset, curPt.Y + inset);

            var tier = Math.Min(TierCount - 1, (int)(t * TierCount));
            dc.DrawLine(pens[tier], prev, cur);
            prev = cur;
        }

        if (drawHalo)
        {
            dc.DrawEllipse(_headHaloOuterBrush, null, prev, haloRadius, haloRadius);
            var midR = haloRadius * 0.54;
            dc.DrawEllipse(_headHaloMidBrush, null, prev, midR, midR);
        }
        if (drawCore)
        {
            dc.DrawEllipse(_headCoreBrush, null, prev, 1.35, 1.35);
        }
    }

    private void RebuildFrozenResources()
    {
        // Aurora soft luminous ribbon tiers (tail -> head)
        double[] auroraWidths = { 1.1, 1.3, 1.55, 1.8, 2.05 };
        byte[] auroraAlphas = { 0x1E, 0x3C, 0x62, 0x8C, 0xB8 };
        for (var i = 0; i < TierCount; i++)
        {
            var mix = i / (double)(TierCount - 1);
            var c = i < 2 ? Lerp(_secondary, _primary, mix * 1.4) : Lerp(_primary, _highlight, (mix - 0.35) / 0.65);
            c.A = auroraAlphas[i];
            _auroraPens[i] = FreezePen(c, auroraWidths[i]);
        }

        // Comet crisp tapering tiers (tail -> bright head)
        double[] cometWidths = { 0.6, 0.95, 1.35, 1.8, 2.2 };
        byte[] cometAlphas = { 0x1A, 0x42, 0x7A, 0xB8, 0xF0 };
        for (var i = 0; i < TierCount; i++)
        {
            var mix = i / (double)(TierCount - 1);
            var c = i < 3 ? Lerp(_secondary, _primary, mix * 1.2) : Lerp(_primary, _highlight, (mix - 0.5) * 2.0);
            c.A = cometAlphas[i];
            _cometPens[i] = FreezePen(c, cometWidths[i]);
        }

        var haloOuter = new SolidColorBrush(WpfColor.FromArgb(0x28, _primary.R, _primary.G, _primary.B));
        haloOuter.Freeze();
        _headHaloOuterBrush = haloOuter;

        var haloMid = new SolidColorBrush(WpfColor.FromArgb(0x5E, _highlight.R, _highlight.G, _highlight.B));
        haloMid.Freeze();
        _headHaloMidBrush = haloMid;

        var coreColor = _highlight;
        coreColor.A = 0xEE;
        var core = new SolidColorBrush(coreColor);
        core.Freeze();
        _headCoreBrush = core;

        _paletteBuilt = true;
    }

    private static WpfPen FreezePen(WpfColor color, double thickness)
    {
        var brush = new SolidColorBrush(color);
        brush.Freeze();
        var pen = new WpfPen(brush, thickness)
        {
            StartLineCap = PenLineCap.Round,
            EndLineCap = PenLineCap.Round
        };
        pen.Freeze();
        return pen;
    }

    private static WpfColor Lerp(WpfColor a, WpfColor b, double t)
    {
        var k = Math.Clamp(t, 0.0, 1.0);
        return WpfColor.FromRgb(
            (byte)Math.Round(a.R + (b.R - a.R) * k),
            (byte)Math.Round(a.G + (b.G - a.G) * k),
            (byte)Math.Round(a.B + (b.B - a.B) * k));
    }
}
