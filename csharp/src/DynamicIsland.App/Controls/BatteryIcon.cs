using System.Windows;
using System.Windows.Media;
using WpfBrush = System.Windows.Media.Brush;
using WpfColor = System.Windows.Media.Color;
using WpfPen = System.Windows.Media.Pen;
using WpfPoint = System.Windows.Point;

namespace DynamicIsland.App.Controls;

public sealed class BatteryIcon : FrameworkElement
{
    private int _percent = 100;
    private bool _isCharging;
    private bool _hasBattery = true;
    private bool _isLightMode;

    private static readonly WpfBrush WellFillBrush;
    private static readonly WpfBrush WellLightFillBrush;
    private static readonly WpfPen ShellNormalPen;
    private static readonly WpfPen ShellLightNormalPen;
    private static readonly WpfPen ShellChargingPen;
    private static readonly WpfPen ShellLightChargingPen;
    private static readonly WpfPen ShellLowPen;
    private static readonly WpfPen ShellLightLowPen;
    private static readonly WpfBrush CapNormalBrush;
    private static readonly WpfBrush CapLightNormalBrush;
    private static readonly WpfBrush CapChargingBrush;
    private static readonly WpfBrush CapLightChargingBrush;
    private static readonly WpfBrush CapLowBrush;
    private static readonly WpfBrush CapLightLowBrush;

    private static readonly WpfBrush FillHighBrush;
    private static readonly WpfBrush FillMediumBrush;
    private static readonly WpfBrush FillLowBrush;
    private static readonly WpfBrush FillAcBrush;

    private static readonly WpfBrush BoltFillBrush;
    private static readonly WpfPen BoltOutlinePen;
    private static readonly StreamGeometry BoltGeometry;

    public int Percent => _percent;
    public bool IsCharging => _isCharging;
    public bool HasBattery => _hasBattery;
    public bool IsLightMode => _isLightMode;

    static BatteryIcon()
    {
        WellFillBrush = Freeze(new SolidColorBrush(WpfColor.FromArgb(0x34, 0x05, 0x07, 0x0B)));
        WellLightFillBrush = Freeze(new SolidColorBrush(WpfColor.FromArgb(0x18, 0x0F, 0x17, 0x2A)));

        ShellNormalPen = FreezePen(WpfColor.FromArgb(0xB8, 0xFF, 0xFF, 0xFF), 1.1);
        ShellLightNormalPen = FreezePen(WpfColor.FromArgb(0xB8, 0x0F, 0x17, 0x2A), 1.1);
        ShellChargingPen = FreezePen(WpfColor.FromArgb(0xC8, 0x6E, 0xE7, 0xB7), 1.1);
        ShellLightChargingPen = FreezePen(WpfColor.FromArgb(0xD0, 0x05, 0x96, 0x69), 1.1);
        ShellLowPen = FreezePen(WpfColor.FromArgb(0xDC, 0xFB, 0x71, 0x85), 1.1);
        ShellLightLowPen = FreezePen(WpfColor.FromArgb(0xDC, 0xE1, 0x1D, 0x48), 1.1);

        CapNormalBrush = Freeze(new SolidColorBrush(WpfColor.FromArgb(0x8C, 0xFF, 0xFF, 0xFF)));
        CapLightNormalBrush = Freeze(new SolidColorBrush(WpfColor.FromArgb(0x8C, 0x0F, 0x17, 0x2A)));
        CapChargingBrush = Freeze(new SolidColorBrush(WpfColor.FromArgb(0xA8, 0x6E, 0xE7, 0xB7)));
        CapLightChargingBrush = Freeze(new SolidColorBrush(WpfColor.FromArgb(0xB8, 0x05, 0x96, 0x69)));
        CapLowBrush = Freeze(new SolidColorBrush(WpfColor.FromArgb(0xC0, 0xFB, 0x71, 0x85)));
        CapLightLowBrush = Freeze(new SolidColorBrush(WpfColor.FromArgb(0xC8, 0xE1, 0x1D, 0x48)));

        FillHighBrush = Freeze(MakeHorizontalGradient(
            WpfColor.FromRgb(0x4A, 0xDE, 0x80),
            WpfColor.FromRgb(0x10, 0xB9, 0x81)));
        FillMediumBrush = Freeze(MakeHorizontalGradient(
            WpfColor.FromRgb(0xFC, 0xD3, 0x4D),
            WpfColor.FromRgb(0xF5, 0x9E, 0x0B)));
        FillLowBrush = Freeze(MakeHorizontalGradient(
            WpfColor.FromRgb(0xFB, 0x71, 0x85),
            WpfColor.FromRgb(0xE1, 0x1D, 0x48)));
        FillAcBrush = Freeze(MakeHorizontalGradient(
            WpfColor.FromRgb(0x38, 0xBD, 0xF8),
            WpfColor.FromRgb(0x63, 0x66, 0xF1)));

        BoltFillBrush = Freeze(new SolidColorBrush(WpfColor.FromRgb(0xFF, 0xFF, 0xFF)));
        BoltOutlinePen = FreezePen(WpfColor.FromArgb(0xB8, 0x06, 0x08, 0x0E), 0.14);

        var g = new StreamGeometry();
        using (var ctx = g.Open())
        {
            ctx.BeginFigure(new WpfPoint(0.18, -0.95), isFilled: true, isClosed: true);
            ctx.LineTo(new WpfPoint(-0.52, 0.12), true, true);
            ctx.LineTo(new WpfPoint(0.02, 0.12), true, true);
            ctx.LineTo(new WpfPoint(-0.18, 0.95), true, true);
            ctx.LineTo(new WpfPoint(0.52, -0.12), true, true);
            ctx.LineTo(new WpfPoint(-0.02, -0.12), true, true);
        }
        g.Freeze();
        BoltGeometry = g;
    }

    public BatteryIcon()
    {
        IsHitTestVisible = false;
        SnapsToDevicePixels = true;
    }

    public void UpdateState(int percent, bool isCharging, bool hasBattery)
    {
        var clamped = Math.Clamp(percent, 0, 100);
        if (_percent == clamped && _isCharging == isCharging && _hasBattery == hasBattery)
        {
            return;
        }

        _percent = clamped;
        _isCharging = isCharging;
        _hasBattery = hasBattery;
        InvalidateVisual();
    }

    public void SetLightMode(bool isLightMode)
    {
        if (_isLightMode == isLightMode)
        {
            return;
        }

        _isLightMode = isLightMode;
        InvalidateVisual();
    }

    protected override void OnRender(DrawingContext dc)
    {
        var w = ActualWidth;
        var h = ActualHeight;
        if (w < 8.0 || h < 5.0) return;

        var capW = Math.Clamp(h * 0.15, 1.3, 1.9);
        var capGap = 1.0;
        var bodyW = w - capW - capGap;
        var penHalf = 0.55;
        var bodyRect = new Rect(penHalf, penHalf, bodyW - penHalf * 2.0, h - penHalf * 2.0);
        var outerR = Math.Max(1.8, bodyRect.Height * 0.28);

        var isLow = _hasBattery && !_isCharging && _percent <= 20;
        var normalPen = _isLightMode ? ShellLightNormalPen : ShellNormalPen;
        var chargingPen = _isLightMode ? ShellLightChargingPen : ShellChargingPen;
        var lowPen = _isLightMode ? ShellLightLowPen : ShellLowPen;
        var normalCap = _isLightMode ? CapLightNormalBrush : CapNormalBrush;
        var chargingCap = _isLightMode ? CapLightChargingBrush : CapChargingBrush;
        var lowCap = _isLightMode ? CapLightLowBrush : CapLowBrush;
        var wellBrush = _isLightMode ? WellLightFillBrush : WellFillBrush;

        var shellPen = !_hasBattery
            ? normalPen
            : _isCharging ? chargingPen : isLow ? lowPen : normalPen;
        var capBrush = !_hasBattery
            ? normalCap
            : _isCharging ? chargingCap : isLow ? lowCap : normalCap;

        // Inner glass well + crisp hollow capsule shell
        dc.DrawRoundedRectangle(wellBrush, shellPen, bodyRect, outerR, outerR);

        // Positive terminal cap on right
        var capH = Math.Clamp(h * 0.42, 3.2, 5.2);
        var capRect = new Rect(bodyW + capGap, (h - capH) / 2.0, capW, capH);
        dc.DrawRoundedRectangle(capBrush, null, capRect, capW * 0.48, capW * 0.48);

        // Proportional liquid fill inset inside shell
        const double pad = 1.75;
        var maxFillW = Math.Max(0.0, bodyRect.Width - pad * 2.0);
        var fillH = Math.Max(1.0, bodyRect.Height - pad * 2.0);
        var ratio = _hasBattery ? _percent / 100.0 : 1.0;

        if (ratio > 0.0 && maxFillW > 0.0)
        {
            var fillW = Math.Max(Math.Min(2.0, maxFillW), maxFillW * ratio);
            var fillBrush = !_hasBattery
                ? FillAcBrush
                : _isCharging || _percent >= 50
                    ? FillHighBrush
                    : _percent >= 21 ? FillMediumBrush : FillLowBrush;
            var innerR = Math.Max(0.9, fillH * 0.22);
            dc.DrawRoundedRectangle(
                fillBrush,
                null,
                new Rect(bodyRect.Left + pad, bodyRect.Top + pad, fillW, fillH),
                innerR,
                innerR);
        }

        // Crisp lightning bolt centered when charging or AC
        if (_isCharging || !_hasBattery)
        {
            var s = h * 0.44;
            var m = Matrix.Identity;
            m.Scale(s, s);
            m.Translate(bodyRect.Left + bodyRect.Width / 2.0, bodyRect.Top + bodyRect.Height / 2.0);
            dc.PushTransform(new MatrixTransform(m));
            dc.DrawGeometry(BoltFillBrush, BoltOutlinePen, BoltGeometry);
            dc.Pop();
        }
    }

    private static LinearGradientBrush MakeHorizontalGradient(WpfColor left, WpfColor right)
    {
        return new LinearGradientBrush(left, right, new WpfPoint(0, 0.5), new WpfPoint(1, 0.5));
    }

    private static T Freeze<T>(T freezable) where T : Freezable
    {
        freezable.Freeze();
        return freezable;
    }

    private static WpfPen FreezePen(WpfColor color, double thickness)
    {
        var brush = new SolidColorBrush(color);
        brush.Freeze();
        var pen = new WpfPen(brush, thickness)
        {
            LineJoin = PenLineJoin.Round
        };
        pen.Freeze();
        return pen;
    }
}
