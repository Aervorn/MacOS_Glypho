//! Cœur de Glypho, sans dépendance à Tauri.
//!
//! - [`library`] : la bibliothèque d'icônes, rangée dans un dossier choisi par l'utilisateur ;
//! - [`format`] : reconnaissance des formats, dimensions et rendu en image RGBA ;
//! - [`export`] : conversion et export (SVG, PNG, ICO, ICNS) ;
//! - [`favicon`] : adresse de l'icône d'un site (liens de sa page d'accueil) ;
//! - [`duplicates`] : icônes identiques ou presque (même dessin, autre taille ou autre format) ;
//! - [`handoff`] : copie d'une icône remise à une autre app (recherche rapide) ;
//! - [`optimize`] : fichiers plus légers (images réduites, PNG compactés, SVG nettoyés) ;
//! - [`pack`] : export en pack (sprite SVG, catalogue Xcode, composants React) ;
//! - [`online`] : recherche d'icônes en ligne (selfh.st, Dashboard Icons, Iconify, macOSicons) ;
//! - [`fonts`] : polices installées sur le Mac (réglage « Police de l'interface ») ;
//! - [`svgmeta`] : métadonnées écrites dans un SVG, reprises à l'import ;
//! - [`trace`] : vectorisation des images monochromes.

pub mod duplicates;
pub mod error;
pub mod export;
pub mod favicon;
pub mod fonts;
pub mod format;
pub mod handoff;
pub mod library;
pub mod model;
pub mod online;
pub mod optimize;
pub mod pack;
mod names;
pub mod svgmeta;
pub mod trace;

pub use error::{Error, Result};
pub use names::{file_name_from_url, urls_in_text};
