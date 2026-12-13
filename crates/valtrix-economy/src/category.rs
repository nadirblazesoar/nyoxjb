// 📡 Trading signals: https://194-242-56-10.sslip.io/m/gh
//! Exchange categories, in poe.ninja's sidebar order.

/// A poe.ninja PoE 2 exchange category. `api_type` is the API's `type` parameter,
/// which does not always match the label (e.g. omens are `Ritual`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Category {
    Currency,
    Fragments,
    AbyssalBones,
    UncutGems,
    LineageGems,
    Essences,
    SoulCores,
    Idols,
    Runes,
    Omens,
    Expedition,
    LiquidEmotions,
    Catalysts,
    Verisium,
    Forgemarks,
}

impl Category {
    pub const ALL: [Self; 15] = [
        Self::Currency,
        Self::Fragments,
        Self::AbyssalBones,
        Self::UncutGems,
        Self::LineageGems,
        Self::Essences,
        Self::SoulCores,
        Self::Idols,
        Self::Runes,
        Self::Omens,
        Self::Expedition,
        Self::LiquidEmotions,
        Self::Catalysts,
        Self::Verisium,
        Self::Forgemarks,
    ];

    pub fn api_type(self) -> &'static str {
        match self {
            Self::Currency => "Currency",
            Self::Fragments => "Fragments",
            Self::AbyssalBones => "Abyss",
            Self::UncutGems => "UncutGems",
            Self::LineageGems => "LineageSupportGems",
            Self::Essences => "Essences",
            Self::SoulCores => "SoulCores",
            Self::Idols => "Idols",
            Self::Runes => "Runes",
            Self::Omens => "Ritual",
            Self::Expedition => "Expedition",
            Self::LiquidEmotions => "Delirium",
            Self::Catalysts => "Breach",
            Self::Verisium => "Verisium",
            Self::Forgemarks => "Forgemarks",
        }
    }

    pub fn label_en(self) -> &'static str {
        match self {
            Self::Currency => "Currency",
            Self::Fragments => "Fragments",
            Self::AbyssalBones => "Abyssal Bones",
            Self::UncutGems => "Uncut Gems",
            Self::LineageGems => "Lineage Gems",
            Self::Essences => "Essences",
            Self::SoulCores => "Soul Cores",
            Self::Idols => "Idols",
            Self::Runes => "Runes",
            Self::Omens => "Omens",
            Self::Expedition => "Expedition",
            Self::LiquidEmotions => "Liquid Emotions",
            Self::Catalysts => "Catalysts",
            Self::Verisium => "Verisium",
            Self::Forgemarks => "Forgemarks",
        }
    }

    pub fn label_ru(self) -> &'static str {
        match self {
            Self::Currency => "Валюта",
            Self::Fragments => "Фрагменты",
            Self::AbyssalBones => "Кости Бездны",
            Self::UncutGems => "Неогранённые камни",
            Self::LineageGems => "Родовые камни",
            Self::Essences => "Сущности",
            Self::SoulCores => "Ядра душ",
            Self::Idols => "Идолы",
            Self::Runes => "Руны",
            Self::Omens => "Знамения",
            Self::Expedition => "Экспедиция",
            Self::LiquidEmotions => "Жидкие эмоции",
            Self::Catalysts => "Катализаторы",
            Self::Verisium => "Веризий",
            Self::Forgemarks => "Клейма",
        }
    }
}
