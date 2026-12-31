using System.Windows;
using System.Windows.Media;

namespace DynamicIsland.App.Controls;

public sealed class CircularRingGauge : FrameworkElement
{
    private double _progress;
    private double _thickness = 3.8;
    private Color _ringColor = Color.FromRgb(0xF5, 0x9E, 0x0B);
    private Color _trackColor = Color.FromArgb(0x28, 0xFF, 0xFF, 0xFF);
    private bool _pensBuilt;

    private Pen _ringPen;
    private Pen _trackPen;

    private StreamGeometry? _arcGeometry;
    private double _geomProgress = -1.0;
    private double _geomWidth;
    private double _geomHeight;
    private double _geomThickness;
    private bool _geometryValid;

    public double Progress => _progress;

    public CircularRingGauge()
    {
        IsHitTestVisible = false;
        SnapsToDevicePixels = false;

        _ringPen = FreezeRoundPen(_ringColor, _thickness);
        _trackPen = FreezeRoundPen(_trackColor, _thickness);
        _pensBuilt = true;
    }

    public void UpdateState(double progress01, Color ringColor, Color trackColor, double thickness = 3.8)
    {
        var clampedProgress = double.IsNaN(progress01) || double.IsInfinity(progress01)
            ? 0.0
            : Math.Clamp(progress01, 0.0, 1.0);
        var clampedThickness = double.IsNaN(thickness) || double.IsInfinity(thickness)
            ? 3.8
            : Math.Clamp(thickness, 1.0, 24.0);

        var thicknessChanged = Math.Abs(clampedThickness - _thickness) >= 0.01;
        var ringPenChanged = !_pensBuilt || _ringColor != ringColor || thicknessChanged;
        var trackPenChanged = !_pensBuilt || _trackColor != trackColor || thicknessChanged;

        _progress = clampedProgress;
        _thickness = clampedThickness;

        if (ringPenChanged)
        {
            _ringColor = ringColor;
            _ringPen = FreezeRoundPen(ringColor, clampedThickness);
        }

        if (trackPenChanged)
        {
            _trackColor = trackColor;
            _trackPen = FreezeRoundPen(trackColor, clampedThickness);
        }

        _pensBuilt = true;

        var (w, h) = GetEffectiveSize();
        var sizeChanged = Math.Abs(w - _geomWidth) >= 0.25
            || Math.Abs(h - _geomHeight) >= 0.25
            || Math.Abs(clampedThickness - _geomThickness) >= 0.01;

        var crossedEmpty = (clampedProgress <= 0.001) != (_geomProgress <= 0.001);
        var crossedFull = (clampedProgress >= 0.999) != (_geomProgress >= 0.999);
        var progressChanged = !_geometryValid
            || Math.Abs(clampedProgress - _geomProgress) >= 0.003
            || crossedEmpty
            || crossedFull;

        if (progressChanged || sizeChanged)
        {
            if (w > clampedThickness + 2.0 && h > clampedThickness + 2.0)
            {
                RebuildArcGeometry(w, h, clampedThickness, clampedProgress);
            }
            else
            {
                _geometryValid = false;
            }
        }

        if (ringPenChanged || trackPenChanged || progressChanged || sizeChanged)
        {
            InvalidateVisual();
        }
    }

    protected override void OnRenderSizeChanged(SizeChangedInfo sizeInfo)
    {
        base.OnRenderSizeChanged(sizeInfo);

        var w = sizeInfo.NewSize.Width;
        var h = sizeInfo.NewSize.Height;
        if (w <= _thickness + 2.0 || h <= _thickness + 2.0)
        {
            return;
        }

        if (!_geometryValid
            || Math.Abs(w - _geomWidth) >= 0.25
            || Math.Abs(h - _geomHeight) >= 0.25
            || Math.Abs(_thickness - _geomThickness) >= 0.01)
        {
            RebuildArcGeometry(w, h, _thickness, _progress);
            InvalidateVisual();
        }
    }

    protected override void OnRender(DrawingContext dc)
    {
        var w = ActualWidth;
        var h = ActualHeight;
        if (w <= _thickness + 2.0 || h <= _thickness + 2.0)
        {
            return;
        }

        var radius = ComputeRadius(w, h, _thickness);
        if (radius <= 0.5)
        {
            return;
        }

        var center = new Point(w * 0.5, h * 0.5);
        dc.DrawEllipse(null, _trackPen, center, radius, radius);

        if (_progress >= 0.999)
        {
            dc.DrawEllipse(null, _ringPen, center, radius, radius);
        }
        else if (_progress > 0.001 && _arcGeometry is not null)
        {
            dc.DrawGeometry(null, _ringPen, _arcGeometry);
        }
    }

    private void RebuildArcGeometry(double w, double h, double thickness, double progress)
    {
        _geomWidth = w;
        _geomHeight = h;
        _geomThickness = thickness;
        _geomProgress = progress;
        _geometryValid = true;

        if (progress <= 0.001 || progress >= 0.999)
        {
            _arcGeometry = null;
            return;
        }

        var radius = ComputeRadius(w, h, thickness);
        if (radius <= 0.5)
        {
            _arcGeometry = null;
            return;
        }

        var cx = w * 0.5;
        var cy = h * 0.5;
        var effectiveProgress = Math.Clamp(progress, 0.004, 0.9985);
        var startPoint = new Point(cx, cy - radius);
        var endAngleRad = -Math.PI * 0.5 + effectiveProgress * Math.PI * 2.0;
        var endPoint = new Point(
            cx + Math.Cos(endAngleRad) * radius,
            cy + Math.Sin(endAngleRad) * radius);

        var geom = new StreamGeometry();
        using (var ctx = geom.Open())
        {
            ctx.BeginFigure(startPoint, isFilled: false, isClosed: false);
            ctx.ArcTo(
                endPoint,
                new Size(radius, radius),
                rotationAngle: 0.0,
                isLargeArc: effectiveProgress > 0.5,
                sweepDirection: SweepDirection.Clockwise,
                isStroked: true,
                isSmoothJoin: false);
        }

        geom.Freeze();
        _arcGeometry = geom;
    }

    private (double Width, double Height) GetEffectiveSize()
    {
        var w = ActualWidth > 0.0 ? ActualWidth : (!double.IsNaN(Width) ? Width : 0.0);
        var h = ActualHeight > 0.0 ? ActualHeight : (!double.IsNaN(Height) ? Height : 0.0);
        return (w, h);
    }

    private static double ComputeRadius(double w, double h, double thickness)
    {
        return (Math.Min(w, h) - thickness) * 0.5 - 0.5;
    }

    private static Pen FreezeRoundPen(Color color, double thickness)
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
}
