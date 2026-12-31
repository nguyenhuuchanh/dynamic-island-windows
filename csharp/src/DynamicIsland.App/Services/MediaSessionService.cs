using System.IO;
using System.Windows.Media.Imaging;
using Windows.Media.Control;
using WpfColor = System.Windows.Media.Color;

namespace DynamicIsland.App.Services;

public sealed record MediaSnapshot(
    bool HasMedia,
    bool IsPlaying,
    string Title,
    string Artist,
    string SourceApp,
    double Progress,
    string PositionText,
    string DurationText,
    BitmapImage? Thumbnail,
    WpfColor AccentColor,
    bool CanSeek = false)
{
    public static WpfColor DefaultAccent { get; } = WpfColor.FromRgb(56, 189, 248);

    public static MediaSnapshot Empty { get; } =
        new(false, false, string.Empty, string.Empty, string.Empty, 0, "00:00", "00:00", null, DefaultAccent, false);
}

public sealed class MediaSessionService
{
    private readonly SemaphoreSlim _gate = new(1, 1);
    private GlobalSystemMediaTransportControlsSessionManager? _manager;
    private string _lastTrackKey = string.Empty;
    private BitmapImage? _cachedThumb;
    private WpfColor _cachedAccent = MediaSnapshot.DefaultAccent;

    public async Task<MediaSnapshot> ReadSnapshotAsync()
    {
        if (!await _gate.WaitAsync(1500).ConfigureAwait(false))
        {
            return MediaSnapshot.Empty;
        }
        try
        {
            _manager ??= await GlobalSystemMediaTransportControlsSessionManager.RequestAsync();
            var session = _manager?.GetCurrentSession();
            if (session is null)
            {
                _lastTrackKey = string.Empty;
                _cachedThumb = null;
                _cachedAccent = MediaSnapshot.DefaultAccent;
                return MediaSnapshot.Empty;
            }

            var playback = session.GetPlaybackInfo();
            var isPlaying = playback.PlaybackStatus == GlobalSystemMediaTransportControlsSessionPlaybackStatus.Playing;
            var props = await session.TryGetMediaPropertiesAsync();
            var timeline = session.GetTimelineProperties();

            var title = string.IsNullOrWhiteSpace(props?.Title) ? "Đang phát phương tiện" : props!.Title.Trim();
            var artist = string.IsNullOrWhiteSpace(props?.Artist) ? string.Empty : props!.Artist.Trim();
            var source = FormatSourceApp(session.SourceAppUserModelId);

            var rawDuration = timeline.EndTime - timeline.StartTime;
            var canSeek = rawDuration.TotalSeconds > 1.0;
            var duration = rawDuration < TimeSpan.Zero ? TimeSpan.Zero : rawDuration;
            var position = timeline.Position - timeline.StartTime;
            if (position < TimeSpan.Zero) position = TimeSpan.Zero;
            if (duration > TimeSpan.Zero && position > duration) position = duration;

            var progress = duration.TotalSeconds > 0.5
                ? Math.Clamp(position.TotalSeconds / duration.TotalSeconds, 0.0, 1.0)
                : 0.0;

            var trackKey = $"{source}|{title}|{artist}";
            if (!string.Equals(trackKey, _lastTrackKey, StringComparison.Ordinal))
            {
                _lastTrackKey = trackKey;
                _cachedThumb = await LoadThumbnailAsync(props);
                _cachedAccent = _cachedThumb is not null
                    ? ExtractAccentColor(_cachedThumb)
                    : MediaSnapshot.DefaultAccent;
            }

            return new MediaSnapshot(
                true,
                isPlaying,
                title,
                artist,
                source,
                progress,
                FormatSpan(position),
                FormatSpan(duration),
                _cachedThumb,
                _cachedAccent,
                canSeek);
        }
        catch
        {
            return MediaSnapshot.Empty;
        }
        finally
        {
            _gate.Release();
        }
    }

    public async Task TogglePlayPauseAsync()
    {
        try
        {
            _manager ??= await GlobalSystemMediaTransportControlsSessionManager.RequestAsync();
            var session = _manager?.GetCurrentSession();
            if (session is not null)
            {
                await session.TryTogglePlayPauseAsync();
            }
        }
        catch
        {
            // Ignore transient session errors.
        }
    }

    public async Task NextAsync()
    {
        try
        {
            _manager ??= await GlobalSystemMediaTransportControlsSessionManager.RequestAsync();
            var session = _manager?.GetCurrentSession();
            if (session is not null)
            {
                await session.TrySkipNextAsync();
            }
        }
        catch
        {
            // Ignore transient session errors.
        }
    }

    public async Task PreviousAsync()
    {
        try
        {
            _manager ??= await GlobalSystemMediaTransportControlsSessionManager.RequestAsync();
            var session = _manager?.GetCurrentSession();
            if (session is not null)
            {
                await session.TrySkipPreviousAsync();
            }
        }
        catch
        {
            // Ignore transient session errors.
        }
    }

    public async Task<bool> SeekToRatioAsync(double ratio01)
    {
        try
        {
            if (double.IsNaN(ratio01))
            {
                return false;
            }

            var clamped = Math.Clamp(ratio01, 0.0, 1.0);
            _manager ??= await GlobalSystemMediaTransportControlsSessionManager.RequestAsync();
            var session = _manager?.GetCurrentSession();
            if (session is null)
            {
                return false;
            }

            var timeline = session.GetTimelineProperties();
            var span = timeline.EndTime - timeline.StartTime;
            if (span.TotalSeconds <= 1.0 || span > TimeSpan.FromDays(3650))
            {
                return false;
            }

            var targetTicks = timeline.StartTime.Ticks + (long)(span.Ticks * clamped);
            return await session.TryChangePlaybackPositionAsync(targetTicks);
        }
        catch
        {
            return false;
        }
    }

    private static async Task<BitmapImage?> LoadThumbnailAsync(GlobalSystemMediaTransportControlsSessionMediaProperties? props)
    {
        if (props?.Thumbnail is null) return null;
        try
        {
            using var stream = await props.Thumbnail.OpenReadAsync();
            using var netStream = stream.AsStreamForRead();
            using var ms = new MemoryStream();
            await netStream.CopyToAsync(ms);
            if (ms.Length == 0) return null;
            ms.Position = 0;

            var bmp = new BitmapImage();
            bmp.BeginInit();
            bmp.CacheOption = BitmapCacheOption.OnLoad;
            bmp.DecodePixelWidth = 180;
            bmp.StreamSource = ms;
            bmp.EndInit();
            bmp.Freeze();
            return bmp;
        }
        catch
        {
            return null;
        }
    }

    private static WpfColor ExtractAccentColor(BitmapImage bmp)
    {
        try
        {
            var w = bmp.PixelWidth;
            var h = bmp.PixelHeight;
            var bpp = (bmp.Format.BitsPerPixel + 7) / 8;
            if (w <= 0 || h <= 0 || bpp < 3)
            {
                return MediaSnapshot.DefaultAccent;
            }

            var stride = w * bpp;
            var pixels = new byte[stride * h];
            bmp.CopyPixels(pixels, stride, 0);

            double sumR = 0, sumG = 0, sumB = 0, weightSum = 0;
            const int grid = 8;

            for (var gy = 0; gy < grid; gy++)
            {
                var py = Math.Clamp((int)((gy + 0.5) * h / grid), 0, h - 1);
                for (var gx = 0; gx < grid; gx++)
                {
                    var px = Math.Clamp((int)((gx + 0.5) * w / grid), 0, w - 1);
                    var idx = py * stride + px * bpp;
                    var b = pixels[idx];
                    var g = pixels[idx + 1];
                    var r = pixels[idx + 2];

                    var max = Math.Max(r, Math.Max(g, b));
                    var min = Math.Min(r, Math.Min(g, b));
                    var sat = max == 0 ? 0.0 : (double)(max - min) / max;
                    var lum = max / 255.0;

                    if (lum < 0.16 || sat < 0.18) continue;

                    var weight = sat * lum;
                    sumR += r * weight;
                    sumG += g * weight;
                    sumB += b * weight;
                    weightSum += weight;
                }
            }

            if (weightSum < 0.05)
            {
                return MediaSnapshot.DefaultAccent;
            }

            var avgR = sumR / weightSum;
            var avgG = sumG / weightSum;
            var avgB = sumB / weightSum;

            // Boost brightness gently so accent reads crisply on OLED obsidian.
            var peak = Math.Max(avgR, Math.Max(avgG, avgB));
            if (peak > 1 && peak < 210)
            {
                var lift = Math.Min(1.65, 225.0 / peak);
                avgR = Math.Min(255, avgR * lift);
                avgG = Math.Min(255, avgG * lift);
                avgB = Math.Min(255, avgB * lift);
            }

            return WpfColor.FromRgb(
                (byte)Math.Clamp((int)Math.Round(avgR), 60, 255),
                (byte)Math.Clamp((int)Math.Round(avgG), 60, 255),
                (byte)Math.Clamp((int)Math.Round(avgB), 60, 255));
        }
        catch
        {
            return MediaSnapshot.DefaultAccent;
        }
    }

    private static string FormatSpan(TimeSpan ts)
    {
        if (ts < TimeSpan.Zero) ts = TimeSpan.Zero;
        return ts.TotalHours >= 1
            ? $"{(int)ts.TotalHours}:{ts.Minutes:D2}:{ts.Seconds:D2}"
            : $"{ts.Minutes:D2}:{ts.Seconds:D2}";
    }

    private static string FormatSourceApp(string? raw)
    {
        if (string.IsNullOrWhiteSpace(raw)) return "Hệ thống";
        var lower = raw.ToLowerInvariant();
        if (lower.Contains("chrome")) return "Chrome";
        if (lower.Contains("msedge") || lower.Contains("edge")) return "Edge";
        if (lower.Contains("spotify")) return "Spotify";
        if (lower.Contains("firefox")) return "Firefox";
        if (lower.Contains("coccoc")) return "Cốc Cốc";
        if (lower.Contains("brave")) return "Brave";
        if (lower.Contains("zalo")) return "Zalo";
        var trimmed = raw.Replace(".exe", "", StringComparison.OrdinalIgnoreCase);
        var sep = trimmed.LastIndexOfAny(['\\', '/', '.']);
        return sep >= 0 && sep + 1 < trimmed.Length ? trimmed[(sep + 1)..] : trimmed;
    }
}
