//! Icônes identiques ou presque : même contenu (SHA-256), ou même dessin à une autre taille, sous un
//! autre nom ou dans un autre format (empreintes visuelles proches, voir `format::fingerprint_of`).

use std::collections::HashSet;

use crate::format::{FINGERPRINT_GRID, FINGERPRINT_VERSION};
use crate::model::{Icon, Tone};

/// Écart maximal en bits (sur 256) entre deux empreintes : dessin, puis silhouette.
const MAX_SHAPE: u32 = 20;
const MAX_MASK: u32 = 12;
/// Part maximale des cellules du dessin (hors fond) dont la couleur diffère nettement d'une icône à l'autre.
const MAX_COLOR_DIFF: f32 = 0.25;
/// Écart de couleur (par canal, en 16 niveaux) à partir duquel deux cellules diffèrent nettement.
const COLOR_STEP: i32 = 4;
/// Opacité (sur 15) à partir de laquelle une cellule compte comme visible.
const VISIBLE_CELL: u8 = 8;

/// Paire d'icônes marquée « ce ne sont pas des doublons » (identifiants dans l'ordre).
pub type Pair = (String, String);

pub fn pair(a: &str, b: &str) -> Pair {
    if a <= b {
        (a.to_string(), b.to_string())
    } else {
        (b.to_string(), a.to_string())
    }
}

/// Empreinte lue (voir `format::fingerprint_of`).
struct Print {
    shape: [u64; 4],
    mask: [u64; 4],
    /// Opacité, rouge, vert, bleu de chaque cellule de la grille (de 0 à 15)
    cells: Vec<[u8; 4]>,
    /// Couleur la plus fréquente parmi les cellules visibles : le fond de l'icône
    background: [u8; 3],
}

fn parts(fingerprint: &str) -> Option<Print> {
    let cells_count = (FINGERPRINT_GRID * FINGERPRINT_GRID) as usize;
    let body = fingerprint.strip_prefix(FINGERPRINT_VERSION)?;
    if body.len() != 128 + cells_count * 4 || !body.is_ascii() {
        return None;
    }
    let word = |i: usize| u64::from_str_radix(&body[i * 16..i * 16 + 16], 16).ok();
    let mut shape = [0u64; 4];
    let mut mask = [0u64; 4];
    for i in 0..4 {
        shape[i] = word(i)?;
        mask[i] = word(i + 4)?;
    }
    let cells = body[128..]
        .as_bytes()
        .chunks(4)
        .map(|c| {
            let digit = |b: u8| (b as char).to_digit(16).map(|d| d as u8);
            Some([digit(c[0])?, digit(c[1])?, digit(c[2])?, digit(c[3])?])
        })
        .collect::<Option<Vec<_>>>()?;
    let mut counts: std::collections::HashMap<[u8; 3], u32> = std::collections::HashMap::new();
    for c in cells.iter().filter(|c| c[0] >= VISIBLE_CELL) {
        *counts.entry([c[1], c[2], c[3]]).or_default() += 1;
    }
    let background = counts.into_iter().max_by_key(|&(color, n)| (n, color)).map(|(color, _)| color).unwrap_or([0; 3]);
    Some(Print { shape, mask, cells, background })
}

fn distance(a: &[u64; 4], b: &[u64; 4]) -> u32 {
    a.iter().zip(b).map(|(x, y)| (x ^ y).count_ones()).sum()
}

/// Les deux icônes ont-elles le même dessin ?
pub fn similar(a: &Icon, b: &Icon) -> bool {
    let print = |i: &Icon| i.info.fingerprint.as_deref().and_then(parts);
    similar_with(a, print(a).as_ref(), b, print(b).as_ref())
}

/// Comme [`similar`], avec les empreintes déjà lues (comparaison de toute une bibliothèque).
fn similar_with(a: &Icon, pa: Option<&Print>, b: &Icon, pb: Option<&Print>) -> bool {
    if !a.info.sha256.is_empty() && a.info.sha256 == b.info.sha256 {
        return true;
    }
    let (Some(pa), Some(pb)) = (pa, pb) else {
        return false;
    };
    // Une icône presque vide (silhouette sans aucun pixel) ressemble à toutes les autres icônes vides
    if pa.mask == [0; 4] || pb.mask == [0; 4] {
        return false;
    }
    if distance(&pa.shape, &pb.shape) > MAX_SHAPE || distance(&pa.mask, &pb.mask) > MAX_MASK || !same_tone(a.info.tone, b.info.tone) {
        return false;
    }
    // Les couleurs, cellule par cellule : deux pastilles sombres au glyphe différent ont presque la même
    // silhouette, mais pas les mêmes couleurs au centre
    let apart = |x: &[u8], y: &[u8]| (0..3).any(|k| (x[k] as i32 - y[k] as i32).abs() > COLOR_STEP);
    // Seules comptent les cellules où l'une des deux icônes montre autre chose que son fond : le fond, commun,
    // ne dit rien du dessin
    let (mut drawn, mut different) = (0u32, 0u32);
    for (ca, cb) in pa.cells.iter().zip(&pb.cells) {
        if ca[0] < VISIBLE_CELL || cb[0] < VISIBLE_CELL {
            continue;
        }
        if apart(&ca[1..], &pa.background) || apart(&cb[1..], &pb.background) {
            drawn += 1;
            different += u32::from(apart(&ca[1..], &cb[1..]));
        }
    }
    // Un même dessin dans une autre couleur de fond (ou de trait, pour un logo sur transparent) est une variante, pas un doublon
    !apart(&pa.background, &pb.background) && different as f32 <= MAX_COLOR_DIFF * drawn as f32
}

/// Garde-fou : un même dessin a à peu près la même part de noir et de blanc (une flèche noire et la même
/// flèche blanche ne sont pas des doublons).
fn same_tone(a: Option<Tone>, b: Option<Tone>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => (a.dark - b.dark).abs() < 0.35 && (a.light - b.light).abs() < 0.35,
        _ => true,
    }
}

/// Regroupe `n` éléments en groupes où **chacun ressemble à tous les autres** (pas de chaîne : si A ressemble
/// à B et B à C, mais pas A à C, C n'entre pas dans le groupe de A et B). Un groupe naît de la première
/// icône libre qui peut en être l'origine (`seeds`, ou toutes), et accueille dans l'ordre les suivantes qui
/// ressemblent à tous ses membres. Les groupes d'un seul élément sont écartés ; les éléments de chaque groupe
/// sont dans l'ordre d'origine.
pub fn cluster(n: usize, seeds: Option<&[usize]>, similar: impl Fn(usize, usize) -> bool) -> Vec<Vec<usize>> {
    let mut taken = vec![false; n];
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let all: Vec<usize> = (0..n).collect();
    for &seed in seeds.unwrap_or(&all) {
        if taken[seed] {
            continue;
        }
        let mut group = vec![seed];
        for candidate in 0..n {
            if candidate == seed || taken[candidate] {
                continue;
            }
            if group.iter().all(|&member| similar(member, candidate)) {
                group.push(candidate);
            }
        }
        if group.len() > 1 {
            for &i in &group {
                taken[i] = true;
            }
            group.sort_unstable();
            groups.push(group);
        }
    }
    groups.sort_by_key(|g| g[0]);
    groups
}

/// Groupes d'icônes semblables (deux icônes ou plus), dans l'ordre de la bibliothèque. `only` : seulement
/// les groupes qui contiennent l'une de ces icônes (celles qu'on vient d'importer). Les paires de `ignored`
/// ne sont jamais rapprochées.
pub fn groups(icons: &[Icon], only: Option<&[String]>, ignored: &HashSet<Pair>) -> Vec<Vec<String>> {
    let wanted: Option<HashSet<&str>> = only.map(|ids| ids.iter().map(String::as_str).collect());
    let seeds: Option<Vec<usize>> = wanted.as_ref().map(|w| (0..icons.len()).filter(|&i| w.contains(icons[i].id.as_str())).collect());
    // Les empreintes sont lues une fois, pas à chaque comparaison
    let prints: Vec<Option<Print>> = icons.iter().map(|i| i.info.fingerprint.as_deref().and_then(parts)).collect();
    cluster(icons.len(), seeds.as_deref(), |i, j| {
        similar_with(&icons[i], prints[i].as_ref(), &icons[j], prints[j].as_ref()) && !ignored.contains(&pair(&icons[i].id, &icons[j].id))
    })
        .into_iter()
        .map(|g| g.into_iter().map(|i| icons[i].id.clone()).collect())
        .collect()
}

/// L'icône à garder dans un groupe : un SVG plutôt qu'une image bitmap, puis la plus grande (ou celle qui
/// contient le plus de tailles), puis la plus ancienne de la bibliothèque.
pub fn best<'a>(group: &[&'a Icon]) -> Option<&'a Icon> {
    group.iter().copied().max_by(|a, b| {
        let key = |i: &Icon| (i.info.format.is_some_and(|f| f.is_vector()), i.info.width.max(i.info.height), i.info.sizes.len());
        key(a).cmp(&key(b)).then_with(|| b.imported.cmp(&a.imported))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::{self, tests::STAR, Format};
    use crate::model::FileInfo;

    fn icon(id: &str, bytes: &[u8], format: Format) -> Icon {
        let (tone, fingerprint) = format::analyze(bytes, format).unwrap();
        Icon {
            id: id.into(),
            file: format!("{id}.{}", format.extension()),
            name: id.into(),
            tags: vec![],
            favorite: false,
            author: String::new(),
            license: String::new(),
            source: String::new(),
            notes: String::new(),
            created: String::new(),
            imported: format!("2026-01-0{}", id.len()),
            info: FileInfo { format: Some(format), sha256: format::sha256(bytes), tone: Some(tone), fingerprint: Some(fingerprint), ..Default::default() },
        }
    }

    const CIRCLE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><circle cx="12" cy="12" r="9" fill="#2563eb"/></svg>"##;
    const HOUSE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M3 11l9-8 9 8v10H3z" fill="#16a34a"/></svg>"##;

    #[test]
    fn finds_the_same_drawing_in_another_size_and_format() {
        let star_png = format::png_bytes(&format::render_square(STAR.as_bytes(), Format::Svg, 256).unwrap()).unwrap();
        // Même étoile, autre couleur et autres dimensions déclarées
        let star_big = STAR.replace("width=\"24\" height=\"24\"", "width=\"512\" height=\"512\"").replace("#f5a524", "#e8a020");
        let icons = vec![
            icon("star", STAR.as_bytes(), Format::Svg),
            icon("circle", CIRCLE.as_bytes(), Format::Svg),
            icon("star-png", &star_png, Format::Png),
            icon("house", HOUSE.as_bytes(), Format::Svg),
            icon("star-big", star_big.as_bytes(), Format::Svg),
        ];
        let found = groups(&icons, None, &HashSet::new());
        assert_eq!(found, vec![vec!["star".to_string(), "star-png".into(), "star-big".into()]]);

        // Après un import : seulement les groupes de la nouvelle icône
        assert!(groups(&icons, Some(&["house".to_string()]), &HashSet::new()).is_empty());
        assert_eq!(groups(&icons, Some(&["star-png".to_string()]), &HashSet::new()).len(), 1);

        // « Ce ne sont pas des doublons » : la paire n'est plus rapprochée
        let ignored: HashSet<Pair> = [pair("star-png", "star"), pair("star-big", "star"), pair("star-png", "star-big")].into();
        assert!(groups(&icons, None, &ignored).is_empty());

        let refs: Vec<&Icon> = icons.iter().filter(|i| i.id.starts_with("star")).collect();
        assert_eq!(best(&refs).unwrap().id, "star", "le SVG le plus ancien");
    }

    #[test]
    fn a_black_and_a_white_arrow_are_not_duplicates() {
        let arrow = |c: &str| format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M4 12h12l-5-5 2-2 9 9-9 9-2-2 5-5H4z" fill="{c}"/></svg>"##);
        let icons = vec![icon("black", arrow("#000").as_bytes(), Format::Svg), icon("white", arrow("#fff").as_bytes(), Format::Svg)];
        assert!(groups(&icons, None, &HashSet::new()).is_empty());
    }

    #[test]
    fn groups_never_chain_unrelated_icons() {
        // 0~1, 1~2, 2~3 : en chaîne, tout ne ferait qu'un groupe ; ici chaque membre ressemble à tous les autres
        let near = |a: usize, b: usize| a.abs_diff(b) <= 1;
        assert_eq!(cluster(4, None, near), vec![vec![0, 1], vec![2, 3]]);
        // Après un import : seulement les groupes de l'icône nouvelle (la 2), qui peut venir après ses voisines
        assert_eq!(cluster(4, Some(&[2]), near), vec![vec![1, 2]]);
        assert!(cluster(3, None, |_, _| false).is_empty());
    }

    /// Pastille sombre à angles arrondis (icône d'app) avec un dessin au centre.
    fn app_icon(glyph: &str) -> String {
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><rect width="100" height="100" rx="22" fill="#1c1c1e"/>{glyph}</svg>"##
        )
    }

    #[test]
    fn dark_app_icons_with_different_glyphs_are_not_duplicates() {
        // Même pastille, dessins différents : l'ancien regroupement les réunissait tous
        let glyphs = [
            r##"<circle cx="50" cy="50" r="22" fill="#2563eb"/>"##,
            r##"<path d="M50 24l8 18 20 2-15 13 5 20-18-10-18 10 5-20-15-13 20-2z" fill="#38bdf8"/>"##,
            r##"<rect x="30" y="38" width="40" height="24" rx="4" fill="#22c55e"/>"##,
            r##"<path d="M35 30h12v40H35zM53 30h12v40H53z" fill="#f97316"/>"##,
            r##"<path d="M25 70l25-45 25 45z" fill="#e11d48"/>"##,
        ];
        let icons: Vec<Icon> = glyphs.iter().enumerate().map(|(n, g)| icon(&format!("app{n}"), app_icon(g).as_bytes(), Format::Svg)).collect();
        assert!(groups(&icons, None, &HashSet::new()).is_empty());

        // Le même dessin en PNG est bien reconnu
        let svg = app_icon(glyphs[1]);
        let png = format::png_bytes(&format::render_square(svg.as_bytes(), Format::Svg, 512).unwrap()).unwrap();
        let mut icons = icons;
        icons.push(icon("app1-png", &png, Format::Png));
        let found = groups(&icons, None, &HashSet::new());
        assert_eq!(found, vec![vec!["app1".to_string(), "app1-png".to_string()]]);
    }

    #[test]
    fn the_same_shape_in_another_color_is_a_variant() {
        let circle = |c: &str| format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><circle cx="12" cy="12" r="9" fill="{c}"/></svg>"##);
        let icons = vec![icon("blue", circle("#2563eb").as_bytes(), Format::Svg), icon("red", circle("#dc2626").as_bytes(), Format::Svg), icon("blue2", circle("#2860e0").as_bytes(), Format::Svg)];
        assert_eq!(groups(&icons, None, &HashSet::new()), vec![vec!["blue".to_string(), "blue2".to_string()]]);
    }

    #[test]
    fn old_fingerprints_are_ignored() {
        let mut a = icon("a", STAR.as_bytes(), Format::Svg);
        let mut b = icon("b", STAR.replace("#f5a524", "#e8a020").as_bytes(), Format::Svg);
        assert!(similar(&a, &b));
        // Ancienne empreinte (32 chiffres) : jamais rapprochée, en attendant le recalcul à l'ouverture
        a.info.fingerprint = Some("0".repeat(32));
        b.info.fingerprint = Some("0".repeat(32));
        assert!(!similar(&a, &b));
    }
}
