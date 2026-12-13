//! Application settings, stored as TOML. Unknown / missing fields fall back to
//! defaults so older config files keep working.

use std::path::Path;

use serde::{Deserialize, Serialize};

pub const SCHEMA_VERSION: u32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    #[default]
    En,
    Ru,
    Uk,
    De,
    Fr,
    Es,
    /// Portuguese (Brazil).
    PtBr,
    Pl,
}

impl Language {
    /// Every interface language, in the order the settings picker lists them.
    pub const ALL: [Self; 8] = [
        Self::En,
        Self::Ru,
        Self::Uk,
        Self::De,
        Self::Fr,
        Self::Es,
        Self::PtBr,
        Self::Pl,
    ];

    /// Config / command-line code (`en`, `ru`, `uk`, `de`, `fr`, `es`, `pt_br`, `pl`).
    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Ru => "ru",
            Self::Uk => "uk",
            Self::De => "de",
            Self::Fr => "fr",
            Self::Es => "es",
            Self::PtBr => "pt_br",
            Self::Pl => "pl",
        }
    }

    /// Parses [`Language::code`]; `pt-br` / `pt` are accepted for Portuguese, case is ignored.
    pub fn from_code(code: &str) -> Option<Self> {
        let code = code.trim().to_ascii_lowercase().replace('-', "_");
        let code = if code == "pt" { "pt_br" } else { code.as_str() };
        Self::ALL.into_iter().find(|l| l.code() == code)
    }

    /// The language's own name, as shown in the language picker.
    pub fn native_name(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Ru => "Русский",
            Self::Uk => "Українська",
            Self::De => "Deutsch",
            Self::Fr => "Français",
            Self::Es => "Español",
            Self::PtBr => "Português (Brasil)",
            Self::Pl => "Polski",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CopyMode {
    /// Send Ctrl+Alt+C (advanced description with tiers and ranges).
    #[default]
    CtrlAltC,
    /// Send Ctrl+C.
    CtrlC,
    /// Do not send any keys; read what the user copied.
    ClipboardOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum OverlayAnchor {
    /// Middle of the screen, between the stash (left) and the inventory (right).
    #[default]
    Center,
    /// Beside the cursor, on the side facing the screen centre.
    Cursor,
    /// `fixed_pos`.
    Fixed,
}

/// Layout of the price-check overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum OverlayStyle {
    /// Item info, estimate card, filters, listings and the explanation.
    Detailed,
    /// One price line, closed filters and a short listings table.
    Compact,
    /// Exiled Exchange-like: the modifiers as a dense editable list, then the listings.
    Minimal,
    /// The item as the game's own tooltip (modifiers switch filters), then the listings.
    /// Never shows an estimate. A new installation starts with it.
    #[default]
    Game,
}

impl OverlayStyle {
    pub const ALL: [Self; 4] = [Self::Detailed, Self::Compact, Self::Minimal, Self::Game];

    /// Config / developer-script code.
    pub fn code(self) -> &'static str {
        match self {
            Self::Detailed => "detailed",
            Self::Compact => "compact",
            Self::Minimal => "minimal",
            Self::Game => "game",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum NetworkMode {
    Economy,
    #[default]
    Standard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DisplayCurrency {
    /// A price check: the currency similar items are listed in. Elsewhere: divine above
    /// one divine, exalted below.
    #[default]
    Auto,
    Exalted,
    Chaos,
    Divine,
}

/// Neon accent palette. `Custom` uses `custom_primary` / `custom_secondary`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum GlowPreset {
    #[default]
    Amethyst,
    Magenta,
    Ember,
    Venom,
    Crimson,
    Frost,
    Custom,
}

impl GlowPreset {
    pub const ALL: [Self; 7] = [
        Self::Amethyst,
        Self::Magenta,
        Self::Ember,
        Self::Venom,
        Self::Crimson,
        Self::Frost,
        Self::Custom,
    ];

    /// Gradient colours (start, end) of a built-in preset; `None` for `Custom`.
    pub fn colors(self) -> Option<([u8; 3], [u8; 3])> {
        Some(match self {
            Self::Amethyst => ([0xb0, 0x6c, 0xff], [0xff, 0x5c, 0xc8]),
            Self::Magenta => ([0xff, 0x4f, 0xa3], [0x9b, 0x6b, 0xff]),
            Self::Ember => ([0xff, 0x6a, 0x3d], [0xff, 0xb3, 0x47]),
            Self::Venom => ([0x2e, 0xf5, 0xa0], [0x1f, 0xc8, 0xff]),
            Self::Crimson => ([0xff, 0x33, 0x5c], [0xc0, 0x3c, 0xff]),
            Self::Frost => ([0x4f, 0xc3, 0xff], [0x8c, 0x7b, 0xff]),
            Self::Custom => return None,
        })
    }
}

/// Gradient colours (start, end) as RGB.
pub type AccentPair = ([u8; 3], [u8; 3]);

/// Colour theme: surfaces, text and whether neon effects (glows, light strips,
/// gradients) are drawn. The accent colours stay user-editable on top of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemeId {
    /// Graphite with a violet tint, neon on (the original look).
    #[default]
    Valtrix,
    /// Deep blue-black, neon on.
    Abyss,
    /// Warm charcoal, neon on.
    Forge,
    /// Green-black, neon on.
    Venom,
    /// Neutral grey, flat.
    Graphite,
    /// Slate blue-grey, flat.
    Midnight,
    /// Arctic blue-grey, flat.
    Nord,
    /// Dark leather and muted gold, flat.
    Exile,
}

impl ThemeId {
    pub const ALL: [Self; 8] = [
        Self::Valtrix,
        Self::Abyss,
        Self::Forge,
        Self::Venom,
        Self::Graphite,
        Self::Midnight,
        Self::Nord,
        Self::Exile,
    ];

    /// Neon themes draw glows, light strips and gradients; the others are flat.
    pub fn neon(self) -> bool {
        matches!(self, Self::Valtrix | Self::Abyss | Self::Forge | Self::Venom)
    }

    /// Accent the theme was designed around: a neon preset, or a fixed colour pair.
    pub fn accent(self) -> (GlowPreset, Option<AccentPair>) {
        match self {
            Self::Valtrix => (GlowPreset::Amethyst, None),
            Self::Abyss => (GlowPreset::Frost, None),
            Self::Forge => (GlowPreset::Ember, None),
            Self::Venom => (GlowPreset::Venom, None),
            Self::Graphite => (GlowPreset::Custom, Some(([0x4c, 0x9a, 0xff], [0x6c, 0xb0, 0xff]))),
            Self::Midnight => (GlowPreset::Custom, Some(([0x53, 0x9b, 0xf5], [0x6c, 0xb6, 0xff]))),
            Self::Nord => (GlowPreset::Custom, Some(([0x88, 0xc0, 0xd0], [0x81, 0xa1, 0xc1]))),
            Self::Exile => (GlowPreset::Custom, Some(([0xc8, 0xa3, 0x5a], [0xa8, 0x84, 0x4a]))),
        }
    }
}

/// Interface font.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum FontChoice {
    /// Small capitals close to the game's own (Alegreya Sans SC + Philosopher).
    #[default]
    Game,
    /// A plain sans-serif (Noto Sans).
    Clean,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppearanceConfig {
    pub theme: ThemeId,
    pub font: FontChoice,
    pub glow_preset: GlowPreset,
    /// `#rrggbb`, used when `glow_preset = "custom"`.
    pub custom_primary: String,
    pub custom_secondary: String,
    /// Glow strength multiplier, 0.0 (flat) ..= 1.5.
    pub glow_intensity: f32,
}

impl Default for AppearanceConfig {
    fn default() -> Self {
        let (a, b) = GlowPreset::Amethyst.colors().unwrap_or_default();
        Self {
            theme: ThemeId::default(),
            font: FontChoice::default(),
            glow_preset: GlowPreset::Amethyst,
            custom_primary: to_hex(a),
            custom_secondary: to_hex(b),
            glow_intensity: 1.0,
        }
    }
}

impl AppearanceConfig {
    /// Switches to `theme` together with the accent it was designed around.
    pub fn set_theme(&mut self, theme: ThemeId) {
        self.theme = theme;
        let (preset, colors) = theme.accent();
        self.glow_preset = preset;
        if let Some((a, b)) = colors {
            self.custom_primary = to_hex(a);
            self.custom_secondary = to_hex(b);
        }
    }

    /// Effective gradient colours; an unparsable custom colour falls back to the default preset.
    pub fn colors(&self) -> ([u8; 3], [u8; 3]) {
        let fallback = GlowPreset::default().colors().unwrap_or_default();
        self.glow_preset.colors().unwrap_or_else(|| {
            (
                parse_hex(&self.custom_primary).unwrap_or(fallback.0),
                parse_hex(&self.custom_secondary).unwrap_or(fallback.1),
            )
        })
    }
}

pub fn to_hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

pub fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 || !h.is_ascii() {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralConfig {
    pub language: Language,
    pub autostart: bool,
    /// Started by Windows, stay hidden in the tray (the overlay hotkey still works).
    pub start_minimized: bool,
    /// Closing the window hides it to the tray instead of quitting.
    pub close_to_tray: bool,
    /// Reading the game's text log (`Client.txt`), shared by every module that uses it.
    pub client_log: ClientLogConfig,
}

/// Opt-in, read-only access to the game's `Client.txt` (trade history and other
/// log-based modules). Off by default.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClientLogConfig {
    pub enabled: bool,
    /// Full path to `Client.txt`; empty = auto-detect (Steam libraries, standalone client).
    pub path: String,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            language: Language::En,
            // A new installation starts with Windows, in the tray.
            autostart: true,
            start_minimized: true,
            close_to_tray: true,
            client_log: ClientLogConfig::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OverlayConfig {
    pub anchor: OverlayAnchor,
    pub style: OverlayStyle,
    /// Top-left position (logical points) when `anchor = fixed`.
    pub fixed_pos: [f32; 2],
    pub scale: f32,
    pub width: f32,
    /// The hotkey's modifier held after the press: the overlay closes when it is let go
    /// (unless the cursor is on the overlay by then). A short press leaves it open.
    pub hold_to_peek: bool,
}

impl Default for OverlayConfig {
    fn default() -> Self {
        Self {
            anchor: OverlayAnchor::Center,
            style: OverlayStyle::Game,
            fixed_pos: [80.0, 80.0],
            scale: 1.0,
            width: 420.0,
            hold_to_peek: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HotkeyConfig {
    pub price_check: String,
    /// Crafting simulator: undo / redo (inside the app window only, not global).
    pub craft_undo: String,
    pub craft_redo: String,
    /// Prices of the Expedition rewards (registered only while the feature is on).
    pub expedition: String,
    /// Crafting assistant over the game (registered only while the feature is on).
    pub craft_assist: String,
}

impl Default for HotkeyConfig {
    fn default() -> Self {
        Self {
            price_check: "Alt+E".into(),
            craft_undo: "Ctrl+Z".into(),
            craft_redo: "Ctrl+Y".into(),
            expedition: "Alt+R".into(),
            craft_assist: "Alt+C".into(),
        }
    }
}

/// Economy module.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EconomyConfig {
    /// Pinned items, `<poe.ninja category>/<item id>` (`Currency/alch`): listed first on the
    /// Economy page and shown on the dashboard.
    pub pinned: Vec<String>,
}

/// Crafting module.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CraftConfig {
    /// The hotkey copies the item under the cursor once and shows the crafting assistant
    /// over the game. Off until the user turns it on.
    pub assist_hotkey: bool,
}

/// Expedition module.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExpeditionConfig {
    /// The hotkey takes one picture of the game window and shows the rewards' prices.
    /// Off until the user turns it on.
    pub reward_prices: bool,
    /// Look for the rewards panel by itself while the game is in front, and show the prices
    /// as soon as it opens. Off until the user turns it on.
    pub auto_prices: bool,
    /// Where to look for the panel, chosen by hand: left, top, right, bottom as shares of the
    /// game window. `None`: anywhere in it.
    pub region: Option<[f32; 4]>,
}

/// Which filters are on when an item is checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DefaultTicks {
    /// The item's valuable modifiers: a narrow search among items like it.
    KeyMods,
    /// As Exiled Exchange 2: totals (life, resistances) and the item's damage or
    /// defence. A wide search.
    #[default]
    Totals,
    /// Every modifier of the item.
    All,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PriceCheckConfig {
    /// Off: the hotkey is not registered (the combination stays with the game) and
    /// nothing is checked.
    pub enabled: bool,
    /// Trade league id; empty = the latest challenge league.
    pub league: String,
    pub copy_mode: CopyMode,
    pub restore_clipboard: bool,
    /// Demo market (synthetic data) instead of the official trade site.
    pub demo_mode: bool,
    pub damage_defence_pct: f64,
    pub core_stat_pct: f64,
    pub max_listing_age_days: u32,
    /// What a search starts with.
    pub default_ticks: DefaultTicks,
    pub display_currency: DisplayCurrency,
    /// Show the estimated price in the overlay. It is computed on this PC from the
    /// listings already fetched, so hiding it changes no requests.
    pub show_estimate: bool,
    /// When the trade API's limit is used up, open the check's search on the trade
    /// site in the browser (it takes focus from the game, so off by default).
    pub open_trade_when_limited: bool,
}

impl Default for PriceCheckConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            league: String::new(),
            copy_mode: CopyMode::CtrlAltC,
            restore_clipboard: false,
            demo_mode: false,
            damage_defence_pct: 0.90,
            core_stat_pct: 0.95,
            max_listing_age_days: 14,
            default_ticks: DefaultTicks::Totals,
            display_currency: DisplayCurrency::Auto,
            show_estimate: true,
            open_trade_when_limited: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NetworkConfig {
    pub mode: NetworkMode,
    /// Contact put into the User-Agent, as GGG requires.
    pub contact: String,
    pub search_cache_ttl_secs: u64,
}

impl Default for NetworkConfig {
    fn default() -> Self {
        Self {
            mode: NetworkMode::Standard,
            contact: crate::REPOSITORY_URL.into(),
            search_cache_ttl_secs: 300,
        }
    }
}

/// Build page: the last character looked up on poe.ninja.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BuildConfig {
    /// Account as typed (`Name#1234`).
    pub account: String,
    pub character: String,
    /// poe.ninja league slug of the last character; empty = the price-check league.
    pub league: String,
    /// Path of Building builds folder chosen by the user; empty = Path of Building's own.
    pub pob_dir: String,
    /// Keep the embedded Path of Building engine started (about 160 MB) instead of
    /// starting it for each build (a few seconds each time).
    pub keep_engine: bool,
}

/// Self-update from the project's GitHub Releases.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdatesConfig {
    /// Ask GitHub for a newer release after start and then every 5 hours.
    pub check_on_startup: bool,
    /// Offer pre-releases too.
    pub beta: bool,
}

impl Default for UpdatesConfig {
    fn default() -> Self {
        Self {
            check_on_startup: true,
            beta: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub schema_version: u32,
    pub general: GeneralConfig,
    pub appearance: AppearanceConfig,
    pub overlay: OverlayConfig,
    pub hotkeys: HotkeyConfig,
    pub price_check: PriceCheckConfig,
    pub network: NetworkConfig,
    pub build: BuildConfig,
    pub updates: UpdatesConfig,
    pub expedition: ExpeditionConfig,
    pub craft: CraftConfig,
    pub economy: EconomyConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            general: GeneralConfig::default(),
            appearance: AppearanceConfig::default(),
            overlay: OverlayConfig::default(),
            hotkeys: HotkeyConfig::default(),
            price_check: PriceCheckConfig::default(),
            network: NetworkConfig::default(),
            build: BuildConfig::default(),
            updates: UpdatesConfig::default(),
            expedition: ExpeditionConfig::default(),
            craft: CraftConfig::default(),
            economy: EconomyConfig::default(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("cannot read or write config: {0}")]
    Io(#[from] std::io::Error),
    #[error("config file is invalid: {0}")]
    Parse(#[from] toml::de::Error),
    #[error("cannot serialize config: {0}")]
    Serialize(#[from] toml::ser::Error),
}

impl AppConfig {
    /// Loads the config; a missing file yields defaults.
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        match std::fs::read_to_string(path) {
            Ok(text) => {
                let mut cfg: Self = toml::from_str(&text)?;
                cfg.migrate();
                Ok(cfg)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }

    fn migrate(&mut self) {
        // v1 defaulted the league to "Standard"; v2 follows the latest league instead.
        if self.schema_version < 2 && self.price_check.league == "Standard" {
            self.price_check.league.clear();
        }
        // v1/v2 defaulted to opening at the cursor; v3 opens in the screen centre.
        if self.schema_version < 3 && self.overlay.anchor == OverlayAnchor::Cursor {
            self.overlay.anchor = OverlayAnchor::Center;
        }
        // Before v4 demo was the only source; v4 has the official trade source.
        if self.schema_version < 4 {
            self.price_check.demo_mode = false;
        }
        // Before v5 a check started from the key modifiers; v5 ticks as Exiled Exchange 2.
        if self.schema_version < 5 && self.price_check.default_ticks == DefaultTicks::KeyMods {
            self.price_check.default_ticks = DefaultTicks::Totals;
        }
        self.schema_version = SCHEMA_VERSION;
    }

    /// Writes atomically (temp file + rename) so a crash cannot leave a half-written file.
    pub fn save(&self, path: &Path) -> Result<(), ConfigError> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text = toml::to_string_pretty(self)?;
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }

    pub fn user_agent(&self) -> String {
        format!(
            "{}/{} (contact: {})",
            crate::APP_NAME,
            crate::APP_VERSION,
            self.network.contact
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_codes_roundtrip() {
        for l in Language::ALL {
            assert_eq!(Language::from_code(l.code()), Some(l));
            // The config file stores the same code.
            let toml = toml::to_string(&GeneralConfig {
                language: l,
                ..GeneralConfig::default()
            })
            .unwrap();
            assert!(toml.contains(&format!("language = \"{}\"", l.code())), "{toml}");
            let back: GeneralConfig = toml::from_str(&toml).unwrap();
            assert_eq!(back.language, l);
        }
        assert_eq!(Language::from_code("PT-BR"), Some(Language::PtBr));
        assert_eq!(Language::from_code("xx"), None);
        // Configs written before the new languages still load.
        let old: GeneralConfig = toml::from_str("language = \"ru\"").unwrap();
        assert_eq!(old.language, Language::Ru);
    }

    #[test]
    fn roundtrip_and_partial_files() {
        let dir = std::env::temp_dir().join(format!("valtrix-cfg-test-{}", std::process::id()));
        let path = dir.join("config.toml");
        let mut c = AppConfig::default();
        c.hotkeys.price_check = "Ctrl+D".into();
        c.build.account = "Exile#0001".into();
        c.build.character = "SomeChar".into();
        c.save(&path).unwrap();
        assert_eq!(AppConfig::load(&path).unwrap(), c);

        std::fs::write(&path, "[hotkeys]\nprice_check = \"Alt+Q\"\n").unwrap();
        let partial = AppConfig::load(&path).unwrap();
        assert_eq!(partial.hotkeys.price_check, "Alt+Q");
        assert_eq!(partial.price_check, PriceCheckConfig::default());
        assert_eq!(partial.build, BuildConfig::default());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn v1_standard_league_migrates_to_latest() {
        let mut c: AppConfig = toml::from_str("schema_version = 1\n[price_check]\nleague = \"Standard\"\n").unwrap();
        c.migrate();
        assert_eq!(c.price_check.league, "");
        let mut kept: AppConfig = toml::from_str("schema_version = 2\n[price_check]\nleague = \"Standard\"\n").unwrap();
        kept.migrate();
        assert_eq!(kept.price_check.league, "Standard");
    }

    #[test]
    fn overlay_defaults_and_a_setting_that_is_gone() {
        let c = AppConfig::default();
        assert_eq!(c.overlay.style, OverlayStyle::Game);
        assert!(c.overlay.hold_to_peek);
        // A saved look stays; `close_on_leave` (never used) is read past.
        let kept: AppConfig = toml::from_str("[overlay]\nstyle = \"detailed\"\nclose_on_leave = false\n").unwrap();
        assert_eq!(kept.overlay.style, OverlayStyle::Detailed);
        assert!(kept.overlay.hold_to_peek);
    }

    #[test]
    fn v2_cursor_anchor_migrates_to_center() {
        let mut c: AppConfig = toml::from_str("schema_version = 2\n[overlay]\nanchor = \"cursor\"\n").unwrap();
        c.migrate();
        assert_eq!(c.overlay.anchor, OverlayAnchor::Center);
        let mut kept: AppConfig = toml::from_str("schema_version = 3\n[overlay]\nanchor = \"cursor\"\n").unwrap();
        kept.migrate();
        assert_eq!(kept.overlay.anchor, OverlayAnchor::Cursor);
    }

    #[test]
    fn v3_demo_mode_switches_to_trade() {
        let mut c: AppConfig = toml::from_str("schema_version = 3\n[price_check]\ndemo_mode = true\n").unwrap();
        c.migrate();
        assert!(!c.price_check.demo_mode);
        let mut kept: AppConfig = toml::from_str("schema_version = 4\n[price_check]\ndemo_mode = true\n").unwrap();
        kept.migrate();
        assert!(kept.price_check.demo_mode);
    }

    #[test]
    fn v4_key_modifiers_switch_to_the_exiled_exchange_ticks() {
        let mut c: AppConfig =
            toml::from_str("schema_version = 4\n[price_check]\ndefault_ticks = \"key_mods\"\n").unwrap();
        c.migrate();
        assert_eq!(c.price_check.default_ticks, DefaultTicks::Totals);
        let mut kept: AppConfig =
            toml::from_str("schema_version = 5\n[price_check]\ndefault_ticks = \"key_mods\"\n").unwrap();
        kept.migrate();
        assert_eq!(kept.price_check.default_ticks, DefaultTicks::KeyMods);
        assert!(AppConfig::default().price_check.enabled, "the price checker starts on");
    }

    #[test]
    fn appearance_colors() {
        assert_eq!(parse_hex("#ff4fa3"), Some([0xff, 0x4f, 0xa3]));
        assert_eq!(parse_hex("zz"), None);
        let mut a = AppearanceConfig {
            glow_preset: GlowPreset::Custom,
            custom_primary: "#010203".into(),
            ..Default::default()
        };
        assert_eq!(a.colors().0, [1, 2, 3]);
        a.custom_primary = "bad".into();
        assert_eq!(a.colors().0, GlowPreset::Amethyst.colors().unwrap().0);
    }

    #[test]
    fn defaults_match_spec() {
        let c = AppConfig::default();
        assert_eq!(c.hotkeys.price_check, "Alt+E");
        assert!(!c.general.client_log.enabled, "reading Client.txt is opt-in");
        assert!(c.updates.check_on_startup && !c.updates.beta);
        assert!(
            c.user_agent()
                .contains("contact: https://github.com/dvxzr/poe2-valtrix")
        );
    }

    #[test]
    fn theme_carries_its_accent_and_old_configs_keep_the_neon_look() {
        let mut a = AppearanceConfig::default();
        a.set_theme(ThemeId::Nord);
        assert!(!a.theme.neon());
        assert_eq!(a.glow_preset, GlowPreset::Custom);
        assert_eq!(a.colors().0, [0x88, 0xc0, 0xd0]);
        a.set_theme(ThemeId::Forge);
        assert_eq!(a.glow_preset, GlowPreset::Ember);

        let old: AppConfig = toml::from_str("[appearance]\nglow_preset = \"venom\"\n").unwrap();
        assert_eq!(old.appearance.theme, ThemeId::Valtrix);
        assert_eq!(old.appearance.glow_preset, GlowPreset::Venom);
    }
}
