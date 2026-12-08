//! Fichier remis à une autre app (glisser ou copie depuis la recherche rapide).
//!
//! On ne donne jamais le fichier de la bibliothèque lui-même : une app qui le déplacerait ou le
//! modifierait toucherait à l'original. C'est une copie, au format choisi, dans un dossier de cache.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::error::{Error, Result};
use crate::export::{export_icon, ExportOptions};
use crate::format::Format;
use crate::names;

/// Format demandé pour le fichier remis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HandoffFormat {
    /// Le fichier tel qu'il est dans la bibliothèque.
    Original,
    Svg,
    Png,
    Ico,
    Icns,
}

/// Écrit dans `dir` la copie à remettre, nommée comme l'icône, et renvoie son chemin.
/// `png_size` ne sert qu'au PNG (0 = taille d'origine). Un fichier déjà préparé est réutilisé :
/// `dir` doit donc être propre à une version de l'icône, un format et une taille.
pub fn handoff_file(
    bytes: &[u8],
    format: Format,
    name: &str,
    choice: HandoffFormat,
    png_size: u32,
    dir: &Path,
) -> Result<PathBuf> {
    let extension = match choice {
        HandoffFormat::Original => format.extension(),
        HandoffFormat::Svg => "svg",
        HandoffFormat::Png => "png",
        HandoffFormat::Ico => "ico",
        HandoffFormat::Icns => "icns",
    };
    let path = dir.join(format!("{}.{extension}", names::sanitize(name)));
    if path.is_file() {
        return Ok(path);
    }
    std::fs::create_dir_all(dir)?;
    if choice == HandoffFormat::Original {
        std::fs::write(&path, bytes)?;
        return Ok(path);
    }
    let options = ExportOptions {
        svg: choice == HandoffFormat::Svg,
        png_sizes: if choice == HandoffFormat::Png { vec![png_size] } else { Vec::new() },
        ico: choice == HandoffFormat::Ico,
        icns: choice == HandoffFormat::Icns,
        vectorize: false,
    };
    export_icon(bytes, format, name, &options, dir, &mut HashSet::new())?
        .into_iter()
        .next()
        .ok_or_else(|| Error::Encode("no file written".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::tests::{red_png, STAR};

    #[test]
    fn original_is_a_copy_named_after_the_icon() {
        let dir = tempfile::tempdir().unwrap();
        let path = handoff_file(STAR.as_bytes(), Format::Svg, "Étoile", HandoffFormat::Original, 0, dir.path()).unwrap();
        assert_eq!(path.file_name().unwrap(), "Étoile.svg");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), STAR);
    }

    #[test]
    fn converts_and_reuses_the_prepared_file() {
        let dir = tempfile::tempdir().unwrap();
        let png = handoff_file(STAR.as_bytes(), Format::Svg, "Star", HandoffFormat::Png, 64, dir.path()).unwrap();
        assert_eq!(png.file_name().unwrap(), "Star.png");
        assert_eq!(crate::format::inspect(&png).unwrap().width, 64);
        // Deuxième demande : même fichier, pas de « Star 2.png »
        let again = handoff_file(STAR.as_bytes(), Format::Svg, "Star", HandoffFormat::Png, 64, dir.path()).unwrap();
        assert_eq!(again, png);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn bitmap_can_be_handed_as_icns() {
        let dir = tempfile::tempdir().unwrap();
        let path = handoff_file(&red_png(32, 32), Format::Png, "Red", HandoffFormat::Icns, 0, dir.path()).unwrap();
        assert_eq!(crate::format::inspect(&path).unwrap().format, Some(Format::Icns));
    }
}
