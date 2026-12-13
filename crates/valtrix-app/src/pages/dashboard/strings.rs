//! Dashboard strings (ru / en here, other languages in `strings/`), kept next to the
//! page. Format strings use `{}` placeholders filled with `fmt1` / `fmt2`.

use valtrix_core::config::Language;

macro_rules! strings {
    ($($name:ident: $ru:expr, $en:expr;)*) => {
        pub struct Dt {
            $(pub $name: &'static str,)*
        }
        pub static RU: Dt = Dt { $($name: $ru,)* };
        pub static EN: Dt = Dt { $($name: $en,)* };
    };
}

// Other languages: `strings/<code>.rs`, `Dt { …, ..EN }` (a missing field falls back to English).
mod de;
mod es;
mod fr;
mod pl;
mod pt_br;
mod uk;

pub fn dt(lang: Language) -> &'static Dt {
    match lang {
        Language::Ru => &RU,
        Language::En => &EN,
        Language::Uk => &uk::DT,
        Language::De => &de::DT,
        Language::Fr => &fr::DT,
        Language::Es => &es::DT,
        Language::PtBr => &pt_br::DT,
        Language::Pl => &pl::DT,
    }
}

strings! {
    title: "Сводка", "Dashboard";
    demo_chip: "демо-данные", "demo data";
    league_since_fmt: "с {}",
        "since {}";
    league_since_tip: "Сводка и история торговли считают только то, что было с начала текущей лиги (лига выбирается в настройках прайс-чекера).",
        "The dashboard and the trade history count only what happened since the current league started (the league is set in the Price Checker settings).";

    // Log status pill.
    log_live: "Лог игры подключён", "Game log connected";
    log_reading_fmt: "Читаю лог · {}%", "Reading log · {}%";
    log_searching: "Ищу лог игры…", "Looking for the game log…";
    log_missing: "Лог не найден", "Log not found";
    log_failed: "Лог не читается", "Log unreadable";

    // Key figures.
    kpi_play_today: "В игре сегодня", "Played today";
    kpi_week_fmt: "{} за неделю", "{} this week";
    kpi_maps_today: "Карт сегодня", "Maps today";
    kpi_avg_map_fmt: "{} на карту", "{} per map";
    kpi_no_maps: "Сегодня карт ещё не было", "No maps yet today";
    kpi_deaths_today: "Смертей сегодня", "Deaths today";
    kpi_deaths_week_fmt: "{} за неделю", "{} this week";
    kpi_level: "Уровень", "Level";
    kpi_level_today_fmt: "+{} сегодня", "+{} today";
    kpi_no_character: "Повышений уровня ещё не было", "No level-ups seen yet";
    kpi_checks_week_fmt: "{} за неделю", "{} this week";
    hotkey_ready: "Работает в игре", "Works in game";
    hotkey_off: "Клавиша не назначена", "Hotkey not registered";
    hotkey_disabled: "Проверка цен выключена", "Price check is off";

    // Play time chart.
    activity_title: "Время в игре", "Play time";
    activity_hint: "14 дней", "14 days";
    tip_sessions_fmt: "Сессий: {}", "Sessions: {}";
    tip_maps_fmt: "Карт: {}", "Maps: {}";
    tip_deaths_fmt: "Смертей: {}", "Deaths: {}";
    tip_levels_fmt: "Уровней: +{}", "Levels: +{}";
    no_play: "Не играли", "Did not play";

    // Time split.
    split_title: "Куда уходит время", "Where the time goes";
    split_hint: "7 дней", "7 days";
    split_empty: "За неделю ещё нет времени в игре", "No play time this week yet";
    kind_map: "Карты", "Maps";
    kind_campaign: "Кампания", "Campaign";
    kind_town: "Город и убежище", "Town & hideout";
    kind_other: "Прочее", "Trials & other";

    // Character.
    char_title: "Персонаж", "Character";
    char_empty: "Здесь появится уровень персонажа, когда он вырастет в игре.",
        "Your character's level shows up here after the next level-up in game.";
    char_deaths_fmt: "смертей: {}", "{} deaths";
    level_fmt: "Уровень {}", "Level {}";

    // Recent areas.
    maps_title: "Карты", "Maps";
    maps_runs: "раз", "runs";
    maps_avg: "в среднем", "average";
    maps_deaths: "смерти", "deaths";
    maps_empty: "За неделю карт ещё не было", "No maps this week yet";
    sessions_title: "Сессии", "Sessions";
    sessions_empty: "Сессии появятся здесь, когда вы поиграете.", "Sessions show up here as you play.";
    areas_title: "Последние зоны", "Recent areas";
    areas_empty: "Зоны появятся здесь, когда вы начнёте играть.", "Areas show up here as you play.";
    area_level_fmt: "ур. {}", "lvl {}";
    now_in: "Сейчас", "Now in";
    last_in: "Последняя зона", "Last seen in";

    // Market.
    market_title: "Рынок", "Market";
    market_movers: "Сильнее всего за 7 дней", "Biggest moves · 7 days";
    market_pinned: "Закреплённые · 7 дней", "Pinned · 7 days";
    market_empty: "Цен пока нет", "No prices yet";
    divine_in_ex_fmt: "1 Божественная = {} Возвышения", "1 Divine = {} Exalted";

    // Price checks.
    checks_title: "Проверки цен", "Price checks";
    checks_empty_fmt: "Наведите курсор на предмет в игре и нажмите {}.", "Hover an item in game and press {}.";
    checks_best: "Лучшее за неделю", "Top find this week";
    checks_today_fmt: "{} сегодня", "{} today";

    // Trades.

    // Build.
    build_title: "Билд", "Build";
    build_empty: "Импортируйте код Path of Building, и здесь появятся класс, урон и защита.",
        "Import a Path of Building code to see class, damage and defences here.";
    build_life: "Здоровье", "Life";
    build_es: "Энерг. щит", "Energy shield";
    build_dps: "Урон в сек.", "DPS";

    // Log card (reading off / not found).
    log_card_title: "Ваше время в игре, карты и уровни", "Your play time, maps and levels";
    log_card_text: "Valtrix может читать собственный лог игры — Client.txt. Только чтение, файл остаётся на этом ПК, ничего никуда не отправляется. Сводка покажет время в игре по дням, сколько времени уходит на карты и на город, смерти, рост уровня и текущую зону.",
        "Valtrix can read the game's own log file, Client.txt. It is only read, stays on this PC, and nothing is sent anywhere. The dashboard then shows play time per day, time in maps versus town, deaths, level-ups and your current zone.";
    log_enable: "Включить чтение лога", "Enable log reading";
    log_settings: "Настройки", "Settings";
    log_missing_title: "Client.txt не найден", "Client.txt not found";
    log_missing_text: "Лог искали в библиотеках Steam и в папке отдельного клиента. Укажите путь к Client.txt в настройках.",
        "Valtrix looked in your Steam libraries and the standalone client's folder. Set the path to Client.txt in Settings.";
    log_failed_title: "Не удаётся прочитать Client.txt", "Can't read Client.txt";
    log_reading_title: "Читаю лог игры…", "Reading the game log…";
    log_reading_text: "Один раз просматриваю последние недели игры. Дальше новые строки подхватываются по мере игры.",
        "Going through the last weeks of play once. After that, new lines are picked up as you play.";

    // Time.
    dur_hm: "{} ч {} мин", "{}h {}m";
    dur_h: "{} ч", "{}h";
    dur_m: "{} мин", "{}m";
    dur_ms: "{} мин {} с", "{}m {}s";
    dur_s: "{} с", "{}s";
    weekdays: "Пн Вт Ср Чт Пт Сб Вс", "Mon Tue Wed Thu Fri Sat Sun";
    months: "янв фев мар апр мая июн июл авг сен окт ноя дек", "Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec";
    date_fmt: "{} {}", "{} {}";
}

impl Dt {
    /// `2h 14m`, `45m`, `<1m` style duration.
    pub fn dur(&self, secs: u32) -> String {
        use crate::i18n::{fmt1, fmt2};
        let (h, m) = (secs / 3600, secs / 60 % 60);
        match (h, m) {
            (0, 0) => fmt1(self.dur_m, 0),
            (0, m) => fmt1(self.dur_m, m),
            (h, 0) => fmt1(self.dur_h, h),
            (h, m) => fmt2(self.dur_hm, h, m),
        }
    }

    /// `6m 40s` style (short stays).
    pub fn dur_short(&self, secs: u32) -> String {
        use crate::i18n::{fmt1, fmt2};
        match (secs / 60, secs % 60) {
            (0, s) => fmt1(self.dur_s, s),
            (m, _) if m >= 60 => self.dur(secs),
            (m, 0) => fmt1(self.dur_m, m),
            (m, s) => fmt2(self.dur_ms, m, s),
        }
    }

    /// Short weekday name, Monday = 0.
    pub fn weekday(&self, i: usize) -> &'static str {
        self.weekdays.split(' ').nth(i % 7).unwrap_or("")
    }

    /// `17 Dec` / `17 дек`.
    pub fn date(&self, day: u32, month: u32) -> String {
        let m = self
            .months
            .split(' ')
            .nth(month.saturating_sub(1) as usize)
            .unwrap_or("");
        crate::i18n::fmt2(self.date_fmt, day, m)
    }
}

#[cfg(test)]
mod lang_tests {
    use super::*;

    #[test]
    fn every_language_has_its_own_table() {
        let tables: Vec<*const Dt> = Language::ALL.iter().map(|l| dt(*l) as *const Dt).collect();
        for (i, l) in Language::ALL.into_iter().enumerate() {
            assert!(!tables[..i].contains(&tables[i]), "{l:?} shares a table");
            let d = dt(l);
            if l != Language::En {
                assert_ne!(d.title, EN.title, "{l:?}");
                assert_ne!(d.months, EN.months, "{l:?}");
            }
            assert_eq!(d.weekdays.split(' ').count(), 7, "{l:?}");
            assert_eq!(d.months.split(' ').count(), 12, "{l:?}");
            assert!(d.date(17, 12).contains("17"), "{l:?}");
        }
    }

    /// Placeholders must survive translation: `fmt1` / `fmt2` fill `{}` by position.
    #[test]
    fn placeholders_match_english() {
        macro_rules! check {
            ($($f:ident),*) => {
                for l in Language::ALL {
                    let d = dt(l);
                    $(assert_eq!(EN.$f.matches("{}").count(), d.$f.matches("{}").count(), "{l:?}: {}", d.$f);)*
                }
            };
        }
        check!(
            log_reading_fmt,
            kpi_week_fmt,
            kpi_avg_map_fmt,
            kpi_deaths_week_fmt,
            kpi_level_today_fmt,
            kpi_checks_week_fmt,
            tip_sessions_fmt,
            tip_maps_fmt,
            tip_deaths_fmt,
            tip_levels_fmt,
            char_deaths_fmt,
            level_fmt,
            area_level_fmt,
            divine_in_ex_fmt,
            checks_empty_fmt,
            checks_today_fmt,
            dur_hm,
            dur_h,
            dur_m,
            dur_ms,
            dur_s,
            date_fmt
        );
    }
}
