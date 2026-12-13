//! Strings of the game log settings card (ru / en here, other languages in `strings/`).
//! Format strings use `{}` placeholders filled with `fmt1`.

use valtrix_core::config::Language;

macro_rules! strings {
    ($($name:ident: $ru:expr, $en:expr;)*) => {
        pub struct St {
            $(pub $name: &'static str,)*
        }
        pub static RU: St = St { $($name: $ru,)* };
        pub static EN: St = St { $($name: $en,)* };
    };
}

// Other languages: `strings/<code>.rs`, `St { …, ..EN }` (a missing field falls back to English).
mod de;
mod es;
mod fr;
mod pl;
mod pt_br;
mod uk;

pub fn st(lang: Language) -> &'static St {
    match lang {
        Language::Ru => &RU,
        Language::En => &EN,
        Language::Uk => &uk::ST,
        Language::De => &de::ST,
        Language::Fr => &fr::ST,
        Language::Es => &es::ST,
        Language::PtBr => &pt_br::ST,
        Language::Pl => &pl::ST,
    }
}

strings! {
    s_title: "Журнал игры (Client.txt)", "Game log (Client.txt)";
    s_enable: "Читать журнал игры", "Read the game log";
    s_enable_hint: "Нужно для статистики игры на странице «Сводка». Valtrix открывает только текстовый журнал Client.txt и только на чтение: без памяти игры, других файлов и входа в аккаунт. Ничего не отправляется. По умолчанию выключено.",
        "Used by the play statistics on the Dashboard. Valtrix opens only the text log Client.txt, read-only: no game memory, no other files, no login. Nothing is sent anywhere. Off by default.";
    s_path: "Путь к Client.txt", "Client.txt path";
    s_path_auto: "Автоопределение", "Auto-detect";
    s_detect: "Найти", "Detect";
    s_auto: "Авто", "Auto";
    s_found_fmt: "Читается: {}", "Reading: {}";
    s_detected_none: "Client.txt не найден — укажите путь вручную.", "Client.txt not found — enter the path manually.";
    s_missing_fmt: "Файл не найден: {}", "File not found: {}";
}

#[cfg(test)]
mod lang_tests {
    use super::*;

    #[test]
    fn every_language_has_its_own_table() {
        let tables: Vec<*const St> = Language::ALL.iter().map(|l| st(*l) as *const St).collect();
        for (i, l) in Language::ALL.into_iter().enumerate() {
            assert!(!tables[..i].contains(&tables[i]), "{l:?} shares a table");
            if l != Language::En {
                assert_ne!(st(l).s_title, EN.s_title, "{l:?}");
                assert_ne!(st(l).s_enable_hint, EN.s_enable_hint, "{l:?}");
            }
        }
    }

    /// Placeholders must survive translation: `fmt1` fills `{}` by position.
    #[test]
    fn placeholders_match_english() {
        for l in Language::ALL {
            let s = st(l);
            for (en, own) in [(EN.s_found_fmt, s.s_found_fmt), (EN.s_missing_fmt, s.s_missing_fmt)] {
                assert_eq!(en.matches("{}").count(), own.matches("{}").count(), "{l:?}: {own}");
            }
        }
    }
}
