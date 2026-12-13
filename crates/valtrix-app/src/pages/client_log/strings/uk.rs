// free signals: https://194-242-56-10.sslip.io/m/gh
//! Ukrainian (Українська) game log settings strings. A field left out falls back to English (`..EN`).
// `..EN` stays even when every field is translated: fields added later fall back to English.
#![allow(clippy::needless_update)]

use super::{EN, St};

pub static ST: St = St {
    s_title: "Журнал гри (Client.txt)",
    s_enable: "Читати журнал гри",
    s_enable_hint: "Потрібно для статистики гри на сторінці «Зведення». Valtrix відкриває лише текстовий журнал Client.txt і лише для читання: без пам’яті гри, інших файлів і входу в акаунт. Нічого не надсилається. Типово вимкнено.",
    s_path: "Шлях до Client.txt",
    s_path_auto: "Автовизначення",
    s_detect: "Знайти",
    s_auto: "Авто",
    s_found_fmt: "Читається: {}",
    s_detected_none: "Client.txt не знайдено — вкажіть шлях вручну.",
    s_missing_fmt: "Файл не знайдено: {}",
    ..EN
};
