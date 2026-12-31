using System.Runtime.InteropServices;
using System.Windows.Interop;

namespace DynamicIsland.App.Native;

public sealed record TrayMenuEntry(
    string? Text,
    Action? OnClick = null,
    bool IsChecked = false,
    bool IsSeparator = false,
    IReadOnlyList<TrayMenuEntry>? Children = null);

public sealed class TrayIconService : IDisposable
{
    private const uint WM_USER = 0x0400;
    private const uint WM_TRAYICON = WM_USER + 0x42;
    private const uint WM_NULL = 0x0000;
    private const int WM_LBUTTONUP = 0x0202;
    private const int WM_LBUTTONDBLCLK = 0x0203;
    private const int WM_RBUTTONUP = 0x0205;
    private const int WM_CONTEXTMENU = 0x007B;

    private const uint NIM_ADD = 0x00000000;
    private const uint NIM_MODIFY = 0x00000001;
    private const uint NIM_DELETE = 0x00000002;
    private const uint NIF_MESSAGE = 0x00000001;
    private const uint NIF_ICON = 0x00000002;
    private const uint NIF_TIP = 0x00000004;

    private const uint MF_STRING = 0x00000000;
    private const uint MF_CHECKED = 0x00000008;
    private const uint MF_POPUP = 0x00000010;
    private const uint MF_SEPARATOR = 0x00000800;

    private const uint TPM_RETURNCMD = 0x0100;
    private const uint TPM_RIGHTBUTTON = 0x0002;

    private const uint BI_RGB = 0;
    private const uint DIB_RGB_COLORS = 0;

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private struct NOTIFYICONDATAW
    {
        public uint cbSize;
        public IntPtr hWnd;
        public uint uID;
        public uint uFlags;
        public uint uCallbackMessage;
        public IntPtr hIcon;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)]
        public string szTip;
        public uint dwState;
        public uint dwStateMask;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 256)]
        public string szInfo;
        public uint uVersion;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 64)]
        public string szInfoTitle;
        public uint dwInfoFlags;
        public Guid guidItem;
        public IntPtr hBalloonIcon;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct BITMAPINFOHEADER
    {
        public uint biSize;
        public int biWidth;
        public int biHeight;
        public ushort biPlanes;
        public ushort biBitCount;
        public uint biCompression;
        public uint biSizeImage;
        public int biXPelsPerMeter;
        public int biYPelsPerMeter;
        public uint biClrUsed;
        public uint biClrImportant;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct BITMAPINFO
    {
        public BITMAPINFOHEADER bmiHeader;
        public uint bmiColors;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct ICONINFO
    {
        [MarshalAs(UnmanagedType.Bool)]
        public bool fIcon;
        public int xHotspot;
        public int yHotspot;
        public IntPtr hbmMask;
        public IntPtr hbmColor;
    }

    [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool Shell_NotifyIconW(uint dwMessage, ref NOTIFYICONDATAW lpData);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern uint RegisterWindowMessageW(string lpString);

    [DllImport("user32.dll")]
    private static extern IntPtr CreatePopupMenu();

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool AppendMenuW(IntPtr hMenu, uint uFlags, UIntPtr uIDNewItem, string? lpNewItem);

    [DllImport("user32.dll")]
    private static extern uint TrackPopupMenuEx(IntPtr hmenu, uint fuFlags, int x, int y, IntPtr hwnd, IntPtr lptpm);

    [DllImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool DestroyMenu(IntPtr hMenu);

    [DllImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool SetForegroundWindow(IntPtr hWnd);

    [DllImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool PostMessageW(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam);

    [DllImport("user32.dll")]
    private static extern IntPtr CreateIconIndirect(ref ICONINFO piconinfo);

    [DllImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool DestroyIcon(IntPtr hIcon);

    [DllImport("gdi32.dll")]
    private static extern IntPtr CreateDIBSection(IntPtr hdc, ref BITMAPINFO pbmi, uint usage, out IntPtr ppvBits, IntPtr hSection, uint offset);

    [DllImport("gdi32.dll")]
    private static extern IntPtr CreateBitmap(int nWidth, int nHeight, uint nPlanes, uint nBitCount, IntPtr lpBits);

    [DllImport("gdi32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool DeleteObject(IntPtr ho);

    private string _tooltip;
    private readonly Func<IReadOnlyList<TrayMenuEntry>> _menuBuilder;
    private readonly Action _onLeftClick;
    private readonly uint _taskbarCreatedMsg;
    private readonly HwndSource _hwndSource;
    private readonly IntPtr _hwnd;
    private readonly IntPtr _hIcon;
    private long _lastLeftClickTickMs;
    private bool _disposed;

    public TrayIconService(string tooltip, Func<IReadOnlyList<TrayMenuEntry>> menuBuilder, Action onLeftClick)
    {
        _tooltip = tooltip;
        _menuBuilder = menuBuilder;
        _onLeftClick = onLeftClick;
        _taskbarCreatedMsg = RegisterWindowMessageW("TaskbarCreated");

        var parameters = new HwndSourceParameters("DynamicIslandTraySink")
        {
            Width = 0,
            Height = 0,
            WindowStyle = 0
        };
        _hwndSource = new HwndSource(parameters);
        _hwndSource.AddHook(WndProc);
        _hwnd = _hwndSource.Handle;

        _hIcon = CreatePillHIcon();
        AddNotifyIcon();
    }

    private void AddNotifyIcon()
    {
        var nid = new NOTIFYICONDATAW
        {
            cbSize = (uint)Marshal.SizeOf<NOTIFYICONDATAW>(),
            hWnd = _hwnd,
            uID = 1,
            uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage = WM_TRAYICON,
            hIcon = _hIcon,
            szTip = _tooltip,
            szInfo = string.Empty,
            szInfoTitle = string.Empty
        };
        _ = Shell_NotifyIconW(NIM_ADD, ref nid);
    }

    private void DeleteNotifyIcon()
    {
        var nid = new NOTIFYICONDATAW
        {
            cbSize = (uint)Marshal.SizeOf<NOTIFYICONDATAW>(),
            hWnd = _hwnd,
            uID = 1,
            szTip = string.Empty,
            szInfo = string.Empty,
            szInfoTitle = string.Empty
        };
        _ = Shell_NotifyIconW(NIM_DELETE, ref nid);
    }

    public void UpdateTooltip(string tooltip)
    {
        if (_disposed) return;
        _tooltip = tooltip;
        var nid = new NOTIFYICONDATAW
        {
            cbSize = (uint)Marshal.SizeOf<NOTIFYICONDATAW>(),
            hWnd = _hwnd,
            uID = 1,
            uFlags = NIF_TIP,
            szTip = _tooltip,
            szInfo = string.Empty,
            szInfoTitle = string.Empty
        };
        _ = Shell_NotifyIconW(NIM_MODIFY, ref nid);
    }

    private IntPtr WndProc(IntPtr hwnd, int msg, IntPtr wParam, IntPtr lParam, ref bool handled)
    {
        if (msg == (int)_taskbarCreatedMsg && _taskbarCreatedMsg != 0)
        {
            AddNotifyIcon();
            handled = true;
            return IntPtr.Zero;
        }

        if (msg == (int)WM_TRAYICON)
        {
            var eventId = lParam.ToInt32() & 0xFFFF;
            if (eventId == WM_LBUTTONUP || eventId == WM_LBUTTONDBLCLK)
            {
                var now = Environment.TickCount64;
                if (now - _lastLeftClickTickMs >= 220)
                {
                    _lastLeftClickTickMs = now;
                    _onLeftClick();
                }
                handled = true;
            }
            else if (eventId == WM_RBUTTONUP || eventId == WM_CONTEXTMENU)
            {
                ShowMenuAtCursor();
                handled = true;
            }
        }

        return IntPtr.Zero;
    }

    public void ShowMenuAtCursor()
    {
        if (_disposed) return;

        var entries = _menuBuilder();
        var hMenu = CreatePopupMenu();
        if (hMenu == IntPtr.Zero) return;

        var actions = new Dictionary<uint, Action>();
        var subMenus = new List<IntPtr>();
        uint nextId = 1001;

        try
        {
            PopulateMenu(hMenu, entries, actions, subMenus, ref nextId);

            var pt = Win32Interop.GetCursorPoint();
            _ = SetForegroundWindow(_hwnd);
            var cmd = TrackPopupMenuEx(hMenu, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.X, pt.Y, _hwnd, IntPtr.Zero);
            _ = PostMessageW(_hwnd, WM_NULL, IntPtr.Zero, IntPtr.Zero);

            if (cmd != 0 && actions.TryGetValue(cmd, out var action))
            {
                action();
            }
        }
        finally
        {
            _ = DestroyMenu(hMenu);
        }
    }

    private static void PopulateMenu(
        IntPtr hMenu,
        IReadOnlyList<TrayMenuEntry> entries,
        Dictionary<uint, Action> actions,
        List<IntPtr> subMenus,
        ref uint nextId)
    {
        foreach (var entry in entries)
        {
            if (entry.IsSeparator)
            {
                _ = AppendMenuW(hMenu, MF_SEPARATOR, UIntPtr.Zero, null);
                continue;
            }

            if (entry.Children is { Count: > 0 })
            {
                var hSub = CreatePopupMenu();
                if (hSub != IntPtr.Zero)
                {
                    subMenus.Add(hSub);
                    PopulateMenu(hSub, entry.Children, actions, subMenus, ref nextId);
                    _ = AppendMenuW(hMenu, MF_POPUP | MF_STRING, new UIntPtr((ulong)hSub.ToInt64()), entry.Text);
                }
                continue;
            }

            var id = nextId++;
            if (entry.OnClick is not null)
            {
                actions[id] = entry.OnClick;
            }

            var flags = MF_STRING | (entry.IsChecked ? MF_CHECKED : 0u);
            _ = AppendMenuW(hMenu, flags, new UIntPtr(id), entry.Text);
        }
    }

    private static IntPtr CreatePillHIcon()
    {
        const int size = 32;
        var pixels = new uint[size * size];

        // Pure pixel-rendered 32x32 ARGB Dynamic Island pill (zero GDI+/System.Drawing dependency)
        for (var y = 0; y < size; y++)
        {
            for (var x = 0; x < size; x++)
            {
                var px = x + 0.5;
                var py = y + 0.5;

                // Rounded capsule SDF: center (16, 16), half-length 8, radius 7
                var cx = Math.Clamp(px, 9.0, 23.0);
                var dx = px - cx;
                var dy = py - 16.0;
                var dist = Math.Sqrt(dx * dx + dy * dy);

                if (dist > 7.5)
                {
                    pixels[y * size + x] = 0x00000000;
                    continue;
                }

                // Subtle luminous rim
                if (dist >= 6.0)
                {
                    var alpha = (byte)Math.Clamp((7.5 - dist) / 1.5 * 220, 0, 220);
                    pixels[y * size + x] = ((uint)alpha << 24) | 0x00A8D8FF;
                    continue;
                }

                // Dark obsidian fill
                var col = 0xFF0A0D14u;

                // Cyan status orb on left centered at (10, 16), r=2.9
                var ox = px - 10.2;
                var oy = py - 16.0;
                if (ox * ox + oy * oy <= 8.4)
                {
                    col = 0xFF38BDF8u;
                }

                // Equalizer bars on right
                if (x is 17 or 18 && y is >= 14 and <= 18) col = 0xFF818CF8u;
                else if (x is 20 or 21 && y is >= 12 and <= 20) col = 0xFF38BDF8u;
                else if (x is 23 or 24 && y is >= 14 and <= 18) col = 0xFF818CF8u;

                pixels[y * size + x] = col;
            }
        }

        var bmi = new BITMAPINFO
        {
            bmiHeader = new BITMAPINFOHEADER
            {
                biSize = (uint)Marshal.SizeOf<BITMAPINFOHEADER>(),
                biWidth = size,
                biHeight = -size, // top-down DIB
                biPlanes = 1,
                biBitCount = 32,
                biCompression = BI_RGB
            }
        };

        var hColor = CreateDIBSection(IntPtr.Zero, ref bmi, DIB_RGB_COLORS, out var bits, IntPtr.Zero, 0);
        if (hColor == IntPtr.Zero || bits == IntPtr.Zero)
        {
            if (hColor != IntPtr.Zero) _ = DeleteObject(hColor);
            return IntPtr.Zero;
        }

        var hMask = CreateBitmap(size, size, 1, 1, IntPtr.Zero);
        try
        {
            var raw = new int[pixels.Length];
            Buffer.BlockCopy(pixels, 0, raw, 0, pixels.Length * sizeof(uint));
            Marshal.Copy(raw, 0, bits, raw.Length);

            var iconInfo = new ICONINFO
            {
                fIcon = true,
                hbmMask = hMask,
                hbmColor = hColor
            };
            return CreateIconIndirect(ref iconInfo);
        }
        finally
        {
            _ = DeleteObject(hColor);
            if (hMask != IntPtr.Zero) _ = DeleteObject(hMask);
        }
    }

    public void Dispose()
    {
        if (_disposed) return;
        _disposed = true;

        DeleteNotifyIcon();
        if (_hIcon != IntPtr.Zero)
        {
            _ = DestroyIcon(_hIcon);
        }
        _hwndSource.RemoveHook(WndProc);
        _hwndSource.Dispose();
    }
}
