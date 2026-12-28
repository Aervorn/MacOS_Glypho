//! Recherche d'icônes en ligne : le réseau et le cache. La lecture des réponses et la recherche dans
//! les catalogues sont dans `glypho_core::online`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use glypho_core::online::{self, CatalogEntry, OnlineIcon};

/// Un catalogue est relu sur GitHub au plus une fois par semaine ; entre-temps, celui du cache.
const CATALOG_MAX_AGE: Duration = Duration::from_secs(7 * 24 * 3600);
const RESULTS: usize = 120;

/// Catalogues déjà lus pendant cette session (quelques milliers d'entrées chacun).
static CATALOGS: Mutex<Option<HashMap<&'static str, Arc<Vec<CatalogEntry>>>>> = Mutex::new(None);

pub fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(30))
        .user_agent(concat!("Glypho/", env!("CARGO_PKG_VERSION"), " (+https://github.com/Aervorn/MacOS_Glypho)"))
        .build()
}

/// Erreur réseau → code traduit par l'interface (`errors.<code>`).
fn code(e: ureq::Error) -> String {
    match e {
        ureq::Error::Status(401 | 403, _) => "badApiKey".into(),
        ureq::Error::Status(429, _) => "quota".into(),
        ureq::Error::Status(status, _) => format!("httpStatus:{status}"),
        ureq::Error::Transport(_) => "network".into(),
    }
}

fn get_bytes(agent: &ureq::Agent, url: &str) -> Result<Vec<u8>, String> {
    let response = agent.get(url).call().map_err(code)?;
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut std::io::Read::take(response.into_reader(), 64 * 1024 * 1024), &mut bytes).map_err(|_| "network".to_string())?;
    Ok(bytes)
}

/// Fichier du cache s'il est assez récent (ou s'il n'y a pas de réseau : `any_age`).
fn cached(path: &Path, any_age: bool) -> Option<Vec<u8>> {
    let age = std::fs::metadata(path).ok()?.modified().ok().and_then(|m| SystemTime::now().duration_since(m).ok())?;
    (any_age || age < CATALOG_MAX_AGE).then(|| std::fs::read(path).ok()).flatten()
}

/// Lit (cache) ou télécharge les fichiers d'un catalogue, puis les analyse.
fn load_catalog(source: &'static str, cache: &Path) -> Result<Arc<Vec<CatalogEntry>>, String> {
    if let Some(found) = crate::lock(&CATALOGS).as_ref().and_then(|m| m.get(source).cloned()) {
        return Ok(found);
    }
    let urls: &[&str] = match source {
        "selfhst" => &[online::SELFHST_INDEX],
        _ => &[online::DASHBOARD_METADATA, online::DASHBOARD_TREE],
    };
    std::fs::create_dir_all(cache).map_err(|_| "io".to_string())?;
    let agent = agent();
    let mut files = Vec::new();
    for (i, url) in urls.iter().enumerate() {
        let path = cache.join(format!("{source}-{i}.json"));
        let bytes = match cached(&path, false) {
            Some(bytes) => bytes,
            None => match get_bytes(&agent, url) {
                Ok(bytes) => {
                    let _ = std::fs::write(&path, &bytes);
                    bytes
                }
                // Hors ligne : le dernier catalogue connu, même ancien
                Err(e) => cached(&path, true).ok_or(e)?,
            },
        };
        files.push(bytes);
    }
    let entries = match source {
        "selfhst" => online::parse_selfhst(&files[0]),
        _ => online::parse_dashboard(&files[0], &files[1]),
    }
    .map_err(|_| {
        // Réponse inattendue (page de connexion d'un Wi-Fi public…) : la garder en cache bloquerait la recherche une semaine
        for i in 0..urls.len() {
            let _ = std::fs::remove_file(cache.join(format!("{source}-{i}.json")));
        }
        "badResponse".to_string()
    })?;
    let entries = Arc::new(entries);
    crate::lock(&CATALOGS).get_or_insert_with(HashMap::new).insert(source, entries.clone());
    Ok(entries)
}

/// Recherche dans une source : `selfhst`, `dashboard`, `iconify` ou `macosicons` (avec `key`).
pub fn search(source: &str, query: &str, key: &str, cache: PathBuf) -> Result<Vec<OnlineIcon>, String> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    match source {
        "selfhst" | "dashboard" => {
            let name: &'static str = if source == "selfhst" { "selfhst" } else { "dashboard" };
            let entries = load_catalog(name, &cache)?;
            let to_icon = if name == "selfhst" { online::selfhst_icon } else { online::dashboard_icon };
            Ok(online::search(&entries, query, RESULTS).into_iter().map(to_icon).collect())
        }
        "iconify" => {
            let bytes = get_bytes(&agent(), &online::iconify_search_url(query, RESULTS))?;
            online::parse_iconify(&bytes).map_err(|_| "badResponse".to_string())
        }
        "macosicons" => {
            if key.trim().is_empty() {
                return Err("noApiKey".into());
            }
            let response = agent()
                .post(online::MACOSICONS_SEARCH)
                .set("x-api-key", key.trim())
                .set("Content-Type", "application/json")
                .send_string(&online::macosicons_request(query))
                .map_err(code)?;
            let mut bytes = Vec::new();
            std::io::Read::read_to_end(&mut std::io::Read::take(response.into_reader(), 16 * 1024 * 1024), &mut bytes).map_err(|_| "network".to_string())?;
            online::parse_macosicons(&bytes).map_err(|_| "badResponse".to_string())
        }
        _ => Err("badResponse".into()),
    }
}
