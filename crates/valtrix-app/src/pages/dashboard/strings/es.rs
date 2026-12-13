// 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
//! Spanish (Español) Dashboard strings. A field left out falls back to English (`..EN`).
// `..EN` stays even when every field is translated: fields added later fall back to English.
#![allow(clippy::needless_update)]

use super::{Dt, EN};

pub static DT: Dt = Dt {
    title: "Resumen",
    demo_chip: "datos de demo",
    league_since_fmt: "desde el {}",
    league_since_tip: "El panel y el historial de comercio solo cuentan lo ocurrido desde el inicio de la liga actual (la liga se elige en los ajustes del comprobador de precios).",

    // Log status pill.
    log_live: "Registro del juego conectado",
    log_reading_fmt: "Leyendo registro · {}%",
    log_searching: "Buscando el registro…",
    log_missing: "Registro no encontrado",
    log_failed: "Registro ilegible",

    // Key figures.
    kpi_play_today: "Jugado hoy",
    kpi_week_fmt: "{} esta semana",
    kpi_maps_today: "Mapas hoy",
    kpi_avg_map_fmt: "{} por mapa",
    kpi_no_maps: "Aún no hay mapas hoy",
    kpi_deaths_today: "Muertes hoy",
    kpi_deaths_week_fmt: "{} esta semana",
    kpi_level: "Nivel",
    kpi_level_today_fmt: "+{} hoy",
    kpi_no_character: "Aún no se vio ninguna subida de nivel",
    kpi_checks_week_fmt: "{} esta semana",
    hotkey_ready: "Funciona en el juego",
    hotkey_off: "Atajo no registrado",
    hotkey_disabled: "Comprobación de precios desactivada",

    // Play time chart.
    activity_title: "Tiempo de juego",
    activity_hint: "14 días",
    tip_sessions_fmt: "Sesiones: {}",
    tip_maps_fmt: "Mapas: {}",
    tip_deaths_fmt: "Muertes: {}",
    tip_levels_fmt: "Niveles: +{}",
    no_play: "No jugaste",

    // Time split.
    split_title: "En qué se va el tiempo",
    split_hint: "7 días",
    split_empty: "Aún no hay tiempo de juego esta semana",
    kind_map: "Mapas",
    kind_campaign: "Campaña",
    kind_town: "Ciudad y guarida",
    kind_other: "Otros",

    // Character.
    char_title: "Personaje",
    char_empty: "El nivel de tu personaje aparecerá aquí tras la próxima subida de nivel en el juego.",
    char_deaths_fmt: "{} muertes",
    level_fmt: "Nivel {}",

    // Recent areas.
    maps_title: "Mapas",
    maps_runs: "veces",
    maps_avg: "promedio",
    maps_deaths: "muertes",
    maps_empty: "Aún no hay mapas esta semana",
    sessions_title: "Sesiones",
    sessions_empty: "Las sesiones aparecerán aquí cuando juegues.",
    areas_title: "Zonas recientes",
    areas_empty: "Las zonas aparecen aquí mientras juegas.",
    area_level_fmt: "nv. {}",
    now_in: "Ahora en",
    last_in: "Última zona",

    // Market.
    market_title: "Mercado",
    market_movers: "Mayores cambios · 7 días",
    market_pinned: "Fijados · 7 días",
    market_empty: "Aún no hay precios",
    divine_in_ex_fmt: "1 divino = {} exaltados",

    // Price checks.
    checks_title: "Consultas de precio",
    checks_empty_fmt: "Pasa el cursor sobre un objeto en el juego y pulsa {}.",
    checks_best: "Top de la semana",
    checks_today_fmt: "{} hoy",

    // Trades.

    // Build.
    build_title: "Build",
    build_empty: "Importa un código de Path of Building para ver aquí la clase, el daño y las defensas.",
    build_life: "Vida",
    build_es: "Escudo de energía",
    build_dps: "DPS",

    // Log card (reading off / not found).
    log_card_title: "Tu tiempo de juego, mapas y niveles",
    log_card_text: "Valtrix puede leer el propio registro del juego, Client.txt. Solo se lee, se queda en este PC y no se envía nada. El resumen muestra entonces el tiempo de juego por día, el tiempo en mapas frente a la ciudad, las muertes, las subidas de nivel y tu zona actual.",
    log_enable: "Activar lectura del registro",
    log_settings: "Ajustes",
    log_missing_title: "Client.txt no encontrado",
    log_missing_text: "Valtrix buscó en tus bibliotecas de Steam y en la carpeta del cliente independiente. Indica la ruta de Client.txt en Ajustes.",
    log_failed_title: "No se puede leer Client.txt",
    log_reading_title: "Leyendo el registro del juego…",
    log_reading_text: "Se recorren una vez las últimas semanas de juego. Después, las líneas nuevas se recogen mientras juegas.",

    // Time.
    dur_hm: "{} h {} min",
    dur_h: "{} h",
    dur_m: "{} min",
    dur_ms: "{} min {} s",
    dur_s: "{} s",
    weekdays: "lun mar mié jue vie sáb dom",
    months: "ene feb mar abr may jun jul ago sept oct nov dic",
    date_fmt: "{} {}",
    ..EN
};
