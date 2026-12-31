using System.Runtime.InteropServices;
using System.Windows.Interop;

namespace DynamicIsland.App.Native;

public sealed class GlobalHotkeyService : IDisposable
{
    private const int WM_HOTKEY = 0x0312;
    private const int HOTKEY_EXPAND_ID = 0x4449;
    private const int HOTKEY_POWER_ID = 0x444A;
    private const uint MOD_CONTROL = 0x0002;
    private const uint MOD_SHIFT = 0x0004;
    private const uint MOD_NOREPEAT = 0x4000;
    private const uint VK_SPACE = 0x20;
    private const uint VK_D = 0x44;

    [DllImport("user32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool RegisterHotKey(IntPtr hWnd, int id, uint fsModifiers, uint vk);

    [DllImport("user32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool UnregisterHotKey(IntPtr hWnd, int id);

    private readonly Action _onExpandTriggered;
    private readonly Action? _onPowerTriggered;
    private readonly HwndSource? _hwndSource;
    private readonly IntPtr _hwnd;
    private bool _disposed;

    public bool IsRegistered { get; }
    public bool IsPowerRegistered { get; }

    public GlobalHotkeyService(Action onExpandTriggered, Action? onPowerTriggered = null)
    {
        ArgumentNullException.ThrowIfNull(onExpandTriggered);
        _onExpandTriggered = onExpandTriggered;
        _onPowerTriggered = onPowerTriggered;

        try
        {
            var parameters = new HwndSourceParameters("DynamicIslandHotkeySink")
            {
                Width = 0,
                Height = 0,
                WindowStyle = 0
            };
            _hwndSource = new HwndSource(parameters);
            _hwndSource.AddHook(WndProc);
            _hwnd = _hwndSource.Handle;

            if (_hwnd != IntPtr.Zero)
            {
                IsRegistered = RegisterHotKey(
                    _hwnd,
                    HOTKEY_EXPAND_ID,
                    MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT,
                    VK_SPACE);

                if (_onPowerTriggered is not null)
                {
                    IsPowerRegistered = RegisterHotKey(
                        _hwnd,
                        HOTKEY_POWER_ID,
                        MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT,
                        VK_D);
                }
            }
        }
        catch
        {
            IsRegistered = false;
            IsPowerRegistered = false;
        }
    }

    private IntPtr WndProc(IntPtr hwnd, int msg, IntPtr wParam, IntPtr lParam, ref bool handled)
    {
        if (msg == WM_HOTKEY && !_disposed)
        {
            var id = (int)wParam.ToInt64();
            if (id == HOTKEY_EXPAND_ID)
            {
                handled = true;
                _onExpandTriggered();
            }
            else if (id == HOTKEY_POWER_ID && _onPowerTriggered is not null)
            {
                handled = true;
                _onPowerTriggered();
            }
        }

        return IntPtr.Zero;
    }

    public void Dispose()
    {
        if (_disposed) return;
        _disposed = true;

        if (_hwnd != IntPtr.Zero)
        {
            if (IsRegistered)
            {
                try { _ = UnregisterHotKey(_hwnd, HOTKEY_EXPAND_ID); } catch { }
            }
            if (IsPowerRegistered)
            {
                try { _ = UnregisterHotKey(_hwnd, HOTKEY_POWER_ID); } catch { }
            }
        }

        if (_hwndSource is not null)
        {
            try
            {
                _hwndSource.RemoveHook(WndProc);
                _hwndSource.Dispose();
            }
            catch
            {
                // Ignore shutdown disposal errors.
            }
        }
    }
}
