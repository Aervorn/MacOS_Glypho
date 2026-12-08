//! Vectorisation des images monochromes (un dessin d'une seule couleur, sur fond transparent ou uni).
//!
//! Volontairement limitée à ce cas : une photo ou un logo en plusieurs couleurs donnerait un résultat
//! approximatif, alors qu'un pictogramme se retrouve presque à l'identique.

use image::{GrayImage, Luma, RgbaImage};
use visioncortex::{BinaryImage, PathSimplifyMode, PointF64};

/// Côté visé avant le tracé : les petites images sont agrandies pour que les courbes restent rondes.
const WORK_SIDE: u32 = 1024;
const MAX_SCALE: u32 = 8;
/// Au-delà, l'image est d'abord réduite : le tracé deviendrait long sans gagner en finesse.
const MAX_SIDE: u32 = 2048;
/// Écart toléré (par composante) entre un pixel et la couleur du dessin.
const TOLERANCE: f32 = 40.0;
/// Part des pixels qui doivent respecter cet écart (le reste : lissage, compression).
const SHARE: f32 = 0.96;

/// Ce qu'on a reconnu dans l'image.
struct Drawing {
    /// Couverture du dessin, de 0 (fond) à 255.
    coverage: GrayImage,
    ink: [u8; 3],
    /// Couleur du fond quand l'image n'est pas transparente.
    paper: Option<[u8; 3]>,
}

/// SVG vectorisé, ou `None` si l'image n'est pas monochrome.
pub fn vectorize(img: &RgbaImage) -> Option<String> {
    let (width, height) = img.dimensions();
    let longest = width.max(height);
    if longest == 0 {
        return None;
    }
    if longest > MAX_SIDE {
        let side = |v: u32| (v as u64 * MAX_SIDE as u64 / longest as u64).max(1) as u32;
        return vectorize(&image::imageops::resize(img, side(width), side(height), image::imageops::FilterType::Triangle));
    }
    let drawing = analyze(img)?;

    let scale = (WORK_SIDE.div_ceil(longest)).clamp(1, MAX_SCALE);
    let coverage = if scale > 1 {
        image::imageops::resize(&drawing.coverage, width * scale, height * scale, image::imageops::FilterType::CatmullRom)
    } else {
        drawing.coverage
    };
    let (w, h) = coverage.dimensions();
    // Un pixel de marge : un dessin qui touche le bord est tracé comme les autres
    let mut binary = BinaryImage::new_w_h(w as usize + 2, h as usize + 2);
    for (x, y, p) in coverage.enumerate_pixels() {
        if p[0] >= 128 {
            binary.set_pixel(x as usize + 1, y as usize + 1, true);
        }
    }

    // Poussières de moins d'un pixel d'origine
    let speckle = (scale * scale) as usize;
    let mut paths = String::new();
    for cluster in binary.to_clusters(false).into_iter() {
        if cluster.size() < speckle {
            continue;
        }
        // Mêmes seuils que VTracer : coins à 60°, segments de 4 px, raccords à 45°
        let compound = cluster.to_compound_path(PathSimplifyMode::Spline, 60f64.to_radians(), 4.0, 10, 45f64.to_radians());
        let (d, offset) = compound.to_svg_string(true, PointF64::default(), Some(2));
        paths.push_str(&format!("<path d=\"{d}\" transform=\"translate({:.2} {:.2})\"/>", offset.x - 1.0, offset.y - 1.0));
    }
    if paths.is_empty() {
        return None;
    }

    let background = drawing
        .paper
        .map(|c| format!("<rect width=\"{w}\" height=\"{h}\" fill=\"{}\"/>", hex(c)))
        .unwrap_or_default();
    Some(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" viewBox=\"0 0 {w} {h}\">\
         {background}<g fill=\"{}\">{paths}</g></svg>\n",
        hex(drawing.ink)
    ))
}

fn hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

fn analyze(img: &RgbaImage) -> Option<Drawing> {
    let total = (img.width() * img.height()) as usize;
    let transparent = img.pixels().filter(|p| p[3] < 128).count();
    if transparent * 100 >= total {
        on_transparency(img)
    } else {
        on_paper(img)
    }
}

fn mean(colors: impl Iterator<Item = [u8; 3]>) -> Option<[u8; 3]> {
    let (mut sum, mut count) = ([0u64; 3], 0u64);
    for c in colors {
        for i in 0..3 {
            sum[i] += c[i] as u64;
        }
        count += 1;
    }
    (count > 0).then(|| [(sum[0] / count) as u8, (sum[1] / count) as u8, (sum[2] / count) as u8])
}

fn rgb(p: &image::Rgba<u8>) -> [u8; 3] {
    [p[0], p[1], p[2]]
}

fn distance(a: [u8; 3], b: [u8; 3]) -> f32 {
    (0..3).map(|i| (a[i] as f32 - b[i] as f32).abs()).fold(0.0, f32::max)
}

/// Fond transparent : tous les pixels bien opaques doivent avoir la même couleur.
fn on_transparency(img: &RgbaImage) -> Option<Drawing> {
    // Un dessin très fin n'a pas toujours de pixel tout à fait opaque
    let strongest = img.pixels().map(|p| p[3]).max()?;
    if strongest < 128 {
        return None;
    }
    let solid = || img.pixels().filter(move |p| p[3] as u16 * 10 >= strongest as u16 * 9).map(rgb);
    let ink = mean(solid())?;
    let (near, count) = solid().fold((0usize, 0usize), |(n, c), p| (n + (distance(p, ink) <= TOLERANCE) as usize, c + 1));
    if (near as f32) < count as f32 * SHARE {
        return None;
    }
    let coverage = GrayImage::from_fn(img.width(), img.height(), |x, y| Luma([img.get_pixel(x, y)[3]]));
    Some(Drawing { coverage, ink, paper: None })
}

/// Fond uni : chaque pixel doit être le fond, l'encre, ou un mélange des deux (bords lissés).
fn on_paper(img: &RgbaImage) -> Option<Drawing> {
    let (w, h) = img.dimensions();
    let border: Vec<[u8; 3]> = (0..w)
        .flat_map(|x| [(x, 0), (x, h - 1)])
        .chain((0..h).flat_map(|y| [(0, y), (w - 1, y)]))
        .map(|(x, y)| rgb(img.get_pixel(x, y)))
        .collect();
    let paper = mean(border.iter().copied())?;
    // Le fond est la couleur la plus répandue sur le bord ; la moyenne ne vaut que s'il est uni
    if (border.iter().filter(|c| distance(**c, paper) <= TOLERANCE).count() as f32) < border.len() as f32 * 0.9 {
        return None;
    }
    let farthest = img.pixels().map(|p| distance(rgb(p), paper)).fold(0.0, f32::max);
    if farthest < 64.0 {
        return None;
    }
    let ink = mean(img.pixels().map(rgb).filter(|c| distance(*c, paper) >= farthest * 0.85))?;
    let axis: Vec<f32> = (0..3).map(|i| ink[i] as f32 - paper[i] as f32).collect();
    let length: f32 = axis.iter().map(|v| v * v).sum();
    let mut near = 0usize;
    let mut coverage = GrayImage::new(w, h);
    for (x, y, p) in img.enumerate_pixels() {
        let c = rgb(p);
        let t = ((0..3).map(|i| (c[i] as f32 - paper[i] as f32) * axis[i]).sum::<f32>() / length).clamp(0.0, 1.0);
        let mix = [0, 1, 2].map(|i| (paper[i] as f32 + axis[i] * t).round() as u8);
        near += (distance(c, mix) <= TOLERANCE) as usize;
        coverage.put_pixel(x, y, Luma([(t * 255.0) as u8]));
    }
    ((near as f32) >= (w * h) as f32 * SHARE).then_some(Drawing { coverage, ink, paper: Some(paper) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::{render_square, Format};
    use image::Rgba;

    /// Anneau de rayon 20 / 10 au centre d'un carré de 48 px.
    fn ring(ink: Rgba<u8>, paper: Rgba<u8>) -> RgbaImage {
        RgbaImage::from_fn(48, 48, |x, y| {
            let d = ((x as f32 - 23.5).powi(2) + (y as f32 - 23.5).powi(2)).sqrt();
            if (10.0..=20.0).contains(&d) {
                ink
            } else {
                paper
            }
        })
    }

    #[test]
    fn traces_a_one_colour_drawing_and_keeps_its_hole() {
        let svg = vectorize(&ring(Rgba([200, 30, 40, 255]), Rgba([0, 0, 0, 0]))).unwrap();
        assert!(svg.contains("width=\"48\" height=\"48\""));
        assert!(svg.contains("fill=\"#c81e28\""));
        assert!(!svg.contains("<image") && !svg.contains("<rect"));
        let img = render_square(svg.as_bytes(), Format::Svg, 96).unwrap();
        assert_eq!(img.get_pixel(48, 48)[3], 0, "le trou reste vide");
        assert_eq!(img.get_pixel(48, 18)[3], 255, "l'anneau est plein");
        assert_eq!(img.get_pixel(3, 3)[3], 0);
    }

    #[test]
    fn keeps_a_plain_background() {
        let svg = vectorize(&ring(Rgba([0, 0, 0, 255]), Rgba([255, 255, 255, 255]))).unwrap();
        assert!(svg.contains("<rect") && svg.contains("fill=\"#ffffff\"") && svg.contains("fill=\"#000000\""));
        let img = render_square(svg.as_bytes(), Format::Svg, 48).unwrap();
        assert_eq!(img.get_pixel(24, 24)[0], 255);
        assert_eq!(img.get_pixel(24, 8)[0], 0);
    }

    #[test]
    fn refuses_several_colours_and_empty_images() {
        let two = RgbaImage::from_fn(32, 32, |x, _| match x {
            0..=3 => Rgba([0, 0, 0, 0]),
            4..=17 => Rgba([255, 0, 0, 255]),
            _ => Rgba([0, 0, 255, 255]),
        });
        assert!(vectorize(&two).is_none());
        let photo = RgbaImage::from_fn(64, 64, |x, y| Rgba([(x * 4) as u8, (y * 4) as u8, ((x + y) * 2) as u8, 255]));
        assert!(vectorize(&photo).is_none());
        assert!(vectorize(&RgbaImage::new(16, 16)).is_none());
    }

    #[test]
    fn a_drawing_touching_the_edges_is_traced() {
        let half = RgbaImage::from_fn(20, 20, |x, _| if x < 10 { Rgba([0, 0, 0, 255]) } else { Rgba([0, 0, 0, 0]) });
        let svg = vectorize(&half).unwrap();
        let img = render_square(svg.as_bytes(), Format::Svg, 40).unwrap();
        assert_eq!(img.get_pixel(5, 20)[3], 255);
        assert_eq!(img.get_pixel(35, 20)[3], 0);
    }
}
