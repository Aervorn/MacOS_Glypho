//! Optimisation de la taille des fichiers : images trop grandes réduites, PNG réencodés au plus compact,
//! SVG débarrassés de leurs commentaires et métadonnées. Le résultat n'est gardé que s'il est
//! nettement plus léger ; l'original est alors mis à la Corbeille par la bibliothèque. Une image animée n'est
//! jamais touchée : réencodée, elle ne garderait que sa première image.

use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType as PngFilter, PngEncoder};
use image::{imageops, ExtendedColorType, ImageEncoder, RgbaImage};

use crate::error::{Error, Result};
use crate::format::{self, Format};

/// Plus grand côté conservé par défaut : la taille d'une icône d'app macOS.
pub const DEFAULT_MAX_SIDE: u32 = 1024;

/// Un gain de moins de 5 % ne vaut pas un fichier remplacé.
const MIN_GAIN: f64 = 0.05;

/// Qualité des JPEG réencodés : indiscernable à l'œil, bien plus léger qu'une photo d'appareil.
const JPEG_QUALITY: u8 = 85;

/// Version plus légère du fichier, avec son format (un BMP ou un TIFF devient un PNG). `None` si le format
/// n'est pas géré (GIF, ICO et ICNS : plusieurs images), si l'image est animée ou s'il n'y a rien à gagner.
pub fn optimize(bytes: &[u8], format: Format, max_side: u32) -> Result<Option<(Vec<u8>, Format)>> {
    let result = match format {
        Format::Svg => minify_svg(bytes).map(|b| (b, Format::Svg)),
        _ if animated(bytes, format) => None,
        Format::Png | Format::Jpeg | Format::Webp | Format::Bmp | Format::Tiff => Some(raster(bytes, format, max_side)?),
        Format::Gif | Format::Ico | Format::Icns => None,
    };
    Ok(result.filter(|(new, _)| (new.len() as f64) <= bytes.len() as f64 * (1.0 - MIN_GAIN)))
}

/// PNG (APNG) ou WebP animé ? L'annonce de l'animation précède toujours la première image.
fn animated(bytes: &[u8], format: Format) -> bool {
    match format {
        Format::Png => {
            let mut at = 8;
            while let Some(header) = bytes.get(at..at + 8) {
                match &header[4..] {
                    b"acTL" => return true,
                    b"IDAT" => return false,
                    _ => at += 12 + u32::from_be_bytes([header[0], header[1], header[2], header[3]]) as usize,
                }
            }
            false
        }
        // En-tête étendu (VP8X) : le deuxième bit des indicateurs annonce une animation
        Format::Webp => bytes.get(12..16) == Some(b"VP8X") && bytes.get(20).is_some_and(|flags| flags & 0b10 != 0),
        _ => false,
    }
}

fn raster(bytes: &[u8], format: Format, max_side: u32) -> Result<(Vec<u8>, Format)> {
    let mut img = format::decode(bytes, format)?;
    let side = img.width().max(img.height());
    if max_side > 0 && side > max_side {
        let (w, h) = (img.width() as f64 * max_side as f64 / side as f64, img.height() as f64 * max_side as f64 / side as f64);
        img = imageops::resize(&img, (w.round() as u32).max(1), (h.round() as u32).max(1), imageops::FilterType::Lanczos3);
    }
    let profile = format::rgb_profile(bytes);
    // Un JPEG reste un JPEG (pas de transparence à garder) ; tout le reste devient un PNG
    if format == Format::Jpeg {
        Ok((encode_jpeg(&img, profile)?, Format::Jpeg))
    } else {
        Ok((encode_png(&img, profile)?, Format::Png))
    }
}

fn encode_png(img: &RgbaImage, profile: Option<Vec<u8>>) -> Result<Vec<u8>> {
    let opaque = img.pixels().all(|p| p[3] == 255);
    let mut out = Vec::new();
    let mut encoder = PngEncoder::new_with_quality(Cursor::new(&mut out), CompressionType::Best, PngFilter::Adaptive);
    if let Some(profile) = profile {
        encoder.set_icc_profile(profile).map_err(|e| Error::Encode(e.to_string()))?;
    }
    let written = if opaque {
        // Sans transparence, trois canaux suffisent
        let rgb: Vec<u8> = img.pixels().flat_map(|p| [p[0], p[1], p[2]]).collect();
        encoder.write_image(&rgb, img.width(), img.height(), ExtendedColorType::Rgb8)
    } else {
        encoder.write_image(img.as_raw(), img.width(), img.height(), ExtendedColorType::Rgba8)
    };
    written.map_err(|e| Error::Encode(e.to_string()))?;
    Ok(out)
}

fn encode_jpeg(img: &RgbaImage, profile: Option<Vec<u8>>) -> Result<Vec<u8>> {
    let rgb: Vec<u8> = img.pixels().flat_map(|p| [p[0], p[1], p[2]]).collect();
    let mut out = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(Cursor::new(&mut out), JPEG_QUALITY);
    if let Some(profile) = profile {
        encoder.set_icc_profile(profile).map_err(|e| Error::Encode(e.to_string()))?;
    }
    encoder
        .write_image(&rgb, img.width(), img.height(), ExtendedColorType::Rgb8)
        .map_err(|e| Error::Encode(e.to_string()))?;
    Ok(out)
}

/// Retire `<début … fin>` (commentaires, métadonnées) du texte, partout où ils apparaissent.
fn strip_between(text: &str, start: &str, end: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find(start) {
        out.push_str(&rest[..i]);
        match rest[i..].find(end) {
            Some(j) => rest = &rest[i + j + end.len()..],
            // Jamais refermé : on laisse le reste tel quel
            None => return format!("{out}{}", &rest[i..]),
        }
    }
    out.push_str(rest);
    out
}

/// SVG sans commentaires, `<metadata>` ni blancs entre les balises. `None` s'il n'est pas du texte UTF-8
/// ou si le résultat ne se lit plus.
fn minify_svg(bytes: &[u8]) -> Option<Vec<u8>> {
    let text = std::str::from_utf8(bytes).ok()?;
    let mut out = strip_between(text, "<!--", "-->");
    out = strip_between(&out, "<metadata", "</metadata>");
    // Les blancs entre balises comptent dans un texte (`<tspan>a</tspan> <tspan>b</tspan>`) : on n'y touche pas
    if !out.contains("<text") {
        let mut compact = String::with_capacity(out.len());
        let mut chars = out.chars().peekable();
        let mut gap = String::new();
        while let Some(c) = chars.next() {
            if c == '>' {
                compact.push(c);
                gap.clear();
                while let Some(&n) = chars.peek() {
                    if n.is_whitespace() {
                        gap.push(n);
                        chars.next();
                    } else {
                        break;
                    }
                }
                // Les blancs suivis d'un texte (et pas d'une balise) sont gardés
                if chars.peek() != Some(&'<') {
                    compact.push_str(&gap);
                }
            } else {
                compact.push(c);
            }
        }
        out = compact;
    }
    let out = out.trim().to_string();
    // Le SVG allégé doit toujours se lire
    format::decode(out.as_bytes(), Format::Svg).ok()?;
    Some(out.into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Image bruitée : le PNG pèse lourd, donc la réduction rapporte vraiment.
    fn noisy_png(side: u32) -> Vec<u8> {
        let mut seed = 12345u32;
        let img = RgbaImage::from_fn(side, side, |_, _| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            image::Rgba([(seed >> 8) as u8, (seed >> 16) as u8, (seed >> 24) as u8, 255])
        });
        format::png_bytes(&img).unwrap()
    }

    #[test]
    fn shrinks_a_huge_image() {
        let bytes = noisy_png(1600);
        let (new, format) = optimize(&bytes, Format::Png, 512).unwrap().expect("réduit");
        assert_eq!(format, Format::Png);
        assert!(new.len() < bytes.len() / 4);
        let img = format::decode(&new, Format::Png).unwrap();
        assert_eq!((img.width(), img.height()), (512, 512));
    }

    #[test]
    fn keeps_the_ratio_of_non_square_images() {
        let mut seed = 7u32;
        let noisy = RgbaImage::from_fn(2000, 1000, |_, _| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            image::Rgba([(seed >> 8) as u8, (seed >> 16) as u8, 0, 255])
        });
        let (new, _) = optimize(&format::png_bytes(&noisy).unwrap(), Format::Png, 1000).unwrap().unwrap();
        let out = format::decode(&new, Format::Png).unwrap();
        assert_eq!((out.width(), out.height()), (1000, 500));
    }

    #[test]
    fn leaves_small_icons_alone() {
        // Une fois compacte, une icône ne bouge plus (optimiser deux fois ne gagne rien)
        let (compact, _) = optimize(&format::tests::red_png(16, 16), Format::Png, DEFAULT_MAX_SIDE).unwrap().expect("PNG par défaut moins compact");
        assert!(optimize(&compact, Format::Png, DEFAULT_MAX_SIDE).unwrap().is_none());
    }

    #[test]
    fn bmp_becomes_png() {
        let img = RgbaImage::from_pixel(64, 64, image::Rgba([200, 30, 30, 255]));
        let mut bmp = Vec::new();
        img.write_to(&mut Cursor::new(&mut bmp), image::ImageFormat::Bmp).unwrap();
        let (new, format) = optimize(&bmp, Format::Bmp, DEFAULT_MAX_SIDE).unwrap().expect("plus léger en PNG");
        assert_eq!(format, Format::Png);
        assert!(new.len() < bmp.len());
    }

    #[test]
    fn jpeg_stays_jpeg() {
        let mut seed = 3u32;
        let img = RgbaImage::from_fn(900, 900, |_, _| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            image::Rgba([(seed >> 8) as u8, (seed >> 16) as u8, (seed >> 24) as u8, 255])
        });
        let jpeg = encode_jpeg(&img, None).unwrap();
        let (_, format) = optimize(&jpeg, Format::Jpeg, 300).unwrap().expect("réduit");
        assert_eq!(format, Format::Jpeg);
    }

    #[test]
    fn animated_and_multi_image_formats_are_skipped() {
        assert!(optimize(b"GIF89a", Format::Gif, DEFAULT_MAX_SIDE).unwrap().is_none());
        assert!(optimize(&[0, 0, 1, 0], Format::Ico, DEFAULT_MAX_SIDE).unwrap().is_none());
    }

    #[test]
    fn cleans_up_an_svg() {
        let svg = format!(
            "<?xml version=\"1.0\"?>\n<!-- {} -->\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10\" height=\"10\">\n  <metadata>{}</metadata>\n  <rect width=\"10\" height=\"10\" fill=\"#f00\"/>\n</svg>\n",
            "x".repeat(400),
            "y".repeat(400)
        );
        let (new, format) = optimize(svg.as_bytes(), Format::Svg, DEFAULT_MAX_SIDE).unwrap().expect("allégé");
        assert_eq!(format, Format::Svg);
        let text = String::from_utf8(new).unwrap();
        assert!(!text.contains("<!--") && !text.contains("metadata") && !text.contains("\n  <rect"));
        assert!(text.contains("<rect") && text.starts_with("<?xml"));
    }

    #[test]
    fn svg_text_keeps_its_spaces() {
        let svg = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"100\" height=\"20\"><!-- {} --><text x=\"0\" y=\"10\"><tspan>a</tspan> <tspan>b</tspan></text></svg>",
            "x".repeat(300)
        );
        let (new, _) = optimize(svg.as_bytes(), Format::Svg, DEFAULT_MAX_SIDE).unwrap().unwrap();
        assert!(String::from_utf8(new).unwrap().contains("</tspan> <tspan>"));
    }

    #[test]
    fn broken_svg_is_not_touched() {
        let svg = format!("<svg><!-- {} --><rect", "x".repeat(300));
        assert!(optimize(svg.as_bytes(), Format::Svg, DEFAULT_MAX_SIDE).unwrap().is_none());
    }

    #[test]
    fn animations_are_left_alone() {
        // Un bloc `acTL` glissé juste après l'en-tête : un PNG animé
        let mut apng = noisy_png(600);
        assert!(optimize(&apng, Format::Png, 128).unwrap().is_some());
        apng.splice(33..33, [0, 0, 0, 8, b'a', b'c', b'T', b'L', 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert!(optimize(&apng, Format::Png, 128).unwrap().is_none());

        let webp = |flags: u8| [b"RIFF\0\0\0\0WEBPVP8X\x0a\0\0\0".as_slice(), &[flags, 0, 0, 0]].concat();
        assert!(animated(&webp(0b10), Format::Webp) && !animated(&webp(0b1_0000), Format::Webp));
    }

    #[test]
    fn colour_profiles_are_kept() {
        let mut profile = vec![0u8; 128];
        profile[16..20].copy_from_slice(b"RGB ");
        let img = format::decode(&noisy_png(600), Format::Png).unwrap();
        let png = encode_png(&img, Some(profile.clone())).unwrap();
        let (new, _) = optimize(&png, Format::Png, 128).unwrap().unwrap();
        assert_eq!(format::rgb_profile(&new), Some(profile.clone()));
        // Un profil de gris ne va pas avec des pixels RVB
        profile[16..20].copy_from_slice(b"GRAY");
        let png = encode_png(&img, Some(profile)).unwrap();
        assert_eq!(format::rgb_profile(&png), None);
    }

    #[test]
    fn an_optimized_photo_stays_the_right_way_up() {
        let (w, h) = {
            let (bytes, _) = raster(&format::tests::turned_jpeg(), Format::Jpeg, 20).unwrap();
            let img = format::decode(&bytes, Format::Jpeg).unwrap();
            assert!(img.get_pixel(5, 2)[0] > 180, "le rouge reste en haut");
            img.dimensions()
        };
        assert_eq!((w, h), (10, 20));
    }
}
