namespace DynamicIsland.Core;

public static class QuickNoteStore
{
    public const int MaxLength = 4000;

    public static string Load(string path)
    {
        try
        {
            if (string.IsNullOrWhiteSpace(path) || !File.Exists(path))
            {
                return string.Empty;
            }

            var text = File.ReadAllText(path);
            return text.Length > MaxLength ? text[..MaxLength] : text;
        }
        catch
        {
            return string.Empty;
        }
    }

    public static void Save(string path, string? content)
    {
        if (string.IsNullOrWhiteSpace(path)) return;

        var dir = Path.GetDirectoryName(path);
        if (!string.IsNullOrEmpty(dir))
        {
            Directory.CreateDirectory(dir);
        }

        var text = content ?? string.Empty;
        if (text.Length > MaxLength)
        {
            text = text[..MaxLength];
        }

        var tmpPath = path + ".tmp";
        File.WriteAllText(tmpPath, text);
        File.Move(tmpPath, path, overwrite: true);
    }
}
