// free signals: https://194-242-56-10.sslip.io/m/gh
//! Portuguese, Brazil (Português (Brasil)) game log settings strings. A field left out falls back to English (`..EN`).
// `..EN` stays even when every field is translated: fields added later fall back to English.
#![allow(clippy::needless_update)]

use super::{EN, St};

pub static ST: St = St {
    s_title: "Log do jogo (Client.txt)",
    s_enable: "Ler o log do jogo",
    s_enable_hint: "Usado pelas estatísticas de jogo do Painel. O Valtrix abre só o log de texto Client.txt, em modo leitura: sem memória do jogo, sem outros arquivos, sem login. Nada é enviado. Desligado por padrão.",
    s_path: "Caminho do Client.txt",
    s_path_auto: "Detectar automaticamente",
    s_detect: "Detectar",
    s_auto: "Auto",
    s_found_fmt: "Lendo: {}",
    s_detected_none: "Client.txt não encontrado; digite o caminho manualmente.",
    s_missing_fmt: "Arquivo não encontrado: {}",
    ..EN
};
