// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! Spanish (Español) game log settings strings. A field left out falls back to English (`..EN`).
// `..EN` stays even when every field is translated: fields added later fall back to English.
#![allow(clippy::needless_update)]

use super::{EN, St};

pub static ST: St = St {
    s_title: "Registro del juego (Client.txt)",
    s_enable: "Leer el registro del juego",
    s_enable_hint: "Lo usan las estadísticas de juego del Resumen. Valtrix solo abre el registro de texto Client.txt, en solo lectura: ni memoria del juego, ni otros archivos, ni inicio de sesión. No se envía nada. Desactivado por defecto.",
    s_path: "Ruta de Client.txt",
    s_path_auto: "Detección automática",
    s_detect: "Detectar",
    s_auto: "Auto",
    s_found_fmt: "Leyendo: {}",
    s_detected_none: "Client.txt no encontrado; escribe la ruta a mano.",
    s_missing_fmt: "Archivo no encontrado: {}",
    ..EN
};
