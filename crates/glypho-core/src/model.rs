//! Données enregistrées dans la bibliothèque (JSON) et envoyées à l'interface.

use serde::{Deserialize, Serialize};

use crate::format::Format;

/// Une icône : son fichier dans `Icons/` et ses métadonnées.
///
/// Enregistrée dans `.glypho/icons/<id>.json`, un fichier par icône : deux Mac qui
/// partagent la bibliothèque par iCloud Drive ne modifient jamais le même fichier en même temps
/// pour deux icônes différentes.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Icon {
    pub id: String,
    /// Nom du fichier dans `Icons/` (sans dossier).
    pub file: String,
    /// Nom affiché, indépendant du fichier (dont le nom est aléatoire).
    pub name: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub favorite: bool,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub license: String,
    /// Adresse d'origine (site, dépôt…).
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub notes: String,
    /// Date de création de l'icône (AAAA-MM-JJ), modifiable. Par défaut, celle du fichier importé.
    #[serde(default)]
    pub created: String,
    /// Date d'import (RFC 3339).
    #[serde(default)]
    pub imported: String,
    /// Mémoire du fichier : recalculée si le fichier change (date de modification différente).
    #[serde(default)]
    pub info: FileInfo,
}

/// Ce que Glypho a lu dans le fichier.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FileInfo {
    pub format: Option<Format>,
    /// Dimensions en pixels (pour un SVG : taille déclarée, arrondie). Pour un ICO ou un ICNS :
    /// la plus grande image du fichier.
    pub width: u32,
    pub height: u32,
    /// Tailles contenues dans un ICO ou un ICNS (côté en pixels), sinon vide.
    #[serde(default)]
    pub sizes: Vec<u32>,
    pub bytes: u64,
    /// Date de modification du fichier, en millisecondes.
    pub modified_ms: i64,
    /// Empreinte SHA-256 du contenu, pour repérer les doublons à l'import.
    #[serde(default)]
    pub sha256: String,
    /// Clarté du dessin : absente pour une fiche d'une version précédente (calculée à l'ouverture).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tone: Option<Tone>,
    /// Empreinte visuelle (préfixe de version, puis chiffres hexadécimaux) : repère les icônes presque identiques (même dessin,
    /// autre taille ou autre format). Voir `duplicates`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fingerprint: Option<String>,
}

/// Part des pixels visibles très sombres et très clairs (de 0 à 1). L'interface s'en sert pour poser
/// un fond de contraste sous une icône qui se confondrait avec l'apparence (texte noir en mode sombre,
/// logo blanc en mode clair).
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Tone {
    pub dark: f32,
    pub light: f32,
    /// L'icône a son propre fond (pastille, icône d'app…) avec un dessin qui s'en détache : un fond de
    /// contraste n'apporterait rien. Absent pour une fiche d'une version précédente (recalculé à l'ouverture).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub framed: Option<bool>,
}

/// Un tag. Chaque tag est un « dossier » de la barre latérale ; une icône peut en avoir plusieurs.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Tag {
    pub id: String,
    pub name: String,
    /// Couleur de la pastille (nom d'une couleur de la palette de l'interface).
    #[serde(default)]
    pub color: String,
    /// Symbole affiché à la place de l'étiquette : `emoji:🎨`, `lucide:<nom>` ou `icon:<id>`
    /// (une icône de la bibliothèque) ; vide : l'étiquette de la couleur du tag.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub symbol: String,
    /// Tag parent (sous-catégorie) ; vide : tag de premier niveau. L'ordre des tags dans la liste donne
    /// celui des tags d'un même parent.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub parent: String,
}

/// Collection intelligente : une recherche enregistrée, affichée dans la barre latérale.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SavedSearch {
    pub id: String,
    pub name: String,
    /// Texte cherché.
    #[serde(default)]
    pub query: String,
    /// Vue dans laquelle chercher : `all`, `favorites`, `recent`, `untagged`, `tag` ou `format`.
    #[serde(default)]
    pub view: String,
    /// Identifiant du tag ou famille de format, selon `view`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub value: String,
}

/// Métadonnées modifiables depuis l'inspecteur. Les champs absents ne changent pas.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetaPatch {
    pub author: Option<String>,
    pub license: Option<String>,
    pub source: Option<String>,
    pub notes: Option<String>,
    pub created: Option<String>,
    pub favorite: Option<bool>,
}

/// État complet de la bibliothèque, envoyé à l'interface.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub root: String,
    pub icons: Vec<Icon>,
    pub tags: Vec<Tag>,
    pub searches: Vec<SavedSearch>,
}

/// Contenu à importer sans fichier : téléchargé depuis une adresse, ou collé.
#[derive(Debug, Clone)]
pub struct ImportData {
    /// Nom du fichier d'origine (sert de nom à l'icône et d'indice d'extension).
    pub name: String,
    pub bytes: Vec<u8>,
    /// Adresse d'origine, recopiée dans le champ « Source » de l'icône.
    pub source: String,
    /// Auteur et licence, quand la source les donne (recherche en ligne).
    pub author: String,
    pub license: String,
}

/// Bilan d'un import.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    /// Identifiants des icônes ajoutées.
    pub added: Vec<String>,
    /// Fichiers identiques à une icône déjà présente (ignorés).
    pub duplicates: Vec<String>,
    /// Fichiers refusés : format inconnu ou illisible (nom du fichier, raison).
    pub failed: Vec<(String, String)>,
    /// L'import a été interrompu avant la fin (bouton « Annuler »).
    #[serde(default)]
    pub cancelled: bool,
}

/// Bilan d'une optimisation de taille.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OptimizeReport {
    /// Identifiants des icônes devenues plus légères.
    pub optimized: Vec<String>,
    /// Icônes laissées telles quelles : déjà légères, ou format non géré.
    pub unchanged: usize,
    /// Octets gagnés en tout.
    pub saved: u64,
    /// Icônes en échec (nom, raison).
    pub failed: Vec<(String, String)>,
    /// La tâche a été interrompue avant la fin (bouton « Annuler »).
    pub cancelled: bool,
}

impl ImportReport {
    /// Ajoute le bilan d'un lot au bilan général.
    pub fn extend(&mut self, other: ImportReport) {
        self.added.extend(other.added);
        self.duplicates.extend(other.duplicates);
        self.failed.extend(other.failed);
        self.cancelled |= other.cancelled;
    }
}
