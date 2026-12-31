using System.Runtime.InteropServices;

namespace DynamicIsland.App.Native;

public sealed class AudioEndpointService : IDisposable
{
    private const int ERender = 0;
    private const int ERoleMultimedia = 1;
    private const int CLSCTX_ALL = 23;

    private readonly object _sync = new();
    private IAudioEndpointVolume? _volume;

    public AudioEndpointService()
    {
        // Lazy-initialize on first call so background MTA polling never binds COM RCW to UI STA thread.
    }

    private bool TryInitLocked()
    {
        if (_volume is not null)
        {
            return true;
        }

        IMMDeviceEnumerator? enumerator = null;
        IMMDevice? device = null;
        try
        {
            enumerator = (IMMDeviceEnumerator)new MMDeviceEnumeratorCom();
            var hr = enumerator.GetDefaultAudioEndpoint(ERender, ERoleMultimedia, out device);
            if (hr != 0 || device is null)
            {
                return false;
            }

            var iid = typeof(IAudioEndpointVolume).GUID;
            hr = device.Activate(ref iid, CLSCTX_ALL, IntPtr.Zero, out var obj);
            if (hr != 0 || obj is null)
            {
                return false;
            }

            _volume = (IAudioEndpointVolume)obj;
            return true;
        }
        catch
        {
            _volume = null;
            return false;
        }
        finally
        {
            if (device is not null) Marshal.ReleaseComObject(device);
            if (enumerator is not null) Marshal.ReleaseComObject(enumerator);
        }
    }

    public (int VolumePercent, bool IsMuted) ReadState()
    {
        lock (_sync)
        {
            try
            {
                if (!TryInitLocked() || _volume is null) return (0, false);
                var hr1 = _volume.GetMasterVolumeLevelScalar(out var scalar);
                var hr2 = _volume.GetMute(out var muted);
                if (hr1 != 0 || hr2 != 0)
                {
                    ReleaseVolumeLocked();
                    return (0, false);
                }
                return (Math.Clamp((int)Math.Round(scalar * 100f), 0, 100), muted);
            }
            catch
            {
                ReleaseVolumeLocked();
                return (0, false);
            }
        }
    }

    public int GetVolumePercent()
    {
        lock (_sync)
        {
            try
            {
                if (!TryInitLocked() || _volume is null) return 0;
                var hr = _volume.GetMasterVolumeLevelScalar(out var scalar);
                if (hr != 0)
                {
                    ReleaseVolumeLocked();
                    return 0;
                }
                return Math.Clamp((int)Math.Round(scalar * 100f), 0, 100);
            }
            catch
            {
                ReleaseVolumeLocked();
                return 0;
            }
        }
    }

    public void SetVolumePercent(int percent)
    {
        lock (_sync)
        {
            try
            {
                if (!TryInitLocked() || _volume is null) return;
                var scalar = Math.Clamp(percent, 0, 100) / 100f;
                var guid = Guid.Empty;
                var hr = _volume.SetMasterVolumeLevelScalar(scalar, ref guid);
                if (hr != 0)
                {
                    ReleaseVolumeLocked();
                }
            }
            catch
            {
                ReleaseVolumeLocked();
            }
        }
    }

    public bool GetMuted()
    {
        lock (_sync)
        {
            try
            {
                if (!TryInitLocked() || _volume is null) return false;
                var hr = _volume.GetMute(out var muted);
                if (hr != 0)
                {
                    ReleaseVolumeLocked();
                    return false;
                }
                return muted;
            }
            catch
            {
                ReleaseVolumeLocked();
                return false;
            }
        }
    }

    public bool ToggleMute()
    {
        lock (_sync)
        {
            try
            {
                if (!TryInitLocked() || _volume is null) return false;
                var hrGet = _volume.GetMute(out var curMuted);
                if (hrGet != 0)
                {
                    ReleaseVolumeLocked();
                    return false;
                }
                var next = !curMuted;
                var guid = Guid.Empty;
                var hr = _volume.SetMute(next, ref guid);
                if (hr != 0)
                {
                    ReleaseVolumeLocked();
                    return false;
                }
                return next;
            }
            catch
            {
                ReleaseVolumeLocked();
                return false;
            }
        }
    }

    private void ReleaseVolumeLocked()
    {
        if (_volume is null) return;
        try { Marshal.ReleaseComObject(_volume); } catch { }
        _volume = null;
    }

    public void Dispose()
    {
        lock (_sync)
        {
            ReleaseVolumeLocked();
        }
    }

    [ComImport]
    [Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")]
    private class MMDeviceEnumeratorCom { }

    [Guid("A95664D2-9614-4F35-A746-DE8DB63617E6")]
    [InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IMMDeviceEnumerator
    {
        [PreserveSig]
        int EnumAudioEndpoints(int dataFlow, int stateMask, out IntPtr devices);

        [PreserveSig]
        int GetDefaultAudioEndpoint(int dataFlow, int role, out IMMDevice? endpoint);

        [PreserveSig]
        int GetDevice([MarshalAs(UnmanagedType.LPWStr)] string pwstrId, out IMMDevice? device);

        [PreserveSig]
        int RegisterEndpointNotificationCallback(IntPtr client);

        [PreserveSig]
        int UnregisterEndpointNotificationCallback(IntPtr client);
    }

    [Guid("D666063F-1587-4E43-81F1-B948E807363F")]
    [InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IMMDevice
    {
        [PreserveSig]
        int Activate(ref Guid iid, int clsCtx, IntPtr activationParams, [MarshalAs(UnmanagedType.IUnknown)] out object? interfacePointer);

        [PreserveSig]
        int OpenPropertyStore(int stgmAccess, out IntPtr properties);

        [PreserveSig]
        int GetId([MarshalAs(UnmanagedType.LPWStr)] out string id);

        [PreserveSig]
        int GetState(out int state);
    }

    [Guid("5CDF2C82-841E-4546-9722-0CF74078229A")]
    [InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IAudioEndpointVolume
    {
        [PreserveSig]
        int RegisterControlChangeNotify(IntPtr notify);

        [PreserveSig]
        int UnregisterControlChangeNotify(IntPtr notify);

        [PreserveSig]
        int GetChannelCount(out uint channelCount);

        [PreserveSig]
        int SetMasterVolumeLevel(float levelDb, ref Guid eventContext);

        [PreserveSig]
        int SetMasterVolumeLevelScalar(float level, ref Guid eventContext);

        [PreserveSig]
        int GetMasterVolumeLevel(out float levelDb);

        [PreserveSig]
        int GetMasterVolumeLevelScalar(out float level);

        [PreserveSig]
        int SetChannelVolumeLevel(uint channelNumber, float levelDb, ref Guid eventContext);

        [PreserveSig]
        int SetChannelVolumeLevelScalar(uint channelNumber, float level, ref Guid eventContext);

        [PreserveSig]
        int GetChannelVolumeLevel(uint channelNumber, out float levelDb);

        [PreserveSig]
        int GetChannelVolumeLevelScalar(uint channelNumber, out float level);

        [PreserveSig]
        int SetMute([MarshalAs(UnmanagedType.Bool)] bool isMuted, ref Guid eventContext);

        [PreserveSig]
        int GetMute([MarshalAs(UnmanagedType.Bool)] out bool isMuted);
    }
}
