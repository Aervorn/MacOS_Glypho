//! Bibliothèque d'icônes rangée dans un dossier choisi par l'utilisateur.
//!
//! ```text
//! <dossier>/
//!   Icons/                  fichiers d'icônes, avec des noms lisibles
//!   .glypho/
//!     library.json          version du format
//!     tags.json             tags, dans l'ordre de la barre latérale
//!     icons/<id>.json       métadonnées d'une icône (un fichier par icône)
//!     duplicates.json       paires marquées « ce ne sont pas des doublons »
//! ```
//!
//! Le dossier peut être sur iCloud Drive ou un disque partagé. Un fichier ajouté à la main dans
//! `Icons/` est repris à l'ouverture suivante (ou à [`Library::rescan`]) ; une icône dont le
//! fichier a disparu est retirée.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::format::{self, Format};
use crate::model::{Icon, ImportData, ImportReport, MetaPatch, Snapshot, Tag, SavedSearch};
use crate::duplicates::{self, Pair};
use crate::names;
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
}

#[derive(Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct DuplicatesFile {
    #[serde(default)]
    not_duplicates: Vec<Pair>,
}

impl Library {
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
        let tags_path = meta.join("tags.json");
        let tags: Vec<Tag> = if tags_path.exists() { serde_json::from_slice(&std::fs::read(&tags_path)?)? } else { Vec::new() };

        let mut icons = Vec::new();
        for entry in std::fs::read_dir(meta.join("icons"))? {
            let path = entry?.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            // Un fichier abîmé (synchro interrompue…) est ignoré plutôt que de bloquer l'ouverture
            if let Ok(icon) = std::fs::read(&path).map_err(Error::from).and_then(|b| Ok(serde_json::from_slice::<Icon>(&b)?)) {
                icons.push(icon);
            }
        }
        icons.sort_by(|a, b| a.imported.cmp(&b.imported).then_with(|| a.name.cmp(&b.name)));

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
        let mut library = Library { root: root.to_path_buf(), icons, tags, searches, not_duplicates };
        library.rescan()?;
        library.fill_missing_analysis();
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

    fn icon_mut(&mut self, id: &str) -> Result<&mut Icon> {
        self.icons.iter_mut().find(|i| i.id == id).ok_or_else(|| Error::IconNotFound(id.to_string()))
    }

    fn save_icon(&self, icon: &Icon) -> Result<()> {
        write_json(&self.meta_path(&icon.id), icon)
    }

    fn save_tags(&self) -> Result<()> {
        write_json(&self.root.join(META_DIR).join("tags.json"), &self.tags)
    }

    /// Met la bibliothèque en accord avec le dossier `Icons/` : fichiers ajoutés à la main,
    /// supprimés ou modifiés hors de Glypho. Renvoie `true` si quelque chose a changé.
    pub fn rescan(&mut self) -> Result<bool> {
        let dir = self.icons_dir();
        let mut on_disk: HashMap<String, std::fs::Metadata> = HashMap::new();
        for entry in std::fs::read_dir(&dir)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let meta = entry.metadata()?;
            if name.starts_with('.') || !meta.is_file() {
                continue;
            }
            on_disk.insert(name, meta);
        }

        let mut changed = false;
        // Icônes dont le fichier a disparu (ou en double sur le même fichier)
        let mut seen = HashSet::new();
        let mut removed = Vec::new();
        self.icons.retain(|icon| {
            let keep = on_disk.contains_key(&icon.file) && seen.insert(icon.file.clone());
            if !keep {
                removed.push(icon.id.clone());
            }
            keep
        });
        for id in removed {
            changed = true;
            let _ = std::fs::remove_file(self.meta_path(&id));
        }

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

    /// Clarté et empreinte des icônes importées par une version précédente : calculées une fois, puis
    /// enregistrées.
    fn fill_missing_analysis(&mut self) {
        for i in 0..self.icons.len() {
            let info = &self.icons[i].info;
            if info.tone.is_some_and(|t| t.framed.is_some()) && info.fingerprint.is_some() {
                continue;
            }
            let Ok((bytes, format)) = self.read(&self.icons[i].id) else { continue };
            match format::analyze(&bytes, format) {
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

    /// Copie les fichiers dans la bibliothèque. Un fichier identique (même contenu) à une icône
    /// déjà présente est ignoré ; un format inconnu est refusé. Les icônes ajoutées reçoivent `tags`.
    pub fn import(&mut self, paths: &[PathBuf], tags: &[String]) -> ImportReport {
        let mut report = ImportReport::default();
        let tags: Vec<String> = tags.iter().filter(|t| self.tags.iter().any(|x| &x.id == *t)).cloned().collect();
        let mut hashes: HashSet<String> = self.icons.iter().map(|i| i.info.sha256.clone()).collect();
        let dir = self.icons_dir();

        for source in paths {
            let label = source.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let result = (|| -> Result<Option<Icon>> {
                let source_meta = std::fs::metadata(source)?;
                let mut info = format::inspect(source)?;
                if !hashes.insert(info.sha256.clone()) {
                    return Ok(None);
                }
                let format = info.format.ok_or_else(|| Error::UnsupportedFormat(label.clone()))?;
                let stem = source.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                let target = names::unique_path(&dir, &names::sanitize(&stem), extension_for(source, format), |_| false);
                std::fs::copy(source, &target)?;
                let meta = embedded_meta(format, || std::fs::read(source).ok());
                // Les dates du fichier copié sont celles de la copie : on garde celles de la bibliothèque
                let copied = std::fs::metadata(&target)?;
                info.modified_ms = format::modified_ms(&copied);
                info.bytes = copied.len();
                let file = target.file_name().unwrap().to_string_lossy().into_owned();
                let mut icon = new_icon(file, stem, info, &source_meta, tags.clone());
                self.apply_meta(&mut icon, meta)?;
                Ok(Some(icon))
            })();
            match result {
                Ok(Some(icon)) => {
                    if let Err(e) = self.save_icon(&icon) {
                        report.failed.push((label, e.to_string()));
                        continue;
                    }
                    report.added.push(icon.id.clone());
                    self.icons.push(icon);
                }
                Ok(None) => report.duplicates.push(label),
                Err(e) => report.failed.push((label, e.code().to_string())),
            }
        }
        report
    }

    /// Reprend dans la fiche ce que le fichier dit de lui, sans remplacer ce qu'on sait déjà.
    /// Le titre ne devient le nom (et celui du fichier) que si le nom d'origine ne disait rien.
    fn apply_meta(&self, icon: &mut Icon, meta: SvgMeta) -> Result<()> {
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
            let stem = names::sanitize(&meta.title);
            let dir = self.icons_dir();
            let extension = Path::new(&icon.file).extension().and_then(|e| e.to_str()).unwrap_or("svg").to_string();
            let target = names::unique_path(&dir, &stem, &extension, |_| false);
            std::fs::rename(dir.join(&icon.file), &target)?;
            icon.file = target.file_name().unwrap().to_string_lossy().into_owned();
            icon.name = stem;
        }
        Ok(())
    }

    /// Importe des contenus sans fichier (adresse web, presse-papiers), avec les mêmes règles que
    /// [`Library::import`] : doublons ignorés, format reconnu d'après le contenu.
    pub fn import_data(&mut self, items: Vec<ImportData>, tags: &[String]) -> ImportReport {
        let mut report = ImportReport::default();
        let tags: Vec<String> = tags.iter().filter(|t| self.tags.iter().any(|x| &x.id == *t)).cloned().collect();
        let mut hashes: HashSet<String> = self.icons.iter().map(|i| i.info.sha256.clone()).collect();
        let dir = self.icons_dir();

        for item in items {
            let label = item.name.clone();
            let result = (|| -> Result<Option<Icon>> {
                let hint = Path::new(&item.name);
                let mut info = format::inspect_bytes(&item.bytes, hint)?;
                if !hashes.insert(info.sha256.clone()) {
                    return Ok(None);
                }
                let format = info.format.ok_or_else(|| Error::UnsupportedFormat(label.clone()))?;
                let stem = hint.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                let stem = names::sanitize(&stem);
                let target = names::unique_path(&dir, &stem, extension_for(hint, format), |_| false);
                std::fs::write(&target, &item.bytes)?;
                info.modified_ms = format::modified_ms(&std::fs::metadata(&target)?);
                let file = target.file_name().unwrap().to_string_lossy().into_owned();
                let mut icon = new_icon(file, stem, info, &std::fs::metadata(&target)?, tags.clone());
                icon.source = item.source.trim().to_string();
                icon.author = item.author.trim().to_string();
                icon.license = item.license.trim().to_string();
                self.apply_meta(&mut icon, embedded_meta(format, || Some(item.bytes.clone())))?;
                Ok(Some(icon))
            })();
            match result {
                Ok(Some(icon)) => {
                    if let Err(e) = self.save_icon(&icon) {
                        report.failed.push((label, e.to_string()));
                        continue;
                    }
                    report.added.push(icon.id.clone());
                    self.icons.push(icon);
                }
                Ok(None) => report.duplicates.push(label),
                Err(e) => report.failed.push((label, e.code().to_string())),
            }
        }
        report
    }

    pub fn rename(&mut self, id: &str, name: &str) -> Result<Icon> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::EmptyName);
        }
        let dir = self.icons_dir();
        let icon = self.icon_mut(id)?.clone();
        let ext = Path::new(&icon.file).extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
        let wanted = names::sanitize(name);
        let current_stem = Path::new(&icon.file).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let mut file = icon.file.clone();
        if wanted != current_stem {
            // Seule la casse change : renommage direct (le disque ne distingue pas les deux noms)
            let target = if wanted.to_lowercase() == current_stem.to_lowercase() {
                dir.join(if ext.is_empty() { wanted.clone() } else { format!("{wanted}.{ext}") })
            } else {
                names::unique_path(&dir, &wanted, &ext, |_| false)
            };
            std::fs::rename(dir.join(&icon.file), &target)?;
            file = target.file_name().unwrap().to_string_lossy().into_owned();
        }
        let icon = self.icon_mut(id)?;
        icon.name = name.to_string();
        icon.file = file;
        let icon = icon.clone();
        self.save_icon(&icon)?;
        Ok(icon)
    }

    /// Supprime les icônes : `discard` reçoit chaque fichier (l'app le met à la Corbeille).
    pub fn delete(&mut self, ids: &[String], discard: impl Fn(&Path) -> std::io::Result<()>) -> Result<()> {
        for id in ids {
            let Some(path) = self.icon_path(id) else { continue };
            if path.exists() {
                discard(&path)?;
            }
            let _ = std::fs::remove_file(self.meta_path(id));
            self.icons.retain(|i| &i.id != id);
        }
        Ok(())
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
        write_json(&self.root.join(META_DIR).join("duplicates.json"), &DuplicatesFile { not_duplicates: pairs })
    }

    /// Fusionne des doublons dans `keep` : elle reçoit les tags des autres, reste ou devient favorite si l'une
    /// l'était, et complète ses informations vides (auteur, licence, source, notes, date de création la plus
    /// ancienne). Les autres fichiers sont ensuite jetés par `discard` (la Corbeille).
    pub fn merge(&mut self, keep: &str, others: &[String], discard: impl Fn(&Path) -> std::io::Result<()>) -> Result<Icon> {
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
        self.delete(&ids, discard)?;
        Ok(icon)
    }

    pub fn update_meta(&mut self, id: &str, patch: MetaPatch) -> Result<Icon> {
        let icon = self.icon_mut(id)?;
        let set = |field: &mut String, value: Option<String>| {
            if let Some(v) = value {
                *field = v.trim().to_string();
            }
        };
        set(&mut icon.author, patch.author);
        set(&mut icon.license, patch.license);
        set(&mut icon.source, patch.source);
        set(&mut icon.notes, patch.notes);
        set(&mut icon.created, patch.created);
        if let Some(f) = patch.favorite {
            icon.favorite = f;
        }
        let icon = icon.clone();
        self.save_icon(&icon)?;
        Ok(icon)
    }

    /// Ajoute (`on`) ou retire le tag des icônes.
    pub fn set_tag(&mut self, ids: &[String], tag: &str, on: bool) -> Result<()> {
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
        self.tags.push(tag.clone());
        self.save_tags()?;
        Ok(tag)
    }

    /// Change ce qui est donné (`None` : inchangé). `symbol` vide : plus de symbole.
    pub fn update_tag(&mut self, id: &str, name: Option<&str>, color: Option<&str>, symbol: Option<&str>) -> Result<Tag> {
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
        self.searches.push(search.clone());
        self.save_searches()?;
        Ok(search)
    }

    pub fn update_search(&mut self, id: &str, name: &str, query: &str) -> Result<()> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::EmptyName);
        }
        let search = self.searches.iter_mut().find(|s| s.id == id).ok_or_else(|| Error::SearchNotFound(id.to_string()))?;
        search.name = name.to_string();
        search.query = query.trim().to_string();
        self.save_searches()
    }

    /// Retire la collection ; les icônes ne sont pas touchées.
    pub fn delete_search(&mut self, id: &str) -> Result<()> {
        self.searches.retain(|s| s.id != id);
        self.save_searches()
    }

    fn save_searches(&self) -> Result<()> {
        write_json(&self.root.join(META_DIR).join("searches.json"), &self.searches)
    }

    /// Contenu et format du fichier d'une icône.
    pub fn read(&self, id: &str) -> Result<(Vec<u8>, Format)> {
        let icon = self.icon(id).ok_or_else(|| Error::IconNotFound(id.to_string()))?;
        let path = self.icons_dir().join(&icon.file);
        let bytes = std::fs::read(&path)?;
        let format = icon.info.format.or_else(|| Format::detect(&bytes, &path)).ok_or_else(|| Error::UnsupportedFormat(icon.file.clone()))?;
        Ok((bytes, format))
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

    #[test]
    fn svg_metadata_fills_the_card_without_replacing_the_source() {
        let (_lib_dir, src, mut lib) = setup();
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8" xmlns:dc="http://purl.org/dc/elements/1.1/"><title>Rocket</title><desc>Take-off</desc><metadata><dc:creator>Ada</dc:creator><dc:rights>MIT</dc:rights></metadata><rect width="8" height="8"/></svg>"#;
        std::fs::write(src.path().join("icon.svg"), svg).unwrap();
        let report = lib.import(&[src.path().join("icon.svg")], &[]);
        let icon = lib.icon(&report.added[0]).unwrap();
        assert_eq!((icon.name.as_str(), icon.file.as_str()), ("Rocket", "Rocket.svg"));
        assert_eq!((icon.author.as_str(), icon.license.as_str(), icon.notes.as_str()), ("Ada", "MIT", "Take-off"));
        assert!(lib.icons_dir().join("Rocket.svg").is_file());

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
        assert!(lib_dir.path().join("Icons/star.svg").exists());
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
        assert_eq!(icon.file, "home icon.svg");
        assert_eq!(icon.source, "https://example.com/home");
        assert_eq!((icon.author.as_str(), icon.license.as_str()), ("Jane", "MIT"));
        // Extension trompeuse : le contenu l'emporte
        assert_eq!(lib.icon(&report.added[1]).unwrap().file, "pixel.png");
        assert!(lib_dir.path().join("Icons/pixel.png").exists());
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
        let kept = lib.merge(&big_id, std::slice::from_ref(&star), |p| std::fs::remove_file(p)).unwrap();
        assert_eq!(kept.tags, [tag.id.clone()]);
        assert!(kept.favorite);
        assert_eq!(kept.author, "Jane");
        assert!(lib.icon(&star).is_none());
        assert!(!lib_dir.path().join("Icons/star.svg").exists());

        // « Pas des doublons » : retenu, même après réouverture
        lib.import(&[src.path().join("star.svg")], &[]);
        let group = lib.duplicate_groups(None).remove(0);
        lib.keep_apart(&group).unwrap();
        assert!(lib.duplicate_groups(None).is_empty());
        assert!(Library::open(lib_dir.path()).unwrap().duplicate_groups(None).is_empty());
    }

    #[test]
    fn rename_renames_the_file() {
        let (lib_dir, src, mut lib) = setup();
        let report = lib.import(&[src.path().join("star.svg")], &[]);
        let id = &report.added[0];
        let icon = lib.rename(id, "Gold star").unwrap();
        assert_eq!(icon.file, "Gold star.svg");
        assert!(lib_dir.path().join("Icons/Gold star.svg").exists());
        assert!(!lib_dir.path().join("Icons/star.svg").exists());
        // Changement de casse seulement
        let icon = lib.rename(id, "gold Star").unwrap();
        assert_eq!(icon.file, "gold Star.svg");
        assert!(lib.rename(id, "  ").is_err());
    }

    #[test]
    fn rescan_follows_the_folder() {
        let (lib_dir, src, mut lib) = setup();
        lib.import(&[src.path().join("star.svg")], &[]);
        // Ajout et suppression à la main dans le Finder
        std::fs::copy(src.path().join("red.png"), lib_dir.path().join("Icons/added.png")).unwrap();
        std::fs::remove_file(lib_dir.path().join("Icons/star.svg")).unwrap();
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

        lib.delete(&report.added[..1], |p| std::fs::remove_file(p)).unwrap();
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

}
