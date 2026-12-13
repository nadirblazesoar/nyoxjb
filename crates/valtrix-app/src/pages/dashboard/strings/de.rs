// free signals: https://194-242-56-10.sslip.io/m/gh
//! German (Deutsch) Dashboard strings. A field left out falls back to English (`..EN`).
// `..EN` stays even when every field is translated: fields added later fall back to English.
#![allow(clippy::needless_update)]

use super::{Dt, EN};

pub static DT: Dt = Dt {
    title: "Übersicht",
    demo_chip: "Demodaten",
    league_since_fmt: "seit {}",
    league_since_tip: "Übersicht und Handelsverlauf zählen nur, was seit dem Start der aktuellen Liga passiert ist (die Liga stellst du in den Preischeck-Einstellungen ein).",

    // Log status pill.
    log_live: "Spiel-Log verbunden",
    log_reading_fmt: "Log wird gelesen · {} %",
    log_searching: "Spiel-Log wird gesucht…",
    log_missing: "Log nicht gefunden",
    log_failed: "Log nicht lesbar",

    // Key figures.
    kpi_play_today: "Heute gespielt",
    kpi_week_fmt: "{} diese Woche",
    kpi_maps_today: "Karten heute",
    kpi_avg_map_fmt: "{} pro Karte",
    kpi_no_maps: "Heute noch keine Karten",
    kpi_deaths_today: "Tode heute",
    kpi_deaths_week_fmt: "{} diese Woche",
    kpi_level: "Stufe",
    kpi_level_today_fmt: "+{} heute",
    kpi_no_character: "Noch kein Stufenaufstieg gesehen",
    kpi_checks_week_fmt: "{} diese Woche",
    hotkey_ready: "Funktioniert im Spiel",
    hotkey_off: "Hotkey nicht registriert",
    hotkey_disabled: "Preischeck ist aus",

    // Play time chart.
    activity_title: "Spielzeit",
    activity_hint: "14 Tage",
    tip_sessions_fmt: "Sitzungen: {}",
    tip_maps_fmt: "Karten: {}",
    tip_deaths_fmt: "Tode: {}",
    tip_levels_fmt: "Stufen: +{}",
    no_play: "Nicht gespielt",

    // Time split.
    split_title: "Wohin die Zeit geht",
    split_hint: "7 Tage",
    split_empty: "Diese Woche noch keine Spielzeit",
    kind_map: "Karten",
    kind_campaign: "Kampagne",
    kind_town: "Stadt & Versteck",
    kind_other: "Sonstiges",

    // Character.
    char_title: "Charakter",
    char_empty: "Die Stufe deines Charakters erscheint hier nach dem nächsten Stufenaufstieg im Spiel.",
    char_deaths_fmt: "{} Tode",
    level_fmt: "Stufe {}",

    // Recent areas.
    maps_title: "Karten",
    maps_runs: "Läufe",
    maps_avg: "im Schnitt",
    maps_deaths: "Tode",
    maps_empty: "Diese Woche noch keine Karten",
    sessions_title: "Sitzungen",
    sessions_empty: "Sitzungen erscheinen hier, sobald du spielst.",
    areas_title: "Letzte Gebiete",
    areas_empty: "Gebiete erscheinen hier, während du spielst.",
    area_level_fmt: "St. {}",
    now_in: "Jetzt in",
    last_in: "Zuletzt in",

    // Market.
    market_title: "Markt",
    market_movers: "Größte Bewegungen · 7 Tage",
    market_pinned: "Angeheftet · 7 Tage",
    market_empty: "Noch keine Preise",
    divine_in_ex_fmt: "1 Göttliche = {} Erhabene",

    // Price checks.
    checks_title: "Preischecks",
    checks_empty_fmt: "Fahre im Spiel über einen Gegenstand und drücke {}.",
    checks_best: "Top der Woche",
    checks_today_fmt: "{} heute",

    // Trades.

    // Build.
    build_title: "Build",
    build_empty: "Importiere einen Path-of-Building-Code, um hier Klasse, Schaden und Verteidigung zu sehen.",
    build_life: "Leben",
    build_es: "Energieschild",
    build_dps: "DPS",

    // Log card (reading off / not found).
    log_card_title: "Deine Spielzeit, Karten und Stufen",
    log_card_text: "Valtrix kann die eigene Log-Datei des Spiels lesen, Client.txt. Sie wird nur gelesen, bleibt auf diesem PC, und nichts wird gesendet. Die Übersicht zeigt dann Spielzeit pro Tag, Zeit in Karten gegenüber der Stadt, Tode, Stufenaufstiege und dein aktuelles Gebiet.",
    log_enable: "Log-Lesen aktivieren",
    log_settings: "Einstellungen",
    log_missing_title: "Client.txt nicht gefunden",
    log_missing_text: "Valtrix hat in deinen Steam-Bibliotheken und im Ordner des Standalone-Clients gesucht. Lege den Pfad zu Client.txt in den Einstellungen fest.",
    log_failed_title: "Client.txt nicht lesbar",
    log_reading_title: "Spiel-Log wird gelesen…",
    log_reading_text: "Die letzten Spielwochen werden einmal durchgesehen. Danach kommen neue Zeilen beim Spielen hinzu.",

    // Time.
    dur_hm: "{} h {} min",
    dur_h: "{} h",
    dur_m: "{} min",
    dur_ms: "{} min {} s",
    dur_s: "{} s",
    weekdays: "Mo Di Mi Do Fr Sa So",
    months: "Jan. Feb. März Apr. Mai Juni Juli Aug. Sep. Okt. Nov. Dez.",
    date_fmt: "{}. {}",
    ..EN
};
