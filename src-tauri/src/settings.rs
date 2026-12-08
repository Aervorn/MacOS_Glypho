//! Réglages de l'app, dans `~/Library/Application Support/io.github.aervorn.glypho/settings.json`.
//!
//! Ils sont propres au Mac (la bibliothèque, elle, peut être partagée par iCloud Drive).

use std::path::Path;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Dossier de la bibliothèque.
    pub library_path: Option<String>,
    /// "fr" ou "en" ; absent tant que l'utilisateur n'a pas choisi (langue du système).
    pub language: Option<String>,
    /// Recherche rapide coupée dans les réglages (active par défaut).
    pub quick_disabled: bool,
    /// Raccourci global de la recherche rapide ; absent : celui par défaut.
    pub quick_shortcut: Option<String>,
    /// Nom de la touche tel qu'il est gravé sur le clavier (« A » en AZERTY pour `KeyQ`).
    pub quick_key_label: String,
    /// Réglages de l'interface (thème, vignettes, export…), au format choisi par elle.
    pub prefs: serde_json::Value,
}

const FILE: &str = "settings.json";

impl Settings {
    pub fn load(dir: &Path) -> Settings {
        std::fs::read(dir.join(FILE)).ok().and_then(|data| serde_json::from_slice(&data).ok()).unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        let tmp = dir.join(format!("{FILE}.tmp"));
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(tmp, dir.join(FILE))
    }
}

/// Langue du système, ramenée à "fr" ou "en" (pour les menus avant le premier choix).
pub fn system_language() -> String {
    let output = std::process::Command::new("defaults").args(["read", "-g", "AppleLanguages"]).output();
    let first = output.ok().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    // Sortie de la forme : ( "fr-FR", "en-FR" )
    let first = first.split('"').nth(1).unwrap_or("en").to_lowercase();
    if first.starts_with("fr") { "fr" } else { "en" }.to_string()
}
