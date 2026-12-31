using Windows.Devices.Enumeration;

namespace DynamicIsland.App.Services;

public sealed record BluetoothDeviceSnapshot(string Name, bool IsConnected, int? BatteryPercent);

public sealed class BluetoothBatteryService
{
    private const string BatteryPropertyKey = "{104EA319-6EE2-4701-BD47-8DDBF425BBE5} 2";
    private const string IsConnectedPropertyKey = "System.Devices.Aep.IsConnected";

    // Query paired classic Bluetooth + Bluetooth LE audio/input devices via AEP association endpoint.
    private const string BtAepSelector =
        "(System.Devices.Aep.ProtocolId:=\"{e0cbf06c-cd8b-4647-bb8a-263b43f0f974}\" OR " +
        "System.Devices.Aep.ProtocolId:=\"{bb7bb05e-5972-42b5-94fc-76eaa7084d49}\") AND " +
        "System.Devices.Aep.IsPaired:=System.StructuredQueryType.Boolean#True";

    // Tightly scoped Bluetooth PnP device class fallback (avoids enumerating all system hardware).
    private const string BtClassPnpSelector =
        "System.Devices.ClassGuid:=\"{e0cbf06c-cd8b-4647-bb8a-263b43f0f974}\" AND " +
        "System.Devices.Present:=System.StructuredQueryType.Boolean#True";

    public async Task<IReadOnlyList<BluetoothDeviceSnapshot>> ReadDevicesAsync()
    {
        var results = new List<BluetoothDeviceSnapshot>();
        try
        {
            var extraProps = new[] { IsConnectedPropertyKey, BatteryPropertyKey };
            var devices = await DeviceInformation.FindAllAsync(BtAepSelector, extraProps, DeviceInformationKind.AssociationEndpoint);

            foreach (var dev in devices)
            {
                if (string.IsNullOrWhiteSpace(dev.Name)) continue;

                var isConnected = false;
                if (dev.Properties.TryGetValue(IsConnectedPropertyKey, out var connObj) && connObj is bool b)
                {
                    isConnected = b;
                }

                int? battery = ParseBattery(dev.Properties.TryGetValue(BatteryPropertyKey, out var batObj) ? batObj : null);
                results.Add(new BluetoothDeviceSnapshot(dev.Name.Trim(), isConnected, battery));
            }

            if (results.Count > 0 && !results.Any(r => r.BatteryPercent.HasValue))
            {
                var pnpNodes = await DeviceInformation.FindAllAsync(
                    BtClassPnpSelector,
                    new[] { BatteryPropertyKey },
                    DeviceInformationKind.Device);

                foreach (var node in pnpNodes)
                {
                    if (string.IsNullOrWhiteSpace(node.Name)) continue;
                    var battery = ParseBattery(node.Properties.TryGetValue(BatteryPropertyKey, out var bObj) ? bObj : null);
                    if (!battery.HasValue) continue;

                    var nodeName = node.Name.Trim();
                    var match = results.FindIndex(r =>
                        r.Name.Contains(nodeName, StringComparison.OrdinalIgnoreCase) ||
                        nodeName.Contains(r.Name, StringComparison.OrdinalIgnoreCase));
                    if (match >= 0)
                    {
                        var cur = results[match];
                        results[match] = cur with { BatteryPercent = battery.Value };
                    }
                    else
                    {
                        results.Add(new BluetoothDeviceSnapshot(nodeName, true, battery.Value));
                    }
                }
            }
        }
        catch
        {
            return Array.Empty<BluetoothDeviceSnapshot>();
        }

        return results
            .GroupBy(d => d.Name, StringComparer.OrdinalIgnoreCase)
            .Select(g => g.OrderByDescending(x => x.IsConnected).ThenByDescending(x => x.BatteryPercent.HasValue).First())
            .OrderByDescending(d => d.IsConnected)
            .ThenByDescending(d => d.BatteryPercent.HasValue)
            .ThenBy(d => d.Name, StringComparer.OrdinalIgnoreCase)
            .Take(6)
            .ToList();
    }

    private static int? ParseBattery(object? raw)
    {
        if (raw is null) return null;
        try
        {
            var val = Convert.ToInt32(raw);
            return val is >= 0 and <= 100 ? val : null;
        }
        catch
        {
            return null;
        }
    }
}
