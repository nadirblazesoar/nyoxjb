// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! German (Deutsch) game log settings strings. A field left out falls back to English (`..EN`).
// `..EN` stays even when every field is translated: fields added later fall back to English.
#![allow(clippy::needless_update)]

use super::{EN, St};

pub static ST: St = St {
    s_title: "Spiel-Log (Client.txt)",
    s_enable: "Spiel-Log lesen",
    s_enable_hint: "Für die Spielstatistik in der Übersicht. Valtrix öffnet nur das Text-Log Client.txt, nur lesend: kein Spielspeicher, keine anderen Dateien, kein Login. Nichts wird gesendet. Standardmäßig aus.",
    s_path: "Pfad zu Client.txt",
    s_path_auto: "Automatisch erkennen",
    s_detect: "Suchen",
    s_auto: "Auto",
    s_found_fmt: "Gelesen wird: {}",
    s_detected_none: "Client.txt nicht gefunden — gib den Pfad manuell ein.",
    s_missing_fmt: "Datei nicht gefunden: {}",
    ..EN
};
