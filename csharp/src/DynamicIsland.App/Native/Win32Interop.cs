using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
using DynamicIsland.Core;

namespace DynamicIsland.App.Native;

public readonly record struct ScreenPoint(int X, int Y);
public readonly record struct BatteryInfo(int Percent, bool IsCharging, bool HasBattery);

public static class Win32Interop
{
    private const int GWL_EXSTYLE = -20;
    private const int WS_EX_TOOLWINDOW = 0x00000080;
    private const int WS_EX_NOACTIVATE = 0x08000000;
    private const int VK_LBUTTON = 0x01;
    private const uint MONITOR_DEFAULTTONEAREST = 0x00000002;
    private const uint ES_CONTINUOUS = 0x80000000;
    private const uint ES_SYSTEM_REQUIRED = 0x00000001;
    private const uint ES_DISPLAY_REQUIRED = 0x00000002;
    private const uint SWP_NOSIZE = 0x0001;
    private const uint SWP_NOZORDER = 0x0004;
    private const uint SWP_NOACTIVATE = 0x0010;

    [StructLayout(LayoutKind.Sequential)]
    private struct POINT
    {
        public int X;
        public int Y;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct RECT
    {
        public int Left;
        public int Top;
        public int Right;
        public int Bottom;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct MONITORINFO
    {
        public uint cbSize;
        public RECT rcMonitor;
        public RECT rcWork;
        public uint dwFlags;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct SYSTEM_POWER_STATUS
    {
        public byte ACLineStatus;
        public byte BatteryFlag;
        public byte BatteryLifePercent;
        public byte SystemStatusFlag;
        public uint BatteryLifeTime;
        public uint BatteryFullLifeTime;
    }

    [DllImport("user32.dll", EntryPoint = "GetWindowLongPtrW", SetLastError = true)]
    private static extern IntPtr GetWindowLongPtr64(IntPtr hWnd, int nIndex);

    [DllImport("user32.dll", EntryPoint = "SetWindowLongPtrW", SetLastError = true)]
    private static extern IntPtr SetWindowLongPtr64(IntPtr hWnd, int nIndex, IntPtr dwNewLong);

    [DllImport("user32.dll")]
    private static extern bool GetCursorPos(out POINT lpPoint);

    [DllImport("user32.dll")]
    private static extern short GetAsyncKeyState(int vKey);

    [DllImport("user32.dll")]
    private static extern IntPtr GetForegroundWindow();

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern int GetClassName(IntPtr hWnd, StringBuilder lpClassName, int nMaxCount);

    [DllImport("user32.dll")]
    private static extern bool GetWindowRect(IntPtr hWnd, out RECT lpRect);

    [DllImport("user32.dll")]
    private static extern IntPtr MonitorFromWindow(IntPtr hwnd, uint dwFlags);

    [DllImport("user32.dll")]
    private static extern bool GetMonitorInfo(IntPtr hMonitor, ref MONITORINFO lpmi);

    [StructLayout(LayoutKind.Sequential)]
    private struct FILETIME
    {
        public uint dwLowDateTime;
        public uint dwHighDateTime;

        public ulong ToUInt64() => ((ulong)dwHighDateTime << 32) | dwLowDateTime;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct MEMORYSTATUSEX
    {
        public uint dwLength;
        public uint dwMemoryLoad;
        public ulong ullTotalPhys;
        public ulong ullAvailPhys;
        public ulong ullTotalPageFile;
        public ulong ullAvailPageFile;
        public ulong ullTotalVirtual;
        public ulong ullAvailVirtual;
        public ulong ullAvailExtendedVirtual;
    }

    [DllImport("kernel32.dll")]
    private static extern bool GetSystemPowerStatus(out SYSTEM_POWER_STATUS lpSystemPowerStatus);

    [DllImport("kernel32.dll")]
    private static extern uint SetThreadExecutionState(uint esFlags);

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern bool GlobalMemoryStatusEx(ref MEMORYSTATUSEX lpBuffer);

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern bool GetSystemTimes(out FILETIME lpIdleTime, out FILETIME lpKernelTime, out FILETIME lpUserTime);

    [DllImport("user32.dll")]
    private static extern bool SetForegroundWindow(IntPtr hWnd);

    [DllImport("user32.dll", SetLastError = true)]
    private static extern bool SetWindowPos(IntPtr hWnd, IntPtr hWndInsertAfter, int X, int Y, int cx, int cy, uint uFlags);

    [DllImport("user32.dll", EntryPoint = "GetClipboardSequenceNumber")]
    private static extern uint NativeGetClipboardSequenceNumber();

    [DllImport("user32.dll")]
    private static extern IntPtr GetDC(IntPtr hWnd);

    [DllImport("user32.dll")]
    private static extern int ReleaseDC(IntPtr hWnd, IntPtr hDC);

    [DllImport("kernel32.dll")]
    private static extern IntPtr GetCurrentProcess();

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern bool SetProcessWorkingSetSize(IntPtr hProcess, IntPtr dwMinimumWorkingSetSize, IntPtr dwMaximumWorkingSetSize);

    [DllImport("gdi32.dll")]
    private static extern uint GetPixel(IntPtr hdc, int nXPos, int nYPos);

    public static void ApplyIslandWindowStyles(IntPtr hwnd)
    {
        if (hwnd == IntPtr.Zero) return;
        try
        {
            var current = GetWindowLongPtr64(hwnd, GWL_EXSTYLE).ToInt64();
            var updated = current | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            SetWindowLongPtr64(hwnd, GWL_EXSTYLE, new IntPtr(updated));
        }
        catch
        {
            // Ignore style error on unexpected handles.
        }
    }

    public static void SetWindowActivatable(IntPtr hwnd, bool activatable)
    {
        if (hwnd == IntPtr.Zero) return;
        try
        {
            var current = GetWindowLongPtr64(hwnd, GWL_EXSTYLE).ToInt64();
            var updated = activatable
                ? (current | WS_EX_TOOLWINDOW) & ~WS_EX_NOACTIVATE
                : current | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            SetWindowLongPtr64(hwnd, GWL_EXSTYLE, new IntPtr(updated));
            if (activatable)
            {
                _ = SetForegroundWindow(hwnd);
            }
        }
        catch
        {
            // Ignore transient handle errors.
        }
    }

    public static void MoveWindowFast(IntPtr hwnd, int xPx, int yPx)
    {
        if (hwnd == IntPtr.Zero) return;
        try
        {
            _ = SetWindowPos(hwnd, IntPtr.Zero, xPx, yPx, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
        catch
        {
            // Ignore transient window handle errors.
        }
    }

    public static void SetKeepAwake(bool enable)
    {
        try
        {
            _ = SetThreadExecutionState(enable
                ? ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED
                : ES_CONTINUOUS);
        }
        catch
        {
            // Ignore if unsupported.
        }
    }

    public static uint GetClipboardSequenceNumber()
    {
        try
        {
            return NativeGetClipboardSequenceNumber();
        }
        catch
        {
            return 0;
        }
    }

    public static (byte R, byte G, byte B) SampleScreenPixel(int screenX, int screenY)
    {
        var hdc = GetDC(IntPtr.Zero);
        if (hdc == IntPtr.Zero) return (0, 0, 0);
        try
        {
            var colorRef = GetPixel(hdc, screenX, screenY);
            if (colorRef == 0xFFFFFFFF) return (0, 0, 0);
            var r = (byte)(colorRef & 0x000000FF);
            var g = (byte)((colorRef & 0x0000FF00) >> 8);
            var b = (byte)((colorRef & 0x00FF0000) >> 16);
            return (r, g, b);
        }
        finally
        {
            _ = ReleaseDC(IntPtr.Zero, hdc);
        }
    }

    public static int GetSystemMemoryUsagePercent()
    {
        try
        {
            var mem = new MEMORYSTATUSEX { dwLength = (uint)Marshal.SizeOf<MEMORYSTATUSEX>() };
            if (GlobalMemoryStatusEx(ref mem))
            {
                return Math.Clamp((int)mem.dwMemoryLoad, 0, 100);
            }
        }
        catch
        {
            // Fall through to 0.
        }
        return 0;
    }

    public static bool TryGetSystemTimes(out ulong idle, out ulong kernel, out ulong user)
    {
        idle = 0;
        kernel = 0;
        user = 0;
        try
        {
            if (GetSystemTimes(out var ftIdle, out var ftKernel, out var ftUser))
            {
                idle = ftIdle.ToUInt64();
                kernel = ftKernel.ToUInt64();
                user = ftUser.ToUInt64();
                return true;
            }
        }
        catch
        {
            // Fall through.
        }
        return false;
    }

    public static ScreenPoint GetCursorPoint()
    {
        if (GetCursorPos(out var pt))
        {
            return new ScreenPoint(pt.X, pt.Y);
        }
        return new ScreenPoint(0, 0);
    }

    public static bool IsLeftMouseDown()
    {
        return (GetAsyncKeyState(VK_LBUTTON) & 0x8000) != 0;
    }

    public static BatteryInfo GetBatteryInfo()
    {
        try
        {
            if (GetSystemPowerStatus(out var status))
            {
                var noBattery = (status.BatteryFlag & 128) != 0 || status.BatteryLifePercent == 255;
                var percent = noBattery ? 100 : Math.Clamp((int)status.BatteryLifePercent, 0, 100);
                var charging = status.ACLineStatus == 1;
                return new BatteryInfo(percent, charging, !noBattery);
            }
        }
        catch
        {
            // Fall through to safe default.
        }
        return new BatteryInfo(100, false, false);
    }

    public static bool IsPrimaryMonitorFullscreen(IntPtr selfHwnd)
    {
        try
        {
            var fg = GetForegroundWindow();
            if (fg == IntPtr.Zero || fg == selfHwnd)
            {
                return false;
            }

            var sb = new StringBuilder(128);
            _ = GetClassName(fg, sb, sb.Capacity);
            var cls = sb.ToString();

            if (!GetWindowRect(fg, out var wr))
            {
                return false;
            }

            var mon = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
            if (mon == IntPtr.Zero)
            {
                return false;
            }

            var mi = new MONITORINFO { cbSize = (uint)Marshal.SizeOf<MONITORINFO>() };
            if (!GetMonitorInfo(mon, ref mi))
            {
                return false;
            }

            var winRect = new RectBounds(wr.Left, wr.Top, wr.Right, wr.Bottom);
            var monRect = new RectBounds(mi.rcMonitor.Left, mi.rcMonitor.Top, mi.rcMonitor.Right, mi.rcMonitor.Bottom);
            return FullscreenGeometry.IsFullscreenOnMonitor(winRect, monRect, cls, 2);
        }
        catch
        {
            return false;
        }
    }

    public static void TrimWorkingSet()
    {
        try
        {
            _ = SetProcessWorkingSetSize(GetCurrentProcess(), new IntPtr(-1), new IntPtr(-1));
        }
        catch
        {
            // Ignore trim errors on restricted environments.
        }
    }

    public static void LaunchScreenSnip()
    {
        try
        {
            Process.Start(new ProcessStartInfo("ms-screenclip:") { UseShellExecute = true });
        }
        catch
        {
            // Ignore if shell handler unavailable.
        }
    }

    public static void OpenBluetoothSettings()
    {
        try
        {
            Process.Start(new ProcessStartInfo("ms-settings:bluetooth") { UseShellExecute = true });
        }
        catch
        {
            // Ignore if shell handler unavailable.
        }
    }
}
