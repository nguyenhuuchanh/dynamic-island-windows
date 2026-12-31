namespace DynamicIsland.Core;

public enum AmbientTheme
{
    CloudWaves,
    Snow,
    Sakura,
    AutumnLeaves,
    Sunbeams,
    None
}

public sealed class AmbientParticle
{
    public double X { get; set; }
    public double Y { get; set; }
    public double Vx { get; set; }
    public double Vy { get; set; }
    public double Size { get; set; }
    public double Opacity { get; set; }
    public double Phase { get; set; }
    public double RotationDeg { get; set; }
    public double SpinDegPerSec { get; set; }
    public int Variant { get; set; }
}

public sealed class AmbientSceneEngine
{
    private readonly List<AmbientParticle> _particles = new(32);
    private readonly Random _rng;
    private double _lastWidth;
    private double _lastHeight;

    public AmbientTheme Theme { get; private set; } = AmbientTheme.CloudWaves;
    public double TimeSec { get; private set; }
    public IReadOnlyList<AmbientParticle> Particles => _particles;

    public static IReadOnlyList<AmbientTheme> AllThemes { get; } = new[]
    {
        AmbientTheme.CloudWaves,
        AmbientTheme.Snow,
        AmbientTheme.Sakura,
        AmbientTheme.AutumnLeaves,
        AmbientTheme.Sunbeams,
        AmbientTheme.None
    };

    public AmbientSceneEngine(int seed = 20261229)
    {
        _rng = new Random(seed);
    }

    public static string GetDisplayName(AmbientTheme theme) => theme switch
    {
        AmbientTheme.CloudWaves => "Sóng mây",
        AmbientTheme.Snow => "Tuyết rơi",
        AmbientTheme.Sakura => "Hoa đào",
        AmbientTheme.AutumnLeaves => "Lá vàng",
        AmbientTheme.Sunbeams => "Nắng chói",
        AmbientTheme.None => "Tắt",
        _ => "Sóng mây"
    };

    public static string GetShortLabel(AmbientTheme theme) => theme switch
    {
        AmbientTheme.CloudWaves => "Mây",
        AmbientTheme.Snow => "Tuyết",
        AmbientTheme.Sakura => "Đào",
        AmbientTheme.AutumnLeaves => "Lá vàng",
        AmbientTheme.Sunbeams => "Nắng",
        AmbientTheme.None => "Tắt",
        _ => "Mây"
    };

    public static AmbientTheme NextTheme(AmbientTheme current) => current switch
    {
        AmbientTheme.CloudWaves => AmbientTheme.Snow,
        AmbientTheme.Snow => AmbientTheme.Sakura,
        AmbientTheme.Sakura => AmbientTheme.AutumnLeaves,
        AmbientTheme.AutumnLeaves => AmbientTheme.Sunbeams,
        AmbientTheme.Sunbeams => AmbientTheme.None,
        AmbientTheme.None => AmbientTheme.CloudWaves,
        _ => AmbientTheme.CloudWaves
    };

    public static int GetTargetParticleCount(AmbientTheme theme) => theme switch
    {
        AmbientTheme.CloudWaves => 10,
        AmbientTheme.Snow => 24,
        AmbientTheme.Sakura => 18,
        AmbientTheme.AutumnLeaves => 16,
        AmbientTheme.Sunbeams => 18,
        AmbientTheme.None => 0,
        _ => 0
    };

    public void SetTheme(AmbientTheme theme, double width, double height)
    {
        Theme = theme;
        _particles.Clear();

        var w = SanitizeDim(width, 424.0);
        var h = SanitizeDim(height, 182.0);
        _lastWidth = w;
        _lastHeight = h;

        var count = GetTargetParticleCount(theme);
        for (var i = 0; i < count; i++)
        {
            _particles.Add(CreateParticle(theme, w, h, i));
        }
    }

    public void Step(double dtSec, double width, double height)
    {
        var dt = double.IsNaN(dtSec) || double.IsInfinity(dtSec)
            ? 0.0
            : Math.Clamp(dtSec, 0.0, 0.1);

        var w = SanitizeDim(width, _lastWidth > 0 ? _lastWidth : 424.0);
        var h = SanitizeDim(height, _lastHeight > 0 ? _lastHeight : 182.0);

        if (_lastWidth > 0 && _lastHeight > 0 &&
            (Math.Abs(w - _lastWidth) > 1.0 || Math.Abs(h - _lastHeight) > 1.0))
        {
            var sx = w / _lastWidth;
            var sy = h / _lastHeight;
            for (var i = 0; i < _particles.Count; i++)
            {
                _particles[i].X = Wrap(_particles[i].X * sx, w);
                _particles[i].Y = Wrap(_particles[i].Y * sy, h);
            }
        }

        _lastWidth = w;
        _lastHeight = h;

        if (Theme == AmbientTheme.None || dt <= 0.0)
        {
            return;
        }

        TimeSec += dt;

        for (var i = 0; i < _particles.Count; i++)
        {
            var p = _particles[i];
            switch (Theme)
            {
                case AmbientTheme.CloudWaves:
                    p.X += p.Vx * dt;
                    p.Y += Math.Sin(TimeSec * 0.7 + p.Phase) * 3.5 * dt;
                    break;

                case AmbientTheme.Snow:
                    p.X += (p.Vx + Math.Sin(TimeSec * 1.15 + p.Phase) * 9.0) * dt;
                    p.Y += p.Vy * dt;
                    p.RotationDeg = NormalizeDeg(p.RotationDeg + p.SpinDegPerSec * dt);
                    break;

                case AmbientTheme.Sakura:
                    p.X += (p.Vx + Math.Sin(TimeSec * 1.85 + p.Phase) * 18.0) * dt;
                    p.Y += (p.Vy + Math.Cos(TimeSec * 1.4 + p.Phase) * 5.0) * dt;
                    p.RotationDeg = NormalizeDeg(p.RotationDeg + p.SpinDegPerSec * dt);
                    break;

                case AmbientTheme.AutumnLeaves:
                    p.X += (p.Vx + Math.Sin(TimeSec * 1.45 + p.Phase) * 24.0) * dt;
                    p.Y += (p.Vy + Math.Cos(TimeSec * 1.9 + p.Phase) * 6.5) * dt;
                    p.RotationDeg = NormalizeDeg(p.RotationDeg + p.SpinDegPerSec * dt);
                    break;

                case AmbientTheme.Sunbeams:
                    p.X += (p.Vx + Math.Sin(TimeSec * 0.8 + p.Phase) * 4.5) * dt;
                    p.Y += (p.Vy + Math.Cos(TimeSec * 0.65 + p.Phase) * 3.5) * dt;
                    break;
            }

            p.X = Wrap(p.X, w);
            p.Y = Wrap(p.Y, h);
        }
    }

    private AmbientParticle CreateParticle(AmbientTheme theme, double w, double h, int index)
    {
        var variant = index % 3;
        var phase = _rng.NextDouble() * Math.PI * 2.0;

        return theme switch
        {
            AmbientTheme.CloudWaves => new AmbientParticle
            {
                X = _rng.NextDouble() * w,
                Y = h * (0.28 + _rng.NextDouble() * 0.66),
                Vx = 6.0 + _rng.NextDouble() * 14.0,
                Vy = 0.0,
                Size = 16.0 + _rng.NextDouble() * 26.0,
                Opacity = 0.14 + _rng.NextDouble() * 0.18,
                Phase = phase,
                RotationDeg = 0.0,
                SpinDegPerSec = 0.0,
                Variant = variant
            },
            AmbientTheme.Snow => new AmbientParticle
            {
                X = _rng.NextDouble() * w,
                Y = _rng.NextDouble() * h,
                Vx = -5.0 + _rng.NextDouble() * 10.0,
                Vy = 15.0 + _rng.NextDouble() * 24.0,
                Size = 1.2 + _rng.NextDouble() * 2.3,
                Opacity = 0.42 + _rng.NextDouble() * 0.50,
                Phase = phase,
                RotationDeg = _rng.NextDouble() * 360.0,
                SpinDegPerSec = -20.0 + _rng.NextDouble() * 40.0,
                Variant = variant
            },
            AmbientTheme.Sakura => new AmbientParticle
            {
                X = _rng.NextDouble() * w,
                Y = _rng.NextDouble() * h,
                Vx = 10.0 + _rng.NextDouble() * 16.0,
                Vy = 12.0 + _rng.NextDouble() * 18.0,
                Size = 3.6 + _rng.NextDouble() * 3.0,
                Opacity = 0.52 + _rng.NextDouble() * 0.38,
                Phase = phase,
                RotationDeg = _rng.NextDouble() * 360.0,
                SpinDegPerSec = (variant == 0 ? 1 : -1) * (35.0 + _rng.NextDouble() * 55.0),
                Variant = variant
            },
            AmbientTheme.AutumnLeaves => new AmbientParticle
            {
                X = _rng.NextDouble() * w,
                Y = _rng.NextDouble() * h,
                Vx = 8.0 + _rng.NextDouble() * 18.0,
                Vy = 14.0 + _rng.NextDouble() * 18.0,
                Size = 4.4 + _rng.NextDouble() * 3.6,
                Opacity = 0.55 + _rng.NextDouble() * 0.35,
                Phase = phase,
                RotationDeg = _rng.NextDouble() * 360.0,
                SpinDegPerSec = (variant % 2 == 0 ? 1 : -1) * (45.0 + _rng.NextDouble() * 70.0),
                Variant = variant
            },
            AmbientTheme.Sunbeams => new AmbientParticle
            {
                X = _rng.NextDouble() * w,
                Y = _rng.NextDouble() * h,
                Vx = 3.0 + _rng.NextDouble() * 7.0,
                Vy = -3.0 - _rng.NextDouble() * 6.0,
                Size = 1.1 + _rng.NextDouble() * 1.9,
                Opacity = 0.25 + _rng.NextDouble() * 0.50,
                Phase = phase,
                RotationDeg = 0.0,
                SpinDegPerSec = 0.0,
                Variant = variant
            },
            _ => new AmbientParticle()
        };
    }

    private static double SanitizeDim(double value, double fallback)
    {
        if (double.IsNaN(value) || double.IsInfinity(value) || value <= 1.0)
        {
            return fallback;
        }
        return value;
    }

    private static double Wrap(double value, double limit)
    {
        if (limit <= 0 || double.IsNaN(value) || double.IsInfinity(value)) return 0.0;
        var mod = value % limit;
        return mod < 0 ? mod + limit : mod;
    }

    private static double NormalizeDeg(double deg)
    {
        var mod = deg % 360.0;
        return mod < 0 ? mod + 360.0 : mod;
    }
}
