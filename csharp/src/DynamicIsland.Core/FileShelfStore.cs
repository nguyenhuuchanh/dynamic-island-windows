using System.Text.Json;

namespace DynamicIsland.Core;

public sealed record ShelfFileItem(string FullPath, string FileName, long SizeBytes, string Extension)
{
    public string FormattedSize
    {
        get
        {
            if (SizeBytes < 1024) return $"{Math.Max(0, SizeBytes)} B";
            if (SizeBytes < 1024L * 1024L) return $"{SizeBytes / 1024.0:0.#} KB";
            return $"{SizeBytes / (1024.0 * 1024.0):0.#} MB";
        }
    }
}

public sealed class FileShelfStore
{
    public const int MaxItems = 8;

    private readonly List<ShelfFileItem> _items = new();
    private static readonly JsonSerializerOptions JsonOptions = new() { WriteIndented = true };

    public IReadOnlyList<ShelfFileItem> Items => _items;

    public int AddFiles(
        IEnumerable<string> paths,
        Func<string, bool>? existsCheck = null,
        Func<string, long>? sizeLookup = null)
    {
        var checkExists = existsCheck ?? DefaultFileExists;
        var getSize = sizeLookup ?? DefaultFileSize;
        var added = 0;

        foreach (var raw in paths)
        {
            if (_items.Count >= MaxItems)
            {
                break;
            }
            if (string.IsNullOrWhiteSpace(raw))
            {
                continue;
            }

            string normalized;
            try
            {
                normalized = Path.GetFullPath(raw.Trim());
            }
            catch
            {
                continue;
            }

            if (_items.Any(i => string.Equals(i.FullPath, normalized, StringComparison.OrdinalIgnoreCase)))
            {
                continue;
            }

            if (!checkExists(normalized))
            {
                continue;
            }

            long size;
            try
            {
                size = Math.Max(0L, getSize(normalized));
            }
            catch
            {
                size = 0L;
            }

            var name = Path.GetFileName(normalized);
            if (string.IsNullOrEmpty(name))
            {
                name = normalized;
            }
            var ext = Path.GetExtension(normalized).TrimStart('.').ToLowerInvariant();
            _items.Add(new ShelfFileItem(normalized, name, size, ext));
            added++;
        }

        return added;
    }

    public bool Remove(string fullPath)
    {
        var idx = _items.FindIndex(i => string.Equals(i.FullPath, fullPath, StringComparison.OrdinalIgnoreCase));
        if (idx < 0)
        {
            return false;
        }
        _items.RemoveAt(idx);
        return true;
    }

    public void Clear()
    {
        _items.Clear();
    }

    public void PruneMissing(Func<string, bool>? existsCheck = null)
    {
        var checkExists = existsCheck ?? DefaultFileExists;
        _items.RemoveAll(i => !checkExists(i.FullPath));
    }

    public void SaveToFile(string jsonPath)
    {
        var dir = Path.GetDirectoryName(jsonPath);
        if (!string.IsNullOrEmpty(dir))
        {
            Directory.CreateDirectory(dir);
        }
        var json = JsonSerializer.Serialize(_items, JsonOptions);
        File.WriteAllText(jsonPath, json);
    }

    public void LoadFromFile(string jsonPath, Func<string, bool>? existsCheck = null)
    {
        _items.Clear();
        if (!File.Exists(jsonPath))
        {
            return;
        }

        try
        {
            var json = File.ReadAllText(jsonPath);
            var parsed = JsonSerializer.Deserialize<List<ShelfFileItem>>(json);
            if (parsed is null || parsed.Count == 0)
            {
                return;
            }

            var checkExists = existsCheck ?? DefaultFileExists;
            foreach (var item in parsed)
            {
                if (_items.Count >= MaxItems)
                {
                    break;
                }
                if (item is null || string.IsNullOrWhiteSpace(item.FullPath))
                {
                    continue;
                }
                if (_items.Any(existing => string.Equals(existing.FullPath, item.FullPath, StringComparison.OrdinalIgnoreCase)))
                {
                    continue;
                }
                if (!checkExists(item.FullPath))
                {
                    continue;
                }
                var name = string.IsNullOrWhiteSpace(item.FileName) ? Path.GetFileName(item.FullPath) : item.FileName;
                var ext = Path.GetExtension(item.FullPath).TrimStart('.').ToLowerInvariant();
                _items.Add(new ShelfFileItem(item.FullPath, name, Math.Max(0L, item.SizeBytes), ext));
            }
        }
        catch
        {
            _items.Clear();
        }
    }

    private static bool DefaultFileExists(string path)
    {
        try
        {
            return File.Exists(path);
        }
        catch
        {
            return false;
        }
    }

    private static long DefaultFileSize(string path)
    {
        try
        {
            return new FileInfo(path).Length;
        }
        catch
        {
            return 0L;
        }
    }
}
