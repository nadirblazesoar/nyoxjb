// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! Polish (Polski) game log settings strings. A field left out falls back to English (`..EN`).
// `..EN` stays even when every field is translated: fields added later fall back to English.
#![allow(clippy::needless_update)]

use super::{EN, St};

pub static ST: St = St {
    s_title: "Dziennik gry (Client.txt)",
    s_enable: "Czytaj dziennik gry",
    s_enable_hint: "Potrzebne do statystyk gry na Pulpicie. Valtrix otwiera tylko tekstowy dziennik Client.txt, tylko do odczytu: bez pamięci gry, innych plików i logowania. Nic nie jest wysyłane. Domyślnie wyłączone.",
    s_path: "Ścieżka do Client.txt",
    s_path_auto: "Wykryj automatycznie",
    s_detect: "Wykryj",
    s_auto: "Auto",
    s_found_fmt: "Odczyt: {}",
    s_detected_none: "Nie znaleziono Client.txt — podaj ścieżkę ręcznie.",
    s_missing_fmt: "Nie znaleziono pliku: {}",
    ..EN
};
