//! Coque Tauri de Glypho : commandes appelées par l'interface, menus, aperçus et mises à jour.
//! La logique métier est dans `crates/glypho-core`.

mod clipboard;
mod drag_out;
mod menu;
mod online;
mod quick;
mod settings;
mod single_instance;
mod thumbs;
mod window_frame;

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};

use glypho_core::export::ExportOptions;
use glypho_core::library::Library;
use glypho_core::model::{Icon, ImportData, ImportReport, MetaPatch, OptimizeReport, Snapshot};
use serde::Serialize;
use tauri::{Emitter, Manager, State};

use settings::Settings;

pub struct AppState {
    library: Mutex<Option<Library>>,
    settings: Mutex<Settings>,
    config_dir: PathBuf,
    thumbs_dir: PathBuf,
    /// Demande d'arrêt de la tâche longue en cours (bouton « Annuler » de la barre de progression).
    cancel: AtomicBool,
}

/// Erreur renvoyée à l'interface : un code qu'elle traduit (`errors.<code>`) et le message technique.
#[derive(Debug, Serialize)]
pub struct CmdError {
    code: String,
    message: String,
}

impl CmdError {
    fn new(code: &str, message: impl ToString) -> Self {
        CmdError { code: code.to_string(), message: message.to_string() }
    }
}

impl From<glypho_core::Error> for CmdError {
    fn from(e: glypho_core::Error) -> Self {
        CmdError::new(e.code(), e)
    }
}

impl From<std::io::Error> for CmdError {
    fn from(e: std::io::Error) -> Self {
        CmdError::new("io", e)
    }
}

type CmdResult<T> = Result<T, CmdError>;

fn no_library() -> CmdError {
    CmdError::new("noLibrary", "no library open")
}

/// Verrouille, même si un autre fil a paniqué en tenant le verrou : sinon toutes les commandes suivantes
/// échoueraient jusqu'au prochain lancement.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Exécute `f` sur la bibliothèque ouverte.
fn with_library<T>(state: &AppState, f: impl FnOnce(&mut Library) -> CmdResult<T>) -> CmdResult<T> {
    let mut guard = lock(&state.library);
    let library = guard.as_mut().ok_or_else(no_library)?;
    f(library)
}

// --- Tâches longues : avancement et annulation ---------------------------------------------

/// Avancement d'une tâche longue, reçu par l'interface (événement « progress »).
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Progress {
    /// « import », « favicons » ou « optimize ».
    task: &'static str,
    /// « download » (téléchargement) ou « import » (analyse et copie dans la bibliothèque).
    phase: &'static str,
    done: usize,
    total: usize,
    name: String,
}

/// Prépare une tâche : l'éventuelle demande d'arrêt précédente n'a plus lieu d'être.
fn begin_task(app: &tauri::AppHandle) {
    app.state::<AppState>().cancel.store(false, Ordering::Relaxed);
}

/// Envoie l'avancement à l'interface. Renvoie `false` si l'utilisateur a demandé l'arrêt.
fn report(app: &tauri::AppHandle, task: &'static str, phase: &'static str, done: usize, total: usize, name: &str) -> bool {
    let _ = app.emit("progress", Progress { task, phase, done, total, name: name.to_string() });
    !app.state::<AppState>().cancel.load(Ordering::Relaxed)
}

/// Arrête la tâche longue en cours : ce qui est déjà fait est conservé.
#[tauri::command]
fn cancel_task(state: State<'_, AppState>) {
    state.cancel.store(true, Ordering::Relaxed);
}

/// Exécute `f` hors du fil principal (sinon la fenêtre se fige pendant un gros import).
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> CmdResult<T> + Send + 'static) -> CmdResult<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| CmdError::new("io", e))?
}

// --- Application -------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AppInfo {
    name: String,
    version: String,
}

#[tauri::command]
fn app_info(app: tauri::AppHandle) -> AppInfo {
    let info = app.package_info();
    AppInfo { name: info.name.clone(), version: info.version.to_string() }
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> Settings {
    lock(&state.settings).clone()
}

/// Réglages propres à l'interface (thème, taille des vignettes, export…), enregistrés tels quels.
#[tauri::command]
fn save_prefs(state: State<'_, AppState>, prefs: serde_json::Value) -> CmdResult<()> {
    let mut settings = lock(&state.settings);
    settings.prefs = prefs;
    settings.save(&state.config_dir).map_err(CmdError::from)
}

/// Langue de l'interface : "fr", "en" ou "system" (celle du Mac). Enregistrée, et appliquée aux menus de macOS.
#[tauri::command]
fn set_ui_language(app: tauri::AppHandle, state: State<'_, AppState>, lang: String) -> CmdResult<()> {
    // « Langue du système » : aucun choix enregistré, la langue du Mac est relue à chaque lancement
    let choice = match lang.as_str() {
        "fr" | "en" => Some(lang.clone()),
        _ => None,
    };
    let menus = choice.clone().unwrap_or_else(settings::system_language);
    {
        let mut settings = lock(&state.settings);
        settings.language = choice;
        settings.save(&state.config_dir)?;
    }
    menu::install(&app, &menus).map_err(|e| CmdError::new("menu", e))
}

/// Familles de polices installées, pour le réglage « Police de l'interface ».
#[tauri::command]
async fn font_families(app: tauri::AppHandle) -> CmdResult<Vec<String>> {
    let home = app.path().home_dir().map_err(|e| CmdError::new("io", e))?;
    let dirs = glypho_core::fonts::font_dirs(&home);
    // Quelques centaines de fichiers à ouvrir : hors du fil principal
    tauri::async_runtime::spawn_blocking(move || glypho_core::fonts::families(&dirs)).await.map_err(|e| CmdError::new("io", e))
}

/// Ouvre une adresse web dans le navigateur par défaut.
#[tauri::command]
fn open_url(url: String) -> CmdResult<()> {
    if !(url.starts_with("https://") || url.starts_with("http://") || url.starts_with("mailto:")) {
        return Err(CmdError::new("badUrl", url));
    }
    std::process::Command::new("open").arg(&url).spawn()?;
    Ok(())
}

// --- Bibliothèque ------------------------------------------------------------------------

// Ouvrir ou relire une grosse bibliothèque, vider vers la Corbeille : hors du fil principal, sinon la fenêtre se fige.

/// Refuse un dossier qui contient déjà des images étrangères à Glypho : l'ouvrir renommerait leurs fichiers. Le
/// message est leur nombre, montré dans la demande de confirmation.
fn check_foreign_images(root: &std::path::Path) -> CmdResult<()> {
    match Library::foreign_images(root) {
        0 => Ok(()),
        count => Err(CmdError::new("existingImages", count)),
    }
}

/// Ouvre (ou crée) la bibliothèque du dossier choisi, et la retient pour les prochains lancements. `confirmed` :
/// l'utilisateur accepte que les images déjà dans `Icons/` soient ajoutées et renommées.
#[tauri::command]
async fn open_library(app: tauri::AppHandle, path: String, confirmed: bool) -> CmdResult<Snapshot> {
    blocking(move || {
        let state = app.state::<AppState>();
        if !confirmed {
            check_foreign_images(std::path::Path::new(&path))?;
        }
        let library = Library::open(&PathBuf::from(&path))?;
        let snapshot = library.snapshot();
        *lock(&state.library) = Some(library);
        thumbs::clean(&state.thumbs_dir, &snapshot.icons);
        let mut settings = lock(&state.settings);
        settings.library_path = Some(path);
        settings.save(&state.config_dir)?;
        Ok(snapshot)
    })
    .await
}

#[tauri::command]
async fn library_snapshot(app: tauri::AppHandle) -> CmdResult<Option<Snapshot>> {
    blocking(move || current_snapshot(&app.state::<AppState>())).await
}

/// Bibliothèque ouverte, sinon celle du dernier lancement ; `None` si aucune n'a encore été choisie.
pub(crate) fn current_snapshot(state: &AppState) -> CmdResult<Option<Snapshot>> {
    let mut guard = lock(&state.library);
    if let Some(library) = guard.as_ref() {
        return Ok(Some(library.snapshot()));
    }
    let Some(path) = lock(&state.settings).library_path.clone() else { return Ok(None) };
    let root = PathBuf::from(&path);
    if !root.is_dir() {
        // Disque débranché, dossier déplacé ou supprimé : l'interface propose d'en choisir un autre
        return Err(CmdError::new("missingLibrary", path));
    }
    check_foreign_images(&root)?;
    let library = Library::open(&root)?;
    let snapshot = library.snapshot();
    *guard = Some(library);
    drop(guard);
    thumbs::clean(&state.thumbs_dir, &snapshot.icons);
    Ok(Some(snapshot))
}

/// Relit le dossier (fichiers ajoutés ou supprimés dans le Finder, changements d'un autre Mac). `None` si rien
/// n'a changé, ou si une tâche longue occupe la bibliothèque : son bilan enverra de toute façon l'état à jour.
#[tauri::command]
async fn rescan_library(app: tauri::AppHandle) -> CmdResult<Option<Snapshot>> {
    blocking(move || {
        let state = app.state::<AppState>();
        let mut guard = match state.library.try_lock() {
            Ok(guard) => guard,
            Err(TryLockError::Poisoned(e)) => e.into_inner(),
            Err(TryLockError::WouldBlock) => return Ok(None),
        };
        let library = guard.as_mut().ok_or_else(no_library)?;
        Ok(library.rescan()?.then(|| library.snapshot()))
    })
    .await
}

/// Met des fichiers à la Corbeille, en une seule demande au Finder (récupérables avec « Remettre »).
fn to_trash(files: &[PathBuf]) -> std::io::Result<()> {
    // Par paquets : la longueur d'une commande est limitée
    files.chunks(500).try_for_each(|chunk| trash::delete_all(chunk).map_err(std::io::Error::other))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ImportResult {
    report: ImportReport,
    snapshot: Snapshot,
    /// Icônes importées qui ressemblent à d'autres (ou entre elles) : proposées à la fusion.
    similar: Vec<DuplicateGroup>,
}

/// Groupe d'icônes identiques ou presque, et celle que Glypho propose de garder.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DuplicateGroup {
    ids: Vec<String>,
    keep: String,
}

fn duplicate_groups(lib: &Library, only: Option<&[String]>) -> Vec<DuplicateGroup> {
    lib.duplicate_groups(only)
        .into_iter()
        .map(|ids| {
            let keep = lib.suggested_keep(&ids).unwrap_or_else(|| ids[0].clone());
            DuplicateGroup { ids, keep }
        })
        .collect()
}

fn import_result(lib: &Library, report: ImportReport) -> ImportResult {
    let similar = if report.added.is_empty() { Vec::new() } else { duplicate_groups(lib, Some(&report.added)) };
    ImportResult { report, snapshot: lib.snapshot(), similar }
}

/// Doublons de toute la bibliothèque (menu « Rechercher les doublons »). Hors du fil principal : la
/// comparaison est quadratique (quelques dizaines de millisecondes pour des milliers d'icônes).
#[tauri::command]
async fn find_duplicates(state: State<'_, AppState>) -> CmdResult<Vec<DuplicateGroup>> {
    with_library(&state, |lib| Ok(duplicate_groups(lib, None)))
}

/// Fusionne `others` dans `keep` (les autres fichiers vont à la Corbeille).
#[tauri::command]
async fn merge_duplicates(app: tauri::AppHandle, keep: String, others: Vec<String>) -> CmdResult<Snapshot> {
    blocking(move || {
        with_library(&app.state::<AppState>(), |lib| {
            lib.merge(&keep, &others, to_trash)?;
            Ok(lib.snapshot())
        })
    })
    .await
}

/// « Ce ne sont pas des doublons » : ces icônes ne seront plus proposées ensemble.
#[tauri::command]
fn keep_apart(state: State<'_, AppState>, ids: Vec<String>) -> CmdResult<()> {
    with_library(&state, |lib| Ok(lib.keep_apart(&ids)?))
}

/// Importe des fichiers et des dossiers, avec l'avancement (événement « progress ») et l'annulation.
#[tauri::command]
async fn import_icons(app: tauri::AppHandle, paths: Vec<String>, tags: Vec<String>) -> CmdResult<ImportResult> {
    blocking(move || {
        begin_task(&app);
        let paths: Vec<PathBuf> = expand_folders(paths.into_iter().map(PathBuf::from).collect());
        import_files(&app, &paths, &tags)
    })
    .await
}

fn import_files(app: &tauri::AppHandle, paths: &[PathBuf], tags: &[String]) -> CmdResult<ImportResult> {
    let state = app.state::<AppState>();
    with_library(&state, |lib| {
        let report = lib.import_with(paths, tags, |done, total, name| report(app, "import", "import", done, total, name));
        Ok(import_result(lib, report))
    })
}

// --- Import depuis le web et le presse-papiers ---------------------------------------------

/// Taille maximale d'un fichier téléchargé : une icône dépasse rarement quelques centaines de Ko.
const MAX_DOWNLOAD: u64 = 25 * 1024 * 1024;

/// Télécharge une image. L'erreur est un code traduit par l'interface (`errors.<code>`).
fn download(agent: &ureq::Agent, url: &str) -> Result<ImportData, String> {
    let response = agent.get(url).call().map_err(|e| match e {
        ureq::Error::Status(code, _) => format!("httpStatus:{code}"),
        ureq::Error::Transport(_) => "network".to_string(),
    })?;
    let final_url = response.get_url().to_string();
    // Une page web n'est pas une image (sauf si elle sert du SVG)
    let html = response.content_type().contains("html");
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut std::io::Read::take(response.into_reader(), MAX_DOWNLOAD + 1), &mut bytes)
        .map_err(|_| "network".to_string())?;
    if bytes.len() as u64 > MAX_DOWNLOAD {
        return Err("tooLarge".to_string());
    }
    if html && !String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]).contains("<svg") {
        return Err("webPage".to_string());
    }
    Ok(ImportData { name: glypho_core::file_name_from_url(&final_url), bytes, source: url.to_string(), author: String::new(), license: String::new() })
}

/// Télécharge `jobs` six par six, avec l'avancement. Renvoie les contenus, les échecs (nom, code) et
/// `true` si l'utilisateur a annulé.
fn fetch_all<T: Sync>(
    app: &tauri::AppHandle,
    task: &'static str,
    jobs: &[T],
    fetch: impl Fn(&ureq::Agent, &T) -> Result<ImportData, String> + Sync,
    label: impl Fn(&T) -> String,
) -> (Vec<ImportData>, Vec<(String, String)>, bool) {
    let agent = online::agent();
    let mut items = Vec::new();
    let mut failed = Vec::new();
    let mut done = 0;
    if !report(app, task, "download", 0, jobs.len(), "") {
        return (items, failed, true);
    }
    let (agent_ref, fetch_ref) = (&agent, &fetch);
    for chunk in jobs.chunks(6) {
        let results: Vec<Result<ImportData, String>> = std::thread::scope(|scope| {
            // `move` : chaque fil garde ses propres références, sans emprunter la variable de la boucle
            let handles: Vec<_> = chunk.iter().map(|job| scope.spawn(move || fetch_ref(agent_ref, job))).collect();
            handles.into_iter().map(|h| h.join().unwrap_or_else(|_| Err("network".to_string()))).collect()
        });
        for (job, result) in chunk.iter().zip(results) {
            match result {
                Ok(item) => items.push(item),
                Err(code) => failed.push((label(job), code)),
            }
        }
        done += chunk.len();
        let name = chunk.last().map(&label).unwrap_or_default();
        if !report(app, task, "download", done, jobs.len(), &name) {
            return (items, failed, true);
        }
    }
    (items, failed, false)
}

/// Un fichier à télécharger, avec ce que la recherche en ligne sait de lui.
#[derive(Debug, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct OnlinePick {
    url: String,
    /// Nom de l'icône (sinon celui du fichier).
    name: String,
    author: String,
    license: String,
    /// Page d'origine (sinon l'adresse du fichier).
    page: String,
}

fn download_pick(agent: &ureq::Agent, pick: &OnlinePick) -> Result<ImportData, String> {
    let mut item = download(agent, &pick.url)?;
    if !pick.name.trim().is_empty() {
        // Le format est reconnu d'après le contenu : l'extension du fichier sert seulement d'indice
        let ext = std::path::Path::new(&item.name).extension().and_then(|e| e.to_str()).unwrap_or("").to_string();
        item.name = if ext.is_empty() { pick.name.clone() } else { format!("{}.{ext}", pick.name) };
    }
    if !pick.page.is_empty() {
        item.source = pick.page.clone();
    }
    item.author = pick.author.clone();
    item.license = pick.license.clone();
    Ok(item)
}

fn pick_label(pick: &OnlinePick) -> String {
    if pick.name.is_empty() { pick.url.clone() } else { pick.name.clone() }
}

fn download_picks(app: &tauri::AppHandle, task: &'static str, picks: Vec<OnlinePick>) -> (Vec<ImportData>, Vec<(String, String)>, bool) {
    fetch_all(app, task, &picks, download_pick, pick_label)
}

fn download_all(app: &tauri::AppHandle, task: &'static str, urls: Vec<String>) -> (Vec<ImportData>, Vec<(String, String)>, bool) {
    download_picks(app, task, urls.into_iter().map(|url| OnlinePick { url, ..Default::default() }).collect())
}

/// Ajoute à la bibliothèque ce qui a été téléchargé (phase « import » de la progression).
fn import_downloaded(app: &tauri::AppHandle, task: &'static str, downloaded: (Vec<ImportData>, Vec<(String, String)>, bool), tags: &[String]) -> CmdResult<ImportResult> {
    let (items, failed, cancelled) = downloaded;
    let state = app.state::<AppState>();
    with_library(&state, |lib| {
        // Annulé pendant le téléchargement : on garde tout de même ce qui est arrivé
        let mut report = if items.is_empty() { ImportReport::default() } else { lib.import_data_with(&items, tags, |done, total, name| report(app, task, "import", done, total, name)) };
        report.failed.extend(failed);
        report.cancelled |= cancelled;
        Ok(import_result(lib, report))
    })
}

// --- Favicons ---------------------------------------------------------------------------

/// Page d'accueil d'un site : adresse finale (après redirections) et début du HTML, où se trouvent les liens d'icônes.
fn fetch_page(agent: &ureq::Agent, site: &str) -> Result<(String, String), String> {
    let response = agent.get(site).call().map_err(|_| "network".to_string())?;
    let page = response.get_url().to_string();
    let mut bytes = Vec::new();
    // Les liens d'icônes sont dans l'en-tête de la page : inutile de lire plus
    std::io::Read::read_to_end(&mut std::io::Read::take(response.into_reader(), 512 * 1024), &mut bytes).map_err(|_| "network".to_string())?;
    Ok((page, String::from_utf8_lossy(&bytes).into_owned()))
}

/// Cherche l'icône d'un site : les liens de sa page d'accueil, puis les emplacements classiques. La première
/// image lisible est gardée.
fn fetch_favicon(agent: &ureq::Agent, site: &str) -> Result<ImportData, String> {
    // Si la page ne répond pas, `/favicon.ico` peut quand même exister : on tente les emplacements classiques
    let (page, html) = fetch_page(agent, site).unwrap_or_else(|_| (site.to_string(), String::new()));
    let name = glypho_core::favicon::site_name(&page);
    let mut last = "noFavicon".to_string();
    for candidate in glypho_core::favicon::candidates(&html, &page).into_iter().take(6) {
        match download(agent, &candidate.url) {
            Ok(mut item) => match glypho_core::format::Format::detect(&item.bytes, std::path::Path::new(&item.name)) {
                Some(format) => {
                    item.name = format!("{name}.{}", format.extension());
                    item.source = site.to_string();
                    return Ok(item);
                }
                None => last = "badImage".to_string(),
            },
            Err(code) => last = code,
        }
    }
    Err(last)
}

/// Télécharge les favicons de sites (un nom de domaine ou une adresse par ligne) et les importe.
#[tauri::command]
async fn import_favicons(app: tauri::AppHandle, sites: Vec<String>, tags: Vec<String>) -> CmdResult<ImportResult> {
    let sites: Vec<String> = sites.iter().flat_map(|text| glypho_core::favicon::sites_in_text(text)).collect();
    if sites.is_empty() {
        return Err(CmdError::new("noSite", ""));
    }
    blocking(move || {
        begin_task(&app);
        let downloaded = fetch_all(&app, "favicons", &sites, |agent, site| fetch_favicon(agent, site), |site| glypho_core::favicon::site_name(site));
        import_downloaded(&app, "favicons", downloaded, &tags)
    })
    .await
}

/// Recherche d'icônes en ligne. `key` : clé de macOSicons (ignorée par les autres sources).
#[tauri::command]
async fn online_search(app: tauri::AppHandle, source: String, query: String, key: Option<String>) -> CmdResult<Vec<glypho_core::online::OnlineIcon>> {
    let cache = app.path().app_cache_dir().map_err(|e| CmdError::new("io", e))?.join("online");
    tauri::async_runtime::spawn_blocking(move || online::search(&source, &query, key.as_deref().unwrap_or(""), cache))
        .await
        .map_err(|e| CmdError::new("io", e))?
        .map_err(|code| match code.split_once(':') {
            Some((code, detail)) => CmdError::new(code, detail),
            None => CmdError::new(&code, ""),
        })
}

/// Importe les résultats choisis d'une recherche en ligne (auteur, licence et page d'origine compris).
#[tauri::command]
async fn import_online(app: tauri::AppHandle, picks: Vec<OnlinePick>, tags: Vec<String>) -> CmdResult<ImportResult> {
    blocking(move || {
        begin_task(&app);
        let downloaded = download_picks(&app, "import", picks);
        import_downloaded(&app, "import", downloaded, &tags)
    })
    .await
}

/// Importe des images depuis leurs adresses web (https://…/icone.svg). La source de chaque icône
/// est remplie avec son adresse.
#[tauri::command]
async fn import_urls(app: tauri::AppHandle, urls: Vec<String>, tags: Vec<String>) -> CmdResult<ImportResult> {
    let urls: Vec<String> = urls.iter().flat_map(|u| glypho_core::urls_in_text(u)).collect();
    if urls.is_empty() {
        return Err(CmdError::new("noUrl", ""));
    }
    blocking(move || {
        begin_task(&app);
        let downloaded = download_all(&app, "import", urls);
        import_downloaded(&app, "import", downloaded, &tags)
    })
    .await
}

/// Colle ce que contient le presse-papiers : fichiers du Finder, images, code SVG, ou adresses web.
/// `name` : nom donné à une image collée sans nom (traduit par l'interface).
#[tauri::command]
async fn paste_icons(app: tauri::AppHandle, tags: Vec<String>, name: String) -> CmdResult<ImportResult> {
    let contents = clipboard::read();
    blocking(move || {
        begin_task(&app);
        if !contents.files.is_empty() {
            let paths = expand_folders(contents.files);
            return import_files(&app, &paths, &tags);
        }
        let downloaded = if !contents.images.is_empty() {
            let items = contents.images.into_iter().map(|(file, bytes)| {
                let ext = std::path::Path::new(&file).extension().and_then(|e| e.to_str()).unwrap_or("png").to_string();
                ImportData { name: format!("{name}.{ext}"), bytes, source: String::new(), author: String::new(), license: String::new() }
            });
            (items.collect(), Vec::new(), false)
        } else {
            let text = contents.text.unwrap_or_default();
            let trimmed = text.trim();
            if trimmed.starts_with('<') && trimmed.contains("<svg") {
                (vec![ImportData { name: format!("{name}.svg"), bytes: trimmed.as_bytes().to_vec(), source: String::new(), author: String::new(), license: String::new() }], Vec::new(), false)
            } else {
                let urls = glypho_core::urls_in_text(trimmed);
                if urls.is_empty() {
                    return Err(CmdError::new("emptyClipboard", ""));
                }
                download_all(&app, "import", urls)
            }
        };
        import_downloaded(&app, "import", downloaded, &tags)
    })
    .await
}

/// Une icône à remettre à une autre app : son contenu, et de quoi nommer sa copie.
struct Outgoing {
    id: String,
    name: String,
    modified: i64,
    bytes: Vec<u8>,
    format: glypho_core::format::Format,
}

impl Outgoing {
    /// Au-delà, le glisser ou la copie mettrait trop de temps à démarrer.
    const MAX: usize = 200;

    fn collect(state: &AppState, ids: &[String]) -> CmdResult<Vec<Outgoing>> {
        with_library(state, |lib| {
            Ok(ids
                .iter()
                .take(Self::MAX)
                .filter_map(|id| {
                    let icon = lib.icon(id)?;
                    let (name, modified) = (icon.name.clone(), icon.info.modified_ms);
                    let (bytes, format) = lib.read(id).ok()?;
                    Some(Outgoing { id: id.clone(), name, modified, bytes, format })
                })
                .collect())
        })
    }

    /// Copie du fichier dans le cache, nommée comme l'icône (les fichiers de la bibliothèque ont un nom aléatoire).
    fn copy_to(&self, root: &std::path::Path) -> glypho_core::Result<PathBuf> {
        let choice = glypho_core::handoff::HandoffFormat::Original;
        let dir = root.join(format!("{}-{}-{choice:?}-0", self.id, self.modified));
        glypho_core::handoff::handoff_file(&self.bytes, self.format, &self.name, choice, 0, &dir)
    }
}

/// Copie les icônes : fichiers (pour le Finder), PNG de 512 px et code SVG (pour Figma, Keynote…).
#[tauri::command]
async fn copy_icons(app: tauri::AppHandle, ids: Vec<String>) -> CmdResult<usize> {
    let root = quick::handoff_dir(&app)?;
    blocking(move || {
        let sources = Outgoing::collect(&app.state::<AppState>(), &ids)?;
        let count = sources.len();
        let copied = sources
            .into_iter()
            .enumerate()
            .map(|(i, icon)| {
                let path = icon.copy_to(&root)?;
                let Outgoing { bytes, format, .. } = icon;
                // Rendus limités aux premières icônes : coller 200 PNG n'a pas de sens
                let png = (i < 12)
                    .then(|| glypho_core::format::render_square(&bytes, format, 512).and_then(|img| glypho_core::format::png_bytes(&img)).ok())
                    .flatten();
                let svg = format.is_vector().then(|| String::from_utf8(bytes).ok()).flatten();
                Ok(clipboard::Copied { path, png, svg })
            })
            .collect::<glypho_core::Result<Vec<_>>>()?;
        clipboard::write_icons(&copied);
        Ok(count)
    })
    .await
}

/// Texte du presse-papiers (coller dans un champ : les menus Copier / Coller sont ceux de Glypho).
#[tauri::command]
fn clipboard_text() -> String {
    clipboard::read().text.unwrap_or_default()
}

#[tauri::command]
fn set_clipboard_text(text: String) {
    clipboard::write_text(&text);
}

/// Un dossier déposé ou choisi est remplacé par les images qu'il contient (sous-dossiers compris).
fn expand_folders(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for path in paths {
        if path.is_dir() {
            let mut children: Vec<PathBuf> = std::fs::read_dir(&path)
                .map(|entries| entries.filter_map(|e| e.ok().map(|e| e.path())).collect())
                .unwrap_or_default();
            children.sort();
            let children = children
                .into_iter()
                .filter(|p| {
                    let hidden = p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with('.'));
                    let image = p
                        .extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|e| glypho_core::format::IMPORT_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()));
                    // Un raccourci vers un dossier parent ferait tourner la recherche en rond
                    !hidden && (image || (p.is_dir() && !p.is_symlink()))
                })
                .collect();
            out.extend(expand_folders(children));
        } else {
            out.push(path);
        }
    }
    out
}

#[tauri::command]
fn rename_icon(state: State<'_, AppState>, id: String, name: String) -> CmdResult<Icon> {
    with_library(&state, |lib| Ok(lib.rename(&id, &name)?))
}

/// Met les fichiers à la Corbeille (récupérables depuis le Finder).
#[tauri::command]
async fn delete_icons(app: tauri::AppHandle, ids: Vec<String>) -> CmdResult<Snapshot> {
    blocking(move || {
        with_library(&app.state::<AppState>(), |lib| {
            lib.delete(&ids, to_trash)?;
            Ok(lib.snapshot())
        })
    })
    .await
}

#[tauri::command]
fn update_icon_meta(state: State<'_, AppState>, id: String, patch: MetaPatch) -> CmdResult<Icon> {
    with_library(&state, |lib| Ok(lib.update_meta(&id, patch)?))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OptimizeResult {
    report: OptimizeReport,
    snapshot: Snapshot,
}

/// Allège les fichiers de ces icônes (images réduites à `max_side` pixels, PNG compactés, SVG nettoyés). Les
/// originaux vont à la Corbeille.
#[tauri::command]
async fn optimize_icons(app: tauri::AppHandle, ids: Vec<String>, max_side: u32) -> CmdResult<OptimizeResult> {
    blocking(move || {
        begin_task(&app);
        let state = app.state::<AppState>();
        with_library(&state, |lib| {
            let report = lib.optimize(
                &ids,
                max_side,
                |path| trash::delete(path).map_err(std::io::Error::other),
                |done, total, name| report(&app, "optimize", "import", done, total, name),
            );
            Ok(OptimizeResult { report, snapshot: lib.snapshot() })
        })
    })
    .await
}

/// Applique les mêmes propriétés (auteur, licence, source, notes, date de création) à plusieurs icônes.
#[tauri::command]
fn update_icons_meta(state: State<'_, AppState>, ids: Vec<String>, patch: MetaPatch) -> CmdResult<Snapshot> {
    with_library(&state, |lib| {
        lib.update_meta_many(&ids, &patch)?;
        Ok(lib.snapshot())
    })
}

#[tauri::command]
fn set_icon_tag(state: State<'_, AppState>, ids: Vec<String>, tag: String, on: bool) -> CmdResult<Snapshot> {
    with_library(&state, |lib| {
        lib.set_tag(&ids, &tag, on)?;
        Ok(lib.snapshot())
    })
}

#[tauri::command]
fn create_tag(state: State<'_, AppState>, name: String, color: String, symbol: Option<String>, parent: Option<String>) -> CmdResult<Snapshot> {
    with_library(&state, |lib| {
        let tag = lib.create_tag(&name, &color, symbol.as_deref().unwrap_or(""))?;
        if let Some(parent) = parent.as_deref() {
            lib.move_tag(&tag.id, Some(parent), None)?;
        }
        Ok(lib.snapshot())
    })
}

#[tauri::command]
fn update_tag(state: State<'_, AppState>, id: String, name: Option<String>, color: Option<String>, symbol: Option<String>) -> CmdResult<Snapshot> {
    with_library(&state, |lib| {
        lib.update_tag(&id, name.as_deref(), color.as_deref(), symbol.as_deref())?;
        Ok(lib.snapshot())
    })
}

#[tauri::command]
fn delete_tag(state: State<'_, AppState>, id: String) -> CmdResult<Snapshot> {
    with_library(&state, |lib| {
        lib.delete_tag(&id)?;
        Ok(lib.snapshot())
    })
}

#[tauri::command]
fn move_tag(state: State<'_, AppState>, id: String, parent: Option<String>, before: Option<String>) -> CmdResult<Snapshot> {
    with_library(&state, |lib| {
        lib.move_tag(&id, parent.as_deref(), before.as_deref())?;
        Ok(lib.snapshot())
    })
}

// --- Collections intelligentes -------------------------------------------------------------

#[tauri::command]
fn create_search(state: State<'_, AppState>, name: String, query: String, view: String, value: String) -> CmdResult<Snapshot> {
    with_library(&state, |lib| {
        lib.create_search(&name, &query, &view, &value)?;
        Ok(lib.snapshot())
    })
}

#[tauri::command]
fn update_search(state: State<'_, AppState>, id: String, name: String, query: String) -> CmdResult<Snapshot> {
    with_library(&state, |lib| {
        lib.update_search(&id, &name, &query)?;
        Ok(lib.snapshot())
    })
}

#[tauri::command]
fn delete_search(state: State<'_, AppState>, id: String) -> CmdResult<Snapshot> {
    with_library(&state, |lib| {
        lib.delete_search(&id)?;
        Ok(lib.snapshot())
    })
}

// --- Glisser depuis la grille --------------------------------------------------------------

/// Copie les fichiers à glisser dans le cache (jamais les originaux) et renvoie leurs chemins.
#[tauri::command]
async fn prepare_drag(app: tauri::AppHandle, ids: Vec<String>) -> CmdResult<Vec<String>> {
    let root = quick::handoff_dir(&app)?;
    blocking(move || {
        let sources = Outgoing::collect(&app.state::<AppState>(), &ids)?;
        let paths = sources.iter().map(|icon| Ok(icon.copy_to(&root)?.to_string_lossy().into_owned())).collect::<glypho_core::Result<Vec<_>>>()?;
        Ok(paths)
    })
    .await
}

/// Commence le glisser (commande synchrone : sur le fil principal, bouton de la souris enfoncé).
/// `false` : le bouton a été relâché entre-temps.
#[tauri::command]
fn start_drag(app: tauri::AppHandle, state: State<'_, AppState>, id: String, paths: Vec<String>) -> CmdResult<bool> {
    let paths = paths.iter().map(|p| quick::prepared(&app, p)).collect::<CmdResult<Vec<_>>>()?;
    let window = app.get_webview_window("main").ok_or_else(|| CmdError::new("io", "no window"))?;
    let (bytes, format) = with_library(&state, |lib| Ok(lib.read(&id)?))?;
    let image = glypho_core::format::render_square(&bytes, format, 128).and_then(|img| glypho_core::format::png_bytes(&img))?;
    let target = window.clone();
    let on_end: drag_out::OnEnd = Box::new(move |point| {
        let _ = target.emit_to("main", "icons-drag-ended", point);
    });
    drag_out::start(&window, &paths, &image, Some(on_end)).map_err(|e| CmdError::new("io", e))
}

/// Contenu texte d'une icône SVG (pour « Copier le code SVG »).
#[tauri::command]
fn icon_svg_text(state: State<'_, AppState>, id: String) -> CmdResult<String> {
    with_library(&state, |lib| {
        let (bytes, format) = lib.read(&id)?;
        if !format.is_vector() {
            return Err(CmdError::new("notSvg", id));
        }
        String::from_utf8(bytes).map_err(|e| CmdError::new("decode", e))
    })
}

/// Affiche le fichier de l'icône (ou le dossier de la bibliothèque) dans le Finder.
#[tauri::command]
fn reveal_in_finder(state: State<'_, AppState>, id: Option<String>) -> CmdResult<()> {
    let path = with_library(&state, |lib| match &id {
        Some(id) => lib.icon_path(id).ok_or_else(|| CmdError::new("iconNotFound", id)),
        None => Ok(lib.icons_dir()),
    })?;
    std::process::Command::new("open").arg("-R").arg(path).spawn()?;
    Ok(())
}

/// Montre dans le Finder un dossier créé par Glypho (un pack exporté).
#[tauri::command]
fn reveal_path(path: String) -> CmdResult<()> {
    std::process::Command::new("open").arg("-R").arg(path).spawn()?;
    Ok(())
}

// --- Export ------------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ExportReport {
    files: usize,
    /// Images dont on demandait la vectorisation et qui ne sont pas monochromes (intégrées telles quelles).
    not_vectorized: Vec<String>,
    /// Icônes qui n'ont pas pu être exportées (nom, message).
    failed: Vec<(String, String)>,
}

/// Exporte les icônes choisies dans le dossier `dest`. Le travail se fait hors du fil principal :
/// un gros lot (ICNS de 1024 px) peut prendre quelques secondes.
#[tauri::command]
async fn export_icons(state: State<'_, AppState>, ids: Vec<String>, options: ExportOptions, dest: String) -> CmdResult<ExportReport> {
    if options.is_empty() {
        return Err(CmdError::new("nothingToExport", ""));
    }
    // Lecture des fichiers sous verrou, conversion ensuite
    let sources = with_library(&state, |lib| {
        Ok(ids
            .iter()
            .filter_map(|id| lib.icon(id).map(|icon| (icon.name.clone(), lib.read(id))))
            .collect::<Vec<_>>())
    })?;
    let dest = PathBuf::from(dest);
    tauri::async_runtime::spawn_blocking(move || {
        let mut taken = HashSet::new();
        let mut report = ExportReport { files: 0, not_vectorized: Vec::new(), failed: Vec::new() };
        for (name, source) in sources {
            let result = source.and_then(|(bytes, format)| {
                let files = glypho_core::export::export_icon(&bytes, format, &name, &options, &dest, &mut taken)?;
                Ok((files, format))
            });
            match result {
                Ok((files, format)) => {
                    report.files += files.len();
                    // Le SVG est le premier fichier écrit ; une image restée bitmap y est intégrée
                    if options.svg && options.vectorize && !format.is_vector() && std::fs::read_to_string(&files[0]).is_ok_and(|s| s.contains("<image ")) {
                        report.not_vectorized.push(name);
                    }
                }
                Err(e) => report.failed.push((name, e.to_string())),
            }
        }
        report
    })
    .await
    .map_err(|e| CmdError::new("io", e))
}

/// Export en pack (sprite SVG, catalogue Xcode, composants React) dans un nouveau dossier de `dest`.
#[tauri::command]
async fn export_pack(state: State<'_, AppState>, ids: Vec<String>, options: glypho_core::pack::PackOptions, dest: String) -> CmdResult<glypho_core::pack::PackReport> {
    if !options.sprite && options.xcassets.is_none() && options.react.is_none() {
        return Err(CmdError::new("nothingToExport", ""));
    }
    // Un fichier illisible (pas encore téléchargé d'iCloud…) est signalé dans le bilan, pas oublié en silence
    let (icons, unreadable) = with_library(&state, |lib| {
        let (mut icons, mut unreadable) = (Vec::new(), Vec::new());
        for icon in ids.iter().filter_map(|id| lib.icon(id)) {
            match lib.read(&icon.id) {
                Ok((bytes, format)) => icons.push(glypho_core::pack::PackIcon { name: icon.name.clone(), bytes, format }),
                Err(e) => unreadable.push((icon.name.clone(), e.code().to_string())),
            }
        }
        Ok((icons, unreadable))
    })?;
    let dest = PathBuf::from(dest);
    blocking(move || {
        let mut report = glypho_core::pack::export_pack(&icons, &options, &dest)?;
        report.failed.extend(unreadable);
        Ok(report)
    })
    .await
}

// --- Mises à jour ------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UpdateInfo {
    version: String,
    /// Notes de version, en anglais et en français (sections `<!-- lang:xx -->`) : l'interface
    /// affiche celles de la langue choisie.
    notes: String,
}

/// Erreur de l'updater : réseau, signature ou installation.
fn update_error(e: tauri_plugin_updater::Error) -> CmdError {
    use tauri_plugin_updater::Error as E;
    match e {
        E::Reqwest(_) | E::Network(_) | E::ReleaseNotFound => CmdError::new("updateNetwork", e),
        E::Minisign(_) | E::Base64(_) | E::SignatureUtf8(_) => CmdError::new("updateSignature", e),
        E::Io(e) => e.into(),
        e => CmdError::new("update", e),
    }
}

/// Cherche une mise à jour (fichier `latest.json` de la dernière release GitHub).
#[tauri::command]
async fn check_update(app: tauri::AppHandle) -> CmdResult<Option<UpdateInfo>> {
    use tauri_plugin_updater::UpdaterExt;
    let update = app
        .updater()
        .map_err(update_error)?
        .check()
        .await
        .map_err(update_error)?;
    Ok(update.map(|u| UpdateInfo { version: u.version, notes: u.body.unwrap_or_default() }))
}

/// Télécharge et installe la mise à jour (signature vérifiée avec la clé publique de
/// `tauri.conf.json`), puis relance l'app.
#[tauri::command]
async fn install_update(app: tauri::AppHandle) -> CmdResult<()> {
    use tauri_plugin_updater::UpdaterExt;
    let update = app
        .updater()
        .map_err(update_error)?
        .check()
        .await
        .map_err(update_error)?
        .ok_or_else(|| CmdError::new("noUpdate", ""))?;
    update.download_and_install(|_, _| {}, || {}).await.map_err(update_error)?;
    app.restart()
}

// --- Démarrage ---------------------------------------------------------------------------

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(quick::shortcut_plugin())
        // Images des icônes : glypho://localhost/<id>?v=<date de modification>&s=<taille>
        .register_asynchronous_uri_scheme_protocol("glypho", |ctx, request, responder| {
            let app = ctx.app_handle().clone();
            std::thread::spawn(move || responder.respond(thumbs::serve(&app, &request)));
        })
        .setup(|app| {
            if single_instance::older_instance_running(&app.config().identifier) {
                std::process::exit(0);
            }
            let config_dir = app.path().app_config_dir()?;
            std::fs::create_dir_all(&config_dir)?;
            let thumbs_dir = app.path().app_cache_dir()?.join("thumbs");
            std::fs::create_dir_all(&thumbs_dir)?;
            let settings = Settings::load(&config_dir);
            let lang = settings.language.clone().unwrap_or_else(settings::system_language);
            app.manage(AppState { library: Mutex::new(None), settings: Mutex::new(settings), config_dir, thumbs_dir, cancel: AtomicBool::new(false) });

            menu::install(app.handle(), &lang)?;
            // Chaque commande de menu est transmise à l'interface, qui sait quoi faire
            app.on_menu_event(|app, event| quick::menu_event(app, event.id().as_ref()));
            if let Some(window) = app.get_webview_window("main") {
                window_frame::remember(&window);
                quick::keep_running_on_close(&window);
            }
            quick::setup(app.handle())?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            get_settings,
            save_prefs,
            set_ui_language,
            font_families,
            open_url,
            open_library,
            library_snapshot,
            rescan_library,
            import_icons,
            import_urls,
            import_favicons,
            cancel_task,
            online_search,
            import_online,
            paste_icons,
            copy_icons,
            clipboard_text,
            set_clipboard_text,
            rename_icon,
            delete_icons,
            update_icon_meta,
            update_icons_meta,
            optimize_icons,
            set_icon_tag,
            create_tag,
            update_tag,
            delete_tag,
            move_tag,
            create_search,
            update_search,
            delete_search,
            prepare_drag,
            start_drag,
            icon_svg_text,
            reveal_in_finder,
            reveal_path,
            export_icons,
            find_duplicates,
            merge_duplicates,
            keep_apart,
            export_pack,
            check_update,
            install_update,
            quick::quick_status,
            quick::set_quick,
            quick::quick_suspend,
            quick::quick_snapshot,
            quick::quick_hide,
            quick::quick_open,
            quick::quick_prepare,
            quick::quick_drag,
            quick::quick_copy,
        ])
        .build(tauri::generate_context!())
        .expect("impossible de lancer Glypho")
        .run(|app, event| quick::run_event(app, &event));
}
