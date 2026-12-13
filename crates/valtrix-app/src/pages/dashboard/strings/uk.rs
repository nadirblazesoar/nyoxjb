// 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
//! Ukrainian (Українська) Dashboard strings. A field left out falls back to English (`..EN`).
// `..EN` stays even when every field is translated: fields added later fall back to English.
#![allow(clippy::needless_update)]

use super::{Dt, EN};

pub static DT: Dt = Dt {
    title: "Зведення",
    demo_chip: "демодані",
    league_since_fmt: "з {}",
    league_since_tip: "Зведення та історія торгівлі рахують лише те, що було з початку поточної ліги (лігу вибирають у налаштуваннях прайс-чекера).",

    // Log status pill.
    log_live: "Журнал гри підключено",
    log_reading_fmt: "Читаю журнал · {}%",
    log_searching: "Шукаю журнал гри…",
    log_missing: "Журнал не знайдено",
    log_failed: "Журнал не читається",

    // Key figures.
    kpi_play_today: "У грі сьогодні",
    kpi_week_fmt: "{} за тиждень",
    kpi_maps_today: "Мап сьогодні",
    kpi_avg_map_fmt: "{} на мапу",
    kpi_no_maps: "Сьогодні мап ще не було",
    kpi_deaths_today: "Смертей сьогодні",
    kpi_deaths_week_fmt: "{} за тиждень",
    kpi_level: "Рівень",
    kpi_level_today_fmt: "+{} сьогодні",
    kpi_no_character: "Підвищень рівня ще не було",
    kpi_checks_week_fmt: "{} за тиждень",
    hotkey_ready: "Працює в грі",
    hotkey_off: "Клавішу не призначено",
    hotkey_disabled: "Перевірку цін вимкнено",

    // Play time chart.
    activity_title: "Час у грі",
    activity_hint: "14 днів",
    tip_sessions_fmt: "Сесій: {}",
    tip_maps_fmt: "Мап: {}",
    tip_deaths_fmt: "Смертей: {}",
    tip_levels_fmt: "Рівнів: +{}",
    no_play: "Не грали",

    // Time split.
    split_title: "Куди йде час",
    split_hint: "7 днів",
    split_empty: "За тиждень ще немає часу в грі",
    kind_map: "Мапи",
    kind_campaign: "Кампанія",
    kind_town: "Місто й сховок",
    kind_other: "Інше",

    // Character.
    char_title: "Персонаж",
    char_empty: "Тут з’явиться рівень персонажа, коли він зросте в грі.",
    char_deaths_fmt: "смертей: {}",
    level_fmt: "Рівень {}",

    // Recent areas.
    maps_title: "Карти",
    maps_runs: "разів",
    maps_avg: "у середньому",
    maps_deaths: "смерті",
    maps_empty: "Цього тижня карт ще не було",
    sessions_title: "Сесії",
    sessions_empty: "Сесії з’являться тут, коли ви пограєте.",
    areas_title: "Останні зони",
    areas_empty: "Зони з’являться тут, коли ви почнете грати.",
    area_level_fmt: "рів. {}",
    now_in: "Зараз",
    last_in: "Остання зона",

    // Market.
    market_title: "Ринок",
    market_movers: "Найбільші зміни · 7 днів",
    market_pinned: "Закріплені · 7 днів",
    market_empty: "Цін поки немає",
    divine_in_ex_fmt: "1 Divine = {} Exalted",

    // Price checks.
    checks_title: "Перевірки цін",
    checks_empty_fmt: "Наведіть курсор на предмет у грі й натисніть {}.",
    checks_best: "Найкраще за тиждень",
    checks_today_fmt: "{} сьогодні",

    // Trades.

    // Build.
    build_title: "Білд",
    build_empty: "Імпортуйте код Path of Building, і тут з’являться клас, шкода й захист.",
    build_life: "Здоров’я",
    build_es: "Енерг. щит",
    build_dps: "DPS",

    // Log card (reading off / not found).
    log_card_title: "Ваш час у грі, мапи й рівні",
    log_card_text: "Valtrix може читати власний журнал гри — Client.txt. Лише читання, файл залишається на цьому ПК, нічого нікуди не надсилається. Зведення покаже час у грі за днями, скільки часу йде на мапи й на місто, смерті, зростання рівня та поточну зону.",
    log_enable: "Увімкнути читання журналу",
    log_settings: "Налаштування",
    log_missing_title: "Client.txt не знайдено",
    log_missing_text: "Журнал шукали в бібліотеках Steam і в теці окремого клієнта. Вкажіть шлях до Client.txt у налаштуваннях.",
    log_failed_title: "Не вдається прочитати Client.txt",
    log_reading_title: "Читаю журнал гри…",
    log_reading_text: "Один раз переглядаю останні тижні гри. Далі нові рядки підхоплюються під час гри.",

    // Time.
    dur_hm: "{} год {} хв",
    dur_h: "{} год",
    dur_m: "{} хв",
    dur_ms: "{} хв {} с",
    dur_s: "{} с",
    weekdays: "Пн Вт Ср Чт Пт Сб Нд",
    months: "січ лют бер квіт трав черв лип серп вер жовт лист груд",
    date_fmt: "{} {}",
    ..EN
};
