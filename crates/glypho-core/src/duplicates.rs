//! Icônes identiques ou presque : même contenu (SHA-256), ou même dessin à une autre taille, sous un
//! autre nom ou dans un autre format (empreintes visuelles proches, voir `format::fingerprint_of`).

use std::collections::{HashMap, HashSet};

use crate::model::{Icon, Tone};

/// Écart maximal (en bits sur 64) entre deux empreintes : dessin, puis silhouette.
const MAX_SHAPE: u32 = 6;
const MAX_MASK: u32 = 6;

/// Paire d'icônes marquée « ce ne sont pas des doublons » (identifiants dans l'ordre).
pub type Pair = (String, String);

pub fn pair(a: &str, b: &str) -> Pair {
    if a <= b {
        (a.to_string(), b.to_string())
    } else {
        (b.to_string(), a.to_string())
    }
}

fn parts(fingerprint: &str) -> Option<(u64, u64)> {
    if fingerprint.len() != 32 {
        return None;
    }
    Some((u64::from_str_radix(&fingerprint[..16], 16).ok()?, u64::from_str_radix(&fingerprint[16..], 16).ok()?))
}

/// Les deux icônes ont-elles le même dessin ?
pub fn similar(a: &Icon, b: &Icon) -> bool {
    if !a.info.sha256.is_empty() && a.info.sha256 == b.info.sha256 {
        return true;
    }
    let (Some((sa, ma)), Some((sb, mb))) = (a.info.fingerprint.as_deref().and_then(parts), b.info.fingerprint.as_deref().and_then(parts)) else {
        return false;
    };
    // Une icône presque vide (silhouette sans aucun pixel) ressemble à toutes les autres icônes vides
    if ma == 0 || mb == 0 {
        return false;
    }
    (sa ^ sb).count_ones() <= MAX_SHAPE && (ma ^ mb).count_ones() <= MAX_MASK && same_tone(a.info.tone, b.info.tone)
}

/// Garde-fou : un même dessin a à peu près la même part de noir et de blanc (une flèche noire et la même
/// flèche blanche ne sont pas des doublons).
fn same_tone(a: Option<Tone>, b: Option<Tone>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => (a.dark - b.dark).abs() < 0.35 && (a.light - b.light).abs() < 0.35,
        _ => true,
    }
}

/// Groupes d'icônes semblables (deux icônes ou plus), dans l'ordre de la bibliothèque. `only` : seulement
/// les groupes qui contiennent l'une de ces icônes (celles qu'on vient d'importer). Les paires de `ignored`
/// ne sont jamais rapprochées.
pub fn groups(icons: &[Icon], only: Option<&[String]>, ignored: &HashSet<Pair>) -> Vec<Vec<String>> {
    let n = icons.len();
    let mut parent: Vec<usize> = (0..n).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let wanted: Option<HashSet<&str>> = only.map(|ids| ids.iter().map(String::as_str).collect());
    for i in 0..n {
        for j in (i + 1)..n {
            // Après un import, seules comptent les paires avec une icône nouvelle
            if let Some(w) = &wanted {
                if !w.contains(icons[i].id.as_str()) && !w.contains(icons[j].id.as_str()) {
                    continue;
                }
            }
            if similar(&icons[i], &icons[j]) && !ignored.contains(&pair(&icons[i].id, &icons[j].id)) {
                let (a, b) = (root(&mut parent, i), root(&mut parent, j));
                if a != b {
                    parent[b.max(a)] = a.min(b);
                }
            }
        }
    }
    let mut by_root: HashMap<usize, Vec<String>> = HashMap::new();
    let mut order = Vec::new();
    for i in 0..n {
        let r = root(&mut parent, i);
        let group = by_root.entry(r).or_insert_with(|| {
            order.push(r);
            Vec::new()
        });
        group.push(icons[i].id.clone());
    }
    order.into_iter().filter_map(|r| by_root.remove(&r)).filter(|g| g.len() > 1).collect()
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
}
