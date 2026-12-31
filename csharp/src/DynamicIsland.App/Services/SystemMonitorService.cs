using System.Diagnostics;
using DynamicIsland.App.Native;

namespace DynamicIsland.App.Services;

public readonly record struct SystemStatsSnapshot(int CpuPercent, int MemoryPercent, double AppPrivateMb);

public sealed class SystemMonitorService
{
    private ulong _prevIdle;
    private ulong _prevKernel;
    private ulong _prevUser;
    private bool _hasPrev;
    private int _lastCpuPercent;
    private readonly Process _self = Process.GetCurrentProcess();

    public SystemStatsSnapshot Sample()
    {
        var cpu = _lastCpuPercent;
        if (Win32Interop.TryGetSystemTimes(out var idle, out var kernel, out var user))
        {
            if (_hasPrev)
            {
                var dIdle = idle >= _prevIdle ? idle - _prevIdle : 0;
                var dKernel = kernel >= _prevKernel ? kernel - _prevKernel : 0;
                var dUser = user >= _prevUser ? user - _prevUser : 0;
                var total = dKernel + dUser;
                if (total > 0)
                {
                    var busy = total >= dIdle ? total - dIdle : 0;
                    cpu = Math.Clamp((int)Math.Round(busy * 100.0 / total), 0, 100);
                    _lastCpuPercent = cpu;
                }
            }
            _prevIdle = idle;
            _prevKernel = kernel;
            _prevUser = user;
            _hasPrev = true;
        }

        var memPct = Win32Interop.GetSystemMemoryUsagePercent();
        double appPrivateMb = 0;
        try
        {
            _self.Refresh();
            appPrivateMb = Math.Round(_self.PrivateMemorySize64 / (1024.0 * 1024.0), 0);
        }
        catch
        {
            // Ignore transient refresh failure.
        }

        return new SystemStatsSnapshot(cpu, memPct, appPrivateMb);
    }
}
