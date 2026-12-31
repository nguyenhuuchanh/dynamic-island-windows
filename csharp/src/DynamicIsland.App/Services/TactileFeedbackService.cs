using System.Buffers.Binary;
using System.IO;
using System.Media;

namespace DynamicIsland.App.Services;

public enum TactileCue
{
    Tap,
    Expand,
    Collapse,
    SwipeTab,
    Toggle
}

public sealed class TactileFeedbackService : IDisposable
{
    private const int SampleRate = 44100;
    private const short Channels = 1;
    private const short BitsPerSample = 16;
    private const short BytesPerSample = BitsPerSample / 8;
    private const short BlockAlign = Channels * BytesPerSample;
    private const int WavHeaderBytes = 44;
    private const long ThrottleIntervalMs = 40;
    private const double DefaultPeakAmplitude = 0.16;

    private readonly byte[][] _cueBuffers;
    private long _lastPlayTick = -ThrottleIntervalMs;
    private volatile bool _disposed;

    public bool IsEnabled { get; set; } = true;

    public TactileFeedbackService()
    {
        _cueBuffers =
        [
            SynthesizeThumpWav(startHz: 190.0, endHz: 110.0, durationMs: 4.5, peakAmplitude: DefaultPeakAmplitude),
            SynthesizeThumpWav(startHz: 160.0, endHz: 260.0, durationMs: 8.0, peakAmplitude: DefaultPeakAmplitude),
            SynthesizeThumpWav(startHz: 240.0, endHz: 130.0, durationMs: 7.0, peakAmplitude: DefaultPeakAmplitude),
            SynthesizeThumpWav(startHz: 220.0, endHz: 170.0, durationMs: 5.0, peakAmplitude: DefaultPeakAmplitude),
            SynthesizeThumpWav(startHz: 280.0, endHz: 200.0, durationMs: 5.0, peakAmplitude: DefaultPeakAmplitude)
        ];
    }

    public void Play(TactileCue cue)
    {
        if (!IsEnabled || _disposed)
        {
            return;
        }

        var index = (int)cue;
        if ((uint)index >= (uint)_cueBuffers.Length)
        {
            return;
        }

        var now = Environment.TickCount64;
        var prev = Interlocked.Read(ref _lastPlayTick);
        if (now - prev < ThrottleIntervalMs)
        {
            return;
        }

        if (Interlocked.CompareExchange(ref _lastPlayTick, now, prev) != prev)
        {
            return;
        }

        var wavBytes = _cueBuffers[index];
        _ = ThreadPool.QueueUserWorkItem(static state =>
        {
            if (state is not byte[] bytes)
            {
                return;
            }

            try
            {
                using var stream = new MemoryStream(bytes, writable: false);
                using var player = new SoundPlayer(stream);
                player.PlaySync();
            }
            catch
            {
                // Ignore transient audio endpoint errors.
            }
        }, wavBytes);
    }

    private static byte[] SynthesizeThumpWav(double startHz, double endHz, double durationMs, double peakAmplitude)
    {
        var sampleCount = Math.Max(16, (int)Math.Round(SampleRate * (durationMs / 1000.0)));
        var dataBytes = sampleCount * BytesPerSample;
        var buffer = new byte[WavHeaderBytes + dataBytes];
        var span = buffer.AsSpan();

        // RIFF WAVE header
        buffer[0] = (byte)'R';
        buffer[1] = (byte)'I';
        buffer[2] = (byte)'F';
        buffer[3] = (byte)'F';
        BinaryPrimitives.WriteInt32LittleEndian(span.Slice(4, 4), 36 + dataBytes);
        buffer[8] = (byte)'W';
        buffer[9] = (byte)'A';
        buffer[10] = (byte)'V';
        buffer[11] = (byte)'E';

        // fmt subchunk (16-bit mono Linear PCM @ 44100 Hz)
        buffer[12] = (byte)'f';
        buffer[13] = (byte)'m';
        buffer[14] = (byte)'t';
        buffer[15] = (byte)' ';
        BinaryPrimitives.WriteInt32LittleEndian(span.Slice(16, 4), 16);
        BinaryPrimitives.WriteInt16LittleEndian(span.Slice(20, 2), 1);
        BinaryPrimitives.WriteInt16LittleEndian(span.Slice(22, 2), Channels);
        BinaryPrimitives.WriteInt32LittleEndian(span.Slice(24, 4), SampleRate);
        BinaryPrimitives.WriteInt32LittleEndian(span.Slice(28, 4), SampleRate * BlockAlign);
        BinaryPrimitives.WriteInt16LittleEndian(span.Slice(32, 2), BlockAlign);
        BinaryPrimitives.WriteInt16LittleEndian(span.Slice(34, 2), BitsPerSample);

        // data subchunk
        buffer[36] = (byte)'d';
        buffer[37] = (byte)'a';
        buffer[38] = (byte)'t';
        buffer[39] = (byte)'a';
        BinaryPrimitives.WriteInt32LittleEndian(span.Slice(40, 4), dataBytes);

        var phase = 0.0;
        var invLast = 1.0 / (sampleCount - 1);
        var amp = Math.Clamp(peakAmplitude, 0.0, 1.0) * short.MaxValue;

        for (var i = 0; i < sampleCount; i++)
        {
            var t = i * invLast;
            var envelope = 0.5 * (1.0 - Math.Cos(2.0 * Math.PI * t));
            var freq = startHz + (endHz - startHz) * t;
            var sampleValue = Math.Sin(phase) * envelope * amp;
            phase += 2.0 * Math.PI * freq / SampleRate;

            var pcm = (short)Math.Clamp((int)Math.Round(sampleValue), short.MinValue, short.MaxValue);
            BinaryPrimitives.WriteInt16LittleEndian(span.Slice(WavHeaderBytes + i * BytesPerSample, 2), pcm);
        }

        return buffer;
    }

    public void Dispose()
    {
        _disposed = true;
    }
}
