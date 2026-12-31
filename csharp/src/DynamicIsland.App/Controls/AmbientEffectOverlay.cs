using System.Windows;
using System.Windows.Media;
using DynamicIsland.Core;
using WpfBrush = System.Windows.Media.Brush;
using WpfColor = System.Windows.Media.Color;
using WpfPen = System.Windows.Media.Pen;
using WpfPoint = System.Windows.Point;

namespace DynamicIsland.App.Controls;

public sealed class AmbientEffectOverlay : FrameworkElement
{
    private const int WaveSegments = 18;
    private const int MaxPooledTransforms = 32;

    private readonly AmbientSceneEngine _engine = new();
    private bool _initialized;

    // Pooled mutable transforms (zero per-frame MatrixTransform allocations at 60-144 FPS)
    private readonly MatrixTransform[] _particleTransforms = new MatrixTransform[MaxPooledTransforms];

    // Pre-frozen brushes, pens & sculpted vector geometries
    private static readonly (double U, double V, double R, double Phase)[] SkyStars =
    {
        (0.11, 0.16, 1.0, 0.4),
        (0.23, 0.28, 0.85, 1.7),
        (0.39, 0.13, 1.15, 2.9),
        (0.54, 0.24, 0.8, 4.1),
        (0.67, 0.14, 1.1, 0.9),
        (0.76, 0.30, 0.85, 3.3),
        (0.86, 0.18, 1.0, 5.2),
        (0.93, 0.32, 0.75, 2.1)
    };
    private static readonly WpfBrush CloudStarBrush;
    private static readonly WpfBrush[] CloudWaveFills;
    private static readonly WpfPen[] CloudWaveCrests;
    private static readonly WpfBrush[] CloudPuffBrushes;

    private static readonly WpfBrush SnowMistBrush;
    private static readonly WpfBrush[] SnowFlakeBrushes;
    private static readonly WpfPen SnowCrystalPen;
    private static readonly WpfBrush SnowCoreGlintBrush;
    private static readonly StreamGeometry SnowflakeCrystalGeometry;

    private static readonly WpfBrush SakuraTintBrush;
    private static readonly WpfBrush[] SakuraPetalBrushes;
    private static readonly WpfBrush SakuraInnerBlushBrush;
    private static readonly WpfBrush SakuraStamenBrush;
    private static readonly StreamGeometry SakuraPetalGeometry;
    private static readonly StreamGeometry SakuraPetalInnerGeometry;
    private static readonly StreamGeometry SakuraBlossomGeometry;

    private static readonly WpfBrush AutumnTintBrush;
    private static readonly WpfBrush[] AutumnLeafBrushes;
    private static readonly WpfPen AutumnVeinPen;
    private static readonly StreamGeometry AutumnLeafGeometry;

    private static readonly WpfBrush SunCoronaBrush;
    private static readonly WpfBrush SunShaftBrush;
    private static readonly WpfBrush SunFlareFillBrush;
    private static readonly WpfPen SunFlareRingPen;
    private static readonly WpfBrush[] SunDustBrushes;
    private static readonly StreamGeometry StarburstGeometry;

    // Reusable mutable wave & shaft geometries updated in place (zero GC churn)
    private readonly PathGeometry[] _waveGeometries = new PathGeometry[4];
    private readonly PathFigure[] _waveFigures = new PathFigure[4];
    private readonly PolyLineSegment[] _waveSegments = new PolyLineSegment[4];
    private readonly PathGeometry[] _crestGeometries = new PathGeometry[2];
    private readonly PathFigure[] _crestFigures = new PathFigure[2];
    private readonly PolyLineSegment[] _crestSegments = new PolyLineSegment[2];
    private readonly PathGeometry[] _shaftGeometries = new PathGeometry[5];
    private readonly PathFigure[] _shaftFigures = new PathFigure[5];
    private readonly PolyLineSegment[] _shaftSegments = new PolyLineSegment[5];

    public AmbientTheme CurrentTheme => _engine.Theme;

    static AmbientEffectOverlay()
    {
        CloudStarBrush = Freeze(new SolidColorBrush(WpfColor.FromArgb(0xC0, 0xE0, 0xF2, 0xFE)));

        CloudWaveFills = new WpfBrush[]
        {
            Freeze(new SolidColorBrush(WpfColor.FromArgb(0x20, 0x31, 0x2E, 0x81))), // deep twilight back wave
            Freeze(new SolidColorBrush(WpfColor.FromArgb(0x28, 0x38, 0xBD, 0xF8))), // sky cyan mid wave
            Freeze(new SolidColorBrush(WpfColor.FromArgb(0x22, 0x81, 0x8C, 0xF8))), // soft lavender wave
            Freeze(new SolidColorBrush(WpfColor.FromArgb(0x18, 0xE2, 0xE8, 0xF0)))  // silver mist front wave
        };

        CloudWaveCrests = new[]
        {
            FreezePen(WpfColor.FromArgb(0x36, 0xBA, 0xE6, 0xFD), 0.9),
            FreezePen(WpfColor.FromArgb(0x26, 0xFF, 0xFF, 0xFF), 0.75)
        };

        CloudPuffBrushes = new WpfBrush[]
        {
            Freeze(MakeFastCloudBrush(WpfColor.FromArgb(0x24, 0xE2, 0xE8, 0xF0))),
            Freeze(MakeFastCloudBrush(WpfColor.FromArgb(0x20, 0x7D, 0xD3, 0xFC))),
            Freeze(MakeFastCloudBrush(WpfColor.FromArgb(0x1C, 0xA5, 0xB4, 0xFC)))
        };

        SnowMistBrush = Freeze(new LinearGradientBrush(
            WpfColor.FromArgb(0x1C, 0xBA, 0xE6, 0xFD),
            WpfColor.FromArgb(0x00, 0x00, 0x00, 0x00),
            new WpfPoint(0.5, 0.0),
            new WpfPoint(0.5, 0.78)));

        SnowFlakeBrushes = new WpfBrush[]
        {
            Freeze(new SolidColorBrush(WpfColor.FromArgb(0xCC, 0xFF, 0xFF, 0xFF))),
            Freeze(new SolidColorBrush(WpfColor.FromArgb(0x98, 0xE0, 0xF2, 0xFE))),
            Freeze(new SolidColorBrush(WpfColor.FromArgb(0x62, 0xBA, 0xE6, 0xFD)))
        };
        // Scaled in unit space (s ~ 3.5..5.2), so 0.16 renders ~0.6-0.8px crisp ice needles
        SnowCrystalPen = FreezePen(WpfColor.FromArgb(0xD8, 0xE0, 0xF2, 0xFE), 0.16);
        SnowCoreGlintBrush = Freeze(new SolidColorBrush(WpfColor.FromArgb(0xEE, 0xFF, 0xFF, 0xFF)));
        SnowflakeCrystalGeometry = BuildSnowflakeCrystalGeometry();

        SakuraTintBrush = Freeze(new LinearGradientBrush(
            WpfColor.FromArgb(0x24, 0xF4, 0x72, 0xB6),
            WpfColor.FromArgb(0x00, 0x00, 0x00, 0x00),
            new WpfPoint(0.92, 0.08),
            new WpfPoint(0.22, 0.88)));

        SakuraPetalBrushes = new WpfBrush[]
        {
            Freeze(new SolidColorBrush(WpfColor.FromArgb(0xCC, 0xF9, 0xA8, 0xD4))),
            Freeze(new SolidColorBrush(WpfColor.FromArgb(0xC0, 0xFB, 0xCF, 0xE8))),
            Freeze(new SolidColorBrush(WpfColor.FromArgb(0xB8, 0xF4, 0x72, 0xB6)))
        };
        SakuraInnerBlushBrush = Freeze(new SolidColorBrush(WpfColor.FromArgb(0x98, 0xF4, 0x3F, 0x5E)));
        SakuraStamenBrush = Freeze(new SolidColorBrush(WpfColor.FromArgb(0xE8, 0xFD, 0xE0, 0x47)));
        SakuraPetalGeometry = BuildSakuraPetalGeometry();
        SakuraPetalInnerGeometry = BuildSakuraPetalInnerGeometry();
        SakuraBlossomGeometry = BuildSakuraBlossomGeometry();

        AutumnTintBrush = Freeze(new LinearGradientBrush(
            WpfColor.FromArgb(0x22, 0xF5, 0x9E, 0x0B),
            WpfColor.FromArgb(0x00, 0x00, 0x00, 0x00),
            new WpfPoint(0.08, 0.92),
            new WpfPoint(0.76, 0.18)));

        AutumnLeafBrushes = new WpfBrush[]
        {
            Freeze(new SolidColorBrush(WpfColor.FromArgb(0xD0, 0xFC, 0xD3, 0x4D))), // golden yellow
            Freeze(new SolidColorBrush(WpfColor.FromArgb(0xC4, 0xF5, 0x9E, 0x0B))), // warm amber
            Freeze(new SolidColorBrush(WpfColor.FromArgb(0xBC, 0xEA, 0x58, 0x0C)))  // maple burnt-orange
        };
        // Scaled in unit space (s ~ 4.4..8.0), so 0.11 renders crisp ~0.5-0.8px radiating veins
        AutumnVeinPen = FreezePen(WpfColor.FromArgb(0x9C, 0x78, 0x35, 0x0F), 0.11);
        AutumnLeafGeometry = BuildMapleLeafGeometry();

        SunCoronaBrush = Freeze(new LinearGradientBrush(
            new GradientStopCollection
            {
                new GradientStop(WpfColor.FromArgb(0x56, 0xFE, 0xF0, 0x8A), 0.0),
                new GradientStop(WpfColor.FromArgb(0x26, 0xF5, 0x9E, 0x0B), 0.38),
                new GradientStop(WpfColor.FromArgb(0x00, 0x00, 0x00, 0x00), 0.86)
            },
            new WpfPoint(0.0, 0.0),
            new WpfPoint(0.75, 0.95)));

        SunShaftBrush = Freeze(new LinearGradientBrush(
            new GradientStopCollection
            {
                new GradientStop(WpfColor.FromArgb(0x38, 0xFD, 0xE6, 0x8A), 0.0),
                new GradientStop(WpfColor.FromArgb(0x18, 0xF5, 0x9E, 0x0B), 0.54),
                new GradientStop(WpfColor.FromArgb(0x00, 0x00, 0x00, 0x00), 1.0)
            },
            new WpfPoint(0.0, 0.0),
            new WpfPoint(1.0, 1.0)));

        SunFlareFillBrush = Freeze(new SolidColorBrush(WpfColor.FromArgb(0x10, 0xFE, 0xF3, 0xC7)));
        SunFlareRingPen = FreezePen(WpfColor.FromArgb(0x24, 0xFD, 0xE6, 0x8A), 0.8);

        SunDustBrushes = new WpfBrush[]
        {
            Freeze(new SolidColorBrush(WpfColor.FromArgb(0xC4, 0xFE, 0xF3, 0xC7))),
            Freeze(new SolidColorBrush(WpfColor.FromArgb(0x9A, 0xFD, 0xE6, 0x8A))),
            Freeze(new SolidColorBrush(WpfColor.FromArgb(0x74, 0xF5, 0x9E, 0x0B)))
        };
        StarburstGeometry = BuildStarburstGeometry();
    }

    public AmbientEffectOverlay()
    {
        IsHitTestVisible = false;
        SnapsToDevicePixels = false;

        for (var i = 0; i < MaxPooledTransforms; i++)
        {
            _particleTransforms[i] = new MatrixTransform(Matrix.Identity);
        }

        for (var i = 0; i < _waveGeometries.Length; i++)
        {
            var pts = new PointCollection(WaveSegments + 2);
            for (var p = 0; p < WaveSegments + 2; p++) pts.Add(new WpfPoint());
            var seg = new PolyLineSegment(pts, true);
            var fig = new PathFigure(new WpfPoint(), new PathSegment[] { seg }, true);
            var geo = new PathGeometry(new[] { fig });

            _waveSegments[i] = seg;
            _waveFigures[i] = fig;
            _waveGeometries[i] = geo;
        }

        for (var i = 0; i < _crestGeometries.Length; i++)
        {
            var pts = new PointCollection(WaveSegments + 1);
            for (var p = 0; p < WaveSegments + 1; p++) pts.Add(new WpfPoint());
            var seg = new PolyLineSegment(pts, true);
            var fig = new PathFigure(new WpfPoint(), new PathSegment[] { seg }, false);
            var geo = new PathGeometry(new[] { fig });

            _crestSegments[i] = seg;
            _crestFigures[i] = fig;
            _crestGeometries[i] = geo;
        }

        for (var i = 0; i < _shaftGeometries.Length; i++)
        {
            var seg = new PolyLineSegment(new[] { new WpfPoint(), new WpfPoint(), new WpfPoint() }, true);
            var fig = new PathFigure(new WpfPoint(), new PathSegment[] { seg }, true);
            var geo = new PathGeometry(new[] { fig });

            _shaftSegments[i] = seg;
            _shaftFigures[i] = fig;
            _shaftGeometries[i] = geo;
        }
    }

    public void SetTheme(AmbientTheme theme)
    {
        var w = ActualWidth > 1 ? ActualWidth : 440.0;
        var h = ActualHeight > 1 ? ActualHeight : 182.0;
        _engine.SetTheme(theme, w, h);
        _initialized = true;
        InvalidateVisual();
    }

    public void AdvanceFrame(double dtSec)
    {
        if (!_initialized)
        {
            var wInit = ActualWidth > 1 ? ActualWidth : 440.0;
            var hInit = ActualHeight > 1 ? ActualHeight : 182.0;
            _engine.SetTheme(_engine.Theme, wInit, hInit);
            _initialized = true;
        }

        if (_engine.Theme == AmbientTheme.None) return;

        var w = ActualWidth > 1 ? ActualWidth : 198.0;
        var h = ActualHeight > 1 ? ActualHeight : 26.0;
        _engine.Step(dtSec, w, h);
        InvalidateVisual();
    }

    protected override void OnRender(DrawingContext dc)
    {
        var w = ActualWidth;
        var h = ActualHeight;
        if (w <= 2 || h <= 2 || _engine.Theme == AmbientTheme.None)
        {
            return;
        }

        if (!_initialized)
        {
            _engine.SetTheme(_engine.Theme, w, h);
            _initialized = true;
        }

        var t = _engine.TimeSec;

        switch (_engine.Theme)
        {
            case AmbientTheme.CloudWaves:
                DrawCloudWaves(dc, w, h, t);
                break;
            case AmbientTheme.Snow:
                DrawSnow(dc, w, h, t);
                break;
            case AmbientTheme.Sakura:
                DrawSakura(dc, w, h, t);
                break;
            case AmbientTheme.AutumnLeaves:
                DrawAutumnLeaves(dc, w, h, t);
                break;
            case AmbientTheme.Sunbeams:
                DrawSunbeams(dc, w, h, t);
                break;
        }
    }

    private void DrawCloudWaves(DrawingContext dc, double w, double h, double t)
    {
        // Upper-sky twinkling micro-stars in expanded view
        if (h >= 50)
        {
            for (var i = 0; i < SkyStars.Length; i++)
            {
                var st = SkyStars[i];
                var twinkle = 0.25 + 0.65 * (0.5 + 0.5 * Math.Sin(t * 2.1 + st.Phase));
                dc.PushOpacity(twinkle);
                dc.DrawEllipse(CloudStarBrush, null, new WpfPoint(st.U * w, st.V * h), st.R, st.R);
                dc.Pop();
            }
        }

        var isCompact = h < 50;
        var compactScale = isCompact ? 0.50 : 1.0;

        // Silky cloud ribbons (skip faintest back ribbon in Compact pill to cut fill overdraw)
        if (!isCompact)
        {
            DrawWaveLayer(dc, 0, w, h, t, baseRatio: 0.45, amp: 14.0, freq: 1.15, speed: 0.34, phase: 2.3, drawCrest: false, crestIndex: 0);
        }
        DrawWaveLayer(dc, 1, w, h, t, baseRatio: 0.56, amp: 12.5 * compactScale, freq: 1.55, speed: 0.55, phase: 0.0, drawCrest: true, crestIndex: 0);
        DrawWaveLayer(dc, 2, w, h, t, baseRatio: 0.67, amp: 10.5 * compactScale, freq: 2.05, speed: -0.44, phase: 1.7, drawCrest: !isCompact, crestIndex: 1);
        DrawWaveLayer(dc, 3, w, h, t, baseRatio: 0.78, amp: 8.5 * compactScale, freq: 2.45, speed: 0.72, phase: 3.1, drawCrest: false, crestIndex: 0);

        // Soft drifting cloud puffs
        var particles = _engine.Particles;
        var count = isCompact ? Math.Min(6, particles.Count) : particles.Count;
        for (var i = 0; i < count; i++)
        {
            var p = particles[i];
            var rx = p.Size * (isCompact ? 0.70 : 1.18);
            var ry = p.Size * (isCompact ? 0.32 : 0.44);
            var brush = CloudPuffBrushes[p.Variant % CloudPuffBrushes.Length];
            dc.PushOpacity(p.Opacity);
            dc.DrawEllipse(brush, null, new WpfPoint(p.X, p.Y), rx, ry);
            dc.Pop();
        }
    }

    private void DrawWaveLayer(
        DrawingContext dc, int layerIdx, double w, double h, double t,
        double baseRatio, double amp, double freq, double speed, double phase,
        bool drawCrest, int crestIndex)
    {
        var baseY = h * baseRatio;
        var fillFig = _waveFigures[layerIdx];
        var fillPts = _waveSegments[layerIdx].Points;
        fillFig.StartPoint = new WpfPoint(0, h);

        var crestPts = drawCrest ? _crestSegments[crestIndex].Points : null;

        for (var i = 0; i <= WaveSegments; i++)
        {
            var u = (double)i / WaveSegments;
            var x = u * w;
            var wave = Math.Sin(u * Math.PI * 2.0 * freq + t * speed + phase) * amp
                       + Math.Cos(u * Math.PI * 1.3 - t * speed * 0.65 + phase) * (amp * 0.42);
            var y = baseY + wave;

            fillPts[i] = new WpfPoint(x, y);
            if (drawCrest && crestPts is not null)
            {
                if (i == 0)
                {
                    _crestFigures[crestIndex].StartPoint = new WpfPoint(x, y);
                    crestPts[0] = new WpfPoint(x, y);
                }
                else
                {
                    crestPts[i] = new WpfPoint(x, y);
                }
            }
        }

        fillPts[WaveSegments + 1] = new WpfPoint(w, h);
        dc.DrawGeometry(CloudWaveFills[layerIdx], null, _waveGeometries[layerIdx]);
        if (drawCrest)
        {
            dc.DrawGeometry(null, CloudWaveCrests[crestIndex], _crestGeometries[crestIndex]);
        }
    }

    private void DrawSnow(DrawingContext dc, double w, double h, double t)
    {
        dc.DrawRectangle(SnowMistBrush, null, new Rect(0, 0, w, h));

        var particles = _engine.Particles;
        for (var i = 0; i < particles.Count && i < MaxPooledTransforms; i++)
        {
            var p = particles[i];
            var shimmer = 0.84 + 0.16 * Math.Sin(t * 2.3 + p.Phase);
            var brush = SnowFlakeBrushes[p.Variant % SnowFlakeBrushes.Length];

            dc.PushOpacity(p.Opacity * shimmer);
            if (p.Size >= 2.0 && h >= 50)
            {
                // Rotating 6-pointed crystalline snowflake
                var s = p.Size * 1.9;
                var m = Matrix.Identity;
                m.Scale(s, s);
                m.Rotate(p.RotationDeg);
                m.Translate(p.X, p.Y);
                _particleTransforms[i].Matrix = m;

                dc.PushTransform(_particleTransforms[i]);
                dc.DrawGeometry(null, SnowCrystalPen, SnowflakeCrystalGeometry);
                dc.DrawEllipse(SnowCoreGlintBrush, null, new WpfPoint(0, 0), 0.16, 0.16);
                dc.Pop();
            }
            else
            {
                // Soft depth bokeh snow orb
                var r = p.Size * (h < 50 ? 0.72 : 1.0);
                dc.DrawEllipse(brush, null, new WpfPoint(p.X, p.Y), r, r);
            }
            dc.Pop();
        }
    }

    private void DrawSakura(DrawingContext dc, double w, double h, double t)
    {
        dc.DrawRectangle(SakuraTintBrush, null, new Rect(0, 0, w, h));

        var particles = _engine.Particles;
        var compactFactor = h < 50 ? 0.70 : 1.0;

        for (var i = 0; i < particles.Count && i < MaxPooledTransforms; i++)
        {
            var p = particles[i];
            var flutterScaleY = 0.60 + 0.40 * Math.Abs(Math.Cos(t * 2.2 + p.Phase));
            var isFullBlossom = h >= 50 && i % 5 == 0;
            var s = p.Size * compactFactor * (isFullBlossom ? 1.18 : 1.0);

            var m = Matrix.Identity;
            m.Scale(s, s * (isFullBlossom ? 0.85 + 0.15 * flutterScaleY : flutterScaleY));
            m.Rotate(p.RotationDeg);
            m.Translate(p.X, p.Y);
            _particleTransforms[i].Matrix = m;

            dc.PushOpacity(p.Opacity);
            dc.PushTransform(_particleTransforms[i]);
            if (isFullBlossom)
            {
                dc.DrawGeometry(SakuraPetalBrushes[p.Variant % SakuraPetalBrushes.Length], null, SakuraBlossomGeometry);
                dc.DrawEllipse(SakuraStamenBrush, null, new WpfPoint(0, 0), 0.22, 0.22);
            }
            else
            {
                dc.DrawGeometry(SakuraPetalBrushes[p.Variant % SakuraPetalBrushes.Length], null, SakuraPetalGeometry);
                dc.DrawGeometry(SakuraInnerBlushBrush, null, SakuraPetalInnerGeometry);
            }
            dc.Pop();
            dc.Pop();
        }
    }

    private void DrawAutumnLeaves(DrawingContext dc, double w, double h, double t)
    {
        dc.DrawRectangle(AutumnTintBrush, null, new Rect(0, 0, w, h));

        var particles = _engine.Particles;
        var compactFactor = h < 50 ? 0.68 : 1.0;

        for (var i = 0; i < particles.Count && i < MaxPooledTransforms; i++)
        {
            var p = particles[i];
            var tumble = 0.56 + 0.44 * Math.Abs(Math.Cos(t * 2.0 + p.Phase));
            var s = p.Size * compactFactor * 1.15;

            var m = Matrix.Identity;
            m.Scale(s, s * tumble);
            m.Rotate(p.RotationDeg);
            m.Translate(p.X, p.Y);
            _particleTransforms[i].Matrix = m;

            dc.PushOpacity(p.Opacity);
            dc.PushTransform(_particleTransforms[i]);
            dc.DrawGeometry(AutumnLeafBrushes[p.Variant % AutumnLeafBrushes.Length], null, AutumnLeafGeometry);
            dc.DrawLine(AutumnVeinPen, new WpfPoint(0.0, 1.02), new WpfPoint(0.0, -0.78));
            dc.DrawLine(AutumnVeinPen, new WpfPoint(0.0, 0.16), new WpfPoint(-0.70, 0.04));
            dc.DrawLine(AutumnVeinPen, new WpfPoint(0.0, 0.16), new WpfPoint(0.70, 0.04));
            dc.Pop();
            dc.Pop();
        }
    }

    private void DrawSunbeams(DrawingContext dc, double w, double h, double t)
    {
        // Breathing golden solar corona anchored top-left
        var coronaAlpha = 0.78 + 0.22 * Math.Sin(t * 0.9);
        dc.PushOpacity(coronaAlpha);
        dc.DrawRectangle(SunCoronaBrush, null, new Rect(0, 0, w, h));
        dc.Pop();

        // 5 volumetric light shafts with gentle angular sway
        var sway0 = Math.Sin(t * 0.45 + 0.0) * w * 0.020;
        var sway1 = Math.Sin(t * 0.52 + 1.2) * w * 0.018;
        var sway2 = Math.Sin(t * 0.40 + 2.4) * w * 0.022;
        var sway3 = Math.Sin(t * 0.48 + 3.7) * w * 0.016;
        var sway4 = Math.Sin(t * 0.42 + 4.9) * w * 0.018;

        DrawLightShaft(dc, 0, h, topX: w * -0.05, topWidth: w * 0.13, bottomOffset: w * 0.24 + sway0, bottomWidth: w * 0.19,
            alpha: 0.46 + 0.18 * Math.Sin(t * 0.7 + 0.0));
        DrawLightShaft(dc, 1, h, topX: w * 0.08, topWidth: w * 0.10, bottomOffset: w * 0.40 + sway1, bottomWidth: w * 0.15,
            alpha: 0.36 + 0.16 * Math.Sin(t * 0.9 + 1.4));
        DrawLightShaft(dc, 2, h, topX: w * 0.20, topWidth: w * 0.09, bottomOffset: w * 0.56 + sway2, bottomWidth: w * 0.16,
            alpha: 0.30 + 0.14 * Math.Sin(t * 0.65 + 2.8));
        DrawLightShaft(dc, 3, h, topX: w * 0.33, topWidth: w * 0.08, bottomOffset: w * 0.72 + sway3, bottomWidth: w * 0.14,
            alpha: 0.24 + 0.12 * Math.Sin(t * 0.8 + 4.1));
        DrawLightShaft(dc, 4, h, topX: w * 0.45, topWidth: w * 0.06, bottomOffset: w * 0.87 + sway4, bottomWidth: w * 0.12,
            alpha: 0.19 + 0.10 * Math.Sin(t * 0.72 + 5.2));

        // 3 subtle translucent lens-flare bokeh rings along diagonal sun axis
        if (h >= 50)
        {
            var flarePulse = 0.72 + 0.28 * Math.Sin(t * 1.15);
            dc.PushOpacity(flarePulse);
            dc.DrawEllipse(SunFlareFillBrush, SunFlareRingPen, new WpfPoint(w * 0.24, h * 0.32), 14, 14);
            dc.DrawEllipse(SunFlareFillBrush, SunFlareRingPen, new WpfPoint(w * 0.48, h * 0.55), 9.5, 9.5);
            dc.DrawEllipse(SunFlareFillBrush, SunFlareRingPen, new WpfPoint(w * 0.72, h * 0.75), 18, 18);
            dc.Pop();
        }

        // Sparkling golden dust motes & 4-point starburst sparkles
        var particles = _engine.Particles;
        for (var i = 0; i < particles.Count && i < MaxPooledTransforms; i++)
        {
            var p = particles[i];
            var pulse = 0.45 + 0.55 * Math.Abs(Math.Sin(t * 1.9 + p.Phase));
            var brush = SunDustBrushes[p.Variant % SunDustBrushes.Length];

            dc.PushOpacity(p.Opacity * pulse);
            if (p.Size >= 1.9 && h >= 50)
            {
                var s = p.Size * 1.95 * (0.75 + 0.25 * pulse);
                var m = Matrix.Identity;
                m.Scale(s, s);
                m.Rotate(t * 18.0 + p.Phase * 40.0);
                m.Translate(p.X, p.Y);
                _particleTransforms[i].Matrix = m;

                dc.PushTransform(_particleTransforms[i]);
                dc.DrawGeometry(brush, null, StarburstGeometry);
                dc.Pop();
            }
            else
            {
                var r = p.Size * (h < 50 ? 0.75 : 1.0);
                dc.DrawEllipse(brush, null, new WpfPoint(p.X, p.Y), r, r);
            }
            dc.Pop();
        }
    }

    private void DrawLightShaft(
        DrawingContext dc, int shaftIdx, double h,
        double topX, double topWidth, double bottomOffset, double bottomWidth, double alpha)
    {
        _shaftFigures[shaftIdx].StartPoint = new WpfPoint(topX, -4);
        _shaftSegments[shaftIdx].Points[0] = new WpfPoint(topX + topWidth, -4);
        _shaftSegments[shaftIdx].Points[1] = new WpfPoint(bottomOffset + bottomWidth, h + 4);
        _shaftSegments[shaftIdx].Points[2] = new WpfPoint(bottomOffset, h + 4);

        dc.PushOpacity(Math.Clamp(alpha, 0.0, 1.0));
        dc.DrawGeometry(SunShaftBrush, null, _shaftGeometries[shaftIdx]);
        dc.Pop();
    }

    private static StreamGeometry BuildSnowflakeCrystalGeometry()
    {
        var g = new StreamGeometry();
        using (var ctx = g.Open())
        {
            for (var arm = 0; arm < 6; arm++)
            {
                var rad = arm * Math.PI / 3.0;
                var cos = Math.Cos(rad);
                var sin = Math.Sin(rad);
                var tip = new WpfPoint(cos, sin);
                ctx.BeginFigure(new WpfPoint(0, 0), isFilled: false, isClosed: false);
                ctx.LineTo(tip, true, false);

                // Symmetrical chevron side barbs at 62% arm length
                const double bx = 0.62;
                const double barbLen = 0.30;
                var basePt = new WpfPoint(cos * bx, sin * bx);
                var b1 = new WpfPoint(
                    basePt.X + Math.Cos(rad + Math.PI / 3.0) * barbLen,
                    basePt.Y + Math.Sin(rad + Math.PI / 3.0) * barbLen);
                var b2 = new WpfPoint(
                    basePt.X + Math.Cos(rad - Math.PI / 3.0) * barbLen,
                    basePt.Y + Math.Sin(rad - Math.PI / 3.0) * barbLen);
                ctx.BeginFigure(b1, isFilled: false, isClosed: false);
                ctx.LineTo(basePt, true, false);
                ctx.LineTo(b2, true, false);
            }
        }
        g.Freeze();
        return g;
    }

    private static StreamGeometry BuildSakuraPetalGeometry()
    {
        var g = new StreamGeometry();
        using (var ctx = g.Open())
        {
            ctx.BeginFigure(new WpfPoint(0.0, 0.95), isFilled: true, isClosed: true);
            ctx.BezierTo(new WpfPoint(-0.78, 0.35), new WpfPoint(-0.85, -0.58), new WpfPoint(-0.26, -0.82), true, true);
            ctx.LineTo(new WpfPoint(0.0, -0.52), true, true);
            ctx.LineTo(new WpfPoint(0.26, -0.82), true, true);
            ctx.BezierTo(new WpfPoint(0.85, -0.58), new WpfPoint(0.78, 0.35), new WpfPoint(0.0, 0.95), true, true);
        }
        g.Freeze();
        return g;
    }

    private static StreamGeometry BuildSakuraPetalInnerGeometry()
    {
        var g = new StreamGeometry();
        using (var ctx = g.Open())
        {
            ctx.BeginFigure(new WpfPoint(0.0, 0.88), isFilled: true, isClosed: true);
            ctx.BezierTo(new WpfPoint(-0.34, 0.45), new WpfPoint(-0.30, 0.05), new WpfPoint(0.0, -0.05), true, true);
            ctx.BezierTo(new WpfPoint(0.30, 0.05), new WpfPoint(0.34, 0.45), new WpfPoint(0.0, 0.88), true, true);
        }
        g.Freeze();
        return g;
    }

    private static StreamGeometry BuildSakuraBlossomGeometry()
    {
        var g = new StreamGeometry();
        using (var ctx = g.Open())
        {
            for (var k = 0; k < 5; k++)
            {
                var rad = k * 2.0 * Math.PI / 5.0 - Math.PI / 2.0;
                var dirX = Math.Cos(rad);
                var dirY = Math.Sin(rad);
                var perpX = -dirY;
                var perpY = dirX;

                var c1 = new WpfPoint(dirX * 0.48 + perpX * 0.38, dirY * 0.48 + perpY * 0.38);
                var tipL = new WpfPoint(dirX * 0.98 + perpX * 0.14, dirY * 0.98 + perpY * 0.14);
                var notch = new WpfPoint(dirX * 0.78, dirY * 0.78);
                var tipR = new WpfPoint(dirX * 0.98 - perpX * 0.14, dirY * 0.98 - perpY * 0.14);
                var c2 = new WpfPoint(dirX * 0.48 - perpX * 0.38, dirY * 0.48 - perpY * 0.38);

                ctx.BeginFigure(new WpfPoint(0, 0), isFilled: true, isClosed: true);
                ctx.QuadraticBezierTo(c1, tipL, true, true);
                ctx.LineTo(notch, true, true);
                ctx.LineTo(tipR, true, true);
                ctx.QuadraticBezierTo(c2, new WpfPoint(0, 0), true, true);
            }
        }
        g.Freeze();
        return g;
    }

    private static StreamGeometry BuildMapleLeafGeometry()
    {
        var g = new StreamGeometry();
        using (var ctx = g.Open())
        {
            ctx.BeginFigure(new WpfPoint(0.0, 1.02), isFilled: true, isClosed: true);
            // Lower-left basal lobe
            ctx.LineTo(new WpfPoint(-0.18, 0.56), true, true);
            ctx.LineTo(new WpfPoint(-0.66, 0.62), true, true);
            ctx.LineTo(new WpfPoint(-0.54, 0.32), true, true);
            // Wide mid-left pointed lobe
            ctx.LineTo(new WpfPoint(-0.98, 0.02), true, true);
            ctx.LineTo(new WpfPoint(-0.60, -0.14), true, true);
            ctx.LineTo(new WpfPoint(-0.72, -0.34), true, true);
            ctx.LineTo(new WpfPoint(-0.34, -0.30), true, true);
            // Tall central pointed lobe
            ctx.LineTo(new WpfPoint(-0.24, -0.66), true, true);
            ctx.LineTo(new WpfPoint(0.0, -1.02), true, true);
            ctx.LineTo(new WpfPoint(0.24, -0.66), true, true);
            // Right mirror lobes
            ctx.LineTo(new WpfPoint(0.34, -0.30), true, true);
            ctx.LineTo(new WpfPoint(0.72, -0.34), true, true);
            ctx.LineTo(new WpfPoint(0.60, -0.14), true, true);
            ctx.LineTo(new WpfPoint(0.98, 0.02), true, true);
            ctx.LineTo(new WpfPoint(0.54, 0.32), true, true);
            ctx.LineTo(new WpfPoint(0.66, 0.62), true, true);
            ctx.LineTo(new WpfPoint(0.18, 0.56), true, true);
        }
        g.Freeze();
        return g;
    }

    private static StreamGeometry BuildStarburstGeometry()
    {
        var g = new StreamGeometry();
        using (var ctx = g.Open())
        {
            ctx.BeginFigure(new WpfPoint(0, -1.0), isFilled: true, isClosed: true);
            ctx.QuadraticBezierTo(new WpfPoint(0.14, -0.14), new WpfPoint(1.0, 0), true, true);
            ctx.QuadraticBezierTo(new WpfPoint(0.14, 0.14), new WpfPoint(0, 1.0), true, true);
            ctx.QuadraticBezierTo(new WpfPoint(-0.14, 0.14), new WpfPoint(-1.0, 0), true, true);
            ctx.QuadraticBezierTo(new WpfPoint(-0.14, -0.14), new WpfPoint(0, -1.0), true, true);
        }
        g.Freeze();
        return g;
    }

    private static WpfBrush MakeFastCloudBrush(WpfColor peakColor)
    {
        return new LinearGradientBrush(
            peakColor,
            WpfColor.FromArgb(0x02, peakColor.R, peakColor.G, peakColor.B),
            new WpfPoint(0.5, 0.0),
            new WpfPoint(0.5, 1.0));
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
            StartLineCap = PenLineCap.Round,
            EndLineCap = PenLineCap.Round
        };
        pen.Freeze();
        return pen;
    }
}
