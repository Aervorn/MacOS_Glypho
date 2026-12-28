//! Recherche d'icônes en ligne : lecture des réponses des sources, recherche dans les catalogues,
//! adresses des fichiers. Le réseau (téléchargements, cache) est dans la coque Tauri ; ici, rien que des
//! données, pour pouvoir le tester.
//!
//! - **selfh.st/icons** et **Dashboard Icons** : un catalogue JSON (index du dépôt GitHub), cherché sur
//!   place ; les fichiers sont servis par jsDelivr.
//! - **Iconify** : API de recherche publique, sans clé.
//! - **macOSicons** : API de recherche avec une clé personnelle.

use serde::{Deserialize, Serialize};

use crate::error::Result;

pub const SELFHST_INDEX: &str = "https://raw.githubusercontent.com/selfhst/icons/main/index.json";
pub const DASHBOARD_METADATA: &str = "https://raw.githubusercontent.com/homarr-labs/dashboard-icons/main/metadata.json";
pub const DASHBOARD_TREE: &str = "https://raw.githubusercontent.com/homarr-labs/dashboard-icons/main/tree.json";
pub const MACOSICONS_SEARCH: &str = "https://api.macosicons.com/api/v1/search";
const SELFHST_CDN: &str = "https://cdn.jsdelivr.net/gh/selfhst/icons";
const DASHBOARD_CDN: &str = "https://cdn.jsdelivr.net/gh/homarr-labs/dashboard-icons";
const ICONIFY_API: &str = "https://api.iconify.design";

/// Un résultat, prêt à afficher et à importer.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OnlineIcon {
    /// Identifiant unique dans la source (`mdi:home`, `immich`…).
    pub id: String,
    pub name: String,
    /// Petite image pour la grille des résultats.
    pub preview: String,
    /// Fichier à importer.
    pub download: String,
    /// Variantes claire et sombre (logos selfh.st / Dashboard Icons), si elles existent.
    pub light: Option<String>,
    pub dark: Option<String>,
    pub author: String,
    pub license: String,
    /// Page d'origine, recopiée dans le champ « Source » de l'icône.
    pub page: String,
    /// Icône d'une seule couleur (`currentColor`) : l'interface propose d'en choisir la couleur.
    pub monochrome: bool,
}

/// Une entrée d'un catalogue (selfh.st, Dashboard Icons).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CatalogEntry {
    /// Nom du fichier sans extension (`immich`).
    pub id: String,
    pub name: String,
    /// Autres noms et catégories, cherchés aussi.
    pub keywords: Vec<String>,
    pub svg: bool,
    /// Fichiers des variantes claire et sombre, sans extension.
    pub light: Option<String>,
    pub dark: Option<String>,
}

/// Texte comparable : minuscules, sans accents courants, sans séparateurs.
fn fold(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' | 'á' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' => 'i',
            'ô' | 'ö' | 'ó' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            '-' | '_' | '.' => ' ',
            c => c,
        })
        .collect()
}

/// Entrées qui contiennent tous les mots de la recherche, les plus proches d'abord : nom exact, puis
/// début du nom, début d'un mot du nom, nom qui contient le mot, et enfin autres noms ou catégories.
pub fn search<'a>(entries: &'a [CatalogEntry], query: &str, limit: usize) -> Vec<&'a CatalogEntry> {
    let words: Vec<String> = fold(query).split_whitespace().map(str::to_string).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let whole = words.join(" ");
    let mut scored: Vec<(u32, &CatalogEntry)> = entries
        .iter()
        .filter_map(|entry| {
            let name = fold(&entry.name);
            let id = fold(&entry.id);
            let keywords: Vec<String> = entry.keywords.iter().map(|k| fold(k)).collect();
            let mut score = 0;
            for word in &words {
                score += if name == *word || id == *word {
                    0
                } else if name.starts_with(word.as_str()) || id.starts_with(word.as_str()) {
                    1
                } else if name.split(' ').chain(id.split(' ')).any(|w| w.starts_with(word.as_str())) {
                    2
                } else if name.contains(word.as_str()) || id.contains(word.as_str()) {
                    3
                } else if keywords.iter().any(|k| k.contains(word.as_str())) {
                    5
                } else {
                    return None;
                };
            }
            // Recherche identique au nom entier : tout en haut
            if name == whole || id == whole {
                score = 0;
            }
            Some((score, entry))
        })
        .collect();
    scored.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.name.len().cmp(&b.1.name.len())).then_with(|| a.1.name.cmp(&b.1.name)));
    scored.into_iter().take(limit).map(|(_, e)| e).collect()
}

// --- selfh.st/icons ------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct SelfhstEntry {
    name: String,
    reference: String,
    #[serde(rename = "SVG", default)]
    svg: String,
    #[serde(default)]
    light: String,
    #[serde(default)]
    dark: String,
    #[serde(default)]
    category: String,
    #[serde(default)]
    tags: String,
}

/// `index.json` du dépôt selfhst/icons.
pub fn parse_selfhst(json: &[u8]) -> Result<Vec<CatalogEntry>> {
    let entries: Vec<SelfhstEntry> = serde_json::from_slice(json)?;
    Ok(entries
        .into_iter()
        .filter(|e| !e.reference.is_empty())
        .map(|e| {
            let mut keywords: Vec<String> = e.tags.split(',').map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect();
            if !e.category.is_empty() {
                keywords.push(e.category);
            }
            let light = (e.light == "Yes").then(|| format!("{}-light", e.reference));
            let dark = (e.dark == "Yes").then(|| format!("{}-dark", e.reference));
            CatalogEntry { id: e.reference, name: e.name, keywords, svg: e.svg == "Yes", light, dark }
        })
        .collect())
}

pub fn selfhst_icon(entry: &CatalogEntry) -> OnlineIcon {
    let ext = if entry.svg { "svg" } else { "png" };
    let url = |file: &str| format!("{SELFHST_CDN}/{ext}/{file}.{ext}");
    OnlineIcon {
        id: entry.id.clone(),
        name: entry.name.clone(),
        preview: url(&entry.id),
        download: url(&entry.id),
        light: entry.light.as_deref().map(url),
        dark: entry.dark.as_deref().map(url),
        author: String::new(),
        license: String::new(),
        page: "https://selfh.st/icons/".into(),
        monochrome: false,
    }
}

// --- Dashboard Icons -----------------------------------------------------------------------

#[derive(Deserialize)]
struct DashboardMeta {
    #[serde(default)]
    aliases: Vec<String>,
    #[serde(default)]
    categories: Vec<String>,
    #[serde(default)]
    colors: Option<DashboardColors>,
}

#[derive(Deserialize)]
struct DashboardColors {
    light: Option<String>,
    dark: Option<String>,
}

#[derive(Deserialize)]
struct DashboardTree {
    #[serde(default)]
    svg: Vec<String>,
    #[serde(default)]
    png: Vec<String>,
}

/// `metadata.json` (noms, autres noms, catégories) et `tree.json` (fichiers présents) du dépôt
/// homarr-labs/dashboard-icons. Une icône sans fichier SVG ni PNG est ignorée.
pub fn parse_dashboard(metadata: &[u8], tree: &[u8]) -> Result<Vec<CatalogEntry>> {
    let metadata: std::collections::BTreeMap<String, DashboardMeta> = serde_json::from_slice(metadata)?;
    let tree: DashboardTree = serde_json::from_slice(tree)?;
    let svg: std::collections::HashSet<&str> = tree.svg.iter().filter_map(|f| f.strip_suffix(".svg")).collect();
    let png: std::collections::HashSet<&str> = tree.png.iter().filter_map(|f| f.strip_suffix(".png")).collect();
    Ok(metadata
        .into_iter()
        .filter_map(|(id, meta)| {
            let has_svg = svg.contains(id.as_str());
            if !has_svg && !png.contains(id.as_str()) {
                return None;
            }
            let files = if has_svg { &svg } else { &png };
            // Le catalogue nomme le fichier de chaque variante ; souvent, l'une des deux est l'icône de base elle-même
            let variant = |name: Option<&String>, suffix: &str| {
                let file = name.cloned().unwrap_or_else(|| format!("{id}-{suffix}"));
                (file != id && files.contains(file.as_str())).then_some(file)
            };
            let colors = meta.colors.as_ref();
            let light = variant(colors.and_then(|c| c.light.as_ref()), "light");
            let dark = variant(colors.and_then(|c| c.dark.as_ref()), "dark");
            let name = display_name(&id);
            let mut keywords = meta.aliases;
            keywords.extend(meta.categories);
            Some(CatalogEntry { id, name, keywords, svg: has_svg, light, dark })
        })
        .collect())
}

/// `home-assistant` → `Home Assistant`
fn display_name(id: &str) -> String {
    id.split('-')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut chars = w.chars();
            chars.next().map(|c| c.to_uppercase().collect::<String>() + chars.as_str()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn dashboard_icon(entry: &CatalogEntry) -> OnlineIcon {
    let ext = if entry.svg { "svg" } else { "png" };
    let url = |file: &str| format!("{DASHBOARD_CDN}/{ext}/{file}.{ext}");
    OnlineIcon {
        id: entry.id.clone(),
        name: entry.name.clone(),
        preview: url(&entry.id),
        download: url(&entry.id),
        light: entry.light.as_deref().map(url),
        dark: entry.dark.as_deref().map(url),
        author: String::new(),
        license: String::new(),
        page: "https://dashboardicons.com".into(),
        monochrome: false,
    }
}

// --- Iconify -------------------------------------------------------------------------------

pub fn iconify_search_url(query: &str, limit: usize) -> String {
    let encoded: String = query
        .bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            b' ' => "+".to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect();
    format!("{ICONIFY_API}/search?query={encoded}&limit={}", limit.clamp(32, 999))
}

#[derive(Deserialize)]
struct IconifyResponse {
    #[serde(default)]
    icons: Vec<String>,
    #[serde(default)]
    collections: std::collections::HashMap<String, IconifyCollection>,
}

#[derive(Deserialize)]
struct IconifyCollection {
    #[serde(default)]
    name: String,
    author: Option<IconifyAuthor>,
    license: Option<IconifyLicense>,
    #[serde(default)]
    palette: bool,
}

#[derive(Deserialize)]
struct IconifyAuthor {
    #[serde(default)]
    name: String,
}

#[derive(Deserialize)]
struct IconifyLicense {
    #[serde(default)]
    title: String,
    #[serde(default)]
    spdx: String,
}

/// Réponse de `/search` d'Iconify. Les icônes d'un jeu sans palette sont en `currentColor`.
pub fn parse_iconify(json: &[u8]) -> Result<Vec<OnlineIcon>> {
    let response: IconifyResponse = serde_json::from_slice(json)?;
    Ok(response
        .icons
        .iter()
        .filter_map(|full| {
            let (prefix, name) = full.split_once(':')?;
            let collection = response.collections.get(prefix);
            let set = collection.map(|c| c.name.clone()).unwrap_or_else(|| prefix.to_string());
            Some(OnlineIcon {
                id: full.clone(),
                name: name.to_string(),
                preview: format!("{ICONIFY_API}/{prefix}/{name}.svg?height=48"),
                download: format!("{ICONIFY_API}/{prefix}/{name}.svg"),
                light: None,
                dark: None,
                author: match collection.and_then(|c| c.author.as_ref()) {
                    Some(a) if !a.name.is_empty() => format!("{} ({set})", a.name),
                    _ => set,
                },
                license: collection
                    .and_then(|c| c.license.as_ref())
                    .map(|l| if l.spdx.is_empty() { l.title.clone() } else { l.spdx.clone() })
                    .unwrap_or_default(),
                page: format!("https://icon-sets.iconify.design/{prefix}/{name}/"),
                monochrome: !collection.is_some_and(|c| c.palette),
            })
        })
        .collect())
}

/// Adresse d'une icône Iconify dans une couleur donnée (`#rrggbb`) ; sans couleur, `currentColor`.
pub fn iconify_colored(download: &str, color: Option<&str>) -> String {
    match color.map(|c| c.trim_start_matches('#')).filter(|c| c.len() == 6 && c.chars().all(|ch| ch.is_ascii_hexdigit())) {
        Some(hex) => format!("{download}?color=%23{hex}"),
        None => download.to_string(),
    }
}

// --- macOSicons ----------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MacosResponse {
    #[serde(default)]
    hits: Vec<MacosHit>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MacosHit {
    #[serde(default, alias = "objectID", alias = "id")]
    uuid: Option<serde_json::Value>,
    #[serde(default)]
    app_name: String,
    #[serde(default)]
    credit: Option<String>,
    #[serde(default)]
    credit_url: Option<String>,
    #[serde(default)]
    icns_url: Option<String>,
    #[serde(default)]
    low_res_png_url: Option<String>,
}

/// Corps de la requête de recherche de macOSicons.
pub fn macosicons_request(query: &str) -> String {
    serde_json::json!({ "query": query }).to_string()
}

/// Réponse de la recherche de macOSicons : l'ICNS est importé (toutes les tailles), le PNG sert d'aperçu.
pub fn parse_macosicons(json: &[u8]) -> Result<Vec<OnlineIcon>> {
    let response: MacosResponse = serde_json::from_slice(json)?;
    Ok(response
        .hits
        .into_iter()
        .enumerate()
        .filter_map(|(i, hit)| {
            let preview = hit.low_res_png_url.clone().or_else(|| hit.icns_url.clone())?;
            let download = hit.icns_url.clone().unwrap_or_else(|| preview.clone());
            let id = match &hit.uuid {
                Some(serde_json::Value::String(s)) => s.clone(),
                Some(v) => v.to_string(),
                None => format!("{}-{i}", hit.app_name),
            };
            Some(OnlineIcon {
                id,
                name: if hit.app_name.is_empty() { "icon".into() } else { hit.app_name },
                preview,
                download,
                light: None,
                dark: None,
                author: hit.credit.unwrap_or_default(),
                license: String::new(),
                page: hit.credit_url.filter(|u| u.starts_with("http")).unwrap_or_else(|| "https://macosicons.com".into()),
                monochrome: false,
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, name: &str, keywords: &[&str]) -> CatalogEntry {
        CatalogEntry { id: id.into(), name: name.into(), keywords: keywords.iter().map(|s| s.to_string()).collect(), svg: true, light: None, dark: None }
    }

    #[test]
    fn search_ranks_the_closest_names_first() {
        let entries = vec![
            entry("home-assistant", "Home Assistant", &["smart home"]),
            entry("homarr", "Homarr", &[]),
            entry("jellyfin", "Jellyfin", &["media"]),
            entry("nut", "NUT", &["ups", "power"]),
            entry("nutify", "Nutify", &[]),
            entry("my-home", "My Home", &[]),
        ];
        let names = |q: &str| search(&entries, q, 10).iter().map(|e| e.id.clone()).collect::<Vec<_>>();
        assert_eq!(names("nut"), ["nut", "nutify"]);
        assert_eq!(names("home"), ["home-assistant", "my-home"]);
        assert_eq!(names("Home Assistant"), ["home-assistant"]);
        assert_eq!(names("ups"), ["nut"]);
        assert_eq!(names("media jelly"), ["jellyfin"]);
        assert!(names("  ").is_empty());
        assert_eq!(search(&entries, "o", 2).len(), 2);
    }

    #[test]
    fn reads_the_selfhst_index() {
        let json = br#"[
            {"Name": "Immich", "Reference": "immich", "SVG": "Yes", "PNG": "Yes", "Light": "No", "Dark": "Yes", "Category": "Self-Hosted", "Tags": "photos, backup"},
            {"Name": "Nutify", "Reference": "nutify", "SVG": "No", "PNG": "Yes", "Light": "No", "Dark": "No", "Category": "Self-Hosted", "Tags": ""}
        ]"#;
        let entries = parse_selfhst(json).unwrap();
        assert_eq!(entries[0].keywords, ["photos", "backup", "Self-Hosted"]);
        let immich = selfhst_icon(&entries[0]);
        assert_eq!(immich.download, "https://cdn.jsdelivr.net/gh/selfhst/icons/svg/immich.svg");
        assert_eq!(immich.dark.as_deref(), Some("https://cdn.jsdelivr.net/gh/selfhst/icons/svg/immich-dark.svg"));
        assert_eq!(immich.light, None);
        assert_eq!(selfhst_icon(&entries[1]).download, "https://cdn.jsdelivr.net/gh/selfhst/icons/png/nutify.png");
    }

    #[test]
    fn reads_the_dashboard_catalog() {
        let metadata = br#"{
            "home-assistant": {"base": "svg", "aliases": ["hass"], "categories": ["automation"], "colors": {"light": "home-assistant-light"}},
            "medusa": {"base": "svg", "aliases": [], "categories": [], "colors": {"dark": "medusa", "light": "medusa-white"}},
            "plex": {"base": "png", "aliases": [], "categories": []},
            "ghost": {"base": "svg", "aliases": []}
        }"#;
        let tree = br#"{"svg": ["home-assistant.svg", "home-assistant-light.svg", "home-assistant-dark.svg", "medusa.svg", "medusa-white.svg"], "png": ["plex.png"], "webp": []}"#;
        let entries = parse_dashboard(metadata, tree).unwrap();
        assert_eq!(entries.len(), 3, "une icône sans fichier est ignorée");
        let hass = entries.iter().find(|e| e.id == "home-assistant").unwrap();
        assert_eq!(hass.name, "Home Assistant");
        assert_eq!(hass.keywords, ["hass", "automation"]);
        assert!(hass.light.is_some() && hass.dark.is_some());
        // La variante sombre est l'icône de base : pas d'adresse inventée (`medusa-dark.svg` n'existe pas)
        let medusa = dashboard_icon(entries.iter().find(|e| e.id == "medusa").unwrap());
        assert_eq!(medusa.light.as_deref(), Some("https://cdn.jsdelivr.net/gh/homarr-labs/dashboard-icons/svg/medusa-white.svg"));
        assert_eq!(medusa.dark, None);
        let plex = dashboard_icon(entries.iter().find(|e| e.id == "plex").unwrap());
        assert_eq!(plex.download, "https://cdn.jsdelivr.net/gh/homarr-labs/dashboard-icons/png/plex.png");
    }

    #[test]
    fn reads_iconify_results() {
        let json = br#"{"icons": ["mdi:home", "twemoji:house"], "total": 2,
            "collections": {
                "mdi": {"name": "Material Design Icons", "author": {"name": "Pictogrammers"}, "license": {"title": "Apache 2.0", "spdx": "Apache-2.0"}, "palette": false},
                "twemoji": {"name": "Twitter Emoji", "license": {"title": "CC BY 4.0", "spdx": ""}, "palette": true}
            }}"#;
        let icons = parse_iconify(json).unwrap();
        assert_eq!(icons[0].download, "https://api.iconify.design/mdi/home.svg");
        assert_eq!(icons[0].author, "Pictogrammers (Material Design Icons)");
        assert_eq!(icons[0].license, "Apache-2.0");
        assert!(icons[0].monochrome);
        assert_eq!(icons[1].license, "CC BY 4.0");
        assert!(!icons[1].monochrome);
        assert_eq!(iconify_colored(&icons[0].download, Some("#1a2B3c")), "https://api.iconify.design/mdi/home.svg?color=%231a2B3c");
        assert_eq!(iconify_colored(&icons[0].download, Some("rouge")), icons[0].download);
        assert_eq!(iconify_search_url("smart home", 10), "https://api.iconify.design/search?query=smart+home&limit=32");
    }

    #[test]
    fn reads_macosicons_results() {
        let json = br#"{"hits": [
            {"appName": "Safari", "credit": "Elias", "creditUrl": "https://example.com/elias", "icnsUrl": "https://cdn.example.com/a.icns", "lowResPngUrl": "https://cdn.example.com/a.png", "objectID": "abc"},
            {"appName": "Sans fichier"}
        ], "totalHits": 2}"#;
        let icons = parse_macosicons(json).unwrap();
        assert_eq!(icons.len(), 1);
        assert_eq!(icons[0].id, "abc");
        assert_eq!(icons[0].download, "https://cdn.example.com/a.icns");
        assert_eq!(icons[0].preview, "https://cdn.example.com/a.png");
        assert_eq!(icons[0].page, "https://example.com/elias");
        assert_eq!(macosicons_request("Safari"), r#"{"query":"Safari"}"#);
    }
}
