// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! French (Français) game log settings strings. A field left out falls back to English (`..EN`).
// `..EN` stays even when every field is translated: fields added later fall back to English.
#![allow(clippy::needless_update)]

use super::{EN, St};

pub static ST: St = St {
    s_title: "Journal du jeu (Client.txt)",
    s_enable: "Lire le journal du jeu",
    s_enable_hint: "Utilisé par les statistiques de jeu du tableau de bord. Valtrix n’ouvre que le journal texte Client.txt, en lecture seule\u{a0}: ni mémoire du jeu, ni autres fichiers, ni connexion. Rien n’est envoyé. Désactivé par défaut.",
    s_path: "Chemin de Client.txt",
    s_path_auto: "Détection auto",
    s_detect: "Détecter",
    s_auto: "Auto",
    s_found_fmt: "Lecture\u{a0}: {}",
    s_detected_none: "Client.txt introuvable\u{a0}; saisissez le chemin à la main.",
    s_missing_fmt: "Fichier introuvable\u{a0}: {}",
    ..EN
};
