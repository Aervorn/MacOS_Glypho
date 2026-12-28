//! Bibliothèque d'icônes rangée dans un dossier choisi par l'utilisateur.
//!
//! ```text
//! <dossier>/
//!   Icons/                  fichiers d'icônes, avec des noms aléatoires
//!   .glypho/
//!     library.json          version du format
//!     tags.json             tags, dans l'ordre de la barre latérale
//!     icons/<id>.json       métadonnées d'une icône (un fichier par icône)
//!     duplicates.json       paires marquées « ce ne sont pas des doublons »
//! ```
//!
//! Le dossier peut être sur iCloud Drive ou un disque partagé. Un fichier ajouté à la main dans
//! `Icons/` est repris à l'ouverture suivante (ou à [`Library::rescan`]) ; une icône dont le
//! fichier a disparu est masquée, et sa fiche gardée pour son retour.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::format::{self, Format};
use crate::model::{Icon, ImportData, ImportReport, MetaPatch, OptimizeReport, Snapshot, Tag, SavedSearch};
use crate::duplicates::{self, Pair};
use crate::names;
use crate::optimize;
use crate::svgmeta::{self, SvgMeta};

pub const ICONS_DIR: &str = "Icons";
pub const META_DIR: &str = ".glypho";
/// Version du format de la bibliothèque : une version plus récente est refusée.
pub const FORMAT_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct LibraryFile {
    format: u32,
    app: String,
}

pub struct Library {
    root: PathBuf,
    /// Dans l'ordre d'import.
    icons: Vec<Icon>,
    tags: Vec<Tag>,
    /// Collections intelligentes, dans l'ordre de création.
    searches: Vec<SavedSearch>,
    /// Paires d'icônes semblables que l'utilisateur a gardées séparées.
    not_duplicates: HashSet<Pair>,
    /// État de chaque JSON de `.glypho` quand Glypho l'a lu ou écrit : s'il diffère, un autre Mac l'a modifié
    /// (synchro) et il faut le relire avant de le réécrire.
    known: RefCell<HashMap<PathBuf, Stamp>>,
}

/// Date de modification et taille d'un fichier.
type Stamp = (SystemTime, u64);

fn stamp(path: &Path) -> Option<Stamp> {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

#[derive(Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct DuplicatesFile {
    #[serde(default)]
    not_duplicates: Vec<Pair>,
}

impl Library {
    /// Images déjà présentes dans `Icons/` alors que le dossier n'est pas une bibliothèque Glypho : un projet, par
    /// exemple. [`Library::open`] les ajouterait et renommerait leurs fichiers ; l'app demande donc avant.
    pub fn foreign_images(root: &Path) -> usize {
        if root.join(META_DIR).join("library.json").exists() {
            return 0;
        }
        let Ok(entries) = std::fs::read_dir(root.join(ICONS_DIR)) else { return 0 };
        entries
            .flatten()
            .map(|e| e.path())
            .filter(|path| {
                let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                // Un nom aléatoire de Glypho : une bibliothèque dont la synchro n'est pas terminée
                if stem.starts_with('.') || names::is_random_stem(stem) || !path.is_file() {
                    return false;
                }
                let mut head = Vec::new();
                let read = std::fs::File::open(path).and_then(|f| std::io::Read::read_to_end(&mut std::io::Read::take(f, 4096), &mut head));
                read.is_ok() && Format::detect(&head, path).is_some()
            })
            .count()
    }

    /// Ouvre la bibliothèque du dossier, ou la crée si le dossier n'en contient pas encore.
    pub fn open(root: &Path) -> Result<Library> {
        if !root.is_dir() {
            return Err(Error::NotALibrary(root.to_path_buf()));
        }
        let meta = root.join(META_DIR);
        std::fs::create_dir_all(meta.join("icons"))?;
        std::fs::create_dir_all(root.join(ICONS_DIR))?;
        let info = meta.join("library.json");
        if info.exists() {
            let file: LibraryFile = serde_json::from_slice(&std::fs::read(&info)?)?;
            if file.format > FORMAT_VERSION {
                return Err(Error::NewerLibrary(file.format));
            }
        } else {
            write_json(&info, &LibraryFile { format: FORMAT_VERSION, app: "Glypho".into() })?;
        }
        let mut known = HashMap::new();
        // L'état est relevé avant la lecture : un changement arrivé entre les deux sera relu plus tard
        let mut remember = |path: &Path| {
            if let Some(s) = stamp(path) {
                known.insert(path.to_path_buf(), s);
            }
        };
        let tags_path = meta.join("tags.json");
        remember(&tags_path);
        let tags: Vec<Tag> = if tags_path.exists() { serde_json::from_slice(&std::fs::read(&tags_path)?)? } else { Vec::new() };

        let mut icons = Vec::new();
        for entry in std::fs::read_dir(meta.join("icons"))? {
            let path = entry?.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            remember(&path);
            // Un fichier abîmé (synchro interrompue…) est ignoré plutôt que de bloquer l'ouverture
            if let Some(icon) = read_card(&path) {
                icons.push(icon);
            }
        }
        icons.sort_by(|a, b| a.imported.cmp(&b.imported).then_with(|| a.name.cmp(&b.name)));

        remember(&meta.join("duplicates.json"));
        remember(&meta.join("searches.json"));
        // Fichier facultatif : abîmé ou absent, aucune paire n'est écartée
        let not_duplicates = std::fs::read(meta.join("duplicates.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<DuplicatesFile>(&b).ok())
            .map(|f| f.not_duplicates.into_iter().collect())
            .unwrap_or_default();
        // Comme les paires écartées : abîmé ou absent, aucune collection plutôt qu'une bibliothèque fermée
        let searches = std::fs::read(meta.join("searches.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Vec<SavedSearch>>(&b).ok())
            .unwrap_or_default();
        let mut library = Library { root: root.to_path_buf(), icons, tags, searches, not_duplicates, known: RefCell::new(known) };
        library.rescan()?;
        library.fill_missing_analysis();
        // Les fichiers gardent un nom aléatoire (un échec, disque en lecture seule par exemple, n'empêche pas l'ouverture)
        let _ = library.randomize_file_names();
        Ok(library)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn icons_dir(&self) -> PathBuf {
        self.root.join(ICONS_DIR)
    }

    fn meta_path(&self, id: &str) -> PathBuf {
        self.root.join(META_DIR).join("icons").join(format!("{id}.json"))
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot { root: self.root.to_string_lossy().into_owned(), icons: self.icons.clone(), tags: self.tags.clone(), searches: self.searches.clone() }
    }

    pub fn icon(&self, id: &str) -> Option<&Icon> {
        self.icons.iter().find(|i| i.id == id)
    }

    /// Chemin du fichier de l'icône.
    pub fn icon_path(&self, id: &str) -> Option<PathBuf> {
        self.icon(id).map(|i| self.icons_dir().join(&i.file))
    }

    /// Icône à modifier, dans sa version la plus récente : la fiche est réécrite en entier ensuite.
    fn icon_mut(&mut self, id: &str) -> Result<&mut Icon> {
        self.reload_card(id);
        self.icons.iter_mut().find(|i| i.id == id).ok_or_else(|| Error::IconNotFound(id.to_string()))
    }

    fn save_icon(&self, icon: &Icon) -> Result<()> {
        self.write(&self.meta_path(&icon.id), icon)
    }

    fn save_tags(&self) -> Result<()> {
        self.write(&self.file("tags.json"), &self.tags)
    }

    /// Fichier de `.glypho/`.
    fn file(&self, name: &str) -> PathBuf {
        self.root.join(META_DIR).join(name)
    }

    /// Écrit un JSON et retient son état.
    fn write<T: Serialize>(&self, path: &Path, value: &T) -> Result<()> {
        write_json(path, value)?;
        if let Some(s) = stamp(path) {
            self.known.borrow_mut().insert(path.to_path_buf(), s);
        }
        Ok(())
    }

    /// Contenu du JSON s'il a changé sans passer par cette bibliothèque (un autre Mac, par la synchro).
    /// `None` : inchangé, absent, ou illisible pour l'instant (une synchro en cours : on réessaiera).
    fn changed<T: serde::de::DeserializeOwned>(&self, path: &Path) -> Option<T> {
        let now = stamp(path)?;
        if self.known.borrow().get(path) == Some(&now) {
            return None;
        }
        let value = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
        self.known.borrow_mut().insert(path.to_path_buf(), now);
        Some(value)
    }

    /// Reprend la fiche d'une icône si un autre Mac l'a modifiée. Renvoie `true` si elle a changé.
    fn reload_card(&mut self, id: &str) -> bool {
        let Some(fresh) = self.changed::<Icon>(&self.meta_path(id)) else { return false };
        // Copie de conflit (voir `read_card`)
        if fresh.id != id {
            return false;
        }
        match self.icons.iter_mut().find(|i| i.id == id) {
            Some(icon) if *icon != fresh => {
                *icon = fresh;
                true
            }
            _ => false,
        }
    }

    /// Reprend les tags, les collections et les paires écartées modifiés par un autre Mac.
    fn reload_lists(&mut self) -> bool {
        let mut changed = false;
        if let Some(tags) = self.changed::<Vec<Tag>>(&self.file("tags.json")) {
            changed |= tags != self.tags;
            self.tags = tags;
        }
        if let Some(searches) = self.changed::<Vec<SavedSearch>>(&self.file("searches.json")) {
            changed |= searches != self.searches;
            self.searches = searches;
        }
        if let Some(file) = self.changed::<DuplicatesFile>(&self.file("duplicates.json")) {
            self.not_duplicates = file.not_duplicates.into_iter().collect();
        }
        changed
    }

    /// Met la bibliothèque en accord avec le dossier `Icons/` : fichiers ajoutés à la main,
    /// supprimés ou modifiés hors de Glypho. Renvoie `true` si quelque chose a changé.
    pub fn rescan(&mut self) -> Result<bool> {
        let dir = self.icons_dir();
        let mut on_disk: HashMap<String, std::fs::Metadata> = HashMap::new();
        for entry in std::fs::read_dir(&dir)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            // Fichier disparu entre-temps (synchro en cours) : ignoré, pas une erreur
            let Ok(meta) = entry.metadata() else { continue };
            if name.starts_with('.') || !meta.is_file() {
                continue;
            }
            on_disk.insert(name, meta);
        }

        // Ce qu'un autre Mac a changé depuis : tags et fiches déjà chargées
        let mut changed = self.reload_lists();
        for id in self.icons.iter().map(|i| i.id.clone()).collect::<Vec<_>>() {
            changed |= self.reload_card(&id);
        }

        // Fichier absent : l'icône est masquée, mais sa fiche reste. La synchro peut livrer la fiche avant
        // le fichier, et une icône remise depuis la Corbeille retrouve ainsi ses tags.
        let before: HashSet<String> = self.icons.iter().map(|i| i.id.clone()).collect();
        self.icons.retain(|icon| on_disk.contains_key(&icon.file));

        // Fiches arrivées depuis l'ouverture (synchro, fichier revenu)
        let loaded: HashSet<String> = self.icons.iter().map(|i| i.id.clone()).collect();
        for entry in std::fs::read_dir(self.root.join(META_DIR).join("icons"))? {
            let path = entry?.path();
            let id = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            if path.extension().and_then(|e| e.to_str()) != Some("json") || loaded.contains(id) {
                continue;
            }
            let state = stamp(&path);
            if let Some(icon) = read_card(&path) {
                if on_disk.contains_key(&icon.file) {
                    if let Some(s) = state {
                        self.known.borrow_mut().insert(path, s);
                    }
                    self.icons.push(icon);
                }
            }
        }

        // Deux fiches pour un même fichier : la plus ancienne l'emporte. L'autre n'est supprimée que si
        // elle est vierge (créée automatiquement parce que le fichier est arrivé avant sa fiche).
        self.icons.sort_by(|a, b| a.imported.cmp(&b.imported).then_with(|| a.name.cmp(&b.name)));
        let mut seen = HashSet::new();
        let mut extra = Vec::new();
        self.icons.retain(|icon| {
            let keep = seen.insert(icon.file.clone());
            if !keep {
                extra.push(icon.clone());
            }
            keep
        });
        for icon in extra.iter().filter(|i| is_blank(i)) {
            let _ = std::fs::remove_file(self.meta_path(&icon.id));
        }
        changed |= before.len() != self.icons.len() || self.icons.iter().any(|i| !before.contains(&i.id));

        // Fichiers modifiés hors de Glypho : informations relues
        for i in 0..self.icons.len() {
            let meta = &on_disk[&self.icons[i].file];
            if format::modified_ms(meta) != self.icons[i].info.modified_ms || meta.len() != self.icons[i].info.bytes {
                let path = dir.join(&self.icons[i].file);
                if let Ok(info) = format::inspect(&path) {
                    self.icons[i].info = info;
                    self.save_icon(&self.icons[i])?;
                    changed = true;
                }
            }
        }

        // Fichiers sans fiche : ajoutés à la main dans le dossier
        let known: HashSet<String> = self.icons.iter().map(|i| i.file.clone()).collect();
        let mut new_files: Vec<&String> = on_disk.keys().filter(|f| !known.contains(*f)).collect();
        new_files.sort();
        for file in new_files {
            let path = dir.join(file);
            let Ok(info) = format::inspect(&path) else { continue };
            let stem = Path::new(file).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let icon = new_icon(file.clone(), stem, info, &on_disk[file], Vec::new());
            self.save_icon(&icon)?;
            self.icons.push(icon);
            changed = true;
        }
        Ok(changed)
    }

    /// Clarté et empreinte des icônes importées par une version précédente (ou dont l'empreinte a changé de
    /// format) : calculées une fois, en parallèle, puis enregistrées.
    fn fill_missing_analysis(&mut self) {
        let current = |info: &crate::model::FileInfo| {
            info.tone.is_some_and(|t| t.framed.is_some()) && info.fingerprint.as_deref().is_some_and(|f| f.is_empty() || f.starts_with(format::FINGERPRINT_VERSION))
        };
        let todo: Vec<usize> = (0..self.icons.len()).filter(|&i| !current(&self.icons[i].info)).collect();
        if todo.is_empty() {
            return;
        }
        let dir = self.icons_dir();
        let workers = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2).clamp(1, 8);
        let icons = &self.icons;
        let results: Vec<(usize, Option<Result<(crate::model::Tone, String)>>)> = std::thread::scope(|scope| {
            let handles: Vec<_> = todo
                .chunks(todo.len().div_ceil(workers))
                .map(|chunk| {
                    let dir = &dir;
                    scope.spawn(move || {
                        chunk
                            .iter()
                            .map(|&i| (i, read_file(dir, &icons[i]).ok().map(|(bytes, format)| format::analyze(&bytes, format))))
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            handles.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
        });
        for (i, analysis) in results {
            // Fichier illisible : on réessaiera à la prochaine ouverture
            let Some(analysis) = analysis else { continue };
            match analysis {
                Ok((tone, fingerprint)) => {
                    self.icons[i].info.tone = Some(tone);
                    self.icons[i].info.fingerprint = Some(fingerprint);
                }
                // Empreinte vide : « impossible à dessiner », pour ne pas réessayer à chaque ouverture
                Err(_) => {
                    self.icons[i].info.tone = Some(crate::model::Tone { framed: Some(false), ..Default::default() });
                    self.icons[i].info.fingerprint = Some(String::new());
                }
            }
            let _ = self.save_icon(&self.icons[i]);
        }
    }

    /// Donne un nom aléatoire aux fichiers qui n'en ont pas (« VS Code 2.svg »…). Le nom de l'icône ne
    /// change pas. Renvoie le nombre de fichiers renommés.
    pub fn randomize_file_names(&mut self) -> Result<usize> {
        let dir = self.icons_dir();
        let mut renamed = 0;
        for i in 0..self.icons.len() {
            let path = PathBuf::from(&self.icons[i].file);
            if names::is_random_stem(path.file_stem().and_then(|s| s.to_str()).unwrap_or("")) {
                continue;
            }
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            let target = names::random_path(&dir, &ext);
            // Un fichier qui ne se laisse pas renommer garde son nom
            if std::fs::rename(dir.join(&self.icons[i].file), &target).is_err() {
                continue;
            }
            self.icons[i].file = target.file_name().unwrap().to_string_lossy().into_owned();
            self.save_icon(&self.icons[i])?;
            renamed += 1;
        }
        Ok(renamed)
    }

    /// Tags demandés qui existent.
    fn known_tags(&self, tags: &[String]) -> Vec<String> {
        tags.iter().filter(|t| self.tags.iter().any(|x| &x.id == *t)).cloned().collect()
    }

    /// Copie les fichiers dans la bibliothèque. Un fichier identique (même contenu) à une icône
    /// déjà présente est ignoré ; un format inconnu est refusé. Les icônes ajoutées reçoivent `tags`.
    pub fn import(&mut self, paths: &[PathBuf], tags: &[String]) -> ImportReport {
        self.import_with(paths, tags, |_, _, _| true)
    }

    /// Comme [`Library::import`], avec le suivi de l'avancement : `progress(faits, total, nom)` est appelé après
    /// chaque fichier ; répondre `false` arrête l'import (les icônes déjà ajoutées restent). Les fichiers sont
    /// lus et analysés par lots, en parallèle.
    pub fn import_with(&mut self, paths: &[PathBuf], tags: &[String], mut progress: impl FnMut(usize, usize, &str) -> bool) -> ImportReport {
        let mut report = ImportReport::default();
        let tags = self.known_tags(tags);
        let mut hashes: HashSet<String> = self.icons.iter().map(|i| i.info.sha256.clone()).collect();
        let dir = self.icons_dir();
        let total = paths.len();
        let mut done = 0;

        for chunk in paths.chunks(ANALYSIS_CHUNK) {
            let inspected = parallel(chunk, |path| format::inspect(path));
            for (source, info) in chunk.iter().zip(inspected) {
                let label = source.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let result = (|| -> Result<Option<Icon>> {
                    let source_meta = std::fs::metadata(source)?;
                    let mut info = info?;
                    if hashes.contains(&info.sha256) {
                        return Ok(None);
                    }
                    let format = info.format.ok_or_else(|| Error::UnsupportedFormat(label.clone()))?;
                    let stem = source.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                    let target = names::random_path(&dir, extension_for(source, format));
                    std::fs::copy(source, &target)?;
                    let meta = embedded_meta(format, || std::fs::read(source).ok());
                    // Les dates du fichier copié sont celles de la copie : on garde celles de la bibliothèque
                    let copied = std::fs::metadata(&target)?;
                    info.modified_ms = format::modified_ms(&copied);
                    info.bytes = copied.len();
                    let file = target.file_name().unwrap().to_string_lossy().into_owned();
                    let mut icon = new_icon(file, stem, info, &source_meta, tags.clone());
                    apply_meta(&mut icon, meta);
                    Ok(Some(icon))
                })();
                if let Some(sha256) = self.finish_import(result, &label, &mut report) {
                    hashes.insert(sha256);
                }
                done += 1;
                if !progress(done, total, &label) {
                    report.cancelled = true;
                    return report;
                }
            }
        }
        report
    }

    /// Range le résultat d'un fichier importé dans le bilan (et enregistre la fiche). Renvoie l'empreinte de
    /// l'icône ajoutée : un fichier en échec ne doit pas faire passer le suivant, identique, pour un doublon.
    fn finish_import(&mut self, result: Result<Option<Icon>>, label: &str, report: &mut ImportReport) -> Option<String> {
        match result {
            Ok(Some(icon)) => {
                if let Err(e) = self.save_icon(&icon) {
                    // Notre copie, sans fiche, reviendrait plus tard sous un nom aléatoire ; l'original est intact
                    let _ = std::fs::remove_file(self.icons_dir().join(&icon.file));
                    report.failed.push((label.to_string(), e.code().to_string()));
                    return None;
                }
                let sha256 = icon.info.sha256.clone();
                report.added.push(icon.id.clone());
                self.icons.push(icon);
                return Some(sha256);
            }
            Ok(None) => report.duplicates.push(label.to_string()),
            Err(e) => report.failed.push((label.to_string(), e.code().to_string())),
        }
        None
    }

    /// Importe des contenus sans fichier (adresse web, presse-papiers), avec les mêmes règles que
    /// [`Library::import`] : doublons ignorés, format reconnu d'après le contenu.
    pub fn import_data(&mut self, items: Vec<ImportData>, tags: &[String]) -> ImportReport {
        self.import_data_with(&items, tags, |_, _, _| true)
    }

    /// Comme [`Library::import_data`], avec le suivi de l'avancement (voir [`Library::import_with`]).
    pub fn import_data_with(&mut self, items: &[ImportData], tags: &[String], mut progress: impl FnMut(usize, usize, &str) -> bool) -> ImportReport {
        let mut report = ImportReport::default();
        let tags = self.known_tags(tags);
        let mut hashes: HashSet<String> = self.icons.iter().map(|i| i.info.sha256.clone()).collect();
        let dir = self.icons_dir();
        let total = items.len();
        let mut done = 0;

        for chunk in items.chunks(ANALYSIS_CHUNK) {
            let inspected = parallel(chunk, |item| format::inspect_bytes(&item.bytes, Path::new(&item.name)));
            for (item, info) in chunk.iter().zip(inspected) {
                let label = item.name.clone();
                let result = (|| -> Result<Option<Icon>> {
                    let hint = Path::new(&item.name);
                    let mut info = info?;
                    if hashes.contains(&info.sha256) {
                        return Ok(None);
                    }
                    let format = info.format.ok_or_else(|| Error::UnsupportedFormat(label.clone()))?;
                    let stem = hint.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                    let stem = names::sanitize(&stem);
                    let target = names::random_path(&dir, extension_for(hint, format));
                    std::fs::write(&target, &item.bytes)?;
                    info.modified_ms = format::modified_ms(&std::fs::metadata(&target)?);
                    let file = target.file_name().unwrap().to_string_lossy().into_owned();
                    let mut icon = new_icon(file, stem, info, &std::fs::metadata(&target)?, tags.clone());
                    icon.source = item.source.trim().to_string();
                    icon.author = item.author.trim().to_string();
                    icon.license = item.license.trim().to_string();
                    apply_meta(&mut icon, embedded_meta(format, || Some(item.bytes.clone())));
                    Ok(Some(icon))
                })();
                if let Some(sha256) = self.finish_import(result, &label, &mut report) {
                    hashes.insert(sha256);
                }
                done += 1;
                if !progress(done, total, &label) {
                    report.cancelled = true;
                    return report;
                }
            }
        }
        report
    }

    /// Allège les fichiers de ces icônes (voir [`optimize`]) : le nouveau fichier prend la place de l'ancien, que
    /// `discard` retire (l'app le met à la Corbeille). L'icône garde son identifiant, ses tags et ses
    /// métadonnées ; seul son fichier change (donc aussi son extension si le format change). Les calculs se font
    /// par lots, en parallèle ; `progress(faits, total, nom)` est appelé après chaque icône, `false` arrête.
    pub fn optimize(
        &mut self,
        ids: &[String],
        max_side: u32,
        discard: impl Fn(&Path) -> std::io::Result<()>,
        mut progress: impl FnMut(usize, usize, &str) -> bool,
    ) -> OptimizeReport {
        let mut report = OptimizeReport::default();
        let dir = self.icons_dir();
        let todo: Vec<Icon> = ids.iter().filter_map(|id| self.icon(id).cloned()).collect();
        let total = todo.len();
        let mut done = 0;
        for chunk in todo.chunks(ANALYSIS_CHUNK) {
            let computed = parallel(chunk, |icon| {
                let (bytes, format) = read_file(&dir, icon)?;
                Ok::<_, Error>((bytes.len() as u64, optimize::optimize(&bytes, format, max_side)?))
            });
            for (icon, result) in chunk.iter().zip(computed) {
                match result {
                    Ok((before, Some((bytes, format)))) => match self.replace_file(&icon.id, &bytes, format, &discard) {
                        Ok(_) => {
                            report.optimized.push(icon.id.clone());
                            report.saved += before.saturating_sub(bytes.len() as u64);
                        }
                        Err(e) => report.failed.push((icon.name.clone(), e.code().to_string())),
                    },
                    Ok((_, None)) => report.unchanged += 1,
                    Err(e) => report.failed.push((icon.name.clone(), e.code().to_string())),
                }
                done += 1;
                if !progress(done, total, &icon.name) {
                    report.cancelled = true;
                    return report;
                }
            }
        }
        report
    }

    /// Remplace le fichier d'une icône par un nouveau contenu. L'ancien fichier est retiré par `discard` avant
    /// toute modification de la fiche : si cela échoue, rien n'a changé.
    pub fn replace_file(&mut self, id: &str, bytes: &[u8], format: Format, discard: impl Fn(&Path) -> std::io::Result<()>) -> Result<Icon> {
        let old = self.icon_path(id).ok_or_else(|| Error::IconNotFound(id.to_string()))?;
        let target = names::random_path(&self.icons_dir(), format.extension());
        let mut info = format::inspect_bytes(bytes, &target)?;
        std::fs::write(&target, bytes)?;
        if old.exists() {
            if let Err(e) = discard(&old) {
                let _ = std::fs::remove_file(&target);
                return Err(e.into());
            }
        }
        info.modified_ms = format::modified_ms(&std::fs::metadata(&target)?);
        let icon = self.icon_mut(id)?;
        icon.file = target.file_name().unwrap().to_string_lossy().into_owned();
        icon.info = info;
        let icon = icon.clone();
        self.save_icon(&icon)?;
        Ok(icon)
    }

    /// Change le nom affiché. Le fichier garde son nom aléatoire : plusieurs icônes peuvent s'appeler pareil.
    pub fn rename(&mut self, id: &str, name: &str) -> Result<Icon> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::EmptyName);
        }
        let icon = self.icon_mut(id)?;
        icon.name = name.to_string();
        let icon = icon.clone();
        self.save_icon(&icon)?;
        Ok(icon)
    }

    /// Supprime les icônes : `discard` reçoit tous les fichiers en une fois (l'app les met à la Corbeille). En cas
    /// d'échec, seules les icônes dont le fichier est vraiment parti sont retirées.
    pub fn delete(&mut self, ids: &[String], discard: impl Fn(&[PathBuf]) -> std::io::Result<()>) -> Result<()> {
        let targets: Vec<(String, PathBuf)> = ids.iter().filter_map(|id| Some((id.clone(), self.icon_path(id)?))).collect();
        let files: Vec<PathBuf> = targets.iter().map(|(_, p)| p.clone()).filter(|p| p.exists()).collect();
        let result = if files.is_empty() { Ok(()) } else { discard(&files) };
        let gone: HashSet<String> = targets.into_iter().filter(|(_, p)| !p.exists()).map(|(id, _)| id).collect();
        for id in &gone {
            let _ = std::fs::remove_file(self.meta_path(id));
        }
        self.icons.retain(|i| !gone.contains(&i.id));
        Ok(result?)
    }

    /// Groupes d'icônes identiques ou presque. `only` : ceux qui contiennent l'une de ces icônes.
    pub fn duplicate_groups(&self, only: Option<&[String]>) -> Vec<Vec<String>> {
        duplicates::groups(&self.icons, only, &self.not_duplicates)
    }

    /// L'icône que Glypho propose de garder dans un groupe.
    pub fn suggested_keep(&self, group: &[String]) -> Option<String> {
        let icons: Vec<&Icon> = group.iter().filter_map(|id| self.icon(id)).collect();
        duplicates::best(&icons).map(|i| i.id.clone())
    }

    /// « Ce ne sont pas des doublons » : les icônes du groupe ne seront plus rapprochées entre elles.
    pub fn keep_apart(&mut self, ids: &[String]) -> Result<()> {
        self.reload_lists();
        for (i, a) in ids.iter().enumerate() {
            for b in &ids[i + 1..] {
                self.not_duplicates.insert(duplicates::pair(a, b));
            }
        }
        // Les paires d'icônes supprimées depuis ne servent plus
        let known: HashSet<&str> = self.icons.iter().map(|i| i.id.as_str()).collect();
        self.not_duplicates.retain(|(a, b)| known.contains(a.as_str()) && known.contains(b.as_str()));
        let mut pairs: Vec<Pair> = self.not_duplicates.iter().cloned().collect();
        pairs.sort();
        self.write(&self.file("duplicates.json"), &DuplicatesFile { not_duplicates: pairs })
    }

    /// Fusionne des doublons dans `keep` : elle reçoit les tags des autres, reste ou devient favorite si l'une
    /// l'était, et complète ses informations vides (auteur, licence, source, notes, date de création la plus
    /// ancienne). Les autres fichiers sont ensuite jetés par `discard` (la Corbeille).
    pub fn merge(&mut self, keep: &str, others: &[String], discard: impl Fn(&[PathBuf]) -> std::io::Result<()>) -> Result<Icon> {
        let others: Vec<Icon> = others.iter().filter(|id| id.as_str() != keep).filter_map(|id| self.icon(id).cloned()).collect();
        let icon = self.icon_mut(keep)?;
        for other in &others {
            for tag in &other.tags {
                if !icon.tags.contains(tag) {
                    icon.tags.push(tag.clone());
                }
            }
            icon.favorite |= other.favorite;
            for (mine, theirs) in [(&mut icon.author, &other.author), (&mut icon.license, &other.license), (&mut icon.source, &other.source)] {
                if mine.trim().is_empty() && !theirs.trim().is_empty() {
                    *mine = theirs.clone();
                }
            }
            if !other.notes.trim().is_empty() && !icon.notes.contains(other.notes.trim()) {
                icon.notes = if icon.notes.trim().is_empty() { other.notes.trim().to_string() } else { format!("{}\n{}", icon.notes.trim_end(), other.notes.trim()) };
            }
            if !other.created.is_empty() && (icon.created.is_empty() || other.created < icon.created) {
                icon.created = other.created.clone();
            }
        }
        let icon = icon.clone();
        self.save_icon(&icon)?;
        let ids: Vec<String> = others.into_iter().map(|o| o.id).collect();
        // Un tag illustré par une icône fusionnée prend celle qui reste
        self.reload_lists();
        let mut retagged = false;
        for tag in &mut self.tags {
            if tag.symbol.strip_prefix("icon:").is_some_and(|id| ids.iter().any(|i| i == id)) {
                tag.symbol = format!("icon:{keep}");
                retagged = true;
            }
        }
        if retagged {
            self.save_tags()?;
        }
        self.delete(&ids, discard)?;
        Ok(icon)
    }

    pub fn update_meta(&mut self, id: &str, patch: MetaPatch) -> Result<Icon> {
        let icon = self.icon_mut(id)?;
        apply_patch(icon, &patch);
        let icon = icon.clone();
        self.save_icon(&icon)?;
        Ok(icon)
    }

    /// Applique les mêmes changements à plusieurs icônes (éditeur de masse).
    pub fn update_meta_many(&mut self, ids: &[String], patch: &MetaPatch) -> Result<()> {
        for id in ids {
            let icon = self.icon_mut(id)?;
            apply_patch(icon, patch);
            let icon = icon.clone();
            self.save_icon(&icon)?;
        }
        Ok(())
    }

    /// Ajoute (`on`) ou retire le tag des icônes.
    pub fn set_tag(&mut self, ids: &[String], tag: &str, on: bool) -> Result<()> {
        self.reload_lists();
        if !self.tags.iter().any(|t| t.id == tag) {
            return Err(Error::TagNotFound(tag.to_string()));
        }
        for id in ids {
            let icon = self.icon_mut(id)?;
            let has = icon.tags.iter().any(|t| t == tag);
            if has == on {
                continue;
            }
            if on {
                icon.tags.push(tag.to_string());
            } else {
                icon.tags.retain(|t| t != tag);
            }
            let icon = icon.clone();
            self.save_icon(&icon)?;
        }
        Ok(())
    }

    pub fn create_tag(&mut self, name: &str, color: &str, symbol: &str) -> Result<Tag> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::EmptyName);
        }
        let tag = Tag { id: uuid::Uuid::new_v4().to_string(), name: name.to_string(), color: color.to_string(), symbol: symbol.trim().to_string(), parent: String::new() };
        self.reload_lists();
        self.tags.push(tag.clone());
        self.save_tags()?;
        Ok(tag)
    }

    /// Change ce qui est donné (`None` : inchangé). `symbol` vide : plus de symbole.
    pub fn update_tag(&mut self, id: &str, name: Option<&str>, color: Option<&str>, symbol: Option<&str>) -> Result<Tag> {
        self.reload_lists();
        let tag = self.tags.iter_mut().find(|t| t.id == id).ok_or_else(|| Error::TagNotFound(id.to_string()))?;
        if let Some(name) = name {
            let name = name.trim();
            if name.is_empty() {
                return Err(Error::EmptyName);
            }
            tag.name = name.to_string();
        }
        if let Some(color) = color {
            tag.color = color.to_string();
        }
        if let Some(symbol) = symbol {
            tag.symbol = symbol.trim().to_string();
        }
        let tag = tag.clone();
        self.save_tags()?;
        Ok(tag)
    }

    /// Supprime le tag (les icônes restent dans la bibliothèque). Ses sous-tags prennent sa place.
    pub fn delete_tag(&mut self, id: &str) -> Result<()> {
        self.reload_lists();
        if let Some(position) = self.tags.iter().position(|t| t.id == id) {
            let removed = self.tags.remove(position);
            // Les sous-tags rangés avant lui dans le fichier ne comptent plus dans sa position
            let position = position - self.tags[..position].iter().filter(|t| t.parent == id).count();
            let (mut children, mut others): (Vec<Tag>, Vec<Tag>) = std::mem::take(&mut self.tags).into_iter().partition(|t| t.parent == id);
            for child in &mut children {
                child.parent = removed.parent.clone();
            }
            others.splice(position..position, children);
            self.tags = others;
            self.save_tags()?;
        }
        // Une collection limitée à ce tag cherche désormais partout ; sans texte, elle montrerait tout : retirée
        if self.searches.iter().any(|s| s.view == "tag" && s.value == id) {
            self.searches.retain_mut(|s| {
                if s.view != "tag" || s.value != id {
                    return true;
                }
                s.view = "all".to_string();
                s.value.clear();
                !s.query.is_empty()
            });
            self.save_searches()?;
        }
        let ids: Vec<String> = self.icons.iter().filter(|i| i.tags.iter().any(|t| t == id)).map(|i| i.id.clone()).collect();
        for icon_id in ids {
            let icon = self.icon_mut(&icon_id)?;
            icon.tags.retain(|t| t != id);
            let icon = icon.clone();
            self.save_icon(&icon)?;
        }
        Ok(())
    }

    /// Range le tag sous `parent` (`None` : premier niveau), juste avant `before` ; sans `before` (ou s'il
    /// n'est pas du même parent), à la suite des autres.
    pub fn move_tag(&mut self, id: &str, parent: Option<&str>, before: Option<&str>) -> Result<()> {
        self.reload_lists();
        let from = self.tags.iter().position(|t| t.id == id).ok_or_else(|| Error::TagNotFound(id.to_string()))?;
        let parent = parent.unwrap_or("");
        if !parent.is_empty() {
            if !self.tags.iter().any(|t| t.id == parent) {
                return Err(Error::TagNotFound(parent.to_string()));
            }
            // On remonte depuis le futur parent : y croiser le tag déplacé créerait une boucle. La longueur est
            // bornée au cas où le fichier (synchronisé) en contiendrait déjà une.
            let mut current = parent;
            for _ in 0..=self.tags.len() {
                if current == id {
                    return Err(Error::TagCycle);
                }
                match self.tags.iter().find(|t| t.id == current) {
                    Some(tag) if !tag.parent.is_empty() => current = &tag.parent,
                    _ => break,
                }
            }
        }
        let parent = parent.to_string();
        let mut tag = self.tags.remove(from);
        let position = before
            .and_then(|b| self.tags.iter().position(|t| t.id == b && t.parent == parent))
            .unwrap_or(self.tags.len());
        tag.parent = parent;
        self.tags.insert(position, tag);
        self.save_tags()
    }

    /// Enregistre une recherche : le texte tapé et la vue dans laquelle il s'applique.
    pub fn create_search(&mut self, name: &str, query: &str, view: &str, value: &str) -> Result<SavedSearch> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::EmptyName);
        }
        let search = SavedSearch {
            id: uuid::Uuid::new_v4().to_string(),
            name: name.to_string(),
            query: query.trim().to_string(),
            view: view.to_string(),
            value: value.to_string(),
        };
        self.reload_lists();
        self.searches.push(search.clone());
        self.save_searches()?;
        Ok(search)
    }

    pub fn update_search(&mut self, id: &str, name: &str, query: &str) -> Result<()> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::EmptyName);
        }
        self.reload_lists();
        let search = self.searches.iter_mut().find(|s| s.id == id).ok_or_else(|| Error::SearchNotFound(id.to_string()))?;
        search.name = name.to_string();
        search.query = query.trim().to_string();
        self.save_searches()
    }

    /// Retire la collection ; les icônes ne sont pas touchées.
    pub fn delete_search(&mut self, id: &str) -> Result<()> {
        self.reload_lists();
        self.searches.retain(|s| s.id != id);
        self.save_searches()
    }

    fn save_searches(&self) -> Result<()> {
        self.write(&self.file("searches.json"), &self.searches)
    }

    /// Contenu et format du fichier d'une icône.
    pub fn read(&self, id: &str) -> Result<(Vec<u8>, Format)> {
        let icon = self.icon(id).ok_or_else(|| Error::IconNotFound(id.to_string()))?;
        read_file(&self.icons_dir(), icon)
    }
}

/// Lit une fiche. Une copie de conflit (« <id> 2.json ») est ignorée : la prendre pour l'originale
/// ferait écrire ou supprimer la mauvaise fiche.
fn read_card(path: &Path) -> Option<Icon> {
    let icon: Icon = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    (path.file_stem()?.to_str()? == icon.id).then_some(icon)
}

/// Fiche à laquelle l'utilisateur n'a rien ajouté.
fn is_blank(icon: &Icon) -> bool {
    let stem = Path::new(&icon.file).file_stem().and_then(|s| s.to_str()).unwrap_or("");
    icon.name == stem && icon.tags.is_empty() && !icon.favorite && [&icon.author, &icon.license, &icon.source, &icon.notes].iter().all(|v| v.is_empty())
}

/// Contenu et format du fichier d'une icône, dans le dossier `Icons/`.
fn read_file(dir: &Path, icon: &Icon) -> Result<(Vec<u8>, Format)> {
    let path = dir.join(&icon.file);
    let bytes = std::fs::read(&path)?;
    let format = icon.info.format.or_else(|| Format::detect(&bytes, &path)).ok_or_else(|| Error::UnsupportedFormat(icon.file.clone()))?;
    Ok((bytes, format))
}

/// Applique `job` à chaque élément, en parallèle, et rend les résultats dans l'ordre.
/// Un fichier qui ferait paniquer un décodeur est rendu comme illisible, sans interrompre les autres.
fn parallel<T: Sync, R: Send>(items: &[T], job: impl Fn(&T) -> Result<R> + Sync) -> Vec<Result<R>> {
    std::thread::scope(|scope| {
        let job = &job;
        let handles: Vec<_> = items.iter().map(|item| scope.spawn(move || job(item))).collect();
        handles.into_iter().map(|h| h.join().unwrap_or_else(|_| Err(Error::Decode("decoder failure".into())))).collect()
    })
}

/// Nombre de fichiers lus et analysés à la fois pendant un import.
const ANALYSIS_CHUNK: usize = 8;

/// Reprend dans la fiche ce que le fichier dit de lui, sans remplacer ce qu'on sait déjà.
/// Le titre ne devient le nom que si le nom d'origine ne disait rien.
fn apply_meta(icon: &mut Icon, meta: SvgMeta) {
    let fill = |field: &mut String, value: String| {
        if field.is_empty() {
            *field = value;
        }
    };
    fill(&mut icon.author, meta.author);
    fill(&mut icon.license, meta.license);
    fill(&mut icon.source, meta.source);
    fill(&mut icon.notes, meta.description);
    if !meta.created.is_empty() {
        icon.created = meta.created;
    }
    if svgmeta::better_name(&icon.name, &meta.title) {
        icon.name = names::sanitize(&meta.title);
    }
}

/// Champs donnés par `patch` ; les absents ne changent pas.
fn apply_patch(icon: &mut Icon, patch: &MetaPatch) {
    let set = |field: &mut String, value: &Option<String>| {
        if let Some(v) = value {
            *field = v.trim().to_string();
        }
    };
    set(&mut icon.author, &patch.author);
    set(&mut icon.license, &patch.license);
    set(&mut icon.source, &patch.source);
    set(&mut icon.notes, &patch.notes);
    set(&mut icon.created, &patch.created);
    if let Some(f) = patch.favorite {
        icon.favorite = f;
    }
}

/// Extension du fichier copié : celle d'origine si elle correspond au format, sinon l'extension usuelle.
fn extension_for(source: &Path, format: Format) -> &'static str {
    let ext = source.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    match (format, ext.as_str()) {
        (Format::Jpeg, "jpeg") => "jpeg",
        (Format::Tiff, "tif") => "tif",
        _ => format.extension(),
    }
}

/// Métadonnées d'un SVG ; les autres formats n'en ont pas que Glypho lise.
fn embedded_meta(format: Format, bytes: impl FnOnce() -> Option<Vec<u8>>) -> SvgMeta {
    match format {
        Format::Svg => bytes().map(|b| svgmeta::read(&b)).unwrap_or_default(),
        _ => SvgMeta::default(),
    }
}

fn new_icon(file: String, name: String, info: crate::model::FileInfo, source: &std::fs::Metadata, tags: Vec<String>) -> Icon {
    let created = source
        .created()
        .or_else(|_| source.modified())
        .ok()
        .map(|t| chrono::DateTime::<chrono::Local>::from(t).format("%Y-%m-%d").to_string())
        .unwrap_or_default();
    Icon {
        id: uuid::Uuid::new_v4().to_string(),
        file,
        name,
        tags,
        favorite: false,
        author: String::new(),
        license: String::new(),
        source: String::new(),
        notes: String::new(),
        created,
        imported: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
        info,
    }
}

/// Écrit un JSON lisible, d'abord dans un fichier temporaire puis par renommage : une
/// interruption ne laisse jamais un fichier à moitié écrit.
fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let tmp = path.with_extension("json.tmp");
    let mut data = serde_json::to_vec_pretty(value)?;
    data.push(b'\n');
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::tests::{red_png, STAR};

    fn setup() -> (tempfile::TempDir, tempfile::TempDir, Library) {
        let lib_dir = tempfile::tempdir().unwrap();
        let src = tempfile::tempdir().unwrap();
        std::fs::write(src.path().join("star.svg"), STAR).unwrap();
        std::fs::write(src.path().join("red.png"), red_png(16, 16)).unwrap();
        std::fs::write(src.path().join("notes.txt"), "hello").unwrap();
        let lib = Library::open(lib_dir.path()).unwrap();
        (lib_dir, src, lib)
    }

    /// « Corbeille » des tests.
    fn remove_all(files: &[PathBuf]) -> std::io::Result<()> {
        files.iter().try_for_each(std::fs::remove_file)
    }

    #[test]
    fn svg_metadata_fills_the_card_without_replacing_the_source() {
        let (_lib_dir, src, mut lib) = setup();
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8" xmlns:dc="http://purl.org/dc/elements/1.1/"><title>Rocket</title><desc>Take-off</desc><metadata><dc:creator>Ada</dc:creator><dc:rights>MIT</dc:rights></metadata><rect width="8" height="8"/></svg>"#;
        std::fs::write(src.path().join("icon.svg"), svg).unwrap();
        let report = lib.import(&[src.path().join("icon.svg")], &[]);
        let icon = lib.icon(&report.added[0]).unwrap();
        // Le titre devient le nom affiché ; le fichier garde un nom aléatoire
        assert_eq!(icon.name, "Rocket");
        assert!(is_random_file(&icon.file, "svg"), "{}", icon.file);
        assert_eq!((icon.author.as_str(), icon.license.as_str(), icon.notes.as_str()), ("Ada", "MIT", "Take-off"));
        assert!(lib.icons_dir().join(&icon.file).is_file());

        // Import depuis le web : l'auteur donné par la source l'emporte, un nom parlant reste
        let data = ImportData { name: "star-big.svg".into(), bytes: svg.replace("Take-off", "Other").into_bytes(), source: String::new(), author: "Site".into(), license: String::new() };
        let report = lib.import_data(vec![data], &[]);
        let icon = lib.icon(&report.added[0]).unwrap();
        assert_eq!((icon.name.as_str(), icon.author.as_str(), icon.license.as_str()), ("star-big", "Site", "MIT"));
    }

    #[test]
    fn saved_searches_survive_reopening_and_follow_deleted_tags() {
        let (lib_dir, _src, mut lib) = setup();
        let tag = lib.create_tag("Brands", "blue", "").unwrap();
        let a = lib.create_search(" Arrows ", " arrow ", "all", "").unwrap();
        let b = lib.create_search("Brand arrows", "arrow", "tag", &tag.id).unwrap();
        lib.create_search("Brands", "", "tag", &tag.id).unwrap();
        assert!(lib.create_search("  ", "x", "all", "").is_err());
        lib.update_search(&a.id, "Flèches", "arrow svg").unwrap();

        lib.delete_tag(&tag.id).unwrap();
        let searches = Library::open(lib_dir.path()).unwrap().snapshot().searches;
        assert_eq!(searches.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Flèches", "Brand arrows"]);
        assert_eq!(searches[0].query, "arrow svg");
        assert_eq!((searches[1].view.as_str(), searches[1].value.as_str()), ("all", ""));

        lib.delete_search(&b.id).unwrap();
        assert_eq!(lib.snapshot().searches.len(), 1);
    }

    #[test]
    fn import_copies_files_and_skips_duplicates() {
        let (lib_dir, src, mut lib) = setup();
        let tag = lib.create_tag("Brands", "blue", "").unwrap();
        let paths = vec![src.path().join("star.svg"), src.path().join("red.png"), src.path().join("notes.txt")];
        let report = lib.import(&paths, std::slice::from_ref(&tag.id));
        assert_eq!(report.added.len(), 2);
        assert_eq!(report.failed.len(), 1);
        let star = lib.snapshot().icons.into_iter().find(|i| i.name == "star").unwrap();
        assert!(is_random_file(&star.file, "svg"));
        assert!(lib_dir.path().join("Icons").join(&star.file).exists());
        assert!(lib.snapshot().icons.iter().all(|i| i.tags == [tag.id.clone()]));

        // Même contenu sous un autre nom : doublon
        std::fs::copy(src.path().join("star.svg"), src.path().join("star-copy.svg")).unwrap();
        let report = lib.import(&[src.path().join("star-copy.svg")], &[]);
        assert_eq!(report.duplicates, ["star-copy.svg"]);

        // Rouverte, la bibliothèque retrouve tout
        let reopened = Library::open(lib_dir.path()).unwrap();
        assert_eq!(reopened.snapshot().icons.len(), 2);
        assert_eq!(reopened.snapshot().tags.len(), 1);
    }

    #[test]
    fn import_data_writes_downloaded_content() {
        let (lib_dir, _src, mut lib) = setup();
        let items = vec![
            ImportData { name: "home icon".into(), bytes: STAR.as_bytes().to_vec(), source: "https://example.com/home".into(), author: "Jane".into(), license: "MIT".into() },
            ImportData { name: "copie.svg".into(), bytes: STAR.as_bytes().to_vec(), source: String::new(), author: String::new(), license: String::new() },
            ImportData { name: "page.html".into(), bytes: b"<html></html>".to_vec(), source: String::new(), author: String::new(), license: String::new() },
            ImportData { name: "pixel.jpg".into(), bytes: red_png(8, 8), source: String::new(), author: String::new(), license: String::new() },
        ];
        let report = lib.import_data(items, &[]);
        assert_eq!(report.added.len(), 2);
        assert_eq!(report.duplicates, ["copie.svg"]);
        assert_eq!(report.failed.len(), 1);
        let icon = lib.icon(&report.added[0]).unwrap();
        // Sans extension : celle du format reconnu ; la source est gardée
        assert_eq!(icon.name, "home icon");
        assert!(is_random_file(&icon.file, "svg"));
        assert_eq!(icon.source, "https://example.com/home");
        assert_eq!((icon.author.as_str(), icon.license.as_str()), ("Jane", "MIT"));
        // Extension trompeuse : le contenu l'emporte
        let pixel = lib.icon(&report.added[1]).unwrap();
        assert!(is_random_file(&pixel.file, "png"));
        assert!(lib_dir.path().join("Icons").join(&pixel.file).exists());
    }

    #[test]
    fn merges_duplicates_and_remembers_kept_apart() {
        let (lib_dir, src, mut lib) = setup();
        let big = STAR.replace("width=\"24\" height=\"24\"", "width=\"512\" height=\"512\"");
        std::fs::write(src.path().join("star-big.svg"), &big).unwrap();
        let first = lib.import(&[src.path().join("star.svg"), src.path().join("red.png")], &[]);
        let second = lib.import(&[src.path().join("star-big.svg")], &[]);
        let (star, big_id) = (first.added[0].clone(), second.added[0].clone());

        let groups = lib.duplicate_groups(Some(&second.added));
        assert_eq!(groups, vec![vec![star.clone(), big_id.clone()]]);
        assert_eq!(lib.suggested_keep(&groups[0]).as_deref(), Some(big_id.as_str()), "le SVG le plus grand");

        // Les informations de l'autre complètent celle qu'on garde
        let tag = lib.create_tag("Étoiles", "yellow", "").unwrap();
        lib.set_tag(std::slice::from_ref(&star), &tag.id, true).unwrap();
        lib.update_meta(&star, MetaPatch { author: Some("Jane".into()), favorite: Some(true), ..Default::default() }).unwrap();
        let kept = lib.merge(&big_id, std::slice::from_ref(&star), remove_all).unwrap();
        assert_eq!(kept.tags, [tag.id.clone()]);
        assert!(kept.favorite);
        assert_eq!(kept.author, "Jane");
        assert!(lib.icon(&star).is_none());
        assert_eq!(std::fs::read_dir(lib_dir.path().join("Icons")).unwrap().count(), 2, "le fichier fusionné est parti");

        // « Pas des doublons » : retenu, même après réouverture
        lib.import(&[src.path().join("star.svg")], &[]);
        let group = lib.duplicate_groups(None).remove(0);
        lib.keep_apart(&group).unwrap();
        assert!(lib.duplicate_groups(None).is_empty());
        assert!(Library::open(lib_dir.path()).unwrap().duplicate_groups(None).is_empty());
    }

    /// Nom de fichier aléatoire de Glypho (12 chiffres hexadécimaux) avec cette extension.
    fn is_random_file(file: &str, ext: &str) -> bool {
        let path = Path::new(file);
        path.extension().and_then(|e| e.to_str()) == Some(ext) && names::is_random_stem(path.file_stem().and_then(|s| s.to_str()).unwrap_or(""))
    }

    #[test]
    fn rename_keeps_the_random_file_and_allows_identical_names() {
        let (lib_dir, src, mut lib) = setup();
        std::fs::copy(src.path().join("star.svg"), src.path().join("other.svg")).unwrap();
        std::fs::write(src.path().join("other.svg"), STAR.replace("#f5a524", "#00aa00")).unwrap();
        let report = lib.import(&[src.path().join("star.svg"), src.path().join("other.svg")], &[]);
        let (a, b) = (report.added[0].clone(), report.added[1].clone());
        let file_a = lib.icon(&a).unwrap().file.clone();
        // Deux icônes portent le même nom, sans « 2 » nulle part
        let renamed_a = lib.rename(&a, "VS Code").unwrap();
        let renamed_b = lib.rename(&b, "VS Code").unwrap();
        assert_eq!((renamed_a.name.as_str(), renamed_b.name.as_str()), ("VS Code", "VS Code"));
        assert_eq!(renamed_a.file, file_a, "le fichier n'est pas renommé");
        assert_ne!(renamed_a.file, renamed_b.file);
        assert!(lib_dir.path().join("Icons").join(&file_a).exists());
        assert!(lib.rename(&a, "  ").is_err());
        assert_eq!(Library::open(lib_dir.path()).unwrap().icon(&b).unwrap().name, "VS Code");
    }

    #[test]
    fn existing_files_get_random_names_when_the_library_opens() {
        let (lib_dir, src, mut lib) = setup();
        let report = lib.import(&[src.path().join("star.svg")], &[]);
        let id = report.added[0].clone();
        // Fichier d'une version précédente : nommé d'après l'icône
        let old = lib.icon(&id).unwrap().file.clone();
        std::fs::rename(lib_dir.path().join("Icons").join(&old), lib_dir.path().join("Icons/VS Code 2.svg")).unwrap();
        lib.icons[0].file = "VS Code 2.svg".into();
        lib.icons[0].name = "VS Code".into();
        lib.save_icon(&lib.icons[0].clone()).unwrap();
        // Un fichier ajouté à la main dans le Finder
        std::fs::copy(src.path().join("red.png"), lib_dir.path().join("Icons/Rouge.png")).unwrap();

        let reopened = Library::open(lib_dir.path()).unwrap();
        let icons = reopened.snapshot().icons;
        assert_eq!(icons.len(), 2);
        assert!(icons.iter().all(|i| is_random_file(&i.file, if i.name == "Rouge" { "png" } else { "svg" })), "{icons:?}");
        assert!(icons.iter().any(|i| i.name == "VS Code"));
        assert!(!lib_dir.path().join("Icons/VS Code 2.svg").exists());
        // Rien à refaire à la réouverture
        assert_eq!(Library::open(lib_dir.path()).unwrap().snapshot().icons.iter().map(|i| &i.file).collect::<Vec<_>>(), icons.iter().map(|i| &i.file).collect::<Vec<_>>());
    }

    #[test]
    fn import_reports_progress_and_can_be_cancelled() {
        let (_lib_dir, src, mut lib) = setup();
        for n in 0..5 {
            std::fs::write(src.path().join(format!("i{n}.svg")), STAR.replace("#f5a524", &format!("#00{n}{n}00"))).unwrap();
        }
        let paths: Vec<PathBuf> = (0..5).map(|n| src.path().join(format!("i{n}.svg"))).collect();
        let mut seen = Vec::new();
        let report = lib.import_with(&paths, &[], |done, total, name| {
            seen.push((done, total, name.to_string()));
            done < 3
        });
        assert_eq!(seen.iter().map(|(d, t, _)| (*d, *t)).collect::<Vec<_>>(), [(1, 5), (2, 5), (3, 5)]);
        assert_eq!(seen[0].2, "i0.svg");
        assert!(report.cancelled);
        assert_eq!(report.added.len(), 3);
        assert_eq!(lib.snapshot().icons.len(), 3);
    }

    #[test]
    fn bulk_update_changes_every_selected_icon() {
        let (_lib_dir, src, mut lib) = setup();
        let report = lib.import(&[src.path().join("star.svg"), src.path().join("red.png")], &[]);
        lib.update_meta(&report.added[0], MetaPatch { notes: Some("garde".into()), ..Default::default() }).unwrap();
        let patch = MetaPatch { license: Some(" MIT ".into()), author: Some("Jane".into()), created: Some("2025-05-01".into()), ..Default::default() };
        lib.update_meta_many(&report.added, &patch).unwrap();
        for id in &report.added {
            let icon = lib.icon(id).unwrap();
            assert_eq!((icon.license.as_str(), icon.author.as_str(), icon.created.as_str()), ("MIT", "Jane", "2025-05-01"));
        }
        assert_eq!(lib.icon(&report.added[0]).unwrap().notes, "garde", "un champ absent du changement n'est pas touché");
        assert!(lib.update_meta_many(&["absent".to_string()], &patch).is_err());
    }

    #[test]
    fn rescan_follows_the_folder() {
        let (lib_dir, src, mut lib) = setup();
        let report = lib.import(&[src.path().join("star.svg")], &[]);
        let star_file = lib.icon(&report.added[0]).unwrap().file.clone();
        // Ajout et suppression à la main dans le Finder
        std::fs::copy(src.path().join("red.png"), lib_dir.path().join("Icons/added.png")).unwrap();
        std::fs::remove_file(lib_dir.path().join("Icons").join(star_file)).unwrap();
        assert!(lib.rescan().unwrap());
        let snap = lib.snapshot();
        assert_eq!(snap.icons.len(), 1);
        assert_eq!(snap.icons[0].name, "added");
        assert_eq!(snap.icons[0].info.format, Some(Format::Png));
        assert!(!lib.rescan().unwrap());
    }

    #[test]
    fn tags_and_metadata() {
        let (_lib_dir, src, mut lib) = setup();
        let report = lib.import(&[src.path().join("star.svg"), src.path().join("red.png")], &[]);
        let a = lib.create_tag("A", "red", "emoji:🎨").unwrap();
        let b = lib.create_tag("B", "green", "").unwrap();
        lib.set_tag(&report.added, &a.id, true).unwrap();
        lib.set_tag(&report.added[..1], &b.id, true).unwrap();
        assert_eq!(lib.icon(&report.added[0]).unwrap().tags.len(), 2);
        lib.delete_tag(&a.id).unwrap();
        assert_eq!(lib.icon(&report.added[1]).unwrap().tags.len(), 0);
        lib.move_tag(&b.id, None, None).unwrap();
        assert_eq!(lib.update_tag(&b.id, None, None, Some("lucide:star")).unwrap().symbol, "lucide:star");
        assert_eq!(lib.update_tag(&b.id, Some("B2"), None, None).unwrap().symbol, "lucide:star");
        assert_eq!(lib.update_tag(&b.id, None, None, Some("")).unwrap().symbol, "");

        let icon = lib
            .update_meta(&report.added[0], MetaPatch { author: Some(" Jane ".into()), license: Some("MIT".into()), ..Default::default() })
            .unwrap();
        assert_eq!(icon.author, "Jane");
        assert_eq!(icon.license, "MIT");

        lib.delete(&report.added[..1], remove_all).unwrap();
        assert_eq!(lib.snapshot().icons.len(), 1);
    }

    #[test]
    fn refuses_a_newer_library() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join(".glypho")).unwrap();
        std::fs::write(dir.path().join(".glypho/library.json"), r#"{"format": 99, "app": "Glypho"}"#).unwrap();
        assert!(matches!(Library::open(dir.path()), Err(Error::NewerLibrary(99))));
    }

    #[test]
    fn subtags_move_and_survive_reopening() {
        let (dir, _src, mut lib) = setup();
        let a = lib.create_tag("A", "red", "").unwrap();
        let b = lib.create_tag("B", "green", "").unwrap();
        let c = lib.create_tag("C", "blue", "").unwrap();
        let d = lib.create_tag("D", "blue", "").unwrap();
        let names = |lib: &Library| lib.snapshot().tags.iter().map(|t| t.name.clone()).collect::<Vec<_>>();
        // Réorganiser au premier niveau
        lib.move_tag(&d.id, None, Some(&a.id)).unwrap();
        assert_eq!(names(&lib), ["D", "A", "B", "C"]);
        // Sous-catégories, avec un ordre propre
        lib.move_tag(&b.id, Some(&a.id), None).unwrap();
        lib.move_tag(&c.id, Some(&a.id), Some(&b.id)).unwrap();
        assert_eq!(names(&lib), ["D", "A", "C", "B"]);
        // Pas de boucle : ni dans lui-même, ni dans un descendant
        assert!(matches!(lib.move_tag(&a.id, Some(&a.id), None), Err(Error::TagCycle)));
        assert!(matches!(lib.move_tag(&a.id, Some(&b.id), None), Err(Error::TagCycle)));
        assert!(matches!(lib.move_tag(&a.id, Some("absent"), None), Err(Error::TagNotFound(_))));
        let mut lib = Library::open(dir.path()).unwrap();
        assert_eq!(lib.snapshot().tags.iter().filter(|t| t.parent == a.id).count(), 2);
        // Le parent supprimé : ses sous-tags remontent à sa place
        lib.delete_tag(&a.id).unwrap();
        assert_eq!(names(&lib), ["D", "C", "B"]);
        assert!(lib.snapshot().tags.iter().all(|t| t.parent.is_empty()));
    }


    #[test]
    fn optimize_replaces_big_files_and_keeps_the_rest() {
        let (_l, src, mut lib) = setup();
        let mut seed = 99u32;
        let noisy = image::RgbaImage::from_fn(1500, 1500, |_, _| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            image::Rgba([(seed >> 8) as u8, (seed >> 16) as u8, (seed >> 24) as u8, 255])
        });
        std::fs::write(src.path().join("big.png"), format::png_bytes(&noisy).unwrap()).unwrap();
        // Petite icône déjà compacte : elle doit rester telle quelle
        let (compact, _) = optimize::optimize(&red_png(16, 16), Format::Png, 512).unwrap().unwrap();
        std::fs::write(src.path().join("red.png"), compact).unwrap();
        lib.import(&[src.path().join("big.png"), src.path().join("red.png")], &[]);
        let big = lib.icons.iter().find(|i| i.name == "big").unwrap().clone();
        let red = lib.icons.iter().find(|i| i.name == "red").unwrap().clone();
        lib.update_meta(&big.id, MetaPatch { author: Some("Moi".into()), ..Default::default() }).unwrap();
        let old_path = lib.icon_path(&big.id).unwrap();

        let trashed = std::cell::RefCell::new(Vec::new());
        let mut steps = Vec::new();
        let report = lib.optimize(
            &[big.id.clone(), red.id.clone()],
            512,
            |p| {
                trashed.borrow_mut().push(p.to_path_buf());
                Ok(())
            },
            |done, total, _| {
                steps.push((done, total));
                true
            },
        );
        assert_eq!(report.optimized, vec![big.id.clone()]);
        assert_eq!(report.unchanged, 1);
        assert!(report.saved > 100_000);
        assert_eq!(steps, vec![(1, 2), (2, 2)]);
        // L'ancien fichier est parti à la « Corbeille », le nouveau est là, la fiche suit
        assert_eq!(*trashed.borrow(), vec![old_path]);
        let after = lib.icon(&big.id).unwrap();
        assert_ne!(after.file, big.file);
        assert!(lib.icon_path(&big.id).unwrap().exists());
        assert_eq!((after.info.width, after.info.height), (512, 512));
        assert_eq!(after.author, "Moi");
        assert_ne!(after.info.sha256, big.info.sha256);
        // Intact après une réouverture
        let reopened = Library::open(lib.root()).unwrap();
        assert_eq!(reopened.icon(&big.id).unwrap().file, after.file);
    }

    #[test]
    fn optimize_changes_nothing_when_the_trash_fails() {
        let (_l, src, mut lib) = setup();
        let mut seed = 5u32;
        let noisy = image::RgbaImage::from_fn(900, 900, |_, _| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            image::Rgba([(seed >> 8) as u8, (seed >> 16) as u8, (seed >> 24) as u8, 255])
        });
        std::fs::write(src.path().join("big.png"), format::png_bytes(&noisy).unwrap()).unwrap();
        lib.import(&[src.path().join("big.png")], &[]);
        let id = lib.icons[0].id.clone();
        let before = lib.icon(&id).unwrap().clone();
        let report = lib.optimize(&[id.clone()], 300, |_| Err(std::io::Error::other("corbeille indisponible")), |_, _, _| true);
        assert!(report.optimized.is_empty());
        assert_eq!(report.failed.len(), 1);
        assert_eq!(lib.icon(&id).unwrap().file, before.file);
        // Aucun fichier orphelin : seul l'original reste dans Icons/
        assert_eq!(std::fs::read_dir(lib.icons_dir()).unwrap().count(), 1);
    }

    #[test]
    fn optimize_can_be_cancelled() {
        let (_l, src, mut lib) = setup();
        lib.import(&[src.path().join("star.svg"), src.path().join("red.png")], &[]);
        let ids: Vec<String> = lib.icons.iter().map(|i| i.id.clone()).collect();
        let report = lib.optimize(&ids, 512, |_| Ok(()), |_, _, _| false);
        assert!(report.cancelled);
    }

    /// Prépare un second dossier qui a reçu les fiches et les tags, mais pas encore le fichier de l'icône.
    fn half_synced() -> (tempfile::TempDir, tempfile::TempDir, Icon, PathBuf) {
        let (lib_dir, src, mut lib) = setup();
        let id = lib.import(&[src.path().join("star.svg")], &[]).added[0].clone();
        let tag = lib.create_tag("Logos", "#ff0000", "").unwrap();
        lib.set_tag(std::slice::from_ref(&id), &tag.id, true).unwrap();
        lib.rename(&id, "Mon étoile").unwrap();
        let icon = lib.icon(&id).unwrap().clone();

        let other = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(other.path().join(".glypho/icons")).unwrap();
        std::fs::create_dir_all(other.path().join("Icons")).unwrap();
        for f in ["library.json".to_string(), "tags.json".to_string(), format!("icons/{id}.json")] {
            std::fs::copy(lib_dir.path().join(".glypho").join(&f), other.path().join(".glypho").join(&f)).unwrap();
        }
        let original = lib_dir.path().join("Icons").join(&icon.file);
        let keep = src.path().join(&icon.file);
        std::fs::copy(original, &keep).unwrap();
        (other, src, icon, keep)
    }

    #[test]
    fn a_card_waits_for_its_file() {
        let (other, _src, icon, file) = half_synced();
        let mut lib = Library::open(other.path()).unwrap();
        let card = other.path().join(".glypho/icons").join(format!("{}.json", icon.id));
        assert!(card.exists(), "la fiche a été supprimée avant l'arrivée du fichier");
        std::fs::copy(file, other.path().join("Icons").join(&icon.file)).unwrap();
        lib.rescan().unwrap();
        let back = &lib.snapshot().icons[0];
        assert_eq!((&back.id, &back.name, &back.tags), (&icon.id, &icon.name, &icon.tags));
    }

    #[test]
    fn a_card_arriving_after_its_file_wins() {
        let (other, _src, icon, file) = half_synced();
        let card = other.path().join(".glypho/icons").join(format!("{}.json", icon.id));
        let later = std::fs::read(&card).unwrap();
        std::fs::remove_file(&card).unwrap();
        let mut lib = Library::open(other.path()).unwrap();
        std::fs::copy(file, other.path().join("Icons").join(&icon.file)).unwrap();
        lib.rescan().unwrap();
        std::fs::write(&card, later).unwrap();
        lib.rescan().unwrap();
        let snap = lib.snapshot();
        assert_eq!(snap.icons.len(), 1);
        assert_eq!((&snap.icons[0].id, &snap.icons[0].name), (&icon.id, &icon.name));
    }

    #[test]
    fn extra_cards_are_kept_quiet() {
        let (lib_dir, src, mut lib) = setup();
        let id = lib.import(&[src.path().join("star.svg")], &[]).added[0].clone();
        let cards = lib_dir.path().join(".glypho/icons");
        let card = cards.join(format!("{id}.json"));
        // Copie de conflit d'une synchro, et seconde fiche annotée pour le même fichier
        std::fs::copy(&card, cards.join(format!("{id} 2.json"))).unwrap();
        let mut twin = lib.icon(&id).unwrap().clone();
        twin.id = "twin".into();
        twin.notes = "à garder".into();
        twin.imported = "2999-01-01T00:00:00Z".into();
        write_json(&cards.join("twin.json"), &twin).unwrap();

        assert!(!lib.rescan().unwrap());
        let reopened = Library::open(lib_dir.path()).unwrap().snapshot();
        assert_eq!(reopened.icons.len(), 1);
        assert_eq!(reopened.icons[0].id, id);
        assert!(card.exists() && cards.join("twin.json").exists());
    }
    #[test]
    fn changes_made_on_another_mac_are_kept() {
        // Deux bibliothèques ouvertes sur le même dossier : deux Mac qui partagent iCloud Drive
        let (dir, src, mut here) = setup();
        let ids = here.import(&[src.path().join("star.svg"), src.path().join("red.png")], &[]).added;
        let old = here.create_tag("Ancien", "blue", "").unwrap();
        let mut there = Library::open(dir.path()).unwrap();

        let logos = there.create_tag("Logos", "red", "").unwrap();
        there.set_tag(&ids[..1], &logos.id, true).unwrap();
        there.rename(&ids[1], "Carré rouge").unwrap();

        // Au retour dans la fenêtre, les changements de l'autre Mac apparaissent
        assert!(here.rescan().unwrap());
        assert_eq!(here.icon(&ids[0]).unwrap().tags, [logos.id.clone()]);
        assert_eq!(here.icon(&ids[1]).unwrap().name, "Carré rouge");
        assert!(!here.rescan().unwrap(), "rien de nouveau");

        // Même sans relecture, modifier ici n'efface pas ce qui a été fait là-bas
        there.update_meta(&ids[0], MetaPatch { author: Some("Ada Lovelace".into()), ..Default::default() }).unwrap();
        there.create_tag("Bleus", "blue", "").unwrap();
        here.update_meta(&ids[0], MetaPatch { license: Some("MIT".into()), ..Default::default() }).unwrap();
        here.update_tag(&old.id, Some("Archives"), None, None).unwrap();
        let after = Library::open(dir.path()).unwrap().snapshot();
        let star = after.icons.iter().find(|i| i.id == ids[0]).unwrap();
        assert_eq!((star.author.as_str(), star.license.as_str()), ("Ada Lovelace", "MIT"));
        assert_eq!(after.tags.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["Archives", "Logos", "Bleus"]);
    }

    #[test]
    fn a_half_failed_deletion_only_removes_what_is_gone() {
        let (_dir, src, mut lib) = setup();
        let ids = lib.import(&[src.path().join("star.svg"), src.path().join("red.png")], &[]).added;
        let result = lib.delete(&ids, |files| {
            assert_eq!(files.len(), 2, "toute la sélection en une fois");
            std::fs::remove_file(&files[0])?;
            Err(std::io::Error::other("corbeille indisponible"))
        });
        assert!(result.is_err());
        assert_eq!(lib.snapshot().icons.iter().map(|i| i.id.clone()).collect::<Vec<_>>(), ids[1..]);
    }

    #[test]
    fn a_failed_import_leaves_nothing_behind() {
        let (dir, src, mut lib) = setup();
        // Dossier des fiches impossible à écrire : un fichier à sa place
        let cards = dir.path().join(".glypho/icons");
        std::fs::remove_dir_all(&cards).unwrap();
        std::fs::write(&cards, "").unwrap();
        std::fs::copy(src.path().join("star.svg"), src.path().join("same.svg")).unwrap();
        let report = lib.import(&[src.path().join("star.svg"), src.path().join("same.svg")], &[]);
        assert!(report.added.is_empty() && report.duplicates.is_empty(), "{report:?}");
        assert!(report.failed.iter().all(|(_, code)| code == "io") && report.failed.len() == 2);
        assert_eq!(std::fs::read_dir(dir.path().join("Icons")).unwrap().count(), 0);
        assert!(src.path().join("star.svg").exists());
    }

    #[test]
    fn merging_the_icon_of_a_tag_keeps_its_symbol() {
        let (_dir, src, mut lib) = setup();
        let ids = lib.import(&[src.path().join("star.svg"), src.path().join("red.png")], &[]).added;
        let tag = lib.create_tag("Étoiles", "yellow", &format!("icon:{}", ids[0])).unwrap();
        lib.merge(&ids[1], &ids[..1], remove_all).unwrap();
        assert_eq!(lib.snapshot().tags.iter().find(|t| t.id == tag.id).unwrap().symbol, format!("icon:{}", ids[1]));
    }
    #[test]
    fn images_of_another_project_are_noticed_before_opening() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(Library::foreign_images(dir.path()), 0, "dossier vide");
        let icons = dir.path().join("Icons");
        std::fs::create_dir(&icons).unwrap();
        std::fs::write(icons.join("home.svg"), STAR).unwrap();
        std::fs::write(icons.join("logo"), red_png(4, 4)).unwrap();
        std::fs::write(icons.join("index.ts"), "export {}").unwrap();
        std::fs::write(icons.join(".DS_Store"), "").unwrap();
        // Fichier d'une bibliothèque Glypho dont les fiches ne sont pas encore arrivées
        std::fs::write(icons.join("0123456789ab.svg"), STAR).unwrap();
        assert_eq!(Library::foreign_images(dir.path()), 2);
        assert!(icons.join("home.svg").exists() && !dir.path().join(".glypho").exists(), "rien n'est modifié");
        // Une fois la bibliothèque créée, plus rien à demander
        Library::open(dir.path()).unwrap();
        std::fs::write(icons.join("ajout.svg"), STAR).unwrap();
        assert_eq!(Library::foreign_images(dir.path()), 0);
    }
}
