use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

// Logical DIP canvas dimensions (pill centered horizontally at top = PILL_TOP_Y)
pub const WIN_W: f32 = 540.0;
pub const WIN_H: f32 = 232.0;
pub const PILL_TOP_Y: f32 = 0.0;

pub const COMPACT_W: f32 = 212.0;
pub const COMPACT_H: f32 = 30.0;
pub const COMPACT_R: f32 = 14.0;
pub const COMPACT_EAR_R: f32 = 7.0;

pub const HUD_W: f32 = 320.0;
pub const HUD_H: f32 = 54.0;
pub const HUD_R: f32 = 22.0;
pub const HUD_EAR_R: f32 = 9.0;

pub const EXPANDED_W: f32 = 508.0;
pub const EXPANDED_H: f32 = 204.0;
pub const EXPANDED_R: f32 = 24.0;
pub const EXPANDED_EAR_R: f32 = 10.0;

pub const MAX_SHELF_ITEMS: usize = 8;
pub const MAX_CLIP_ITEMS: usize = 10;
pub const MAX_CLIP_CHARS: usize = 4096;
pub const CLIP_VISIBLE_ROWS: usize = 4;
pub const MAX_MIXER_APPS: usize = 8;
pub const MIXER_VISIBLE_ROWS: usize = 3;
pub const MAX_PARTICLES: usize = 22;
pub const ECO_IDLE_DELAY_SEC: f32 = 6.0;
pub const SPARKLINE_LEN: usize = 60;
pub const HOVER_EXPAND_DWELL_SEC: f32 = 0.28;
pub const HOVER_COLLAPSE_LEAVE_SEC: f32 = 0.65;

#[derive(Clone, Copy, Debug)]
pub struct SparklineHistory {
    pub cpu: [u8; SPARKLINE_LEN],
    pub ram: [u8; SPARKLINE_LEN],
    pub len: usize,
    pub head: usize,
    pub generation: u64,
}

impl Default for SparklineHistory {
    fn default() -> Self {
        Self::new()
    }
}

impl SparklineHistory {
    pub const fn new() -> Self {
        Self {
            cpu: [0u8; SPARKLINE_LEN],
            ram: [0u8; SPARKLINE_LEN],
            len: 0,
            head: 0,
            generation: 0,
        }
    }

    pub fn push(&mut self, cpu: u8, ram: u8) {
        self.cpu[self.head] = cpu.min(100);
        self.ram[self.head] = ram.min(100);
        self.head = (self.head + 1) % SPARKLINE_LEN;
        if self.len < SPARKLINE_LEN {
            self.len += 1;
        }
        self.generation = self.generation.wrapping_add(1);
    }

    pub fn cpu_ordered(&self) -> [u8; SPARKLINE_LEN] {
        let mut out = [0u8; SPARKLINE_LEN];
        if self.len == 0 {
            return out;
        }
        let start = if self.len < SPARKLINE_LEN { 0 } else { self.head };
        for i in 0..self.len {
            out[i] = self.cpu[(start + i) % SPARKLINE_LEN];
        }
        out
    }

    pub fn ram_ordered(&self) -> [u8; SPARKLINE_LEN] {
        let mut out = [0u8; SPARKLINE_LEN];
        if self.len == 0 {
            return out;
        }
        let start = if self.len < SPARKLINE_LEN { 0 } else { self.head };
        for i in 0..self.len {
            out[i] = self.ram[(start + i) % SPARKLINE_LEN];
        }
        out
    }

    pub fn peak_cpu(&self) -> u8 {
        if self.len == 0 {
            return 0;
        }
        let start = if self.len < SPARKLINE_LEN { 0 } else { self.head };
        let mut peak = 0u8;
        for i in 0..self.len {
            peak = peak.max(self.cpu[(start + i) % SPARKLINE_LEN]);
        }
        peak
    }

    pub fn peak_ram(&self) -> u8 {
        if self.len == 0 {
            return 0;
        }
        let start = if self.len < SPARKLINE_LEN { 0 } else { self.head };
        let mut peak = 0u8;
        for i in 0..self.len {
            peak = peak.max(self.ram[(start + i) % SPARKLINE_LEN]);
        }
        peak
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProcessEntry {
    pub pid: u32,
    pub name: String,
    pub cpu_pct: f32,
    pub mem_mb: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum FileLockStatus {
    #[default]
    Unscanned,
    Scanning,
    Clean,
    Locked(Vec<String>),
    Missing,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IslandMode {
    Compact,
    Expanded,
    Hud,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExpandedTab {
    Music,
    Shelf,
    Clip,
    Focus,
}

impl ExpandedTab {
    pub fn next(self) -> Self {
        match self {
            ExpandedTab::Music => ExpandedTab::Shelf,
            ExpandedTab::Shelf => ExpandedTab::Clip,
            ExpandedTab::Clip => ExpandedTab::Focus,
            ExpandedTab::Focus => ExpandedTab::Music,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            ExpandedTab::Music => ExpandedTab::Focus,
            ExpandedTab::Shelf => ExpandedTab::Music,
            ExpandedTab::Clip => ExpandedTab::Shelf,
            ExpandedTab::Focus => ExpandedTab::Clip,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            ExpandedTab::Music => "Music",
            ExpandedTab::Shelf => "Shelf",
            ExpandedTab::Clip => "Clip",
            ExpandedTab::Focus => "Focus",
        }
    }

    pub fn from_key(s: &str) -> Option<Self> {
        match s.trim() {
            "Music" => Some(ExpandedTab::Music),
            "Shelf" => Some(ExpandedTab::Shelf),
            "Clip" => Some(ExpandedTab::Clip),
            "Focus" => Some(ExpandedTab::Focus),
            _ => None,
        }
    }

    pub fn index(self) -> usize {
        match self {
            ExpandedTab::Music => 0,
            ExpandedTab::Shelf => 1,
            ExpandedTab::Clip => 2,
            ExpandedTab::Focus => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AmbientTheme {
    CloudWaves,
    AuroraBorealis,
    Snow,
    Sakura,
    AutumnLeaves,
    Sunbeams,
    Starfield,
    Fireflies,
    None,
}

impl AmbientTheme {
    pub const ALL: [AmbientTheme; 9] = [
        AmbientTheme::CloudWaves,
        AmbientTheme::AuroraBorealis,
        AmbientTheme::Snow,
        AmbientTheme::Sakura,
        AmbientTheme::AutumnLeaves,
        AmbientTheme::Sunbeams,
        AmbientTheme::Starfield,
        AmbientTheme::Fireflies,
        AmbientTheme::None,
    ];

    pub fn next(self) -> Self {
        match self {
            AmbientTheme::CloudWaves => AmbientTheme::AuroraBorealis,
            AmbientTheme::AuroraBorealis => AmbientTheme::Snow,
            AmbientTheme::Snow => AmbientTheme::Sakura,
            AmbientTheme::Sakura => AmbientTheme::AutumnLeaves,
            AmbientTheme::AutumnLeaves => AmbientTheme::Sunbeams,
            AmbientTheme::Sunbeams => AmbientTheme::Starfield,
            AmbientTheme::Starfield => AmbientTheme::Fireflies,
            AmbientTheme::Fireflies => AmbientTheme::None,
            AmbientTheme::None => AmbientTheme::CloudWaves,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            AmbientTheme::CloudWaves => "Sóng mây",
            AmbientTheme::AuroraBorealis => "Cực quang",
            AmbientTheme::Snow => "Tuyết rơi",
            AmbientTheme::Sakura => "Hoa đào",
            AmbientTheme::AutumnLeaves => "Lá vàng",
            AmbientTheme::Sunbeams => "Nắng chói",
            AmbientTheme::Starfield => "Ngân hà",
            AmbientTheme::Fireflies => "Đom đóm",
            AmbientTheme::None => "Tắt nền",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            AmbientTheme::CloudWaves => "Mây",
            AmbientTheme::AuroraBorealis => "Quang",
            AmbientTheme::Snow => "Tuyết",
            AmbientTheme::Sakura => "Đào",
            AmbientTheme::AutumnLeaves => "Lá",
            AmbientTheme::Sunbeams => "Nắng",
            AmbientTheme::Starfield => "Sao",
            AmbientTheme::Fireflies => "Đóm",
            AmbientTheme::None => "Tắt",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            AmbientTheme::CloudWaves => "CloudWaves",
            AmbientTheme::AuroraBorealis => "AuroraBorealis",
            AmbientTheme::Snow => "Snow",
            AmbientTheme::Sakura => "Sakura",
            AmbientTheme::AutumnLeaves => "AutumnLeaves",
            AmbientTheme::Sunbeams => "Sunbeams",
            AmbientTheme::Starfield => "Starfield",
            AmbientTheme::Fireflies => "Fireflies",
            AmbientTheme::None => "None",
        }
    }

    pub fn from_key(s: &str) -> Option<Self> {
        match s.trim() {
            "CloudWaves" => Some(AmbientTheme::CloudWaves),
            "AuroraBorealis" => Some(AmbientTheme::AuroraBorealis),
            "Snow" => Some(AmbientTheme::Snow),
            "Sakura" => Some(AmbientTheme::Sakura),
            "AutumnLeaves" => Some(AmbientTheme::AutumnLeaves),
            "Sunbeams" => Some(AmbientTheme::Sunbeams),
            "Starfield" => Some(AmbientTheme::Starfield),
            "Fireflies" => Some(AmbientTheme::Fireflies),
            "None" => Some(AmbientTheme::None),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlassSkin {
    Obsidian,
    AuroraMidnight,
    CrystalDaylight,
}

#[derive(Clone, Copy, Debug)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Rgba {
    pub const fn new(r: u8, g: u8, b: u8, a: f32) -> Self {
        Self {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a,
        }
    }

    pub fn with_alpha(self, a: f32) -> Self {
        Self { a, ..self }
    }

    pub fn mul_alpha(self, factor: f32) -> Self {
        Self {
            a: (self.a * factor).clamp(0.0, 1.0),
            ..self
        }
    }

    pub fn luminance(self) -> f32 {
        fn lin(c: f32) -> f32 {
            if c <= 0.03928 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * lin(self.r.clamp(0.0, 1.0))
            + 0.7152 * lin(self.g.clamp(0.0, 1.0))
            + 0.0722 * lin(self.b.clamp(0.0, 1.0))
    }

    #[cfg(test)]
    pub fn contrast_ratio(self, other: Rgba) -> f32 {
        let l1 = self.luminance();
        let l2 = other.luminance();
        let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        (hi + 0.05) / (lo + 0.05)
    }

    /// Adjusts color brightness while preserving hue so small text/glyphs stay WCAG AA readable
    /// against both `CrystalDaylight` (`is_light = true`) and dark glass (`Obsidian` / `AuroraMidnight`).
    pub fn adaptive_ink(self, is_light: bool) -> Self {
        let mut c = self;
        let lum = c.luminance();
        if is_light {
            if lum > 0.13 {
                let mut lo = 0.0f32;
                let mut hi = 1.0f32;
                for _ in 0..10 {
                    let mid = (lo + hi) * 0.5;
                    let cand = Self {
                        r: c.r * mid,
                        g: c.g * mid,
                        b: c.b * mid,
                        a: c.a,
                    };
                    if cand.luminance() > 0.13 {
                        hi = mid;
                    } else {
                        lo = mid;
                    }
                }
                c.r *= lo;
                c.g *= lo;
                c.b *= lo;
            }
        } else if lum < 0.34 {
            let mut lo = 0.0f32;
            let mut hi = 1.0f32;
            for _ in 0..8 {
                let mid = (lo + hi) * 0.5;
                let cand = Self {
                    r: c.r + (0.94 - c.r) * mid,
                    g: c.g + (0.96 - c.g) * mid,
                    b: c.b + (1.0 - c.b) * mid,
                    a: c.a,
                };
                if cand.luminance() < 0.34 {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            c.r += (0.94 - c.r) * hi;
            c.g += (0.96 - c.g) * hi;
            c.b += (1.0 - c.b) * hi;
        }
        c
    }

    /// Adjusts bar/track fill accent so sliders, EQ bars, and progress rings never wash out on light glass
    /// or disappear into dark backgrounds.
    pub fn adaptive_bar(self, is_light: bool) -> Self {
        let mut c = self;
        let lum = c.luminance();
        if is_light && lum > 0.34 {
            let scale = (0.34 / lum.max(0.01)).sqrt().clamp(0.32, 0.85);
            c.r *= scale;
            c.g *= scale;
            c.b *= scale;
        } else if !is_light && lum < 0.24 {
            let lift = ((0.24 - lum) * 1.35).clamp(0.15, 0.55);
            c.r = (c.r + (1.0 - c.r) * lift).min(1.0);
            c.g = (c.g + (1.0 - c.g) * lift).min(1.0);
            c.b = (c.b + (1.0 - c.b) * lift).min(1.0);
        }
        c
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SkinPalette {
    pub is_light: bool,
    pub pill_top: Rgba,
    pub pill_bottom: Rgba,
    pub rim_sheen: Rgba,
    pub card_fill: Rgba,
    pub card_border: Rgba,
    pub primary_text: Rgba,
    pub secondary_text: Rgba,
    pub muted_text: Rgba,
    pub track_well: Rgba,
    pub tab_active_fill: Rgba,
    pub tab_active_border: Rgba,
    pub hero_fill: Rgba,
    pub hero_glyph: Rgba,
    pub border_base: Rgba,
    pub gesture_bar: Rgba,
}

impl GlassSkin {
    pub const ALL: [GlassSkin; 3] = [
        GlassSkin::Obsidian,
        GlassSkin::AuroraMidnight,
        GlassSkin::CrystalDaylight,
    ];

    pub fn next(self) -> Self {
        match self {
            GlassSkin::Obsidian => GlassSkin::AuroraMidnight,
            GlassSkin::AuroraMidnight => GlassSkin::CrystalDaylight,
            GlassSkin::CrystalDaylight => GlassSkin::Obsidian,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            GlassSkin::Obsidian => "Đen Obsidian",
            GlassSkin::AuroraMidnight => "Đêm Cực Quang",
            GlassSkin::CrystalDaylight => "Kính Sáng",
        }
    }

    pub fn is_light(self) -> bool {
        matches!(self, GlassSkin::CrystalDaylight)
    }

    pub fn key(self) -> &'static str {
        match self {
            GlassSkin::Obsidian => "Obsidian",
            GlassSkin::AuroraMidnight => "AuroraMidnight",
            GlassSkin::CrystalDaylight => "CrystalDaylight",
        }
    }

    pub fn from_key(s: &str) -> Option<Self> {
        match s.trim() {
            "Obsidian" => Some(GlassSkin::Obsidian),
            "AuroraMidnight" => Some(GlassSkin::AuroraMidnight),
            "CrystalDaylight" => Some(GlassSkin::CrystalDaylight),
            _ => None,
        }
    }

    pub fn palette(self) -> SkinPalette {
        match self {
            GlassSkin::Obsidian => SkinPalette {
                is_light: false,
                pill_top: Rgba::new(10, 14, 23, 0.82),
                pill_bottom: Rgba::new(4, 6, 12, 0.88),
                rim_sheen: Rgba::new(186, 230, 253, 0.22),
                card_fill: Rgba::new(24, 34, 54, 0.44),
                card_border: Rgba::new(148, 184, 232, 0.18),
                primary_text: Rgba::new(248, 250, 252, 1.0),
                secondary_text: Rgba::new(203, 213, 225, 1.0),
                muted_text: Rgba::new(160, 176, 198, 1.0),
                track_well: Rgba::new(148, 163, 184, 0.22),
                tab_active_fill: Rgba::new(56, 189, 248, 0.24),
                tab_active_border: Rgba::new(125, 211, 252, 0.44),
                hero_fill: Rgba::new(248, 250, 252, 1.0),
                hero_glyph: Rgba::new(9, 13, 22, 1.0),
                border_base: Rgba::new(186, 230, 253, 0.28),
                gesture_bar: Rgba::new(203, 213, 225, 0.36),
            },
            GlassSkin::AuroraMidnight => SkinPalette {
                is_light: false,
                pill_top: Rgba::new(13, 19, 44, 0.80),
                pill_bottom: Rgba::new(7, 10, 26, 0.88),
                rim_sheen: Rgba::new(165, 180, 252, 0.28),
                card_fill: Rgba::new(36, 48, 98, 0.40),
                card_border: Rgba::new(165, 180, 252, 0.22),
                primary_text: Rgba::new(241, 245, 255, 1.0),
                secondary_text: Rgba::new(199, 210, 254, 1.0),
                muted_text: Rgba::new(162, 177, 226, 1.0),
                track_well: Rgba::new(199, 210, 254, 0.20),
                tab_active_fill: Rgba::new(99, 102, 241, 0.36),
                tab_active_border: Rgba::new(165, 180, 252, 0.50),
                hero_fill: Rgba::new(238, 242, 255, 1.0),
                hero_glyph: Rgba::new(15, 23, 42, 1.0),
                border_base: Rgba::new(165, 180, 252, 0.34),
                gesture_bar: Rgba::new(199, 210, 254, 0.38),
            },
            GlassSkin::CrystalDaylight => SkinPalette {
                is_light: true,
                pill_top: Rgba::new(248, 250, 253, 0.76),
                pill_bottom: Rgba::new(229, 236, 245, 0.82),
                rim_sheen: Rgba::new(255, 255, 255, 0.65),
                card_fill: Rgba::new(15, 23, 42, 0.055),
                card_border: Rgba::new(15, 23, 42, 0.12),
                primary_text: Rgba::new(15, 23, 42, 1.0),
                secondary_text: Rgba::new(30, 41, 59, 1.0),
                muted_text: Rgba::new(71, 85, 105, 1.0),
                track_well: Rgba::new(15, 23, 42, 0.15),
                tab_active_fill: Rgba::new(255, 255, 255, 0.92),
                tab_active_border: Rgba::new(15, 23, 42, 0.16),
                hero_fill: Rgba::new(15, 23, 42, 1.0),
                hero_glyph: Rgba::new(248, 250, 252, 1.0),
                border_base: Rgba::new(15, 23, 42, 0.24),
                gesture_bar: Rgba::new(51, 65, 85, 0.36),
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BorderStyle {
    AppleGlow,
    LiquidChrome,
    EmberPulse,
    SoundWave,
    Comet,
    PlasmaArc,
    Prism,
    Breath,
    Static,
}

impl BorderStyle {
    pub const ALL: [BorderStyle; 9] = [
        BorderStyle::AppleGlow,
        BorderStyle::LiquidChrome,
        BorderStyle::EmberPulse,
        BorderStyle::SoundWave,
        BorderStyle::Comet,
        BorderStyle::PlasmaArc,
        BorderStyle::Prism,
        BorderStyle::Breath,
        BorderStyle::Static,
    ];

    pub fn next(self) -> Self {
        match self {
            BorderStyle::AppleGlow => BorderStyle::LiquidChrome,
            BorderStyle::LiquidChrome => BorderStyle::EmberPulse,
            BorderStyle::EmberPulse => BorderStyle::SoundWave,
            BorderStyle::SoundWave => BorderStyle::Comet,
            BorderStyle::Comet => BorderStyle::PlasmaArc,
            BorderStyle::PlasmaArc => BorderStyle::Prism,
            BorderStyle::Prism => BorderStyle::Breath,
            BorderStyle::Breath => BorderStyle::Static,
            BorderStyle::Static => BorderStyle::AppleGlow,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            BorderStyle::AppleGlow => "Ánh sáng AI",
            BorderStyle::LiquidChrome => "Gương bạc",
            BorderStyle::EmberPulse => "Lửa neon",
            BorderStyle::SoundWave => "Sóng âm",
            BorderStyle::Comet => "Sao băng",
            BorderStyle::PlasmaArc => "Tia điện",
            BorderStyle::Prism => "Lăng kính",
            BorderStyle::Breath => "Nhịp nhạc",
            BorderStyle::Static => "Tĩnh",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            BorderStyle::AppleGlow => "AI",
            BorderStyle::LiquidChrome => "Bạc",
            BorderStyle::EmberPulse => "Lửa",
            BorderStyle::SoundWave => "Sóng",
            BorderStyle::Comet => "Sao",
            BorderStyle::PlasmaArc => "Điện",
            BorderStyle::Prism => "Kính",
            BorderStyle::Breath => "Nhịp",
            BorderStyle::Static => "Tĩnh",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            BorderStyle::AppleGlow => "AppleGlow",
            BorderStyle::LiquidChrome => "LiquidChrome",
            BorderStyle::EmberPulse => "EmberPulse",
            BorderStyle::SoundWave => "SoundWave",
            BorderStyle::Comet => "Comet",
            BorderStyle::PlasmaArc => "PlasmaArc",
            BorderStyle::Prism => "Prism",
            BorderStyle::Breath => "Breath",
            BorderStyle::Static => "Static",
        }
    }

    pub fn from_key(s: &str) -> Option<Self> {
        match s.trim() {
            "AppleGlow" | "Aurora" => Some(BorderStyle::AppleGlow),
            "LiquidChrome" => Some(BorderStyle::LiquidChrome),
            "EmberPulse" => Some(BorderStyle::EmberPulse),
            "SoundWave" => Some(BorderStyle::SoundWave),
            "Comet" => Some(BorderStyle::Comet),
            "PlasmaArc" => Some(BorderStyle::PlasmaArc),
            "Prism" => Some(BorderStyle::Prism),
            "Breath" => Some(BorderStyle::Breath),
            "Static" => Some(BorderStyle::Static),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ClickRipple {
    pub active: bool,
    pub x: f32,
    pub y: f32,
    pub elapsed: f32,
    pub duration: f32,
    pub max_radius: f32,
    pub color: Rgba,
}

impl Default for ClickRipple {
    fn default() -> Self {
        Self {
            active: false,
            x: 0.0,
            y: 0.0,
            elapsed: 0.0,
            duration: 0.42,
            max_radius: 48.0,
            color: Rgba::new(56, 189, 248, 1.0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HudKind {
    Volume,
    Brightness,
    KeyLock,
    Power,
    Tool,
}

#[derive(Clone, Copy, Debug)]
pub struct Spring1D {
    pub pos: f32,
    pub vel: f32,
    pub target: f32,
    pub stiffness: f32,
    pub damping: f32,
}

impl Spring1D {
    pub const fn new(initial: f32, stiffness: f32, damping: f32) -> Self {
        Self {
            pos: initial,
            vel: 0.0,
            target: initial,
            stiffness,
            damping,
        }
    }

    pub fn snap(&mut self, value: f32) {
        self.pos = value;
        self.target = value;
        self.vel = 0.0;
    }

    pub fn step(&mut self, dt_raw: f32) {
        if !dt_raw.is_finite() {
            return;
        }
        let dt = dt_raw.clamp(0.0, 0.05);
        if dt <= 0.0 {
            return;
        }
        // Semi-implicit Euler in 2 substeps for unconditional stability on 60Hz+ displays
        let sub = dt * 0.5;
        for _ in 0..2 {
            let force = (self.target - self.pos) * self.stiffness - self.vel * self.damping;
            self.vel += force * sub;
            self.pos += self.vel * sub;
        }
        if self.is_settled(0.15) {
            self.pos = self.target;
            self.vel = 0.0;
        }
    }

    pub fn is_settled(&self, eps: f32) -> bool {
        (self.target - self.pos).abs() <= eps && self.vel.abs() <= eps * 4.0
    }
}

#[derive(Clone, Debug)]
pub struct PomodoroEngine {
    pub total_secs: u32,
    pub remaining_secs: u32,
    pub is_running: bool,
    pub preset_minutes: u32,
    pub preset_label: &'static str,
    pub is_break: bool,
    pub completed_sessions: u32,
    run_started_at: Option<Instant>,
    run_start_remaining: u32,
}

impl PomodoroEngine {
    pub fn new(minutes: u32, label: &'static str) -> Self {
        let mins = minutes.clamp(1, 120);
        let secs = mins * 60;
        Self {
            total_secs: secs,
            remaining_secs: secs,
            is_running: false,
            preset_minutes: mins,
            preset_label: label,
            is_break: mins <= 10,
            completed_sessions: 0,
            run_started_at: None,
            run_start_remaining: secs,
        }
    }

    pub fn label_for_minutes(minutes: u32) -> &'static str {
        match minutes {
            5 => "Nghỉ 5p",
            10 => "Nghỉ 10p",
            25 => "Học 25p",
            45 => "Sâu 45p",
            m if m <= 10 => "Giải lao",
            _ => "Tập trung",
        }
    }

    pub fn set_preset(&mut self, minutes: u32, label: &'static str) {
        let mins = minutes.clamp(1, 120);
        let secs = mins * 60;
        self.preset_minutes = mins;
        self.preset_label = label;
        self.is_break = mins <= 10;
        self.total_secs = secs;
        self.remaining_secs = secs;
        self.is_running = false;
        self.run_started_at = None;
        self.run_start_remaining = secs;
    }

    pub fn adjust_minutes(&mut self, delta_mins: i32) {
        let next = (self.preset_minutes as i32 + delta_mins).clamp(5, 90) as u32;
        if next != self.preset_minutes || !self.is_running {
            self.set_preset(next, Self::label_for_minutes(next));
        }
    }

    pub fn toggle(&mut self) {
        self.toggle_at(Instant::now());
    }

    pub fn toggle_at(&mut self, now: Instant) {
        if self.is_running {
            let _ = self.sync_elapsed(now);
            self.is_running = false;
            self.run_started_at = None;
            self.run_start_remaining = self.remaining_secs;
        } else {
            if self.remaining_secs == 0 {
                self.remaining_secs = self.total_secs;
            }
            self.is_running = true;
            self.run_start_remaining = self.remaining_secs;
            self.run_started_at = Some(now);
        }
    }

    pub fn reset(&mut self) {
        self.is_running = false;
        self.remaining_secs = self.total_secs;
        self.run_started_at = None;
        self.run_start_remaining = self.total_secs;
    }

    /// Wall-clock sync so timers stay accurate across temp-hide, sleep, or timer throttling.
    pub fn sync_elapsed(&mut self, now: Instant) -> bool {
        if !self.is_running {
            return false;
        }
        let Some(started) = self.run_started_at else {
            return self.tick_one_sec();
        };
        let elapsed = now.saturating_duration_since(started).as_secs() as u32;
        if elapsed >= self.run_start_remaining {
            self.remaining_secs = 0;
            self.is_running = false;
            self.run_started_at = None;
            self.run_start_remaining = 0;
            if !self.is_break {
                self.completed_sessions = self.completed_sessions.saturating_add(1);
            }
            true
        } else {
            self.remaining_secs = self.run_start_remaining - elapsed;
            false
        }
    }

    pub fn tick_one_sec(&mut self) -> bool {
        if !self.is_running {
            return false;
        }
        if self.remaining_secs > 1 {
            self.remaining_secs -= 1;
            self.run_start_remaining = self.remaining_secs;
            self.run_started_at = Some(Instant::now());
            false
        } else {
            self.remaining_secs = 0;
            self.is_running = false;
            self.run_started_at = None;
            self.run_start_remaining = 0;
            if !self.is_break {
                self.completed_sessions = self.completed_sessions.saturating_add(1);
            }
            true
        }
    }

    pub fn progress(&self) -> f32 {
        if self.total_secs == 0 {
            return 0.0;
        }
        ((self.total_secs - self.remaining_secs) as f32 / self.total_secs as f32).clamp(0.0, 1.0)
    }

    pub fn formatted_time(&self) -> String {
        let m = self.remaining_secs / 60;
        let s = self.remaining_secs % 60;
        format!("{m:02}:{s:02}")
    }
}

#[derive(Clone, Debug)]
pub struct FileShelfItem {
    pub full_path: String,
    pub file_name: String,
    pub ext: String,
    pub size_bytes: u64,
    pub lock_status: FileLockStatus,
}

impl FileShelfItem {
    pub fn formatted_size(&self) -> String {
        format_bytes(self.size_bytes)
    }
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 * 1024 {
        format!("{:.1} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    } else if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

#[derive(Clone, Debug, Default)]
pub struct FileShelfStore {
    pub items: Vec<FileShelfItem>,
}

pub fn is_unc_path(raw: &str) -> bool {
    let trimmed = raw.trim();
    let b = trimmed.as_bytes();
    b.len() >= 2 && matches!(b[0], b'\\' | b'/') && matches!(b[1], b'\\' | b'/')
}

impl FileShelfStore {
    pub fn add_paths(&mut self, paths: &[String]) -> usize {
        let mut added = 0;
        for raw in paths {
            let trimmed = raw.trim();
            if trimmed.is_empty() || is_unc_path(trimmed) {
                continue;
            }
            let p = Path::new(trimmed);
            let Ok(meta) = std::fs::metadata(p) else {
                continue;
            };
            if meta.is_dir() {
                continue;
            }
            if self.items.iter().any(|it| it.full_path.eq_ignore_ascii_case(trimmed)) {
                continue;
            }
            let file_name = p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| trimmed.to_string());
            let ext = p
                .extension()
                .map(|e| e.to_string_lossy().to_ascii_uppercase())
                .unwrap_or_else(|| "FILE".to_string());
            self.items.insert(
                0,
                FileShelfItem {
                    full_path: trimmed.to_string(),
                    file_name,
                    ext,
                    size_bytes: meta.len(),
                    lock_status: FileLockStatus::Unscanned,
                },
            );
            added += 1;
            while self.items.len() > MAX_SHELF_ITEMS {
                self.items.pop();
            }
        }
        added
    }

    #[cfg(test)]
    pub fn add_synthetic_for_test(&mut self, path: &str, size_bytes: u64) -> bool {
        let trimmed = path.trim();
        if trimmed.is_empty()
            || self.items.iter().any(|it| it.full_path.eq_ignore_ascii_case(trimmed))
        {
            return false;
        }
        let p = Path::new(trimmed);
        let file_name = p
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| trimmed.to_string());
        let ext = p
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_uppercase())
            .unwrap_or_else(|| "FILE".to_string());
        self.items.insert(
            0,
            FileShelfItem {
                full_path: trimmed.to_string(),
                file_name,
                ext,
                size_bytes,
                lock_status: FileLockStatus::Unscanned,
            },
        );
        while self.items.len() > MAX_SHELF_ITEMS {
            self.items.pop();
        }
        true
    }

    pub fn remove(&mut self, index: usize) -> bool {
        if index < self.items.len() {
            self.items.remove(index);
            true
        } else {
            false
        }
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn prune_missing(&mut self) -> bool {
        let before = self.items.len();
        self.items.retain(|it| Path::new(&it.full_path).exists());
        self.items.len() != before
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipKind {
    Text,
    Link,
    Code,
    Number,
}

impl ClipKind {
    pub fn short_tag(self) -> Option<&'static str> {
        match self {
            ClipKind::Text => None,
            ClipKind::Link => Some("LINK"),
            ClipKind::Code => Some("CODE"),
            ClipKind::Number => Some("MÃ"),
        }
    }
}

pub fn classify_clip_kind(trimmed: &str) -> ClipKind {
    let lower = trimmed.to_ascii_lowercase();
    if (lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("www.")
        || lower.starts_with("mailto:"))
        && !trimmed.contains('\n')
    {
        return ClipKind::Link;
    }
    let char_len = trimmed.chars().count();
    if (4..=24).contains(&char_len)
        && trimmed.chars().any(|c| c.is_ascii_digit())
        && trimmed
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, ' ' | '-' | '+' | '.'))
    {
        return ClipKind::Number;
    }
    if (trimmed.contains('{') && trimmed.contains('}'))
        || trimmed.contains("fn ")
        || trimmed.contains("let ")
        || trimmed.contains("const ")
        || trimmed.contains("#include")
        || trimmed.contains("import ")
        || trimmed.contains("SELECT ")
        || trimmed.contains("=>")
    {
        return ClipKind::Code;
    }
    ClipKind::Text
}

pub fn clean_clipboard_whitespace(raw: &str) -> String {
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipboardEntry {
    pub full_text: String,
    pub preview: String,
    pub time_label: String,
    pub pinned: bool,
    pub kind: ClipKind,
}

#[derive(Clone, Debug, Default)]
pub struct ClipboardHistoryStore {
    pub items: Vec<ClipboardEntry>,
    pub paused: bool,
    pub scroll_offset: usize,
}

impl ClipboardHistoryStore {
    pub fn push_text(&mut self, raw: &str, time_label: &str) -> bool {
        if self.paused {
            return false;
        }
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.chars().count() > MAX_CLIP_CHARS {
            return false;
        }
        if let Some(pos) = self.items.iter().position(|it| it.full_text == trimmed) {
            let was_pinned = self.items[pos].pinned;
            let target_idx = if was_pinned {
                0
            } else {
                self.items.iter().take_while(|it| it.pinned).count()
            };
            if pos == target_idx {
                self.items[pos].time_label = time_label.to_string();
                return false;
            }
            let mut item = self.items.remove(pos);
            item.time_label = time_label.to_string();
            let insert_at = if was_pinned {
                0
            } else {
                self.items.iter().take_while(|it| it.pinned).count()
            };
            self.items.insert(insert_at, item);
            self.clamp_scroll(CLIP_VISIBLE_ROWS);
            return true;
        }
        let single_line = clean_clipboard_whitespace(trimmed);
        let max_prev = match classify_clip_kind(trimmed) {
            ClipKind::Text => 36,
            _ => 31,
        };
        let preview = if single_line.chars().count() > max_prev {
            format!("{}…", single_line.chars().take(max_prev - 1).collect::<String>())
        } else {
            single_line
        };
        let kind = classify_clip_kind(trimmed);
        let insert_at = self.items.iter().take_while(|it| it.pinned).count();
        self.items.insert(
            insert_at,
            ClipboardEntry {
                full_text: trimmed.to_string(),
                preview,
                time_label: time_label.to_string(),
                pinned: false,
                kind,
            },
        );
        while self.items.len() > MAX_CLIP_ITEMS {
            // Drop oldest unpinned entry first; fall back to oldest overall if all are pinned.
            if let Some(unpinned_pos) = self.items.iter().rposition(|it| !it.pinned) {
                self.items.remove(unpinned_pos);
            } else {
                self.items.pop();
            }
        }
        self.clamp_scroll(CLIP_VISIBLE_ROWS);
        true
    }

    pub fn toggle_pin(&mut self, idx: usize) -> bool {
        if idx >= self.items.len() {
            return false;
        }
        let mut entry = self.items.remove(idx);
        entry.pinned = !entry.pinned;
        let insert_at = if entry.pinned {
            0
        } else {
            self.items.iter().take_while(|it| it.pinned).count()
        };
        self.items.insert(insert_at, entry);
        self.clamp_scroll(CLIP_VISIBLE_ROWS);
        true
    }

    pub fn remove(&mut self, idx: usize) -> bool {
        if idx < self.items.len() {
            self.items.remove(idx);
            self.clamp_scroll(CLIP_VISIBLE_ROWS);
            true
        } else {
            false
        }
    }

    /// Clears unpinned items first so pinned notes/links survive; clears everything if only pinned items remain.
    pub fn clear(&mut self) {
        let has_unpinned = self.items.iter().any(|it| !it.pinned);
        if has_unpinned {
            self.items.retain(|it| it.pinned);
        } else {
            self.items.clear();
        }
        self.scroll_offset = 0;
    }

    pub fn clamp_scroll(&mut self, visible_rows: usize) {
        let max_off = self.items.len().saturating_sub(visible_rows.max(1));
        if self.scroll_offset > max_off {
            self.scroll_offset = max_off;
        }
    }

    pub fn scroll_by(&mut self, step: i32, visible_rows: usize) -> bool {
        let prev = self.scroll_offset;
        let max_off = self.items.len().saturating_sub(visible_rows.max(1));
        let next = (self.scroll_offset as i32 + step).clamp(0, max_off as i32) as usize;
        self.scroll_offset = next;
        next != prev
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppAudioSession {
    pub pid: u32,
    pub name: String,
    pub volume_percent: u8,
    pub is_muted: bool,
    pub is_active: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct AmbientParticle {
    pub u: f32,
    pub v: f32,
    pub vx: f32,
    pub vy: f32,
    pub size: f32,
    pub opacity: f32,
    pub phase: f32,
    pub rot_deg: f32,
    pub spin_dps: f32,
    pub variant: u8,
}

pub struct AmbientSim {
    pub time_sec: f32,
    pub particles: [AmbientParticle; MAX_PARTICLES],
}

impl Default for AmbientSim {
    fn default() -> Self {
        Self::new()
    }
}

impl AmbientSim {
    pub fn new() -> Self {
        let mut seed: u32 = 0x5A17_9C3B;
        let mut next_f = || -> f32 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) as f32 / ((1u32 << 24) as f32)
        };
        let mut particles = [AmbientParticle {
            u: 0.0,
            v: 0.0,
            vx: 0.0,
            vy: 0.0,
            size: 3.0,
            opacity: 0.5,
            phase: 0.0,
            rot_deg: 0.0,
            spin_dps: 20.0,
            variant: 0,
        }; MAX_PARTICLES];
        for (i, p) in particles.iter_mut().enumerate() {
            p.u = next_f();
            p.v = next_f();
            p.vx = 0.02 + next_f() * 0.05;
            p.vy = 0.08 + next_f() * 0.14;
            p.size = 2.0 + next_f() * 4.5;
            p.opacity = 0.35 + next_f() * 0.55;
            p.phase = next_f() * std::f32::consts::TAU;
            p.rot_deg = next_f() * 360.0;
            p.spin_dps = (if i % 2 == 0 { 1.0 } else { -1.0 }) * (18.0 + next_f() * 42.0);
            p.variant = (i % 3) as u8;
        }
        Self {
            time_sec: 0.0,
            particles,
        }
    }

    pub fn step(&mut self, dt_raw: f32, theme: AmbientTheme) {
        let dt = dt_raw.clamp(0.0, 0.07);
        if theme == AmbientTheme::None || dt <= 0.0 {
            return;
        }
        self.time_sec += dt;
        let t = self.time_sec;
        for p in &mut self.particles {
            match theme {
                AmbientTheme::CloudWaves | AmbientTheme::AuroraBorealis => {
                    p.u += p.vx * dt * 0.42;
                    if p.u > 1.15 {
                        p.u = -0.15;
                    }
                    p.v = (p.v + (t * 0.65 + p.phase).sin() * 0.010 * dt).clamp(0.14, 0.88);
                }
                AmbientTheme::Snow => {
                    p.v += p.vy * dt * 0.92;
                    p.u += ((t * 1.4 + p.phase).sin() * 0.036 + 0.012) * dt;
                    p.rot_deg = (p.rot_deg + p.spin_dps * dt) % 360.0;
                    if p.v > 1.12 {
                        p.v = -0.08;
                        p.u = (p.u + 0.37).rem_euclid(1.0);
                    }
                    if p.u > 1.08 {
                        p.u = -0.06;
                    }
                }
                AmbientTheme::Sakura => {
                    p.v += p.vy * dt * 0.78;
                    p.u += ((t * 1.7 + p.phase).cos() * 0.055 + 0.028) * dt;
                    p.rot_deg = (p.rot_deg + p.spin_dps * 1.25 * dt) % 360.0;
                    if p.v > 1.12 {
                        p.v = -0.10;
                        p.u = (p.u + 0.29).rem_euclid(1.0);
                    }
                    if p.u > 1.10 {
                        p.u = -0.08;
                    }
                }
                AmbientTheme::AutumnLeaves => {
                    p.v += p.vy * dt * 0.72;
                    p.u += ((t * 1.35 + p.phase).sin() * 0.068 + 0.022) * dt;
                    p.rot_deg = (p.rot_deg + p.spin_dps * 1.55 * dt) % 360.0;
                    if p.v > 1.14 {
                        p.v = -0.12;
                        p.u = (p.u + 0.41).rem_euclid(1.0);
                    }
                    if p.u > 1.12 {
                        p.u = -0.10;
                    }
                }
                AmbientTheme::Sunbeams => {
                    p.v -= p.vy * dt * 0.22;
                    p.u += ((t * 0.8 + p.phase).sin() * 0.018 + 0.012) * dt;
                    p.rot_deg = (p.rot_deg + p.spin_dps * 0.65 * dt) % 360.0;
                    if p.v < -0.08 {
                        p.v = 1.08;
                        p.u = (p.u + 0.31).rem_euclid(1.0);
                    }
                    if p.u > 1.08 {
                        p.u = -0.06;
                    }
                }
                AmbientTheme::Starfield => {
                    let depth = 0.25 + (p.variant as f32) * 0.35;
                    p.u += p.vx * dt * 0.14 * depth;
                    if p.u > 1.06 {
                        p.u = -0.06;
                    }
                    p.v = (p.v + (t * 0.25 + p.phase).sin() * 0.002 * dt).clamp(0.06, 0.94);
                }
                AmbientTheme::Fireflies => {
                    p.u += ((t * 0.62 + p.phase).sin() * 0.032 + (t * 0.27 + p.phase * 1.9).cos() * 0.015) * dt;
                    p.v += ((t * 0.54 + p.phase * 1.3).cos() * 0.028 - (t * 0.31 + p.phase).sin() * 0.012) * dt;
                    if p.u < -0.05 {
                        p.u = 1.05;
                    } else if p.u > 1.05 {
                        p.u = -0.05;
                    }
                    if p.v < 0.08 {
                        p.v = 0.92;
                    } else if p.v > 0.94 {
                        p.v = 0.10;
                    }
                }
                AmbientTheme::None => {}
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectF {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitAction {
    Tab(ExpandedTab),
    CycleSkin,
    CycleTheme,
    CycleBorder,
    Collapse,
    PowerStandby,
    PrevTrack,
    PlayPause,
    NextTrack,
    SeekBar,
    MuteToggle,
    VolumeSlider,
    BatteryChip,
    FocusMediaApp,
    OpenFile(usize),
    RevealFile(usize),
    RemoveFile(usize),
    InspectLock(usize),
    CopyAllFiles,
    ClearFiles,
    ScanFileLocks,
    PomoPreset(u32),
    PomoToggle,
    PomoReset,
    ScreenSnip,
    ToggleStartup,
    ToggleDesktopShortcut,
    ToggleEcoIdle,
    ToggleKeepAwake,
    CopyClipItem(usize),
    ToggleClipPin(usize),
    RemoveClipItem(usize),
    ToggleClipPause,
    ClearClipHistory,
    AppVolSlider(usize),
    AppMuteToggle(usize),
}

#[derive(Clone, Debug)]
pub struct AlbumArtData {
    pub id: u64,
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>, // 32bpp PBGRA
}

#[derive(Clone, Debug)]
pub struct MediaInfo {
    pub has_media: bool,
    pub is_playing: bool,
    pub title: String,
    pub artist: String,
    pub source_app: String,
    pub progress: f32,
    pub pos_text: String,
    pub dur_text: String,
    pub dur_secs: u32,
    pub can_seek: bool,
    pub accent: Rgba,
    pub art: Option<Arc<AlbumArtData>>,
}

impl Default for MediaInfo {
    fn default() -> Self {
        Self {
            has_media: false,
            is_playing: false,
            title: String::new(),
            artist: String::new(),
            source_app: String::new(),
            progress: 0.0,
            pos_text: "00:00".to_string(),
            dur_text: "00:00".to_string(),
            dur_secs: 0,
            can_seek: false,
            accent: Rgba::new(56, 189, 248, 1.0),
            art: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum WirelessKind {
    Mouse,
    Keyboard,
    Audio,
    Gamepad,
    Other,
}

impl WirelessKind {
    pub fn short_label(self) -> &'static str {
        match self {
            WirelessKind::Mouse => "Chuột",
            WirelessKind::Keyboard => "Phím",
            WirelessKind::Audio => "Tai nghe",
            WirelessKind::Gamepad => "Tay cầm",
            WirelessKind::Other => "BT",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WirelessDeviceBattery {
    pub name: String,
    pub kind: WirelessKind,
    pub percent: u8,
    pub is_connected: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct BatteryState {
    pub percent: u8,
    pub is_charging: bool,
    pub has_battery: bool,
}

impl Default for BatteryState {
    fn default() -> Self {
        Self {
            percent: 100,
            is_charging: false,
            has_battery: true,
        }
    }
}

pub struct IslandAppState {
    pub mode: IslandMode,
    pub active_tab: ExpandedTab,
    pub theme: AmbientTheme,
    pub skin: GlassSkin,
    pub border_style: BorderStyle,
    pub is_enabled: bool,
    pub auto_hide_fullscreen: bool,
    pub hover_to_expand: bool,
    pub quick_hud_enabled: bool,
    pub smart_tab: bool,
    pub use_gpu_hw: bool,
    pub eco_idle: bool,
    pub compact_idle_sec: f32,
    pub is_fullscreen_hidden: bool,
    pub temp_hide_until: Option<Instant>,
    pub horizontal_offset_dip: f32,

    // Damped spring morph state
    pub width_spring: Spring1D,
    pub height_spring: Spring1D,
    pub radius_spring: Spring1D,
    pub tab_capsule_x: Spring1D,
    pub tab_capsule_w: Spring1D,
    pub tab_slide_x: Spring1D,
    pub content_alpha: Spring1D,
    pub play_scale: Spring1D,
    pub accent_r: f32,
    pub accent_g: f32,
    pub accent_b: f32,
    pub border_phase: f32,
    pub border_breath_phase: f32,
    pub ambient: AmbientSim,
    pub ripples: [ClickRipple; 4],
    pub ripple_cursor: usize,

    // Transient HUD state
    pub hud_kind: HudKind,
    pub hud_title: String,
    pub hud_value: String,
    pub hud_progress: f32,
    pub hud_remaining_sec: f32,
    pub hud_accent: Rgba,

    // Live telemetry & content
    pub media: MediaInfo,
    pub volume_percent: u8,
    pub is_muted: bool,
    pub audio_device_name: String,
    pub battery: BatteryState,
    pub wireless_devices: Vec<WirelessDeviceBattery>,
    pub cpu_percent: u8,
    pub ram_percent: u8,
    pub self_ws_mb: f32,
    pub sparkline: SparklineHistory,
    pub top_processes: Vec<ProcessEntry>,
    pub shelf_lock_scanning: bool,
    pub shelf_scan_gen: u64,
    pub clock_text: String,
    pub pomodoro: PomodoroEngine,
    pub shelf: FileShelfStore,
    pub clip_history: ClipboardHistoryStore,
    pub app_sessions: Vec<AppAudioSession>,
    pub mixer_scroll: usize,

    // Interactive state
    pub startup_enabled: bool,
    pub desktop_shortcut_exists: bool,
    pub keep_awake: bool,
    pub hover_point: Option<(f32, f32)>,
    pub hover_dwell_sec: f32,
    pub hover_leave_sec: f32,
    pub expanded_by_hover: bool,
    pub eq_phase: f32,
    pub art_rot_deg: f32,
}

impl IslandAppState {
    pub fn new() -> Self {
        Self {
            mode: IslandMode::Compact,
            active_tab: ExpandedTab::Music,
            theme: AmbientTheme::CloudWaves,
            skin: GlassSkin::Obsidian,
            border_style: BorderStyle::AppleGlow,
            is_enabled: true,
            auto_hide_fullscreen: true,
            hover_to_expand: false,
            quick_hud_enabled: true,
            smart_tab: true,
            use_gpu_hw: false,
            eco_idle: true,
            compact_idle_sec: 0.0,
            is_fullscreen_hidden: false,
            temp_hide_until: None,
            horizontal_offset_dip: 0.0,
            width_spring: Spring1D::new(COMPACT_W, 760.0, 55.0),
            height_spring: Spring1D::new(COMPACT_H, 760.0, 55.0),
            radius_spring: Spring1D::new(COMPACT_R, 760.0, 55.0),
            tab_capsule_x: Spring1D::new(0.0, 420.0, 32.0),
            tab_capsule_w: Spring1D::new(48.0, 420.0, 32.0),
            tab_slide_x: Spring1D::new(0.0, 520.0, 36.0),
            content_alpha: Spring1D::new(1.0, 560.0, 46.0),
            play_scale: Spring1D::new(1.0, 520.0, 28.0),
            accent_r: 56.0 / 255.0,
            accent_g: 189.0 / 255.0,
            accent_b: 248.0 / 255.0,
            border_phase: 0.0,
            border_breath_phase: 0.0,
            ambient: AmbientSim::new(),
            ripples: [ClickRipple::default(); 4],
            ripple_cursor: 0,
            hud_kind: HudKind::Volume,
            hud_title: String::new(),
            hud_value: String::new(),
            hud_progress: 0.0,
            hud_remaining_sec: 0.0,
            hud_accent: Rgba::new(56, 189, 248, 1.0),
            media: MediaInfo::default(),
            volume_percent: 50,
            is_muted: false,
            audio_device_name: String::new(),
            battery: BatteryState::default(),
            wireless_devices: Vec::new(),
            cpu_percent: 0,
            ram_percent: 0,
            self_ws_mb: 0.0,
            sparkline: SparklineHistory::new(),
            top_processes: Vec::new(),
            shelf_lock_scanning: false,
            shelf_scan_gen: 0,
            clock_text: "00:00".to_string(),
            pomodoro: PomodoroEngine::new(25, "Học 25p"),
            shelf: FileShelfStore::default(),
            clip_history: ClipboardHistoryStore::default(),
            app_sessions: Vec::new(),
            mixer_scroll: 0,
            startup_enabled: false,
            desktop_shortcut_exists: false,
            keep_awake: false,
            hover_point: None,
            hover_dwell_sec: 0.0,
            hover_leave_sec: 0.0,
            expanded_by_hover: false,
            eq_phase: 0.0,
            art_rot_deg: 0.0,
        }
    }

    pub fn current_pill_rect(&self) -> (RectF, f32) {
        let w = self.width_spring.pos.clamp(120.0, WIN_W - 8.0);
        let h = self.height_spring.pos.clamp(22.0, WIN_H - 10.0);
        let r = self.radius_spring.pos.clamp(8.0, h * 0.5);
        let x = (WIN_W - w) * 0.5;
        (RectF::new(x, PILL_TOP_Y, w, h), r)
    }

    pub fn current_ear_radius(&self) -> f32 {
        let w = self.width_spring.pos;
        if w <= HUD_W {
            let t = ((w - COMPACT_W) / (HUD_W - COMPACT_W)).clamp(0.0, 1.0);
            COMPACT_EAR_R + (HUD_EAR_R - COMPACT_EAR_R) * t
        } else {
            let t = ((w - HUD_W) / (EXPANDED_W - HUD_W)).clamp(0.0, 1.0);
            HUD_EAR_R + (EXPANDED_EAR_R - HUD_EAR_R) * t
        }
    }

    pub fn pick_smart_tab(&self) -> ExpandedTab {
        if self.smart_tab {
            if self.media.has_media && self.media.is_playing {
                return ExpandedTab::Music;
            }
            if self.pomodoro.is_running {
                return ExpandedTab::Focus;
            }
        }
        self.active_tab
    }

    pub fn expand(&mut self, tab: Option<ExpandedTab>) {
        if let Some(t) = tab {
            self.active_tab = t;
            self.sync_tab_targets();
            self.tab_slide_x.snap(0.0);
        } else if self.mode != IslandMode::Expanded {
            let chosen = self.pick_smart_tab();
            if chosen != self.active_tab {
                self.active_tab = chosen;
                self.sync_tab_targets();
                self.tab_slide_x.snap(0.0);
            }
        }
        if self.mode != IslandMode::Expanded {
            self.mode = IslandMode::Expanded;
            self.hud_remaining_sec = 0.0;
            self.expanded_by_hover = false;
            self.hover_dwell_sec = 0.0;
            self.hover_leave_sec = 0.0;
            self.width_spring.target = EXPANDED_W;
            self.height_spring.target = EXPANDED_H;
            self.radius_spring.target = EXPANDED_R;
            self.content_alpha.snap(0.2);
            self.content_alpha.target = 1.0;
        }
    }

    pub fn collapse(&mut self) {
        self.expanded_by_hover = false;
        self.hover_dwell_sec = 0.0;
        self.hover_leave_sec = 0.0;
        if self.mode != IslandMode::Compact {
            self.mode = IslandMode::Compact;
            self.hud_remaining_sec = 0.0;
            self.width_spring.target = COMPACT_W;
            self.height_spring.target = COMPACT_H;
            self.radius_spring.target = COMPACT_R;
            self.content_alpha.snap(0.35);
            self.content_alpha.target = 1.0;
        }
    }

    pub fn pin_expanded(&mut self) {
        self.expanded_by_hover = false;
        self.hover_leave_sec = 0.0;
    }

    /// Drives hover-to-expand dwell (0.28s) and hover-auto-collapse leave (0.65s).
    /// Returns true when the pill mode transitions so the host loop can update timers/dirty state.
    pub fn step_hover_expand(&mut self, dt_raw: f32, pointer_over_pill: bool) -> bool {
        let dt = dt_raw.clamp(0.0, 0.07);
        if !self.hover_to_expand
            || !self.is_enabled
            || self.is_fullscreen_hidden
            || self.temp_hide_until.is_some()
        {
            self.hover_dwell_sec = 0.0;
            self.hover_leave_sec = 0.0;
            return false;
        }
        match self.mode {
            IslandMode::Compact => {
                self.hover_leave_sec = 0.0;
                if pointer_over_pill {
                    self.hover_dwell_sec = (self.hover_dwell_sec + dt).min(1.0);
                    if self.hover_dwell_sec >= HOVER_EXPAND_DWELL_SEC {
                        self.expand(None);
                        self.expanded_by_hover = true;
                        self.hover_dwell_sec = 0.0;
                        self.hover_leave_sec = 0.0;
                        self.wake_activity();
                        return true;
                    }
                } else {
                    self.hover_dwell_sec = 0.0;
                }
            }
            IslandMode::Expanded if self.expanded_by_hover => {
                self.hover_dwell_sec = 0.0;
                if pointer_over_pill {
                    self.hover_leave_sec = 0.0;
                } else {
                    self.hover_leave_sec = (self.hover_leave_sec + dt).min(2.0);
                    if self.hover_leave_sec >= HOVER_COLLAPSE_LEAVE_SEC {
                        self.collapse();
                        return true;
                    }
                }
            }
            _ => {
                self.hover_dwell_sec = 0.0;
                self.hover_leave_sec = 0.0;
            }
        }
        false
    }

    pub fn toggle_expand(&mut self) {
        if self.mode == IslandMode::Expanded {
            self.collapse();
        } else {
            self.expand(None);
        }
    }

    pub fn select_tab(&mut self, tab: ExpandedTab) {
        if self.active_tab != tab {
            let slide_start = if tab.index() > self.active_tab.index() {
                16.0
            } else {
                -16.0
            };
            self.active_tab = tab;
            self.sync_tab_targets();
            self.tab_slide_x.snap(slide_start);
            self.tab_slide_x.target = 0.0;
            self.content_alpha.snap(0.3);
            self.content_alpha.target = 1.0;
        }
    }

    pub fn sync_tab_targets(&mut self) {
        let (x, w) = tab_capsule_metrics(self.active_tab);
        self.tab_capsule_x.target = x;
        self.tab_capsule_w.target = w;
    }

    pub fn trigger_hud(
        &mut self,
        kind: HudKind,
        title: impl Into<String>,
        value: impl Into<String>,
        progress: f32,
        duration_sec: f32,
        accent: Rgba,
    ) {
        self.hud_kind = kind;
        self.hud_title = title.into();
        self.hud_value = value.into();
        self.hud_progress = progress.clamp(0.0, 1.0);
        self.hud_accent = accent;
        self.hud_remaining_sec = duration_sec.max(0.5);

        if self.mode != IslandMode::Expanded {
            if self.mode != IslandMode::Hud {
                self.mode = IslandMode::Hud;
                self.width_spring.target = HUD_W;
                self.height_spring.target = HUD_H;
                self.radius_spring.target = HUD_R;
                self.content_alpha.snap(0.25);
                self.content_alpha.target = 1.0;
            }
        }
    }

    pub fn spawn_ripple(&mut self, x: f32, y: f32, max_radius: f32, color: Rgba) {
        if !x.is_finite() || !y.is_finite() {
            return;
        }
        let idx = self.ripple_cursor % self.ripples.len();
        self.ripple_cursor = (self.ripple_cursor + 1) % self.ripples.len();
        self.ripples[idx] = ClickRipple {
            active: true,
            x,
            y,
            elapsed: 0.0,
            duration: 0.44,
            max_radius: max_radius.max(16.0),
            color,
        };
    }

    pub fn has_active_ripples(&self) -> bool {
        self.ripples.iter().any(|r| r.active)
    }

    pub fn step_animation(&mut self, dt_raw: f32) {
        let dt = dt_raw.clamp(0.0, 0.07);
        self.width_spring.step(dt);
        self.height_spring.step(dt);
        self.radius_spring.step(dt);
        if self.geometry_settled() {
            self.width_spring.snap(self.width_spring.target);
            self.height_spring.snap(self.height_spring.target);
            self.radius_spring.snap(self.radius_spring.target);
        }
        self.tab_capsule_x.step(dt);
        self.tab_capsule_w.step(dt);
        self.tab_slide_x.step(dt);
        self.content_alpha.step(dt);
        self.play_scale.step(dt);

        let target_acc = self.active_accent();
        if (self.eco_idle
            && self.mode == IslandMode::Compact
            && self.compact_idle_sec >= ECO_IDLE_DELAY_SEC)
            || self.accent_is_settled()
        {
            self.accent_r = target_acc.r;
            self.accent_g = target_acc.g;
            self.accent_b = target_acc.b;
        } else {
            let k = 1.0 - (-8.5 * dt).exp();
            self.accent_r += (target_acc.r - self.accent_r) * k;
            self.accent_g += (target_acc.g - self.accent_g) * k;
            self.accent_b += (target_acc.b - self.accent_b) * k;
            if self.accent_is_settled() {
                self.accent_r = target_acc.r;
                self.accent_g = target_acc.g;
                self.accent_b = target_acc.b;
            }
        }

        for r in &mut self.ripples {
            if r.active {
                r.elapsed += dt;
                if r.elapsed >= r.duration {
                    r.active = false;
                }
            }
        }

        if self.mode == IslandMode::Hud && self.hud_remaining_sec > 0.0 {
            self.hud_remaining_sec -= dt;
            if self.hud_remaining_sec <= 0.0 {
                self.collapse();
            }
        }

        if self.theme != AmbientTheme::None {
            self.ambient.step(dt, self.theme);
        }

        if self.border_style != BorderStyle::Static {
            let speed = match self.mode {
                IslandMode::Hud => 0.28,
                _ if self.media.has_media && self.media.is_playing => 0.22,
                _ => 0.14,
            };
            self.border_phase = (self.border_phase + dt * speed).rem_euclid(1.0);
            let breath_speed = if self.media.has_media && self.media.is_playing {
                3.2
            } else {
                1.65
            };
            self.border_breath_phase = (self.border_breath_phase + dt * breath_speed).rem_euclid(std::f32::consts::TAU);
        }

        if self.media.has_media && self.media.is_playing {
            self.eq_phase = (self.eq_phase + dt * 5.2).rem_euclid(std::f32::consts::TAU);
            self.art_rot_deg = (self.art_rot_deg + dt * 36.0).rem_euclid(360.0);
        }

        if self.mode == IslandMode::Compact
            && self.springs_settled()
            && !self.has_active_ripples()
            && self.hover_point.is_none()
            && !(self.media.has_media && self.media.is_playing)
        {
            self.compact_idle_sec = (self.compact_idle_sec + dt).min(60.0);
        } else {
            self.compact_idle_sec = 0.0;
        }
    }

    pub fn wake_activity(&mut self) {
        self.compact_idle_sec = 0.0;
    }

    pub fn is_eco_sleeping(&self) -> bool {
        self.eco_idle
            && self.mode == IslandMode::Compact
            && self.springs_settled()
            && !self.has_active_ripples()
            && self.hover_point.is_none()
            && !(self.media.has_media && self.media.is_playing)
            && self.compact_idle_sec >= ECO_IDLE_DELAY_SEC
    }

    pub fn clamp_mixer_scroll(&mut self) {
        let max_off = self.app_sessions.len().saturating_sub(MIXER_VISIBLE_ROWS);
        if self.mixer_scroll > max_off {
            self.mixer_scroll = max_off;
        }
    }

    pub fn scroll_mixer_by(&mut self, step: i32) -> bool {
        let prev = self.mixer_scroll;
        let max_off = self.app_sessions.len().saturating_sub(MIXER_VISIBLE_ROWS);
        let next = (self.mixer_scroll as i32 + step).clamp(0, max_off as i32) as usize;
        self.mixer_scroll = next;
        next != prev
    }

    /// Outer notch shell geometry settled check (decoupled from internal tab/button springs
    /// so clicking Play or switching tabs never disables ambient weather, borders, or ripples).
    #[inline]
    fn shell_axis_settled(s: &Spring1D) -> bool {
        (s.target - s.pos).abs() <= 0.75 && s.vel.abs() <= 12.0
    }

    pub fn geometry_settled(&self) -> bool {
        Self::shell_axis_settled(&self.width_spring)
            && Self::shell_axis_settled(&self.height_spring)
            && Self::shell_axis_settled(&self.radius_spring)
    }

    pub fn springs_settled(&self) -> bool {
        self.geometry_settled()
            && self.tab_capsule_x.is_settled(0.15)
            && self.tab_capsule_w.is_settled(0.15)
            && self.tab_slide_x.is_settled(0.15)
            && self.content_alpha.is_settled(0.01)
            && self.play_scale.is_settled(0.005)
            && self.accent_is_settled()
    }

    pub fn accent_is_settled(&self) -> bool {
        let target = self.active_accent();
        (target.r - self.accent_r).abs() <= 0.004
            && (target.g - self.accent_g).abs() <= 0.004
            && (target.b - self.accent_b).abs() <= 0.004
    }

    pub fn rendered_accent(&self) -> Rgba {
        Rgba {
            r: self.accent_r.clamp(0.0, 1.0),
            g: self.accent_g.clamp(0.0, 1.0),
            b: self.accent_b.clamp(0.0, 1.0),
            a: 1.0,
        }
    }

    pub fn needs_continuous_frame(&self) -> bool {
        if !self.is_enabled || self.is_fullscreen_hidden || self.temp_hide_until.is_some() {
            return false;
        }
        if self.is_eco_sleeping() {
            return false;
        }
        let springs_moving = !self.springs_settled();
        let ambient_on = self.theme != AmbientTheme::None;
        let border_on = self.border_style != BorderStyle::Static;
        let music_playing = self.media.has_media && self.media.is_playing;
        let hud_active = self.mode == IslandMode::Hud;
        let hover_pending = self.hover_to_expand
            && ((self.mode == IslandMode::Compact && self.hover_point.is_some())
                || (self.mode == IslandMode::Expanded
                    && self.expanded_by_hover
                    && self.hover_point.is_none()));
        springs_moving
            || self.has_active_ripples()
            || ambient_on
            || border_on
            || music_playing
            || hud_active
            || hover_pending
    }

    pub fn active_accent(&self) -> Rgba {
        if self.mode == IslandMode::Hud {
            return self.hud_accent;
        }
        if self.pomodoro.is_running {
            return Rgba::new(245, 158, 11, 1.0);
        }
        if self.media.has_media && self.media.is_playing {
            return self.media.accent;
        }
        match self.theme {
            AmbientTheme::AuroraBorealis => Rgba::new(45, 212, 191, 1.0),
            AmbientTheme::Sakura => Rgba::new(244, 114, 182, 1.0),
            AmbientTheme::Snow => Rgba::new(125, 211, 252, 1.0),
            AmbientTheme::AutumnLeaves => Rgba::new(245, 158, 11, 1.0),
            AmbientTheme::Sunbeams => Rgba::new(250, 204, 21, 1.0),
            _ => Rgba::new(56, 189, 248, 1.0),
        }
    }
}

pub fn tab_capsule_metrics(tab: ExpandedTab) -> (f32, f32) {
    match tab {
        ExpandedTab::Music => (0.0, 48.0),
        ExpandedTab::Shelf => (51.0, 48.0),
        ExpandedTab::Clip => (102.0, 46.0),
        ExpandedTab::Focus => (151.0, 68.0),
    }
}

impl Default for IslandAppState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_converges_to_target_and_settles() {
        let mut s = Spring1D::new(COMPACT_W, 380.0, 29.0);
        s.target = EXPANDED_W;
        for _ in 0..90 {
            s.step(1.0 / 60.0);
        }
        assert!(s.is_settled(0.15), "Spring should settle within 1.5s, got pos={} vel={}", s.pos, s.vel);
        assert!((s.pos - EXPANDED_W).abs() < 0.01);
    }

    #[test]
    fn clipboard_history_dedups_trims_and_respects_pause() {
        let mut store = ClipboardHistoryStore::default();
        assert!(!store.push_text("   ", "15:00"));
        assert!(store.push_text("  Xin chào\nBạn  ", "15:01"));
        assert_eq!(store.items[0].preview, "Xin chào Bạn");
        assert!(store.push_text("https://example.org", "15:02"));
        assert_eq!(store.items[0].full_text, "https://example.org");
        // Duplicate moves to top
        assert!(store.push_text("Xin chào\nBạn", "15:03"));
        assert_eq!(store.items.len(), 2);
        assert_eq!(store.items[0].time_label, "15:03");
        // Pause blocks new pushes
        store.paused = true;
        assert!(!store.push_text("Secret", "15:04"));
        assert_eq!(store.items.len(), 2);
    }

    #[test]
    fn eco_idle_sleeps_after_delay_and_wakes_on_activity() {
        let mut st = IslandAppState::new();
        assert!(st.eco_idle);
        assert!(st.needs_continuous_frame());
        st.compact_idle_sec = ECO_IDLE_DELAY_SEC + 0.5;
        assert!(st.is_eco_sleeping());
        assert!(!st.needs_continuous_frame());
        st.wake_activity();
        assert!(!st.is_eco_sleeping());
        assert!(st.needs_continuous_frame());
    }

    #[test]
    fn eco_idle_never_freezes_active_music_playback() {
        let mut st = IslandAppState::new();
        st.eco_idle = true;
        st.media.has_media = true;
        st.media.is_playing = true;
        for _ in 0..200 {
            st.step_animation(0.05);
        }
        assert_eq!(st.compact_idle_sec, 0.0);
        assert!(!st.is_eco_sleeping());
        assert!(st.needs_continuous_frame());

        st.media.is_playing = false;
        for _ in 0..160 {
            st.step_animation(0.05);
        }
        assert!(st.is_eco_sleeping());
        assert!(!st.needs_continuous_frame());
    }

    #[test]
    fn four_tabs_cycle_and_do_not_overlap() {
        assert_eq!(ExpandedTab::Music.next(), ExpandedTab::Shelf);
        assert_eq!(ExpandedTab::Shelf.next(), ExpandedTab::Clip);
        assert_eq!(ExpandedTab::Clip.next(), ExpandedTab::Focus);
        assert_eq!(ExpandedTab::Focus.next(), ExpandedTab::Music);
        assert_eq!(ExpandedTab::Music.prev(), ExpandedTab::Focus);

        let tabs = [
            ExpandedTab::Music,
            ExpandedTab::Shelf,
            ExpandedTab::Clip,
            ExpandedTab::Focus,
        ];
        let mut prev_end = -1.0f32;
        for t in tabs {
            let (x, w) = tab_capsule_metrics(t);
            assert!(x > prev_end);
            prev_end = x + w;
        }
        assert!(prev_end <= 220.0);
    }

    #[test]
    fn spring_clamps_huge_dt_without_exploding() {
        let mut s = Spring1D::new(100.0, 380.0, 29.0);
        s.target = 300.0;
        s.step(10.0);
        assert!(s.pos.is_finite() && s.vel.is_finite());
        assert!(s.pos > 100.0 && s.pos < 360.0);
    }

    #[test]
    fn island_expand_collapse_and_hud_transitions() {
        let mut st = IslandAppState::new();
        assert_eq!(st.mode, IslandMode::Compact);
        st.trigger_hud(HudKind::Volume, "Âm lượng", "60%", 0.6, 1.0, Rgba::new(56, 189, 248, 1.0));
        assert_eq!(st.mode, IslandMode::Hud);
        assert_eq!(st.height_spring.target, HUD_H);
        for _ in 0..30 {
            st.step_animation(0.04);
        }
        assert_eq!(st.mode, IslandMode::Compact);
        st.expand(Some(ExpandedTab::Shelf));
        assert_eq!(st.mode, IslandMode::Expanded);
        assert_eq!(st.active_tab, ExpandedTab::Shelf);
        st.toggle_expand();
        assert_eq!(st.mode, IslandMode::Compact);
    }

    #[test]
    fn hud_does_not_overwrite_expanded_panel() {
        let mut st = IslandAppState::new();
        st.expand(Some(ExpandedTab::Music));
        st.trigger_hud(HudKind::Volume, "Âm lượng", "70%", 0.7, 2.0, Rgba::new(56, 189, 248, 1.0));
        assert_eq!(st.mode, IslandMode::Expanded);
    }

    #[test]
    fn tab_cycling_wraps_cleanly() {
        assert_eq!(ExpandedTab::Music.next(), ExpandedTab::Shelf);
        assert_eq!(ExpandedTab::Shelf.next(), ExpandedTab::Clip);
        assert_eq!(ExpandedTab::Clip.next(), ExpandedTab::Focus);
        assert_eq!(ExpandedTab::Focus.next(), ExpandedTab::Music);
        assert_eq!(ExpandedTab::Music.prev(), ExpandedTab::Focus);
        assert_eq!(ExpandedTab::Focus.prev(), ExpandedTab::Clip);
        assert_eq!(ExpandedTab::Clip.prev(), ExpandedTab::Shelf);
    }

    #[test]
    fn theme_skin_border_cycle_and_keys_roundtrip() {
        let mut t = AmbientTheme::CloudWaves;
        for expected in AmbientTheme::ALL {
            assert_eq!(t, expected);
            assert_eq!(AmbientTheme::from_key(t.key()), Some(t));
            assert!(t.short_label().chars().count() <= 6);
            t = t.next();
        }
        assert_eq!(t, AmbientTheme::CloudWaves);

        let mut sk = GlassSkin::Obsidian;
        for expected in GlassSkin::ALL {
            assert_eq!(sk, expected);
            assert_eq!(GlassSkin::from_key(sk.key()), Some(sk));
            sk = sk.next();
        }
        assert_eq!(sk, GlassSkin::Obsidian);

        let mut b = BorderStyle::AppleGlow;
        for expected in BorderStyle::ALL {
            assert_eq!(b, expected);
            assert_eq!(BorderStyle::from_key(b.key()), Some(b));
            assert!(!b.short_label().is_empty());
            assert!(b.short_label().chars().count() <= 5);
            b = b.next();
        }
        assert_eq!(b, BorderStyle::AppleGlow);
        assert_eq!(BorderStyle::from_key("Aurora"), Some(BorderStyle::AppleGlow));
        assert_eq!(BorderStyle::from_key("LiquidChrome"), Some(BorderStyle::LiquidChrome));
        assert_eq!(BorderStyle::from_key("EmberPulse"), Some(BorderStyle::EmberPulse));
        assert_eq!(BorderStyle::from_key("SoundWave"), Some(BorderStyle::SoundWave));
        assert_eq!(AmbientTheme::from_key("Starfield"), Some(AmbientTheme::Starfield));
        assert_eq!(AmbientTheme::from_key("Fireflies"), Some(AmbientTheme::Fireflies));
    }

    #[test]
    fn daylight_skin_meets_wcag_aaa_contrast() {
        let pal = GlassSkin::CrystalDaylight.palette();
        assert!(pal.is_light);
        let c1 = pal.pill_bottom.contrast_ratio(pal.primary_text);
        let c2 = pal.pill_bottom.contrast_ratio(pal.secondary_text);
        assert!(c1 >= 7.0, "primary contrast={c1}");
        assert!(c2 >= 7.0, "secondary contrast={c2}");
    }

    #[test]
    fn pomodoro_counts_down_completes_and_resets() {
        let mut p = PomodoroEngine::new(1, "Test");
        assert_eq!(p.formatted_time(), "01:00");
        assert!(!p.tick_one_sec());
        p.toggle();
        for _ in 0..59 {
            assert!(!p.tick_one_sec());
        }
        assert!(p.tick_one_sec());
        assert_eq!(p.remaining_secs, 0);
        assert!(!p.is_running);
        assert!((p.progress() - 1.0).abs() < 0.001);
        p.reset();
        assert_eq!(p.remaining_secs, 60);
        assert_eq!(p.formatted_time(), "01:00");
    }

    #[test]
    fn file_shelf_dedups_and_caps_at_eight() {
        let mut s = FileShelfStore::default();
        assert!(s.add_synthetic_for_test(r"C:\tmp\a.pdf", 2048));
        assert!(!s.add_synthetic_for_test(r"c:\TMP\A.PDF", 2048));
        for i in 0..10 {
            s.add_synthetic_for_test(&format!(r"C:\tmp\f{i}.txt"), 512);
        }
        assert_eq!(s.items.len(), MAX_SHELF_ITEMS);
        assert_eq!(s.items[0].file_name, "f9.txt");
        assert!(s.remove(0));
        assert_eq!(s.items.len(), MAX_SHELF_ITEMS - 1);
        s.clear();
        assert!(s.items.is_empty());
    }

    #[test]
    fn format_bytes_human_readable() {
        assert_eq!(format_bytes(500), "500 B");
        assert_eq!(format_bytes(2048), "2 KB");
        assert_eq!(format_bytes(3 * 1024 * 1024), "3.0 MB");
    }

    #[test]
    fn rect_hit_test_bounds() {
        let r = RectF::new(10.0, 20.0, 100.0, 40.0);
        assert!(r.contains(10.0, 20.0));
        assert!(r.contains(60.0, 40.0));
        assert!(r.contains(110.0, 60.0));
        assert!(!r.contains(9.9, 40.0));
        assert!(!r.contains(60.0, 60.1));
    }

    #[test]
    fn ambient_sim_stays_finite_for_all_themes() {
        let mut sim = AmbientSim::new();
        for theme in AmbientTheme::ALL {
            for _ in 0..120 {
                sim.step(1.0 / 60.0, theme);
            }
            for p in &sim.particles {
                assert!(p.u.is_finite() && p.v.is_finite() && p.rot_deg.is_finite());
            }
        }
    }

    #[test]
    fn needs_continuous_frame_false_when_disabled_or_static() {
        let mut st = IslandAppState::new();
        st.theme = AmbientTheme::None;
        st.border_style = BorderStyle::Static;
        assert!(!st.needs_continuous_frame());

        st.theme = AmbientTheme::Sakura;
        assert!(st.needs_continuous_frame());

        st.is_enabled = false;
        assert!(!st.needs_continuous_frame());
    }

    #[test]
    fn click_ripple_pool_spawns_advances_and_expires() {
        let mut st = IslandAppState::new();
        st.theme = AmbientTheme::None;
        st.border_style = BorderStyle::Static;
        assert!(!st.has_active_ripples());

        for i in 0..6 {
            st.spawn_ripple(50.0 + i as f32, 30.0, 48.0, Rgba::new(56, 189, 248, 1.0));
        }
        assert!(st.has_active_ripples());
        assert!(st.needs_continuous_frame());
        assert_eq!(st.ripples.iter().filter(|r| r.active).count(), 4);

        for _ in 0..30 {
            st.step_animation(0.025);
        }
        assert!(!st.has_active_ripples());
        assert!(!st.needs_continuous_frame());
    }

    #[test]
    fn sparkline_history_wraps_at_sixty_and_tracks_peaks() {
        let mut h = SparklineHistory::new();
        assert_eq!(h.len, 0);
        assert_eq!(h.peak_cpu(), 0);
        assert_eq!(h.peak_ram(), 0);

        for i in 1..=65u8 {
            h.push(i, i.saturating_add(30));
        }
        assert_eq!(h.len, SPARKLINE_LEN);
        assert_eq!(h.head, 5);
        let cpu = h.cpu_ordered();
        let ram = h.ram_ordered();
        assert_eq!(cpu[0], 6);
        assert_eq!(cpu[SPARKLINE_LEN - 1], 65);
        assert_eq!(ram[0], 36);
        assert_eq!(ram[SPARKLINE_LEN - 1], 95);
        assert_eq!(h.peak_cpu(), 65);
        assert_eq!(h.peak_ram(), 95);
        h.push(150, 200);
        assert_eq!(h.cpu_ordered()[SPARKLINE_LEN - 1], 100);
        assert_eq!(h.ram_ordered()[SPARKLINE_LEN - 1], 100);
    }

    #[test]
    fn file_lock_status_defaults_and_variants() {
        let mut shelf = FileShelfStore::default();
        assert!(shelf.add_synthetic_for_test(r"C:\tmp\report.docx", 4096));
        assert_eq!(shelf.items[0].lock_status, FileLockStatus::Unscanned);
        shelf.items[0].lock_status = FileLockStatus::Locked(vec!["Word".to_string()]);
        assert_eq!(
            shelf.items[0].lock_status,
            FileLockStatus::Locked(vec!["Word".to_string()])
        );
    }

    #[test]
    fn hover_to_expand_dwell_pin_and_auto_collapse() {
        let mut st = IslandAppState::new();
        st.theme = AmbientTheme::None;
        st.border_style = BorderStyle::Static;
        st.hover_to_expand = true;
        st.hover_point = Some((270.0, 20.0));
        assert!(st.needs_continuous_frame());

        for _ in 0..5 {
            assert!(!st.step_hover_expand(0.05, true));
        }
        assert_eq!(st.mode, IslandMode::Compact);
        assert!(st.step_hover_expand(0.05, true));
        assert_eq!(st.mode, IslandMode::Expanded);
        assert!(st.expanded_by_hover);

        // Moving away starts auto-collapse timer; pinning stops it.
        for _ in 0..6 {
            assert!(!st.step_hover_expand(0.05, false));
        }
        assert_eq!(st.mode, IslandMode::Expanded);
        st.pin_expanded();
        assert!(!st.expanded_by_hover);
        for _ in 0..20 {
            assert!(!st.step_hover_expand(0.05, false));
        }
        assert_eq!(st.mode, IslandMode::Expanded);

        // Re-test full auto-collapse when NOT pinned.
        st.collapse();
        for _ in 0..6 {
            let _ = st.step_hover_expand(0.05, true);
        }
        assert_eq!(st.mode, IslandMode::Expanded);
        assert!(st.expanded_by_hover);
        let mut collapsed = false;
        for _ in 0..20 {
            if st.step_hover_expand(0.05, false) {
                collapsed = true;
                break;
            }
        }
        assert!(collapsed);
        assert_eq!(st.mode, IslandMode::Compact);
        assert!(!st.expanded_by_hover);
    }

    #[test]
    fn adaptive_accent_guarantees_contrast_on_light_and_dark_skins() {
        let daylight_pal = GlassSkin::CrystalDaylight.palette();
        let dark_bg = GlassSkin::AuroraMidnight.palette().pill_bottom;

        // Extreme pastel yellow album art on CrystalDaylight (both top & bottom glass stops >= 4.5 WCAG AA)
        let bright_yellow = Rgba::new(255, 245, 190, 1.0);
        let ink_light = bright_yellow.adaptive_ink(true);
        assert!(
            daylight_pal.pill_top.contrast_ratio(ink_light) >= 4.5,
            "light top ink contrast too low: {}",
            daylight_pal.pill_top.contrast_ratio(ink_light)
        );
        assert!(
            daylight_pal.pill_bottom.contrast_ratio(ink_light) >= 4.5,
            "light bottom ink contrast too low: {}",
            daylight_pal.pill_bottom.contrast_ratio(ink_light)
        );

        // Extreme dark pure blue album art on AuroraMidnight
        let deep_blue = Rgba::new(10, 20, 220, 1.0);
        let ink_dark = deep_blue.adaptive_ink(false);
        assert!(
            dark_bg.contrast_ratio(ink_dark) >= 4.5,
            "dark ink contrast too low: {}",
            dark_bg.contrast_ratio(ink_dark)
        );
    }

    #[test]
    fn clipboard_pinning_classification_and_scroll_work() {
        let mut store = ClipboardHistoryStore::default();
        assert!(store.push_text("Ghi chú thường 1", "16:00"));
        assert!(store.push_text("https://lms.example.org/course/123", "16:01"));
        assert!(store.push_text("2026601234", "16:02"));
        assert!(store.push_text("fn main() { println!(\"hi\"); }", "16:03"));

        assert_eq!(store.items[0].kind, ClipKind::Code);
        assert_eq!(store.items[1].kind, ClipKind::Number);
        assert_eq!(store.items[2].kind, ClipKind::Link);
        assert_eq!(store.items[3].kind, ClipKind::Text);

        // Pin student ID ("2026601234" at idx 1) -> moves to top & survives clear()
        assert!(store.toggle_pin(1));
        assert!(store.items[0].pinned);
        assert_eq!(store.items[0].full_text, "2026601234");

        store.clear();
        assert_eq!(store.items.len(), 1);
        assert_eq!(store.items[0].full_text, "2026601234");
        // Second clear when only pinned remain clears all
        store.clear();
        assert!(store.items.is_empty());
    }

    #[test]
    fn geometry_settled_decouples_from_tab_and_play_springs() {
        let mut st = IslandAppState::new();
        assert_eq!(st.tab_capsule_w.pos, 48.0);
        assert!(st.geometry_settled());
        assert!(st.springs_settled());

        st.select_tab(ExpandedTab::Focus);
        st.play_scale.snap(0.84);
        st.play_scale.target = 1.0;
        assert!(st.geometry_settled(), "outer notch shell did not resize");
        assert!(!st.springs_settled(), "internal springs are animating");
    }

    #[test]
    fn notch_geometry_and_ear_radius_interpolation() {
        assert_eq!(PILL_TOP_Y, 0.0);
        assert!(EXPANDED_W + 2.0 * EXPANDED_EAR_R <= WIN_W);
        let mut st = IslandAppState::new();
        assert_eq!(st.current_pill_rect().0.y, 0.0);
        assert!((st.current_ear_radius() - COMPACT_EAR_R).abs() < 0.001);

        st.width_spring.snap(HUD_W);
        assert!((st.current_ear_radius() - HUD_EAR_R).abs() < 0.001);

        st.width_spring.snap(EXPANDED_W);
        assert!((st.current_ear_radius() - EXPANDED_EAR_R).abs() < 0.001);

        st.width_spring.snap(100.0);
        assert!((st.current_ear_radius() - COMPACT_EAR_R).abs() < 0.001);
        st.width_spring.snap(900.0);
        assert!((st.current_ear_radius() - EXPANDED_EAR_R).abs() < 0.001);
    }

    #[test]
    fn outer_shell_morph_settles_within_320ms() {
        let mut st = IslandAppState::new();
        st.expand(None);
        let mut open_frames = 0;
        while !st.geometry_settled() && open_frames < 60 {
            st.step_animation(1.0 / 60.0);
            open_frames += 1;
        }
        assert!(
            st.geometry_settled() && open_frames <= 22,
            "open morph took {open_frames} frames (> 22)"
        );

        st.collapse();
        let mut close_frames = 0;
        while !st.geometry_settled() && close_frames < 60 {
            st.step_animation(1.0 / 60.0);
            close_frames += 1;
        }
        assert!(
            st.geometry_settled() && close_frames <= 22,
            "close morph took {close_frames} frames (> 22)"
        );
    }

    #[test]
    fn pomodoro_sync_elapsed_handles_temp_hide_pause_and_completion() {
        use std::time::Duration;
        let t0 = Instant::now();
        let mut p = PomodoroEngine::new(25, "Học 25p");
        p.toggle_at(t0);
        // Simulate 10s temp-hide without per-second ticks
        assert!(!p.sync_elapsed(t0 + Duration::from_secs(10)));
        assert_eq!(p.remaining_secs, 25 * 60 - 10);

        // Pause at +15s and verify idle time does not count while paused
        p.toggle_at(t0 + Duration::from_secs(15));
        assert!(!p.is_running);
        assert_eq!(p.remaining_secs, 25 * 60 - 15);
        assert!(!p.sync_elapsed(t0 + Duration::from_secs(200)));
        assert_eq!(p.remaining_secs, 25 * 60 - 15);

        // Resume and jump past completion
        p.toggle_at(t0 + Duration::from_secs(200));
        assert!(p.sync_elapsed(t0 + Duration::from_secs(200 + 25 * 60)));
        assert!(!p.is_running);
        assert_eq!(p.remaining_secs, 0);
        assert_eq!(p.completed_sessions, 1);
    }

    #[test]
    fn quick_hud_defaults_and_brightness_keylock_variants() {
        let mut st = IslandAppState::new();
        assert!(st.quick_hud_enabled);
        assert!(st.smart_tab);

        st.trigger_hud(
            HudKind::Brightness,
            "Độ sáng",
            "80%",
            0.8,
            1.8,
            Rgba::new(251, 191, 36, 1.0),
        );
        assert_eq!(st.mode, IslandMode::Hud);
        assert_eq!(st.hud_kind, HudKind::Brightness);
        assert_eq!(st.hud_value, "80%");

        st.trigger_hud(
            HudKind::KeyLock,
            "CapsLock",
            "Đang BẬT",
            1.0,
            1.7,
            Rgba::new(251, 191, 36, 1.0),
        );
        assert_eq!(st.hud_kind, HudKind::KeyLock);
        assert_eq!(st.hud_title, "CapsLock");
        assert_eq!(st.hud_value, "Đang BẬT");
    }

    #[test]
    fn smart_tab_picks_music_then_focus_and_preserves_explicit_shelf_drop() {
        let mut st = IslandAppState::new();
        st.active_tab = ExpandedTab::Clip;
        assert_eq!(st.pick_smart_tab(), ExpandedTab::Clip);

        st.pomodoro.toggle();
        assert_eq!(st.pick_smart_tab(), ExpandedTab::Focus);

        st.media.has_media = true;
        st.media.is_playing = true;
        assert_eq!(st.pick_smart_tab(), ExpandedTab::Music);

        // Expand(None) uses smart tab
        st.expand(None);
        assert_eq!(st.active_tab, ExpandedTab::Music);

        // Explicit Shelf drag-drop overrides smart tab
        st.collapse();
        st.expand(Some(ExpandedTab::Shelf));
        assert_eq!(st.active_tab, ExpandedTab::Shelf);

        // Disabled smart_tab keeps active_tab
        st.collapse();
        st.smart_tab = false;
        assert_eq!(st.pick_smart_tab(), ExpandedTab::Shelf);
        st.expand(None);
        assert_eq!(st.active_tab, ExpandedTab::Shelf);
    }

    #[test]
    fn tab_slide_x_moves_directionally_and_settles_to_zero() {
        let mut st = IslandAppState::new();
        st.active_tab = ExpandedTab::Music;
        st.select_tab(ExpandedTab::Focus);
        assert!((st.tab_slide_x.pos - 16.0).abs() < 0.01);
        assert!((st.tab_slide_x.target - 0.0).abs() < 0.01);
        assert!(!st.springs_settled());
        assert!(st.geometry_settled());

        for _ in 0..45 {
            st.step_animation(1.0 / 60.0);
        }
        assert!(st.tab_slide_x.is_settled(0.15));
        assert!((st.tab_slide_x.pos).abs() < 0.01);

        st.select_tab(ExpandedTab::Shelf);
        assert!((st.tab_slide_x.pos - (-16.0)).abs() < 0.01);
        for _ in 0..45 {
            st.step_animation(1.0 / 60.0);
        }
        assert!((st.tab_slide_x.pos).abs() < 0.01);
    }

    #[test]
    fn rendered_accent_lerps_smoothly_and_snaps_when_settled() {
        let mut st = IslandAppState::new();
        st.theme = AmbientTheme::None;
        st.border_style = BorderStyle::Static;
        let initial = st.rendered_accent();
        st.media.has_media = true;
        st.media.is_playing = true;
        st.media.accent = Rgba::new(244, 63, 94, 1.0); // rose

        assert!(!st.accent_is_settled());
        st.step_animation(1.0 / 60.0);
        let mid = st.rendered_accent();
        assert!(mid.r > initial.r && mid.r < st.media.accent.r);
        assert!(mid.b < initial.b && mid.b > st.media.accent.b);

        for _ in 0..80 {
            st.step_animation(1.0 / 60.0);
        }
        let final_c = st.rendered_accent();
        assert!(st.accent_is_settled());
        assert!((final_c.r - st.media.accent.r).abs() < 0.001);
        assert!((final_c.g - st.media.accent.g).abs() < 0.001);
        assert!((final_c.b - st.media.accent.b).abs() < 0.001);

        // Snaps immediately when eco_idle is sleeping in Compact mode
        st.media.is_playing = false;
        st.theme = AmbientTheme::Sakura;
        st.compact_idle_sec = ECO_IDLE_DELAY_SEC + 1.0;
        st.step_animation(1.0 / 60.0);
        let target = st.active_accent();
        assert!((st.rendered_accent().r - target.r).abs() < 0.001);
    }

    #[test]
    fn spring_ignores_nan_and_inf_and_clamps_to_50ms() {
        let mut s = Spring1D::new(10.0, 380.0, 29.0);
        s.target = 200.0;
        s.step(f32::NAN);
        assert_eq!(s.pos, 10.0);
        s.step(f32::INFINITY);
        assert_eq!(s.pos, 10.0);
        s.step(f32::NEG_INFINITY);
        assert_eq!(s.pos, 10.0);

        let mut s_clamped = Spring1D::new(10.0, 380.0, 29.0);
        s_clamped.target = 200.0;
        s_clamped.step(0.05);
        s.step(5.0);
        assert!((s.pos - s_clamped.pos).abs() < 0.001);
    }

    #[test]
    fn unc_paths_are_rejected_by_shelf_add_paths() {
        for unc in [
            r"\\server\share\file.pdf",
            "//server/share/file.pdf",
            r"\\?\UNC\server\share\file.pdf",
            r"\\.\pipe\test",
            r"\/server\share\a.txt",
            r"/\server/share/a.txt",
        ] {
            assert!(is_unc_path(unc), "expected UNC blocked: {unc}");
        }
        assert!(!is_unc_path(r"C:\Temp\doc.pdf"));
        assert!(!is_unc_path("D:/Notes/a.txt"));

        let mut shelf = FileShelfStore::default();
        let added = shelf.add_paths(&[
            r"\\server\share\evil.pdf".to_string(),
            "//server/share/evil.txt".to_string(),
            r"\\?\UNC\evil\share\x.docx".to_string(),
        ]);
        assert_eq!(added, 0);
        assert!(shelf.items.is_empty());
    }
}
