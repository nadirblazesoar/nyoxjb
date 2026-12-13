//! Feature (module) registry. Features are compiled into the binary and can be
//! enabled or disabled in settings; the shell uses this metadata for navigation.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeatureStatus {
    /// Implemented and available.
    Available,
    /// Announced in the roadmap, not implemented yet.
    Planned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FeatureId {
    /// Start page: overview of the other modules and play statistics from the log.
    Dashboard,
    PriceCheck,
    Economy,
    BuildTracker,
    Crafting,
    /// League mechanics, a section each. Expedition: prices of the rewards on screen, where to go.
    Mechanics,
}

#[derive(Debug, Clone, Copy)]
pub struct FeatureInfo {
    pub id: FeatureId,
    pub status: FeatureStatus,
}

pub const FEATURES: &[FeatureInfo] = &[
    FeatureInfo {
        id: FeatureId::Dashboard,
        status: FeatureStatus::Available,
    },
    FeatureInfo {
        id: FeatureId::Economy,
        status: FeatureStatus::Available,
    },
    FeatureInfo {
        id: FeatureId::PriceCheck,
        status: FeatureStatus::Available,
    },
    FeatureInfo {
        id: FeatureId::BuildTracker,
        status: FeatureStatus::Available,
    },
    FeatureInfo {
        id: FeatureId::Crafting,
        status: FeatureStatus::Available,
    },
    FeatureInfo {
        id: FeatureId::Mechanics,
        status: FeatureStatus::Available,
    },
];
