// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! Portuguese, Brazil (Português (Brasil)) Dashboard strings. A field left out falls back to English (`..EN`).
// `..EN` stays even when every field is translated: fields added later fall back to English.
#![allow(clippy::needless_update)]

use super::{Dt, EN};

pub static DT: Dt = Dt {
    title: "Painel",
    demo_chip: "dados de demo",
    league_since_fmt: "desde {}",
    league_since_tip: "O painel e o histórico de trocas contam só o que aconteceu desde o início da liga atual (a liga é escolhida nas configurações do verificador de preços).",

    // Log status pill.
    log_live: "Log do jogo conectado",
    log_reading_fmt: "Lendo o log · {}%",
    log_searching: "Procurando o log do jogo…",
    log_missing: "Log não encontrado",
    log_failed: "Log ilegível",

    // Key figures.
    kpi_play_today: "Jogado hoje",
    kpi_week_fmt: "{} nesta semana",
    kpi_maps_today: "Mapas hoje",
    kpi_avg_map_fmt: "{} por mapa",
    kpi_no_maps: "Nenhum mapa hoje ainda",
    kpi_deaths_today: "Mortes hoje",
    kpi_deaths_week_fmt: "{} nesta semana",
    kpi_level: "Nível",
    kpi_level_today_fmt: "+{} hoje",
    kpi_no_character: "Nenhum aumento de nível visto",
    kpi_checks_week_fmt: "{} nesta semana",
    hotkey_ready: "Funciona no jogo",
    hotkey_off: "Atalho não registrado",
    hotkey_disabled: "Verificação de preço desligada",

    // Play time chart.
    activity_title: "Tempo de jogo",
    activity_hint: "14 dias",
    tip_sessions_fmt: "Sessões: {}",
    tip_maps_fmt: "Mapas: {}",
    tip_deaths_fmt: "Mortes: {}",
    tip_levels_fmt: "Níveis: +{}",
    no_play: "Não jogou",

    // Time split.
    split_title: "Para onde vai o tempo",
    split_hint: "7 dias",
    split_empty: "Ainda sem tempo de jogo nesta semana",
    kind_map: "Mapas",
    kind_campaign: "Campanha",
    kind_town: "Cidade e esconderijo",
    kind_other: "Outros",

    // Character.
    char_title: "Personagem",
    char_empty: "O nível do seu personagem aparece aqui depois do próximo aumento de nível no jogo.",
    char_deaths_fmt: "{} mortes",
    level_fmt: "Nível {}",

    // Recent areas.
    maps_title: "Mapas",
    maps_runs: "vezes",
    maps_avg: "em média",
    maps_deaths: "mortes",
    maps_empty: "Ainda não há mapas esta semana",
    sessions_title: "Sessões",
    sessions_empty: "As sessões aparecem aqui conforme você joga.",
    areas_title: "Áreas recentes",
    areas_empty: "As áreas aparecem aqui conforme você joga.",
    area_level_fmt: "nv. {}",
    now_in: "Agora em",
    last_in: "Última área",

    // Market.
    market_title: "Mercado",
    market_movers: "Maiores variações · 7 dias",
    market_pinned: "Fixados · 7 dias",
    market_empty: "Ainda sem preços",
    divine_in_ex_fmt: "1 Divino = {} Exaltados",

    // Price checks.
    checks_title: "Preços checados",
    checks_empty_fmt: "Passe o cursor sobre um item no jogo e pressione {}.",
    checks_best: "Top da semana",
    checks_today_fmt: "{} hoje",

    // Trades.

    // Build.
    build_title: "Build",
    build_empty: "Importe um código do Path of Building para ver aqui a classe, o dano e as defesas.",
    build_life: "Vida",
    build_es: "Escudo de energia",
    build_dps: "DPS",

    // Log card (reading off / not found).
    log_card_title: "Seu tempo de jogo, mapas e níveis",
    log_card_text: "O Valtrix pode ler o próprio log do jogo, Client.txt. Ele só é lido, fica neste PC e nada é enviado. O painel então mostra o tempo de jogo por dia, o tempo em mapas versus na cidade, mortes, aumentos de nível e a sua área atual.",
    log_enable: "Ativar leitura do log",
    log_settings: "Ajustes",
    log_missing_title: "Client.txt não encontrado",
    log_missing_text: "O Valtrix procurou nas suas bibliotecas da Steam e na pasta do cliente standalone. Defina o caminho do Client.txt nos Ajustes.",
    log_failed_title: "Não foi possível ler o Client.txt",
    log_reading_title: "Lendo o log do jogo…",
    log_reading_text: "As últimas semanas de jogo são lidas uma vez. Depois, as linhas novas entram conforme você joga.",

    // Time.
    dur_hm: "{} h {} min",
    dur_h: "{} h",
    dur_m: "{} min",
    dur_ms: "{} min {} s",
    dur_s: "{} s",
    weekdays: "seg ter qua qui sex sáb dom",
    months: "jan fev mar abr mai jun jul ago set out nov dez",
    date_fmt: "{} {}",
    ..EN
};
