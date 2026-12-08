//! Conversion et export : SVG, PNG (plusieurs tailles), ICO (multi-tailles) et ICNS.

use std::collections::HashSet;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use base64::Engine;
use image::RgbaImage;
use serde::Deserialize;

use crate::error::{Error, Result};
use crate::format::{self, Format};
use crate::names;
use crate::trace;

/// Tailles d'un ICO : celles que Windows utilise (256 est la plus grande permise).
pub const ICO_SIZES: &[u32] = &[16, 24, 32, 48, 64, 128, 256];

/// Types d'un ICNS moderne (PNG), de 16 à 1024 pixels, Retina compris.
const ICNS_TYPES: &[icns::IconType] = &[
    icns::IconType::RGBA32_16x16,
    icns::IconType::RGBA32_16x16_2x,
    icns::IconType::RGBA32_32x32,
    icns::IconType::RGBA32_32x32_2x,
    icns::IconType::RGBA32_128x128,
    icns::IconType::RGBA32_128x128_2x,
    icns::IconType::RGBA32_256x256,
    icns::IconType::RGBA32_256x256_2x,
    icns::IconType::RGBA32_512x512,
    icns::IconType::RGBA32_512x512_2x,
];

/// Plus grand côté de l'image intégrée dans un SVG fabriqué à partir d'une image bitmap.
const EMBED_MAX: u32 = 1024;

/// Ce que l'utilisateur veut obtenir pour chaque icône.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportOptions {
    #[serde(default)]
    pub svg: bool,
    /// Tailles PNG en pixels ; 0 = taille d'origine.
    #[serde(default)]
    pub png_sizes: Vec<u32>,
    #[serde(default)]
    pub ico: bool,
    #[serde(default)]
    pub icns: bool,
    /// SVG tiré d'une image bitmap : la vectoriser si elle est monochrome (sinon elle est intégrée).
    #[serde(default)]
    pub vectorize: bool,
}

impl ExportOptions {
    pub fn is_empty(&self) -> bool {
        !self.svg && self.png_sizes.is_empty() && !self.ico && !self.icns
    }
}

/// Exporte une icône dans `dest`. Les fichiers existants ne sont jamais écrasés (« nom 2.png »).
/// `taken` retient les noms déjà écrits dans ce lot (en minuscules).
pub fn export_icon(
    bytes: &[u8],
    format: Format,
    name: &str,
    options: &ExportOptions,
    dest: &Path,
    taken: &mut HashSet<String>,
) -> Result<Vec<PathBuf>> {
    let stem = names::sanitize(name);
    let mut written = Vec::new();
    let mut write = |file_stem: &str, ext: &str, data: &[u8], taken: &mut HashSet<String>| -> Result<()> {
        let path = names::unique_path(dest, file_stem, ext, |n| taken.contains(n));
        std::fs::write(&path, data)?;
        if let Some(n) = path.file_name().and_then(|n| n.to_str()) {
            taken.insert(n.to_lowercase());
        }
        written.push(path);
        Ok(())
    };

    if options.svg {
        let data = if format.is_vector() {
            bytes.to_vec()
        } else {
            let img = format::decode(bytes, format)?;
            match options.vectorize.then(|| trace::vectorize(&img)).flatten() {
                Some(traced) => traced.into_bytes(),
                None => svg_embedding_bitmap(&img)?.into_bytes(),
            }
        };
        write(&stem, "svg", &data, taken)?;
    }

    let mut sizes = options.png_sizes.clone();
    sizes.sort_unstable();
    sizes.dedup();
    let single_png = sizes.len() == 1;
    for size in sizes {
        let img = if size == 0 { format::decode(bytes, format)? } else { format::render_square(bytes, format, size)? };
        // Une seule taille : « nom.png » ; plusieurs : « nom-32.png », « nom-64.png »…
        let file_stem = if single_png { stem.clone() } else if size == 0 { format!("{stem}-original") } else { format!("{stem}-{size}") };
        write(&file_stem, "png", &format::png_bytes(&img)?, taken)?;
    }

    if options.ico {
        write(&stem, "ico", &ico_bytes(bytes, format)?, taken)?;
    }
    if options.icns {
        write(&stem, "icns", &icns_bytes(bytes, format)?, taken)?;
    }
    Ok(written)
}

/// SVG qui contient l'image en PNG (data URL), à sa taille d'origine (1024 px au plus).
/// Le fichier reste une image bitmap : il n'est pas vectorisé.
pub fn svg_embedding_bitmap(img: &RgbaImage) -> Result<String> {
    let (w, h) = img.dimensions();
    let longest = w.max(h);
    let img = if longest > EMBED_MAX {
        let nw = (w as u64 * EMBED_MAX as u64 / longest as u64).max(1) as u32;
        let nh = (h as u64 * EMBED_MAX as u64 / longest as u64).max(1) as u32;
        image::imageops::resize(img, nw, nh, image::imageops::FilterType::Lanczos3)
    } else {
        img.clone()
    };
    let (w, h) = img.dimensions();
    let data = base64::engine::general_purpose::STANDARD.encode(format::png_bytes(&img)?);
    Ok(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">\
         <image width=\"{w}\" height=\"{h}\" href=\"data:image/png;base64,{data}\"/></svg>\n"
    ))
}

/// Fichier ICO contenant toutes les tailles de [`ICO_SIZES`] (en PNG pour 256, en BMP sinon,
/// comme le fait Windows).
pub fn ico_bytes(bytes: &[u8], format: Format) -> Result<Vec<u8>> {
    let source = Source::new(bytes, format)?;
    let mut dir = ico::IconDir::new(ico::ResourceType::Icon);
    for &size in ICO_SIZES {
        let img = source.square(size)?;
        let icon = ico::IconImage::from_rgba_data(size, size, img.into_raw());
        let entry = if size >= 256 { ico::IconDirEntry::encode_as_png(&icon) } else { ico::IconDirEntry::encode_as_bmp(&icon) }
            .map_err(|e| Error::Encode(e.to_string()))?;
        dir.add_entry(entry);
    }
    let mut out = Cursor::new(Vec::new());
    dir.write(&mut out).map_err(|e| Error::Encode(e.to_string()))?;
    Ok(out.into_inner())
}

/// Fichier ICNS de 16 à 1024 pixels (Retina compris).
pub fn icns_bytes(bytes: &[u8], format: Format) -> Result<Vec<u8>> {
    let source = Source::new(bytes, format)?;
    let mut family = icns::IconFamily::new();
    for &icon_type in ICNS_TYPES {
        let size = icon_type.pixel_width();
        let img = source.square(size)?;
        let image = icns::Image::from_data(icns::PixelFormat::RGBA, size, size, img.into_raw())
            .map_err(|e| Error::Encode(e.to_string()))?;
        family.add_icon_with_type(&image, icon_type).map_err(|e| Error::Encode(e.to_string()))?;
    }
    let mut out = Cursor::new(Vec::new());
    family.write(&mut out).map_err(|e| Error::Encode(e.to_string()))?;
    Ok(out.into_inner())
}

/// Image d'origine décodée une seule fois pour toutes les tailles (sauf un SVG, rendu net à
/// chaque taille).
struct Source<'a> {
    bytes: &'a [u8],
    format: Format,
    decoded: Option<RgbaImage>,
}

impl<'a> Source<'a> {
    fn new(bytes: &'a [u8], format: Format) -> Result<Self> {
        let decoded = if format.is_vector() { None } else { Some(format::decode(bytes, format)?) };
        Ok(Source { bytes, format, decoded })
    }

    fn square(&self, size: u32) -> Result<RgbaImage> {
        match &self.decoded {
            Some(img) => Ok(format::fit_square(img, size)),
            None => format::render_square(self.bytes, self.format, size),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::tests::{red_png, STAR};

    #[test]
    fn exports_every_format_from_svg() {
        let dir = tempfile::tempdir().unwrap();
        let options = ExportOptions { svg: true, png_sizes: vec![32, 512], ico: true, icns: true, vectorize: false };
        let mut taken = HashSet::new();
        let files = export_icon(STAR.as_bytes(), Format::Svg, "Star", &options, dir.path(), &mut taken).unwrap();
        let names: Vec<_> = files.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["Star.svg", "Star-32.png", "Star-512.png", "Star.ico", "Star.icns"]);
        // Le SVG d'origine est copié tel quel
        assert_eq!(std::fs::read_to_string(&files[0]).unwrap(), STAR);

        // Les fichiers produits se relisent avec les bonnes tailles
        let ico = crate::format::inspect(&files[3]).unwrap();
        assert_eq!(ico.format, Some(Format::Ico));
        assert_eq!(ico.sizes, ICO_SIZES);
        let icns = crate::format::inspect(&files[4]).unwrap();
        assert_eq!(icns.format, Some(Format::Icns));
        assert_eq!(icns.sizes, [16, 32, 64, 128, 256, 512, 1024]);
        let back = crate::format::decode(&std::fs::read(&files[4]).unwrap(), Format::Icns).unwrap();
        assert_eq!(back.dimensions(), (1024, 1024));
    }

    #[test]
    fn never_overwrites_and_names_single_png_simply() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Red.png"), b"old").unwrap();
        let options = ExportOptions { png_sizes: vec![64], ..Default::default() };
        let mut taken = HashSet::new();
        let files = export_icon(&red_png(8, 8), Format::Png, "Red", &options, dir.path(), &mut taken).unwrap();
        assert_eq!(files[0].file_name().unwrap(), "Red 2.png");
        assert_eq!(std::fs::read(dir.path().join("Red.png")).unwrap(), b"old");
    }

    #[test]
    fn vectorizes_only_when_asked() {
        let dir = tempfile::tempdir().unwrap();
        let options = ExportOptions { svg: true, vectorize: true, ..Default::default() };
        let mut taken = HashSet::new();
        let square = image::RgbaImage::from_fn(16, 16, |x, y| {
            image::Rgba(if (4..12).contains(&x) && (4..12).contains(&y) { [0, 0, 0, 255] } else { [0, 0, 0, 0] })
        });
        let files = export_icon(&crate::format::png_bytes(&square).unwrap(), Format::Png, "Square", &options, dir.path(), &mut taken).unwrap();
        let svg = std::fs::read_to_string(&files[0]).unwrap();
        assert!(svg.contains("<path") && !svg.contains("<image"));
    }

    #[test]
    fn bitmap_to_svg_embeds_png() {
        let dir = tempfile::tempdir().unwrap();
        let options = ExportOptions { svg: true, ..Default::default() };
        let mut taken = HashSet::new();
        let files = export_icon(&red_png(10, 20), Format::Png, "Red", &options, dir.path(), &mut taken).unwrap();
        let svg = std::fs::read_to_string(&files[0]).unwrap();
        assert!(svg.contains("width=\"10\" height=\"20\""));
        assert!(svg.contains("data:image/png;base64,"));
        // Le SVG produit se relit et s'affiche
        let img = crate::format::render_square(svg.as_bytes(), Format::Svg, 40).unwrap();
        assert_eq!(img.get_pixel(20, 20)[0], 255);
    }
}
