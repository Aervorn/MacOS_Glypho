//! Noms de fichiers sûrs et uniques.

use std::path::{Path, PathBuf};

/// Nom de fichier sans caractère interdit par macOS ou gênant (`/`, `:`, contrôles), sans
/// point ni espace au début ou à la fin, 120 caractères au plus.
pub fn sanitize(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if c == '/' || c == ':' || c == '\\' || c.is_control() { '-' } else { c })
        .collect();
    let trimmed = cleaned.trim().trim_start_matches('.').trim();
    let short: String = trimmed.chars().take(120).collect();
    let short = short.trim().to_string();
    if short.is_empty() {
        "icon".to_string()
    } else {
        short
    }
}

/// Nom de fichier aléatoire (12 chiffres hexadécimaux, sans extension) : les fichiers de `Icons/` ne portent
/// plus le nom de l'icône, pour que plusieurs icônes puissent s'appeler pareil.
pub fn random_stem() -> String {
    uuid::Uuid::new_v4().simple().to_string()[..12].to_string()
}

/// Ce nom de fichier (sans extension) est-il un nom aléatoire de Glypho ?
pub fn is_random_stem(stem: &str) -> bool {
    stem.len() == 12 && stem.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Chemin `dir/<nom aléatoire>.ext` qui n'existe pas encore.
pub fn random_path(dir: &Path, ext: &str) -> PathBuf {
    loop {
        let stem = random_stem();
        let path = dir.join(if ext.is_empty() { stem } else { format!("{stem}.{ext}") });
        if !path.exists() {
            return path;
        }
    }
}

/// Nom de fichier tiré d'une adresse web : dernier segment du chemin, sans la requête et décodé
/// (`…/home%20icon.svg?v=2` → `home icon.svg`). À défaut, le nom du site (`example.com`).
pub fn file_name_from_url(url: &str) -> String {
    let without_scheme = url.split_once("://").map_or(url, |(_, rest)| rest);
    let without_query = without_scheme.split(['?', '#']).next().unwrap_or("");
    let (host, path) = without_query.split_once('/').unwrap_or((without_query, ""));
    let last = path.rsplit('/').find(|s| !s.is_empty()).unwrap_or("");
    let decoded = percent_decode(last);
    if decoded.trim().is_empty() {
        sanitize(host.split('@').next_back().unwrap_or(host))
    } else {
        sanitize(&decoded)
    }
}

/// Adresses web d'un texte collé (une par ligne, ou séparées par des espaces).
pub fn urls_in_text(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|w| w.trim_matches(|c| c == '<' || c == '>' || c == '"' || c == '\''))
        .filter(|w| (w.starts_with("https://") || w.starts_with("http://")) && w.len() > 8)
        .map(str::to_string)
        .collect()
}

/// Décodage `%XX` (UTF-8) ; une séquence invalide est gardée telle quelle.
fn percent_decode(text: &str) -> String {
    let hex = |b: u8| (b as char).to_digit(16).map(|d| d as u8);
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push(h * 16 + l);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Chemin `dir/stem.ext` libre ; sinon `dir/stem 2.ext`, `dir/stem 3.ext`…
/// `taken` permet de refuser des noms supplémentaires (fichiers en cours de création).
pub fn unique_path(dir: &Path, stem: &str, ext: &str, taken: impl Fn(&str) -> bool) -> PathBuf {
    let make = |n: u32| {
        let base = if n == 1 { stem.to_string() } else { format!("{stem} {n}") };
        if ext.is_empty() {
            base
        } else {
            format!("{base}.{ext}")
        }
    };
    let mut n = 1;
    loop {
        let name = make(n);
        let path = dir.join(&name);
        // Comparaison sans la casse : le disque d'un Mac ne distingue pas « A.svg » de « a.svg »
        if !path.exists() && !taken(&name.to_lowercase()) {
            return path;
        }
        n += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_removes_forbidden_characters() {
        assert_eq!(sanitize("a/b:c"), "a-b-c");
        assert_eq!(sanitize("  .hidden "), "hidden");
        assert_eq!(sanitize("..."), "icon");
        assert_eq!(sanitize("Éclair ⚡"), "Éclair ⚡");
    }

    #[test]
    fn file_name_from_url_decodes_the_last_segment() {
        assert_eq!(file_name_from_url("https://example.com/icons/home%20icon.svg?v=2#x"), "home icon.svg");
        assert_eq!(file_name_from_url("https://cdn.site.io/a/b/"), "b");
        assert_eq!(file_name_from_url("https://example.com"), "example.com");
        assert_eq!(file_name_from_url("https://example.com/%C3%A9clair.png"), "éclair.png");
        assert_eq!(file_name_from_url("https://example.com/100%"), "100%");
    }

    #[test]
    fn urls_in_text_keeps_web_addresses() {
        let text = "https://a.com/x.svg\n  <https://b.com/y.png> ftp://c.com/z.ico pas une adresse http://d.org/i.ico";
        assert_eq!(urls_in_text(text), vec!["https://a.com/x.svg", "https://b.com/y.png", "http://d.org/i.ico"]);
        assert!(urls_in_text("<svg></svg>").is_empty());
    }

    #[test]
    fn random_names_are_recognized() {
        let stem = random_stem();
        assert!(is_random_stem(&stem));
        assert_ne!(stem, random_stem());
        assert!(!is_random_stem("VS Code 2"));
        assert!(!is_random_stem("0123456789ag"));
        let dir = tempfile::tempdir().unwrap();
        let path = random_path(dir.path(), "svg");
        assert_eq!(path.extension().unwrap(), "svg");
        assert!(is_random_stem(path.file_stem().unwrap().to_str().unwrap()));
    }

    #[test]
    fn unique_path_adds_a_number() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("star.svg"), "").unwrap();
        let p = unique_path(dir.path(), "star", "svg", |_| false);
        assert_eq!(p.file_name().unwrap(), "star 2.svg");
        let p = unique_path(dir.path(), "star", "svg", |n| n == "star 2.svg");
        assert_eq!(p.file_name().unwrap(), "star 3.svg");
    }
}
