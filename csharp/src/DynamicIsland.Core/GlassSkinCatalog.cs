namespace DynamicIsland.Core;

public enum GlassSkin
{
    Obsidian,
    FrostedGraphite,
    AuroraMidnight,
    CrystalDaylight
}

public readonly record struct GlassSkinPalette(
    bool IsLight,
    uint PillTopArgb,
    uint PillBottomArgb,
    uint CardFillArgb,
    uint CardBorderArgb,
    uint PrimaryTextArgb,
    uint SecondaryTextArgb,
    uint MutedTextArgb,
    uint RimHighlightArgb);

public static class GlassSkinCatalog
{
    public static IReadOnlyList<GlassSkin> AllSkins { get; } = new[]
    {
        GlassSkin.Obsidian,
        GlassSkin.FrostedGraphite,
        GlassSkin.AuroraMidnight,
        GlassSkin.CrystalDaylight
    };

    public static string GetDisplayName(GlassSkin skin) => skin switch
    {
        GlassSkin.Obsidian => "Đen Obsidian",
        GlassSkin.FrostedGraphite => "Khói Titan",
        GlassSkin.AuroraMidnight => "Đêm Cực Quang",
        GlassSkin.CrystalDaylight => "Kính Sáng",
        _ => "Đen Obsidian"
    };

    public static string GetShortLabel(GlassSkin skin) => skin switch
    {
        GlassSkin.Obsidian => "Obsidian",
        GlassSkin.FrostedGraphite => "Titan",
        GlassSkin.AuroraMidnight => "Cực quang",
        GlassSkin.CrystalDaylight => "Kính sáng",
        _ => "Obsidian"
    };

    public static GlassSkin NextSkin(GlassSkin current) => current switch
    {
        GlassSkin.Obsidian => GlassSkin.FrostedGraphite,
        GlassSkin.FrostedGraphite => GlassSkin.AuroraMidnight,
        GlassSkin.AuroraMidnight => GlassSkin.CrystalDaylight,
        GlassSkin.CrystalDaylight => GlassSkin.Obsidian,
        _ => GlassSkin.Obsidian
    };

    public static GlassSkinPalette GetPalette(GlassSkin skin) => skin switch
    {
        GlassSkin.Obsidian => new GlassSkinPalette(
            IsLight: false,
            PillTopArgb: 0xF60B0E15u,
            PillBottomArgb: 0xFD030407u,
            CardFillArgb: 0x14FFFFFFu,
            CardBorderArgb: 0x22FFFFFFu,
            PrimaryTextArgb: 0xFFF8FAFCu,
            SecondaryTextArgb: 0xFFCBD5E1u,
            MutedTextArgb: 0xFF94A3B8u,
            RimHighlightArgb: 0x44FFFFFFu),

        GlassSkin.FrostedGraphite => new GlassSkinPalette(
            IsLight: false,
            PillTopArgb: 0xF41B2230u,
            PillBottomArgb: 0xFA0D111Au,
            CardFillArgb: 0x1AFFFFFFu,
            CardBorderArgb: 0x2EFFFFFFu,
            PrimaryTextArgb: 0xFFF8FAFCu,
            SecondaryTextArgb: 0xFFD8E1EEu,
            MutedTextArgb: 0xFF9AA8BCu,
            RimHighlightArgb: 0x58E2E8F0u),

        GlassSkin.AuroraMidnight => new GlassSkinPalette(
            IsLight: false,
            PillTopArgb: 0xF514112Bu,
            PillBottomArgb: 0xFB070614u,
            CardFillArgb: 0x18A5B4FCu,
            CardBorderArgb: 0x2EA5B4FCu,
            PrimaryTextArgb: 0xFFF8FAFCu,
            SecondaryTextArgb: 0xFFDDD6FEu,
            MutedTextArgb: 0xFFA5B4FCu,
            RimHighlightArgb: 0x52818CF8u),

        GlassSkin.CrystalDaylight => new GlassSkinPalette(
            IsLight: true,
            PillTopArgb: 0xF6F8FAFCu,
            PillBottomArgb: 0xFCE2E8F0u,
            CardFillArgb: 0x140F172Au,
            CardBorderArgb: 0x240F172Au,
            PrimaryTextArgb: 0xFF0F172Au,
            SecondaryTextArgb: 0xFF334155u,
            MutedTextArgb: 0xFF64748Bu,
            RimHighlightArgb: 0x88FFFFFFu),

        _ => new GlassSkinPalette(
            IsLight: false,
            PillTopArgb: 0xF60B0E15u,
            PillBottomArgb: 0xFD030407u,
            CardFillArgb: 0x14FFFFFFu,
            CardBorderArgb: 0x22FFFFFFu,
            PrimaryTextArgb: 0xFFF8FAFCu,
            SecondaryTextArgb: 0xFFCBD5E1u,
            MutedTextArgb: 0xFF94A3B8u,
            RimHighlightArgb: 0x44FFFFFFu)
    };
}
