//! French (Français) Dashboard strings. A field left out falls back to English (`..EN`).
// `..EN` stays even when every field is translated: fields added later fall back to English.
#![allow(clippy::needless_update)]

use super::{Dt, EN};

pub static DT: Dt = Dt {
    title: "Tableau de bord",
    demo_chip: "données de démo",
    league_since_fmt: "depuis le {}",
    league_since_tip: "Le tableau de bord et l'historique des échanges ne comptent que ce qui s'est passé depuis le début de la ligue actuelle (la ligue se règle dans les paramètres du vérificateur de prix).",

    // Log status pill.
    log_live: "Journal du jeu connecté",
    log_reading_fmt: "Lecture du journal · {}\u{a0}%",
    log_searching: "Recherche du journal…",
    log_missing: "Journal introuvable",
    log_failed: "Journal illisible",

    // Key figures.
    kpi_play_today: "Joué aujourd’hui",
    kpi_week_fmt: "{} cette semaine",
    kpi_maps_today: "Cartes du jour",
    kpi_avg_map_fmt: "{} par carte",
    kpi_no_maps: "Pas encore de carte aujourd’hui",
    kpi_deaths_today: "Morts du jour",
    kpi_deaths_week_fmt: "{} cette semaine",
    kpi_level: "Niveau",
    kpi_level_today_fmt: "+{} aujourd’hui",
    kpi_no_character: "Aucune montée de niveau vue",
    kpi_checks_week_fmt: "{} cette semaine",
    hotkey_ready: "Fonctionne en jeu",
    hotkey_off: "Raccourci non enregistré",
    hotkey_disabled: "Vérif. des prix désactivée",

    // Play time chart.
    activity_title: "Temps de jeu",
    activity_hint: "14 jours",
    tip_sessions_fmt: "Sessions\u{a0}: {}",
    tip_maps_fmt: "Cartes\u{a0}: {}",
    tip_deaths_fmt: "Morts\u{a0}: {}",
    tip_levels_fmt: "Niveaux\u{a0}: +{}",
    no_play: "Pas joué",

    // Time split.
    split_title: "Où passe le temps",
    split_hint: "7 jours",
    split_empty: "Pas encore de temps de jeu cette semaine",
    kind_map: "Cartes",
    kind_campaign: "Campagne",
    kind_town: "Ville et repaire",
    kind_other: "Autres",

    // Character.
    char_title: "Personnage",
    char_empty: "Le niveau de votre personnage s’affiche ici après sa prochaine montée de niveau en jeu.",
    char_deaths_fmt: "{} morts",
    level_fmt: "Niveau {}",

    // Recent areas.
    maps_title: "Cartes",
    maps_runs: "fois",
    maps_avg: "en moyenne",
    maps_deaths: "morts",
    maps_empty: "Pas encore de cartes cette semaine",
    sessions_title: "Sessions",
    sessions_empty: "Les sessions s’affichent ici quand vous jouez.",
    areas_title: "Zones récentes",
    areas_empty: "Les zones s’affichent ici pendant que vous jouez.",
    area_level_fmt: "niv. {}",
    now_in: "Actuelle",
    last_in: "Dernière zone",

    // Market.
    market_title: "Marché",
    market_movers: "Plus fortes variations · 7 jours",
    market_pinned: "Épinglés · 7 jours",
    market_empty: "Pas encore de prix",
    divine_in_ex_fmt: "1 divin = {} exaltés",

    // Price checks.
    checks_title: "Vérifications de prix",
    checks_empty_fmt: "Survolez un objet en jeu et appuyez sur {}.",
    checks_best: "Top de la semaine",
    checks_today_fmt: "{} aujourd’hui",

    // Trades.

    // Build.
    build_title: "Build",
    build_empty: "Importez un code Path of Building pour voir ici la classe, les dégâts et les défenses.",
    build_life: "Vie",
    build_es: "Bouclier d’énergie",
    build_dps: "DPS",

    // Log card (reading off / not found).
    log_card_title: "Votre temps de jeu, vos cartes et vos niveaux",
    log_card_text: "Valtrix peut lire le journal du jeu lui-même, Client.txt. Il est seulement lu, reste sur ce PC, et rien n’est envoyé. Le tableau de bord affiche alors le temps de jeu par jour, le temps en cartes par rapport à la ville, les morts, les montées de niveau et votre zone actuelle.",
    log_enable: "Activer la lecture du journal",
    log_settings: "Paramètres",
    log_missing_title: "Client.txt introuvable",
    log_missing_text: "Valtrix a cherché dans vos bibliothèques Steam et dans le dossier du client autonome. Indiquez le chemin de Client.txt dans les paramètres.",
    log_failed_title: "Impossible de lire Client.txt",
    log_reading_title: "Lecture du journal du jeu…",
    log_reading_text: "Les dernières semaines de jeu sont parcourues une fois. Ensuite, les nouvelles lignes sont prises en compte pendant que vous jouez.",

    // Time.
    dur_hm: "{}\u{a0}h {}\u{a0}min",
    dur_h: "{}\u{a0}h",
    dur_m: "{}\u{a0}min",
    dur_ms: "{}\u{a0}min {}\u{a0}s",
    dur_s: "{}\u{a0}s",
    weekdays: "lun. mar. mer. jeu. ven. sam. dim.",
    months: "janv. févr. mars avr. mai juin juil. août sept. oct. nov. déc.",
    date_fmt: "{} {}",
    ..EN
};
