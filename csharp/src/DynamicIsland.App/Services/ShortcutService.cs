using System.IO;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.ComTypes;
using System.Text;

namespace DynamicIsland.App.Services;

public static class ShortcutService
{
    private const string DesktopShortcutFileName = "Bật-Tắt Dynamic Island.lnk";
    private const string StartMenuShortcutFileName = "Dynamic Island.lnk";
    private static readonly Guid ClsidShellLink = new("00021401-0000-0000-C000-000000000046");

    public static string GetDesktopShortcutPath()
    {
        var desktop = Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory);
        return Path.Combine(desktop, DesktopShortcutFileName);
    }

    public static string GetStartMenuShortcutPath()
    {
        var programs = Environment.GetFolderPath(Environment.SpecialFolder.Programs);
        return Path.Combine(programs, StartMenuShortcutFileName);
    }

    public static bool HasDesktopShortcut()
    {
        try
        {
            return File.Exists(GetDesktopShortcutPath());
        }
        catch
        {
            return false;
        }
    }

    public static bool SetDesktopAndStartShortcuts(bool enabled, string exePath, string dataDir)
    {
        try
        {
            var desktopLnk = GetDesktopShortcutPath();
            var startLnk = GetStartMenuShortcutPath();

            if (!enabled)
            {
                if (File.Exists(desktopLnk))
                {
                    File.Delete(desktopLnk);
                }
                return true;
            }

            if (string.IsNullOrWhiteSpace(exePath) || !File.Exists(exePath))
            {
                return false;
            }

            var iconPath = EnsureAppIconFile(dataDir);
            var workDir = Path.GetDirectoryName(exePath) ?? AppContext.BaseDirectory;

            CreateShellShortcut(
                desktopLnk,
                exePath,
                "--toggle",
                workDir,
                iconPath,
                "Bấm để Bật hoặc Tắt nhanh Dynamic Island (Phím tắt: Ctrl+Shift+D)");

            CreateShellShortcut(
                startLnk,
                exePath,
                "--toggle",
                workDir,
                iconPath,
                "Bật / Tắt Dynamic Island cho Windows 11 (Ctrl+Shift+D)");

            return true;
        }
        catch
        {
            return false;
        }
    }

    private static void CreateShellShortcut(
        string lnkPath,
        string targetExe,
        string arguments,
        string workingDirectory,
        string? iconPath,
        string description)
    {
        var dir = Path.GetDirectoryName(lnkPath);
        if (!string.IsNullOrEmpty(dir))
        {
            Directory.CreateDirectory(dir);
        }

        var shellLinkType = Type.GetTypeFromCLSID(ClsidShellLink);
        if (shellLinkType is null) return;

        object? comObj = null;
        try
        {
            comObj = Activator.CreateInstance(shellLinkType);
            if (comObj is not IShellLinkW link) return;

            link.SetPath(targetExe);
            link.SetArguments(arguments);
            link.SetWorkingDirectory(workingDirectory);
            link.SetDescription(description);
            if (!string.IsNullOrEmpty(iconPath) && File.Exists(iconPath))
            {
                link.SetIconLocation(iconPath, 0);
            }

            if (comObj is IPersistFile persistFile)
            {
                persistFile.Save(lnkPath, fRemember: true);
            }
        }
        finally
        {
            if (comObj is not null && Marshal.IsComObject(comObj))
            {
                Marshal.ReleaseComObject(comObj);
            }
        }
    }

    public static string? EnsureAppIconFile(string dataDir)
    {
        try
        {
            Directory.CreateDirectory(dataDir);
            var icoPath = Path.Combine(dataDir, "DynamicIsland.ico");
            if (File.Exists(icoPath) && new FileInfo(icoPath).Length > 512)
            {
                return icoPath;
            }

            const int size = 32;
            var pixels = new uint[size * size];

            for (var y = 0; y < size; y++)
            {
                for (var x = 0; x < size; x++)
                {
                    var px = x + 0.5;
                    var py = y + 0.5;
                    var cx = Math.Clamp(px, 8.5, 23.5);
                    var dx = px - cx;
                    var dy = py - 16.0;
                    var dist = Math.Sqrt(dx * dx + dy * dy);

                    if (dist > 8.2)
                    {
                        pixels[y * size + x] = 0x00000000;
                        continue;
                    }

                    if (dist >= 6.6)
                    {
                        var alpha = (byte)Math.Clamp((8.2 - dist) / 1.6 * 235, 0, 235);
                        pixels[y * size + x] = ((uint)alpha << 24) | 0x007DD3FC;
                        continue;
                    }

                    var col = 0xFF0A0D14u;
                    var ox = px - 10.0;
                    var oy = py - 16.0;
                    if (ox * ox + oy * oy <= 9.0)
                    {
                        col = 0xFF38BDF8u;
                    }
                    else if (x is 17 or 18 && y is >= 14 and <= 18) col = 0xFF818CF8u;
                    else if (x is 20 or 21 && y is >= 12 and <= 20) col = 0xFF38BDF8u;
                    else if (x is 23 or 24 && y is >= 14 and <= 18) col = 0xFF818CF8u;

                    pixels[y * size + x] = col;
                }
            }

            using var ms = new MemoryStream(4400);
            using var bw = new BinaryWriter(ms);

            const int bmpInfoSize = 40;
            const int xorBytes = size * size * 4;
            const int andBytes = (size / 8) * size; // 4 bytes per row * 32 rows = 128 bytes
            const int imageBytes = bmpInfoSize + xorBytes + andBytes;

            // ICONDIR (6 bytes)
            bw.Write((ushort)0); // Reserved
            bw.Write((ushort)1); // Type = 1 (ICO)
            bw.Write((ushort)1); // Count = 1

            // ICONDIRENTRY (16 bytes)
            bw.Write((byte)size);
            bw.Write((byte)size);
            bw.Write((byte)0);
            bw.Write((byte)0);
            bw.Write((ushort)1);  // Color planes
            bw.Write((ushort)32); // Bits per pixel
            bw.Write(imageBytes);
            bw.Write(6 + 16);     // Offset = 22

            // BITMAPINFOHEADER (40 bytes, bottom-up height * 2 for XOR + AND masks)
            bw.Write(bmpInfoSize);
            bw.Write(size);
            bw.Write(size * 2);
            bw.Write((ushort)1);
            bw.Write((ushort)32);
            bw.Write(0u); // BI_RGB
            bw.Write((uint)(xorBytes + andBytes));
            bw.Write(0);
            bw.Write(0);
            bw.Write(0u);
            bw.Write(0u);

            // Bottom-up BGRA XOR bitmap
            for (var y = size - 1; y >= 0; y--)
            {
                for (var x = 0; x < size; x++)
                {
                    bw.Write(pixels[y * size + x]);
                }
            }

            // 1-bit AND mask (all 0 since 32-bit alpha channel defines transparency)
            bw.Write(new byte[andBytes]);
            bw.Flush();

            File.WriteAllBytes(icoPath, ms.ToArray());
            return icoPath;
        }
        catch
        {
            return null;
        }
    }

    [ComImport]
    [InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    [Guid("000214F9-0000-0000-C000-000000000046")]
    private interface IShellLinkW
    {
        void GetPath([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder pszFile, int cch, IntPtr pfd, uint fFlags);
        void GetIDList(out IntPtr ppidl);
        void SetIDList(IntPtr pidl);
        void GetDescription([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder pszName, int cch);
        void SetDescription([MarshalAs(UnmanagedType.LPWStr)] string pszName);
        void GetWorkingDirectory([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder pszDir, int cch);
        void SetWorkingDirectory([MarshalAs(UnmanagedType.LPWStr)] string pszDir);
        void GetArguments([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder pszArgs, int cch);
        void SetArguments([MarshalAs(UnmanagedType.LPWStr)] string pszArgs);
        void GetHotkey(out ushort pwHotkey);
        void SetHotkey(ushort wHotkey);
        void GetShowCmd(out int piShowCmd);
        void SetShowCmd(int iShowCmd);
        void GetIconLocation([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder pszIconPath, int cch, out int piIcon);
        void SetIconLocation([MarshalAs(UnmanagedType.LPWStr)] string pszIconPath, int iIcon);
        void SetRelativePath([MarshalAs(UnmanagedType.LPWStr)] string pszPathRel, uint dwReserved);
        void Resolve(IntPtr hwnd, uint fFlags);
        void SetPath([MarshalAs(UnmanagedType.LPWStr)] string pszFile);
    }
}
