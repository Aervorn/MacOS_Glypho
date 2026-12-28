//! Formats d'images : reconnaissance, informations et rendu en RGBA.

use std::io::Cursor;
use std::path::Path;
use std::sync::LazyLock;

use image::metadata::Orientation;
use image::{imageops, DynamicImage, ImageDecoder, ImageFormat, RgbaImage};
use resvg::{tiny_skia, usvg};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::{Error, Result};
use crate::model::{FileInfo, Tone};

/// Formats acceptés à l'import.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Svg,
    Png,
    Jpeg,
    Gif,
    Webp,
    Bmp,
    Tiff,
    Ico,
    Icns,
}

/// Extensions acceptées à l'import (pour le filtre de la fenêtre d'ouverture).
pub const IMPORT_EXTENSIONS: &[&str] =
    &["svg", "png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff", "ico", "icns"];

/// Plus grand côté rendu pour un SVG sans taille ou très grand (aperçu, export « taille d'origine »).
pub const MAX_RENDER: u32 = 2048;

impl Format {
    /// Extension usuelle, sans point.
    pub fn extension(self) -> &'static str {
        match self {
            Format::Svg => "svg",
            Format::Png => "png",
            Format::Jpeg => "jpg",
            Format::Gif => "gif",
            Format::Webp => "webp",
            Format::Bmp => "bmp",
            Format::Tiff => "tiff",
            Format::Ico => "ico",
            Format::Icns => "icns",
        }
    }

    /// Type MIME, pour servir le fichier à l'interface.
    pub fn mime(self) -> &'static str {
        match self {
            Format::Svg => "image/svg+xml",
            Format::Png => "image/png",
            Format::Jpeg => "image/jpeg",
            Format::Gif => "image/gif",
            Format::Webp => "image/webp",
            Format::Bmp => "image/bmp",
            Format::Tiff => "image/tiff",
            Format::Ico => "image/x-icon",
            Format::Icns => "image/icns",
        }
    }

    /// La WebView sait-elle afficher ce format directement ? Sinon l'interface reçoit un PNG.
    pub fn web_native(self) -> bool {
        matches!(self, Format::Svg | Format::Png | Format::Jpeg | Format::Gif | Format::Webp)
    }

    pub fn is_vector(self) -> bool {
        self == Format::Svg
    }

    fn from_extension(ext: &str) -> Option<Format> {
        Some(match ext.to_ascii_lowercase().as_str() {
            "svg" => Format::Svg,
            "png" => Format::Png,
            "jpg" | "jpeg" => Format::Jpeg,
            "gif" => Format::Gif,
            "webp" => Format::Webp,
            "bmp" => Format::Bmp,
            "tif" | "tiff" => Format::Tiff,
            "ico" => Format::Ico,
            "icns" => Format::Icns,
            _ => return None,
        })
    }

    /// Reconnaît le format d'après le contenu, puis d'après l'extension.
    pub fn detect(bytes: &[u8], path: &Path) -> Option<Format> {
        let by_magic = if bytes.starts_with(b"icns") {
            Some(Format::Icns)
        } else if bytes.starts_with(&[0, 0, 1, 0]) {
            Some(Format::Ico)
        } else if looks_like_svg(bytes) {
            Some(Format::Svg)
        } else {
            match image::guess_format(bytes).ok() {
                Some(ImageFormat::Png) => Some(Format::Png),
                Some(ImageFormat::Jpeg) => Some(Format::Jpeg),
                Some(ImageFormat::Gif) => Some(Format::Gif),
                Some(ImageFormat::WebP) => Some(Format::Webp),
                Some(ImageFormat::Bmp) => Some(Format::Bmp),
                Some(ImageFormat::Tiff) => Some(Format::Tiff),
                Some(ImageFormat::Ico) => Some(Format::Ico),
                _ => None,
            }
        };
        by_magic.or_else(|| path.extension().and_then(|e| e.to_str()).and_then(Format::from_extension))
    }
}

/// Un SVG est du texte qui contient une balise `<svg` (éventuellement après un prologue XML,
/// des commentaires ou un DOCTYPE), ou un SVGZ (gzip).
fn looks_like_svg(bytes: &[u8]) -> bool {
    if bytes.starts_with(&[0x1f, 0x8b]) {
        return false; // gzip : décidé par l'extension (.svgz n'est pas accepté à l'import)
    }
    let head = &bytes[..bytes.len().min(4096)];
    let Ok(text) = std::str::from_utf8(head).or_else(|e| std::str::from_utf8(&head[..e.valid_up_to()])) else {
        return false;
    };
    let t = text.trim_start_matches('\u{feff}').trim_start();
    (t.starts_with('<')) && t.contains("<svg")
}

/// Polices du système, chargées seulement si un SVG contient du texte.
static FONTS: LazyLock<usvg::FontdbResolver> = LazyLock::new(usvg::FontdbResolver::system);

pub(crate) fn parse_svg(bytes: &[u8]) -> Result<usvg::Tree> {
    let resolvers = usvg::Resolvers { font: &*FONTS, ..Default::default() };
    usvg::Tree::from_data(bytes, &usvg::Options::default(), &resolvers).map_err(|e| Error::Decode(e.to_string()))
}

/// Lit les informations d'un fichier (format, dimensions, taille, empreinte).
pub fn inspect(path: &Path) -> Result<FileInfo> {
    let bytes = std::fs::read(path)?;
    let meta = std::fs::metadata(path)?;
    let mut info = inspect_bytes(&bytes, path)?;
    info.modified_ms = modified_ms(&meta);
    Ok(info)
}

/// Informations d'un contenu sans fichier (téléchargé ou collé). `name` sert seulement d'indice
/// d'extension quand le contenu ne suffit pas à reconnaître le format.
pub fn inspect_bytes(bytes: &[u8], name: &Path) -> Result<FileInfo> {
    let format = Format::detect(bytes, name)
        .ok_or_else(|| Error::UnsupportedFormat(name.file_name().unwrap_or_default().to_string_lossy().into_owned()))?;
    let (width, height, sizes) = dimensions(bytes, format)?;
    // Un rendu impossible ne doit pas empêcher l'import : clarté neutre, empreinte vide
    let (tone, fingerprint) = match analyze(bytes, format) {
        Ok((tone, fingerprint)) => (Some(tone), Some(fingerprint)),
        Err(_) => (Some(Tone { framed: Some(false), ..Tone::default() }), Some(String::new())),
    };
    Ok(FileInfo { format: Some(format), width, height, sizes, bytes: bytes.len() as u64, modified_ms: 0, sha256: sha256(bytes), tone, fingerprint })
}

/// Clarté et empreinte visuelle, sur un seul rendu de 48 px.
pub fn analyze(bytes: &[u8], format: Format) -> Result<(Tone, String)> {
    let img = render_square(bytes, format, 48)?;
    Ok((tone_of(&img), fingerprint_of(&img)))
}

/// Clarté d'une icône, mesurée sur un rendu de 48 px (assez pour juger, rapide à calculer).
pub fn tone(bytes: &[u8], format: Format) -> Result<Tone> {
    Ok(tone_of(&render_square(bytes, format, 48)?))
}

/// Préfixe de l'empreinte actuelle. Une fiche dont l'empreinte a un autre format (ancienne version de
/// Glypho) est recalculée à l'ouverture de la bibliothèque, avec la clarté.
pub const FINGERPRINT_VERSION: &str = "2:";

/// Côté de la grille de couleurs de l'empreinte (cellules de 4 px sur un rendu de 48 px).
pub const FINGERPRINT_GRID: u32 = 12;

/// Empreinte visuelle, sur l'icône rendue en 48 px :
/// - 256 bits de dHash (sens des écarts de clarté entre pixels voisins, icône posée sur du blanc) ;
/// - 256 bits de silhouette (pixels opaques, grille de 16 × 16) ;
/// - une grille de 12 × 12 cellules (opacité et couleur moyenne, un chiffre hexadécimal par canal).
///
/// Une même icône à une autre taille, dans un autre format ou légèrement retouchée garde presque la même
/// empreinte ; deux icônes à fond identique (pastilles sombres, par exemple) mais au dessin différent se
/// distinguent grâce à la grille de couleurs. Voir `duplicates`.
pub fn fingerprint_of(img: &RgbaImage) -> String {
    use std::fmt::Write;
    let gray = image::GrayImage::from_fn(img.width(), img.height(), |x, y| {
        let p = img.get_pixel(x, y);
        let a = p[3] as f32 / 255.0;
        let luma = 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32;
        image::Luma([(luma * a + 255.0 * (1.0 - a)).round() as u8])
    });
    let small = imageops::resize(&gray, 17, 16, imageops::FilterType::Triangle);
    let mut shape = [0u64; 4];
    for y in 0..16u32 {
        for x in 0..16u32 {
            let i = (y * 16 + x) as usize;
            let bit = small.get_pixel(x, y)[0] < small.get_pixel(x + 1, y)[0];
            shape[i / 64] |= u64::from(bit) << (63 - i % 64);
        }
    }
    let alpha = image::GrayImage::from_fn(img.width(), img.height(), |x, y| image::Luma([img.get_pixel(x, y)[3]]));
    let small = imageops::resize(&alpha, 16, 16, imageops::FilterType::Triangle);
    let mut mask = [0u64; 4];
    for (i, p) in small.pixels().enumerate() {
        mask[i / 64] |= u64::from(p[0] > 127) << (63 - i % 64);
    }
    let mut out = String::from(FINGERPRINT_VERSION);
    for v in shape.iter().chain(mask.iter()) {
        let _ = write!(out, "{v:016x}");
    }
    let (w, h) = img.dimensions();
    let grid = FINGERPRINT_GRID;
    for cy in 0..grid {
        for cx in 0..grid {
            let (x0, x1) = (cx * w / grid, ((cx + 1) * w / grid).max(cx * w / grid + 1).min(w));
            let (y0, y1) = (cy * h / grid, ((cy + 1) * h / grid).max(cy * h / grid + 1).min(h));
            let (mut alpha_sum, mut n, mut rs, mut gs, mut bs) = (0u32, 0u32, 0u32, 0u32, 0u32);
            for y in y0..y1 {
                for x in x0..x1 {
                    let p = img.get_pixel(x, y);
                    alpha_sum += p[3] as u32;
                    if p[3] >= 128 {
                        n += 1;
                        (rs, gs, bs) = (rs + p[0] as u32, gs + p[1] as u32, bs + p[2] as u32);
                    }
                }
            }
            let area = ((x1 - x0) * (y1 - y0)).max(1);
            let opacity = ((alpha_sum as f32 / (255.0 * area as f32)) * 15.0).round() as u32;
            let nibble = |sum: u32| if n == 0 { 0 } else { ((sum / n + 8) / 17).min(15) };
            let _ = write!(out, "{:x}{:x}{:x}{:x}", opacity.min(15), nibble(rs), nibble(gs), nibble(bs));
        }
    }
    out
}

fn tone_of(img: &RgbaImage) -> Tone {
    // Clarté perçue (L* de CIELAB, de 0 à 100) : un rouge vif n'est pas « sombre », un gris anthracite si
    let lightness_of = |p: &image::Rgba<u8>| {
        let lin = |c: u8| {
            let c = c as f32 / 255.0;
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        };
        let y = 0.2126 * lin(p[0]) + 0.7152 * lin(p[1]) + 0.0722 * lin(p[2]);
        if y > 0.008856 { 116.0 * y.cbrt() - 16.0 } else { 903.3 * y }
    };
    let (mut dark, mut light) = (0u32, 0u32);
    // Pixels qui se verraient encore sur un fond sombre, ou sur un fond clair
    let (mut on_dark, mut on_light) = (0u32, 0u32);
    // Rectangle occupé par le dessin
    let (mut left, mut top, mut right, mut bottom) = (img.width(), img.height(), 0, 0);
    let mut lightnesses = Vec::new();
    for (x, y_pos, p) in img.enumerate_pixels() {
        // Les pixels presque transparents (ombres, anticrénelage) ne comptent pas
        if p[3] < 128 {
            continue;
        }
        (left, top) = (left.min(x), top.min(y_pos));
        (right, bottom) = (right.max(x), bottom.max(y_pos));
        let lightness = lightness_of(p);
        lightnesses.push(lightness);
        if lightness < 25.0 {
            dark += 1;
        } else if lightness > 92.0 {
            light += 1;
        }
        on_dark += u32::from(lightness > 45.0);
        on_light += u32::from(lightness < 75.0);
    }
    let visible = lightnesses.len() as u32;
    if visible == 0 {
        return Tone { framed: Some(false), ..Tone::default() };
    }
    let share = |n: u32| n as f32 / visible as f32;
    // Un fond propre : une forme pleine (un disque remplit 78 % de son carré, une icône d'app 95 %) qui
    // contient un dessin à l'intérieur. Un logo noir posé sur du transparent, même rond mais ajouré, n'en a pas.
    let solid = visible as f32 / ((right - left + 1) * (bottom - top + 1)) as f32 >= 0.74;
    // Le dessin : des pixels détachés de l'apparence où la forme se confondrait (assez nombreux), ou, plus
    // discret (un petit glyphe sur une pastille sombre), des pixels d'une autre clarté que celle du fond
    // dominant de la forme. Une pastille noire unie n'a ni l'un ni l'autre : elle garde son fond de contraste.
    let readable = if dark >= light { share(on_dark) } else { share(on_light) } >= 0.08;
    let mut bins = [0u32; 21];
    for l in &lightnesses {
        bins[((l / 5.0) as usize).min(20)] += 1;
    }
    let dominant = bins.iter().enumerate().max_by_key(|(_, n)| **n).map(|(i, _)| i as f32 * 5.0 + 2.5).unwrap_or(0.0);
    let detail = lightnesses.iter().filter(|l| (**l - dominant).abs() > 15.0).count() as u32;
    Tone { dark: share(dark), light: share(light), framed: Some(solid && (readable || share(detail) >= 0.015)) }
}

pub fn modified_ms(meta: &std::fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn sha256(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// Dimensions (et tailles contenues pour ICO / ICNS).
fn dimensions(bytes: &[u8], format: Format) -> Result<(u32, u32, Vec<u32>)> {
    match format {
        Format::Svg => {
            let size = parse_svg(bytes)?.size();
            Ok((size.width().round() as u32, size.height().round() as u32, Vec::new()))
        }
        Format::Ico => {
            let dir = ico::IconDir::read(Cursor::new(bytes)).map_err(|e| Error::Decode(e.to_string()))?;
            let mut sizes: Vec<u32> = dir.entries().iter().map(|e| e.width().max(e.height())).collect();
            sizes.sort_unstable();
            sizes.dedup();
            let largest = dir.entries().iter().max_by_key(|e| e.width() * e.height());
            let (w, h) = largest.map(|e| (e.width(), e.height())).unwrap_or((0, 0));
            Ok((w, h, sizes))
        }
        Format::Icns => {
            let family = icns::IconFamily::read(Cursor::new(bytes)).map_err(|e| Error::Decode(e.to_string()))?;
            let mut sizes: Vec<u32> = family.available_icons().iter().map(|t| t.pixel_width()).collect();
            sizes.sort_unstable();
            sizes.dedup();
            let largest = sizes.last().copied().unwrap_or(0);
            Ok((largest, largest, sizes))
        }
        _ => {
            let mut decoder = bitmap_decoder(bytes)?;
            let (w, h) = decoder.dimensions();
            // Photo prise en portrait : largeur et hauteur sont échangées à l'affichage
            let turned = matches!(
                orientation(&mut decoder),
                Orientation::Rotate90 | Orientation::Rotate270 | Orientation::Rotate90FlipH | Orientation::Rotate270FlipH
            );
            Ok(if turned { (h, w, Vec::new()) } else { (w, h, Vec::new()) })
        }
    }
}

/// Décodeur d'une image bitmap (avec les limites de mémoire habituelles d'image-rs).
fn bitmap_decoder(bytes: &[u8]) -> Result<impl ImageDecoder + '_> {
    image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| Error::Decode(e.to_string()))?
        .into_decoder()
        .map_err(|e| Error::Decode(e.to_string()))
}

/// Sens de l'image indiqué par ses métadonnées (EXIF) ; illisible : l'image est prise telle quelle.
fn orientation(decoder: &mut impl ImageDecoder) -> Orientation {
    decoder.orientation().unwrap_or(Orientation::NoTransforms)
}

/// Profil de couleur RVB d'une image (Display P3…), à recopier quand le fichier est réencodé : sans lui, ses
/// couleurs changeraient. Un profil d'un autre espace (gris, CMJN) ne va pas avec des pixels RVB.
pub(crate) fn rgb_profile(bytes: &[u8]) -> Option<Vec<u8>> {
    let profile = bitmap_decoder(bytes).ok()?.icc_profile().ok()??;
    (profile.get(16..20) == Some(b"RGB ")).then_some(profile)
}

/// Image du fichier à sa taille naturelle, avec ses proportions (pour un SVG : sa taille déclarée, limitée à
/// [`MAX_RENDER`] ; pour un ICO ou un ICNS : la plus grande image contenue).
pub fn decode(bytes: &[u8], format: Format) -> Result<RgbaImage> {
    match format {
        Format::Svg => {
            let tree = parse_svg(bytes)?;
            let size = tree.size();
            let longest = size.width().max(size.height());
            // Les petits SVG (24 px, souvent) sont rendus plus grands : un export PNG ne doit pas être flou
            let target = (longest.round() as u32).clamp(512, MAX_RENDER);
            let scale = target as f32 / longest;
            let side = |v: f32| ((v * scale).round() as u32).max(1);
            render_svg_tree(&tree, side(size.width()), side(size.height()))
        }
        Format::Ico => {
            let dir = ico::IconDir::read(Cursor::new(bytes)).map_err(|e| Error::Decode(e.to_string()))?;
            let entry = dir
                .entries()
                .iter()
                .max_by_key(|e| (e.width() * e.height(), e.bits_per_pixel()))
                .ok_or_else(|| Error::Decode("empty ICO file".into()))?;
            let img = entry.decode().map_err(|e| Error::Decode(e.to_string()))?;
            RgbaImage::from_raw(img.width(), img.height(), img.into_rgba_data())
                .ok_or_else(|| Error::Decode("bad ICO image".into()))
        }
        Format::Icns => {
            let family = icns::IconFamily::read(Cursor::new(bytes)).map_err(|e| Error::Decode(e.to_string()))?;
            let mut types = family.available_icons();
            types.sort_by_key(|t| std::cmp::Reverse(t.pixel_width()));
            // Le plus grand d'abord ; un type illisible (JPEG 2000, par exemple) laisse la place au suivant
            for t in types {
                if let Ok(img) = family.get_icon_with_type(t) {
                    let img = img.convert_to(icns::PixelFormat::RGBA);
                    let (w, h) = (img.width(), img.height());
                    if let Some(rgba) = RgbaImage::from_raw(w, h, img.into_data().into_vec()) {
                        return Ok(rgba);
                    }
                }
            }
            Err(Error::Decode("no readable image in ICNS file".into()))
        }
        _ => {
            let mut decoder = bitmap_decoder(bytes)?;
            let orientation = orientation(&mut decoder);
            let mut img = DynamicImage::from_decoder(decoder).map_err(|e| Error::Decode(e.to_string()))?;
            img.apply_orientation(orientation);
            Ok(img.into_rgba8())
        }
    }
}

/// Image carrée de `size` × `size` pixels : l'icône y est centrée, à la plus grande taille qui
/// tient, sur un fond transparent. Un SVG est rendu directement à cette taille (net) ; une image
/// bitmap est redimensionnée.
pub fn render_square(bytes: &[u8], format: Format, size: u32) -> Result<RgbaImage> {
    let size = size.max(1);
    if format == Format::Svg {
        return render_svg_tree(&parse_svg(bytes)?, size, size);
    }
    Ok(fit_square(&decode(bytes, format)?, size))
}

/// Dessine le SVG au centre d'une image de cette taille, à la plus grande échelle qui tient.
fn render_svg_tree(tree: &usvg::Tree, width: u32, height: u32) -> Result<RgbaImage> {
    let mut pixmap = tiny_skia::Pixmap::new(width, height).ok_or_else(|| Error::Encode("bad size".into()))?;
    let svg = tree.size();
    let scale = (width as f32 / svg.width()).min(height as f32 / svg.height());
    let dx = (width as f32 - svg.width() * scale) / 2.0;
    let dy = (height as f32 - svg.height() * scale) / 2.0;
    let transform = tiny_skia::Transform::from_row(scale, 0.0, 0.0, scale, dx, dy);
    resvg::render(tree, transform, &mut pixmap.as_mut());
    // tiny-skia travaille en alpha prémultiplié ; PNG, ICO et ICNS attendent l'alpha direct
    let data: Vec<u8> = pixmap
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect();
    RgbaImage::from_raw(width, height, data).ok_or_else(|| Error::Encode("bad pixmap".into()))
}

/// Redimensionne en gardant les proportions et centre sur un carré transparent.
pub fn fit_square(img: &RgbaImage, size: u32) -> RgbaImage {
    let (w, h) = img.dimensions();
    if w == size && h == size {
        return img.clone();
    }
    let longest = w.max(h).max(1) as f32;
    let nw = ((w as f32 * size as f32 / longest).round() as u32).max(1);
    let nh = ((h as f32 * size as f32 / longest).round() as u32).max(1);
    // Agrandir une petite image en Lanczos crée des halos : on garde des pixels nets
    let filter = if nw > w { imageops::FilterType::Nearest } else { imageops::FilterType::Lanczos3 };
    let resized = imageops::resize(img, nw, nh, filter);
    let mut canvas = RgbaImage::new(size, size);
    imageops::overlay(&mut canvas, &resized, ((size - nw) / 2) as i64, ((size - nh) / 2) as i64);
    canvas
}

/// Encode en PNG.
pub fn png_bytes(img: &RgbaImage) -> Result<Vec<u8>> {
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, ImageFormat::Png).map_err(|e| Error::Encode(e.to_string()))?;
    Ok(out.into_inner())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub const STAR: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path d="M12 2l3 7h7l-5.5 4.5L18 21l-6-4-6 4 1.5-7.5L2 9h7z" fill="#f5a524"/></svg>"##;

    pub fn red_png(w: u32, h: u32) -> Vec<u8> {
        let img = RgbaImage::from_pixel(w, h, image::Rgba([255, 0, 0, 255]));
        png_bytes(&img).unwrap()
    }

    #[test]
    fn measures_how_dark_or_light_an_icon_is() {
        // Texte presque noir (le cas du logo SNMP, invisible en mode sombre)
        let dark = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10" fill="#262223"/></svg>"##;
        let tone = super::tone(dark.as_bytes(), Format::Svg).unwrap();
        assert!(tone.dark > 0.95 && tone.light < 0.05);
        let white = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><circle cx="5" cy="5" r="5" fill="#fff"/></svg>"##;
        assert!(super::tone(white.as_bytes(), Format::Svg).unwrap().light > 0.95);
        let red = super::tone(&red_png(8, 8), Format::Png).unwrap();
        assert_eq!((red.dark, red.light), (0.0, 0.0));
        // Entièrement transparente : neutre
        let empty = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"/>"##;
        assert_eq!(super::tone(empty.as_bytes(), Format::Svg).unwrap(), Tone { framed: Some(false), ..Tone::default() });
        let framed = |body: &str| {
            let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">{body}</svg>"#);
            super::tone(svg.as_bytes(), Format::Svg).unwrap().framed.unwrap()
        };
        // Pastille sombre avec un dessin clair, icône blanche avec un dessin foncé : pas besoin de fond
        assert!(framed(r##"<circle cx="12" cy="12" r="12" fill="#111"/><rect x="7" y="7" width="10" height="10" fill="#fff"/>"##));
        assert!(framed(r##"<rect width="24" height="24" fill="#fff"/><rect x="6" y="6" width="12" height="12" fill="#d00"/>"##));
        // Icône d'app sombre à angles arrondis avec un petit glyphe (le « cadre blanc » d'autrefois : elle recevait
        // un fond de contraste clair alors qu'elle a déjà son propre fond)
        assert!(framed(r##"<rect width="24" height="24" rx="5" fill="#1c1c1e"/><rect x="9" y="9" width="6" height="3" fill="#fff"/>"##));
        assert!(framed(r##"<rect width="24" height="24" rx="5" fill="#1c1c1e"/><circle cx="12" cy="12" r="2" fill="#2563eb"/>"##));
        // Disque noir uni, ou trait noir sur transparent : le fond de contraste reste utile
        assert!(!framed(r##"<circle cx="12" cy="12" r="12" fill="#000"/>"##));
        assert!(!framed(r##"<path d="M2 2h20v3H2zM2 10h20v3H2z" fill="#000"/><circle cx="12" cy="20" r="3" fill="#0af"/>"##));
    }

    #[test]
    fn detects_formats_by_content() {
        let p = Path::new("whatever.bin");
        assert_eq!(Format::detect(STAR.as_bytes(), p), Some(Format::Svg));
        let xml = format!("<?xml version=\"1.0\"?>\n<!-- c -->\n{STAR}");
        assert_eq!(Format::detect(xml.as_bytes(), p), Some(Format::Svg));
        assert_eq!(Format::detect(&red_png(4, 4), p), Some(Format::Png));
        assert_eq!(Format::detect(b"icns\0\0\0\x08", p), Some(Format::Icns));
        assert_eq!(Format::detect(b"hello", p), None);
        assert_eq!(Format::detect(b"hello", Path::new("a.ICO")), Some(Format::Ico));
    }

    #[test]
    fn svg_renders_centered_and_sharp() {
        let img = render_square(STAR.as_bytes(), Format::Svg, 256).unwrap();
        assert_eq!(img.dimensions(), (256, 256));
        // Le centre de l'étoile est opaque, le coin est transparent
        assert_eq!(img.get_pixel(128, 128)[3], 255);
        assert_eq!(img.get_pixel(0, 0)[3], 0);
    }

    #[test]
    fn bitmap_keeps_its_proportions() {
        let img = render_square(&red_png(40, 20), Format::Png, 100).unwrap();
        assert_eq!(img.dimensions(), (100, 100));
        assert_eq!(img.get_pixel(50, 50)[3], 255);
        // bandes transparentes en haut et en bas
        assert_eq!(img.get_pixel(50, 5)[3], 0);
        assert_eq!(img.get_pixel(50, 95)[3], 0);
    }

    #[test]
    fn inspect_reads_svg_size() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("star.svg");
        std::fs::write(&path, STAR).unwrap();
        let info = inspect(&path).unwrap();
        assert_eq!(info.format, Some(Format::Svg));
        assert_eq!((info.width, info.height), (24, 24));
        assert_eq!(info.sha256.len(), 64);
    }

    /// JPEG de 40 × 20 (moitié gauche rouge, moitié droite bleue) marqué « à tourner d'un quart de tour » (EXIF 6).
    pub fn turned_jpeg() -> Vec<u8> {
        let img = image::RgbImage::from_fn(40, 20, |x, _| if x < 20 { image::Rgb([255, 0, 0]) } else { image::Rgb([0, 0, 255]) });
        let mut jpeg = Vec::new();
        img.write_to(&mut Cursor::new(&mut jpeg), ImageFormat::Jpeg).unwrap();
        let mut exif = b"Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0".to_vec();
        let mut out = jpeg[..2].to_vec();
        out.extend([0xff, 0xe1]);
        out.extend((exif.len() as u16 + 2).to_be_bytes());
        out.append(&mut exif);
        out.extend(&jpeg[2..]);
        out
    }

    #[test]
    fn photos_are_shown_the_right_way_up() {
        let info = inspect_bytes(&turned_jpeg(), Path::new("photo.jpg")).unwrap();
        assert_eq!((info.width, info.height), (20, 40));
        let img = decode(&turned_jpeg(), Format::Jpeg).unwrap();
        assert_eq!(img.dimensions(), (20, 40));
        // La gauche (rouge) passe en haut
        assert!(img.get_pixel(10, 5)[0] > 200 && img.get_pixel(10, 35)[2] > 200);
    }

    #[test]
    fn a_wide_svg_keeps_its_proportions_at_its_original_size() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 800 200"><rect width="800" height="200" fill="#f00"/></svg>"##;
        let img = decode(svg.as_bytes(), Format::Svg).unwrap();
        assert_eq!(img.dimensions(), (800, 200));
        assert_eq!(img.get_pixel(1, 1)[3], 255);
    }
}
