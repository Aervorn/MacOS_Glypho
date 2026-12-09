//! Favicons : retrouver l'adresse de l'icône d'un site à partir de sa page d'accueil. Le réseau est dans
//! `src-tauri` ; ici, seulement la lecture des adresses saisies et des liens `<link rel="icon">` (testé).

use url::Url;

/// Une adresse où chercher l'icône, avec son rang (plus grand = meilleur).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub url: String,
    pub score: u32,
}

/// Adresse de site saisie par l'utilisateur (« github.com », « https://github.com/Aervorn »…) → adresse
/// complète. `None` si ce n'est pas une adresse web.
pub fn normalize_site(input: &str) -> Option<String> {
    let trimmed = input.trim().trim_matches(|c| c == '<' || c == '>' || c == '"' || c == '\'' || c == ',');
    if trimmed.is_empty() || trimmed.contains(char::is_whitespace) {
        return None;
    }
    let with_scheme = if trimmed.contains("://") { trimmed.to_string() } else { format!("https://{trimmed}") };
    let url = Url::parse(&with_scheme).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let host = url.host_str()?;
    // « localhost » n'a pas de favicon à télécharger ; un nom sans point n'est pas un site
    host.contains('.').then(|| url.to_string())
}

/// Sites d'un texte (un par ligne, ou séparés par des espaces ou des virgules), sans doublon.
pub fn sites_in_text(text: &str) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    text.split(|c: char| c.is_whitespace() || c == ',' || c == ';')
        .filter_map(normalize_site)
        .filter(|site| seen.insert(site.clone()))
        .collect()
}

/// Nom proposé pour l'icône : le nom du site, sans « www. » (`github.com`).
pub fn site_name(site: &str) -> String {
    let host = Url::parse(site).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_else(|| site.to_string());
    host.strip_prefix("www.").map(str::to_string).unwrap_or(host)
}

/// Attributs d'une balise (`name="value"`), noms en minuscules.
fn attributes(tag: &str) -> Vec<(String, String)> {
    let chars: Vec<char> = tag.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        while i < chars.len() && (chars[i].is_whitespace() || chars[i] == '/') {
            i += 1;
        }
        let start = i;
        while i < chars.len() && !chars[i].is_whitespace() && chars[i] != '=' && chars[i] != '/' {
            i += 1;
        }
        if start == i {
            i += 1;
            continue;
        }
        let name: String = chars[start..i].iter().collect::<String>().to_lowercase();
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        let mut value = String::new();
        if i < chars.len() && chars[i] == '=' {
            i += 1;
            while i < chars.len() && chars[i].is_whitespace() {
                i += 1;
            }
            if i < chars.len() && (chars[i] == '"' || chars[i] == '\'') {
                let quote = chars[i];
                i += 1;
                while i < chars.len() && chars[i] != quote {
                    value.push(chars[i]);
                    i += 1;
                }
                i += 1;
            } else {
                while i < chars.len() && !chars[i].is_whitespace() {
                    value.push(chars[i]);
                    i += 1;
                }
            }
        }
        out.push((name, value));
    }
    out
}

/// Contenu des balises `<link …>` de la page (la fin d'une balise est le premier `>` hors guillemets).
fn link_tags(html: &str) -> Vec<&str> {
    let lower = html.to_ascii_lowercase();
    let mut tags = Vec::new();
    let mut from = 0;
    while let Some(found) = lower[from..].find("<link") {
        let start = from + found + 5;
        // « <linkx » n'est pas une balise link
        if !html[start..].starts_with(|c: char| c.is_whitespace() || c == '/') {
            from = start;
            continue;
        }
        let mut quote: Option<char> = None;
        let mut end = html.len();
        for (offset, c) in html[start..].char_indices() {
            match quote {
                Some(q) if c == q => quote = None,
                Some(_) => {}
                None if c == '"' || c == '\'' => quote = Some(c),
                None if c == '>' => {
                    end = start + offset;
                    break;
                }
                None => {}
            }
        }
        tags.push(&html[start..end]);
        from = end;
    }
    tags
}

/// Plus grand côté annoncé par `sizes="16x16 32x32"` (« any » : une image vectorielle, sans limite).
fn declared_size(sizes: &str) -> Option<u32> {
    if sizes.trim().eq_ignore_ascii_case("any") {
        return Some(1024);
    }
    sizes
        .split_whitespace()
        .filter_map(|s| s.to_ascii_lowercase().split_once('x').and_then(|(w, h)| Some(w.parse::<u32>().ok()?.max(h.parse::<u32>().ok()?))))
        .max()
}

/// Adresses possibles de l'icône du site dont la page est `page`, de la meilleure à la moins bonne : les liens
/// de la page (SVG d'abord, puis la plus grande taille annoncée), puis `/apple-touch-icon.png` et
/// `/favicon.ico` à la racine du site.
pub fn candidates(html: &str, page: &str) -> Vec<Candidate> {
    let Ok(base) = Url::parse(page) else { return Vec::new() };
    let mut found: Vec<Candidate> = Vec::new();
    for tag in link_tags(html) {
        let attrs = attributes(tag);
        let get = |name: &str| attrs.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str()).unwrap_or("");
        let rel = get("rel").to_ascii_lowercase();
        let rels: Vec<&str> = rel.split_whitespace().collect();
        let touch = rels.iter().any(|r| r.starts_with("apple-touch-icon"));
        if !touch && !rels.contains(&"icon") {
            continue;
        }
        let href = get("href").trim();
        // Une image intégrée à la page (data:) n'est pas téléchargeable
        if href.is_empty() || href.starts_with("data:") {
            continue;
        }
        let Ok(url) = base.join(href) else { continue };
        if !matches!(url.scheme(), "http" | "https") {
            continue;
        }
        let path = url.path().to_ascii_lowercase();
        let vector = get("type").contains("svg") || path.ends_with(".svg");
        let size = declared_size(get("sizes")).unwrap_or(if touch { 180 } else if path.ends_with(".ico") { 48 } else { 32 });
        let mut score = if vector { 10_000 } else { size };
        // Variante pour l'apparence sombre : la version par défaut passe avant
        if get("media").to_ascii_lowercase().contains("dark") {
            score = score.min(1);
        }
        found.push(Candidate { url: url.to_string(), score });
    }
    for (path, score) in [("/apple-touch-icon.png", 2), ("/favicon.ico", 1)] {
        if let Ok(url) = base.join(path) {
            found.push(Candidate { url: url.to_string(), score });
        }
    }
    // Sans doublon (le meilleur rang est gardé), du meilleur au moins bon ; à rang égal, l'ordre de la page
    let mut unique: Vec<Candidate> = Vec::new();
    for candidate in found {
        match unique.iter_mut().find(|c| c.url == candidate.url) {
            Some(existing) => existing.score = existing.score.max(candidate.score),
            None => unique.push(candidate),
        }
    }
    unique.sort_by_key(|c| std::cmp::Reverse(c.score));
    unique
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_what_the_user_typed() {
        assert_eq!(normalize_site("github.com").as_deref(), Some("https://github.com/"));
        assert_eq!(normalize_site("  https://www.example.org/a/b?x=1 ").as_deref(), Some("https://www.example.org/a/b?x=1"));
        assert_eq!(normalize_site("<http://example.com>,").as_deref(), Some("http://example.com/"));
        assert_eq!(normalize_site("localhost:3000"), None);
        assert_eq!(normalize_site("ftp://example.com"), None);
        assert_eq!(normalize_site("pas une adresse"), None);
        assert_eq!(normalize_site(""), None);
        assert_eq!(sites_in_text("github.com\nhttps://github.com/, apple.com ; nope").len(), 2);
        assert_eq!(site_name("https://www.example.org/x"), "example.org");
        assert_eq!(site_name("https://docs.rs/"), "docs.rs");
    }

    #[test]
    fn ranks_the_links_of_a_page() {
        let html = r#"<!DOCTYPE html><html><head>
            <link rel="stylesheet" href="/style.css">
            <link rel="icon" href="/favicon-16.png" sizes="16x16" type="image/png">
            <LINK REL="Shortcut Icon" HREF="favicon.ico">
            <link rel="apple-touch-icon" sizes="180x180" href="/img/touch.png">
            <link rel="icon" href="/dark.png" sizes="512x512" media="(prefers-color-scheme: dark)">
            <link rel='icon' type='image/svg+xml' href='//cdn.example.org/logo.svg'>
            <link rel="icon" href="data:image/png;base64,AAAA">
            <link rel="manifest" href="/site.webmanifest">
            <linkfoo rel="icon" href="/no.png">
        </head></html>"#;
        let found: Vec<(String, u32)> = candidates(html, "https://www.example.com/blog/").into_iter().map(|c| (c.url, c.score)).collect();
        assert_eq!(
            found,
            vec![
                ("https://cdn.example.org/logo.svg".to_string(), 10_000),
                ("https://www.example.com/img/touch.png".to_string(), 180),
                ("https://www.example.com/blog/favicon.ico".to_string(), 48),
                ("https://www.example.com/favicon-16.png".to_string(), 16),
                ("https://www.example.com/apple-touch-icon.png".to_string(), 2),
                ("https://www.example.com/dark.png".to_string(), 1),
                ("https://www.example.com/favicon.ico".to_string(), 1),
            ]
        );
    }

    #[test]
    fn falls_back_to_the_site_root_without_links() {
        let found = candidates("<html><body>rien</body></html>", "https://example.com/page");
        assert_eq!(found.iter().map(|c| c.url.as_str()).collect::<Vec<_>>(), ["https://example.com/apple-touch-icon.png", "https://example.com/favicon.ico"]);
        assert!(candidates("<link rel=icon href=/a.png>", "pas une adresse").is_empty());
        // Attributs sans guillemets et balises refermées
        let found = candidates("<link rel=icon href=/a.png sizes=64x64 />", "https://example.com/");
        assert_eq!(found[0], Candidate { url: "https://example.com/a.png".into(), score: 64 });
    }
}
