//! Polish (Polski) Dashboard strings. A field left out falls back to English (`..EN`).
// `..EN` stays even when every field is translated: fields added later fall back to English.
#![allow(clippy::needless_update)]

use super::{Dt, EN};

pub static DT: Dt = Dt {
    title: "Pulpit",
    demo_chip: "dane demo",
    league_since_fmt: "od {}",
    league_since_tip: "Pulpit i historia handlu liczą tylko to, co wydarzyło się od startu bieżącej ligi (ligę wybierasz w ustawieniach sprawdzania cen).",

    // Log status pill.
    log_live: "Dziennik gry podłączony",
    log_reading_fmt: "Czytam dziennik · {}%",
    log_searching: "Szukam dziennika gry…",
    log_missing: "Nie znaleziono dziennika",
    log_failed: "Dziennik nieczytelny",

    // Key figures.
    kpi_play_today: "W grze dziś",
    kpi_week_fmt: "{} w tym tygodniu",
    kpi_maps_today: "Mapy dziś",
    kpi_avg_map_fmt: "{} na mapę",
    kpi_no_maps: "Dziś jeszcze bez map",
    kpi_deaths_today: "Zgony dziś",
    kpi_deaths_week_fmt: "{} w tym tygodniu",
    kpi_level: "Poziom",
    kpi_level_today_fmt: "+{} dziś",
    kpi_no_character: "Nie było jeszcze awansu",
    kpi_checks_week_fmt: "{} w tym tygodniu",
    hotkey_ready: "Działa w grze",
    hotkey_off: "Skrót niezarejestrowany",
    hotkey_disabled: "Sprawdzanie cen wyłączone",

    // Play time chart.
    activity_title: "Czas w grze",
    activity_hint: "14 dni",
    tip_sessions_fmt: "Sesje: {}",
    tip_maps_fmt: "Mapy: {}",
    tip_deaths_fmt: "Zgony: {}",
    tip_levels_fmt: "Poziomy: +{}",
    no_play: "Bez gry",

    // Time split.
    split_title: "Na co idzie czas",
    split_hint: "7 dni",
    split_empty: "W tym tygodniu jeszcze bez czasu w grze",
    kind_map: "Mapy",
    kind_campaign: "Kampania",
    kind_town: "Miasto i kryjówka",
    kind_other: "Inne",

    // Character.
    char_title: "Postać",
    char_empty: "Poziom postaci pojawi się tutaj po następnym awansie w grze.",
    char_deaths_fmt: "zgony: {}",
    level_fmt: "Poziom {}",

    // Recent areas.
    maps_title: "Mapy",
    maps_runs: "razy",
    maps_avg: "średnio",
    maps_deaths: "śmierci",
    maps_empty: "W tym tygodniu nie było jeszcze map",
    sessions_title: "Sesje",
    sessions_empty: "Sesje pojawią się tutaj, gdy zagrasz.",
    areas_title: "Ostatnie strefy",
    areas_empty: "Strefy pojawią się tutaj, gdy zaczniesz grać.",
    area_level_fmt: "poz. {}",
    now_in: "Teraz w",
    last_in: "Ostatnio w",

    // Market.
    market_title: "Rynek",
    market_movers: "Największe zmiany · 7 dni",
    market_pinned: "Przypięte · 7 dni",
    market_empty: "Na razie brak cen",
    divine_in_ex_fmt: "1 Divine = {} Exalted",

    // Price checks.
    checks_title: "Sprawdzanie cen",
    checks_empty_fmt: "Najedź kursorem na przedmiot w grze i naciśnij {}.",
    checks_best: "Top tygodnia",
    checks_today_fmt: "{} dziś",

    // Trades.

    // Build.
    build_title: "Build",
    build_empty: "Zaimportuj kod Path of Building, a zobaczysz tu klasę, obrażenia i obronę.",
    build_life: "Życie",
    build_es: "Tarcza energii",
    build_dps: "DPS",

    // Log card (reading off / not found).
    log_card_title: "Twój czas w grze, mapy i poziomy",
    log_card_text: "Valtrix może czytać własny dziennik gry — Client.txt. Tylko odczyt, plik zostaje na tym komputerze, nic nie jest nigdzie wysyłane. Pulpit pokaże wtedy czas gry w poszczególne dni, ile czasu idzie na mapy, a ile na miasto, zgony, awanse i bieżącą strefę.",
    log_enable: "Włącz czytanie dziennika",
    log_settings: "Ustawienia",
    log_missing_title: "Nie znaleziono Client.txt",
    log_missing_text: "Valtrix szukał w bibliotekach Steam i w folderze samodzielnego klienta. Podaj ścieżkę do Client.txt w ustawieniach.",
    log_failed_title: "Nie można odczytać Client.txt",
    log_reading_title: "Czytam dziennik gry…",
    log_reading_text: "Raz przeglądam ostatnie tygodnie gry. Potem nowe wiersze dochodzą na bieżąco w trakcie gry.",

    // Time.
    dur_hm: "{} h {} min",
    dur_h: "{} h",
    dur_m: "{} min",
    dur_ms: "{} min {} s",
    dur_s: "{} s",
    weekdays: "pon. wt. śr. czw. pt. sob. niedz.",
    months: "sty lut mar kwi maj cze lip sie wrz paź lis gru",
    date_fmt: "{} {}",
    ..EN
};
