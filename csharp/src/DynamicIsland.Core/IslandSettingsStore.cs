using System.Text.Json;
using System.Text.Json.Serialization;

namespace DynamicIsland.Core;

public sealed record IslandSettings
{
    public AmbientTheme Theme { get; init; } = AmbientTheme.CloudWaves;
    public bool AutoHideFullscreen { get; init; } = true;
    public BorderAnimationStyle BorderStyle { get; init; } = BorderAnimationStyle.AuroraFlow;
    public double HorizontalOffsetPx { get; init; } = 0.0;
    public bool HoverToExpand { get; init; } = false;
    public bool EcoMode { get; init; } = false;
    public GlassSkin Skin { get; init; } = GlassSkin.Obsidian;
    public bool TouchComfortMode { get; init; } = false;
    public bool TactileSoundEnabled { get; init; } = true;
    public bool IsIslandEnabled { get; init; } = true;

    public IslandSettings()
    {
    }

    public IslandSettings(
        AmbientTheme theme,
        bool autoHideFullscreen,
        BorderAnimationStyle borderStyle = BorderAnimationStyle.AuroraFlow,
        double horizontalOffsetPx = 0.0,
        bool hoverToExpand = false,
        bool ecoMode = false,
        GlassSkin skin = GlassSkin.Obsidian,
        bool touchComfortMode = false,
        bool tactileSoundEnabled = true,
        bool isIslandEnabled = true)
    {
        Theme = theme;
        AutoHideFullscreen = autoHideFullscreen;
        BorderStyle = borderStyle;
        HorizontalOffsetPx = SanitizeOffset(horizontalOffsetPx);
        HoverToExpand = hoverToExpand;
        EcoMode = ecoMode;
        Skin = skin;
        TouchComfortMode = touchComfortMode;
        TactileSoundEnabled = tactileSoundEnabled;
        IsIslandEnabled = isIslandEnabled;
    }

    internal static double SanitizeOffset(double offset)
        => double.IsNaN(offset) || double.IsInfinity(offset) ? 0.0 : offset;
}

public static class IslandSettingsStore
{
    private static readonly JsonSerializerOptions JsonOptions = new()
    {
        WriteIndented = true,
        Converters = { new JsonStringEnumConverter() }
    };

    public static IslandSettings Load(string jsonPath)
    {
        try
        {
            if (string.IsNullOrWhiteSpace(jsonPath) || !File.Exists(jsonPath))
            {
                return new IslandSettings();
            }

            var json = File.ReadAllText(jsonPath);
            if (string.IsNullOrWhiteSpace(json))
            {
                return new IslandSettings();
            }

            var parsed = JsonSerializer.Deserialize<IslandSettings>(json, JsonOptions);
            if (parsed is null ||
                !Enum.IsDefined(typeof(AmbientTheme), parsed.Theme) ||
                !Enum.IsDefined(typeof(BorderAnimationStyle), parsed.BorderStyle) ||
                !Enum.IsDefined(typeof(GlassSkin), parsed.Skin))
            {
                return new IslandSettings();
            }

            return parsed with { HorizontalOffsetPx = IslandSettings.SanitizeOffset(parsed.HorizontalOffsetPx) };
        }
        catch
        {
            return new IslandSettings();
        }
    }

    public static void Save(string jsonPath, IslandSettings settings)
    {
        if (string.IsNullOrWhiteSpace(jsonPath)) return;

        var dir = Path.GetDirectoryName(jsonPath);
        if (!string.IsNullOrEmpty(dir))
        {
            Directory.CreateDirectory(dir);
        }

        var normalized = settings with { HorizontalOffsetPx = IslandSettings.SanitizeOffset(settings.HorizontalOffsetPx) };
        var json = JsonSerializer.Serialize(normalized, JsonOptions);
        var tmpPath = jsonPath + ".tmp";
        File.WriteAllText(tmpPath, json);
        File.Move(tmpPath, jsonPath, overwrite: true);
    }
}
