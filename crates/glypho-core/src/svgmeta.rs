//! Métadonnées écrites dans un SVG : `<title>`, `<desc>` et le bloc `<metadata>` (Dublin Core et
//! Creative Commons, tel que le remplissent Inkscape ou les banques d'icônes). Elles préremplissent
//! la fiche à l'import, sans jamais remplacer ce que la source de l'import a déjà donné.

use roxmltree::{Document, Node, ParsingOptions};

const DC: &str = "http://purl.org/dc/elements/1.1/";
const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
/// Au-delà, ce n'est plus une métadonnée mais un contenu : la fiche reste lisible.
const MAX_SHORT: usize = 200;
const MAX_NOTES: usize = 2000;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct SvgMeta {
    pub title: String,
    pub description: String,
    pub author: String,
    pub license: String,
    pub source: String,
    /// AAAA-MM-JJ.
    pub created: String,
}

/// Lit ce que le SVG dit de lui. Un fichier illisible donne une fiche vide.
pub fn read(bytes: &[u8]) -> SvgMeta {
    let mut meta = SvgMeta::default();
    let Ok(text) = std::str::from_utf8(bytes) else { return meta };
    // Beaucoup de SVG anciens ont un DOCTYPE ; roxmltree borne lui-même l'expansion des entités
    let options = ParsingOptions { allow_dtd: true, ..Default::default() };
    let Ok(doc) = Document::parse_with_options(text, options) else { return meta };
    let root = doc.root_element();

    // Seuls les enfants directs décrivent l'icône : un <title> plus profond est l'infobulle d'une forme
    for child in root.children().filter(Node::is_element) {
        match child.tag_name().name() {
            "title" if meta.title.is_empty() => meta.title = short(&content(child)),
            "desc" if meta.description.is_empty() => meta.description = notes(&content(child)),
            _ => {}
        }
    }

    for block in root.descendants().filter(|n| n.is_element() && n.tag_name().name() == "metadata") {
        for node in block.descendants().filter(Node::is_element) {
            let name = node.tag_name().name();
            if name == "license" && meta.license.is_empty() {
                let url = node.attribute((RDF, "resource")).unwrap_or_default();
                let value = if url.is_empty() { content(node) } else { license_name(url) };
                meta.license = short(&value);
            }
            if node.tag_name().namespace() != Some(DC) {
                continue;
            }
            // Le titre d'un auteur (cc:Agent) n'est pas celui de l'image
            let of_agent = node.ancestors().skip(1).any(|a| matches!(a.tag_name().name(), "creator" | "publisher" | "rights" | "contributor"));
            match name {
                "title" if meta.title.is_empty() && !of_agent => meta.title = short(&content(node)),
                "creator" if meta.author.is_empty() => meta.author = short(&content(node)),
                "rights" if meta.license.is_empty() => meta.license = short(&content(node)),
                "description" if meta.description.is_empty() => meta.description = notes(&content(node)),
                "source" | "identifier" if meta.source.is_empty() => {
                    let value = content(node);
                    if value.starts_with("http://") || value.starts_with("https://") {
                        meta.source = short(&value);
                    }
                }
                "date" if meta.created.is_empty() => meta.created = date(&content(node)),
                _ => {}
            }
        }
    }

    if is_generator_note(&meta.description) {
        meta.description.clear();
    }
    meta
}

/// Le titre vaut-il mieux que ce nom de fichier ? Seulement quand le nom ne dit rien (« icon »,
/// « 1234 », identifiant aléatoire) et que le titre, lui, dit quelque chose.
pub fn better_name(stem: &str, title: &str) -> bool {
    is_generic(stem) && !is_generic(title) && title.chars().count() <= 80
}

fn is_generic(name: &str) -> bool {
    const WORDS: &[&str] = &[
        "", "icon", "icone", "icône", "image", "img", "logo", "svg", "file", "download", "untitled", "sans titre",
        "drawing", "dessin", "vector", "artboard", "layer", "group", "frame", "asset", "pasted image", "image collée",
    ];
    // « icon (3) », « image-12 » : le numéro ne dit rien de plus
    let word = name.trim().to_lowercase().replace(['_', '-'], " ");
    let word = word.trim_end_matches(|c: char| c.is_ascii_digit() || matches!(c, ' ' | '(' | ')' | '.'));
    let hex = name.chars().filter(|c| *c != '-').count() >= 16 && name.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    WORDS.contains(&word) || hex
}

/// Texte d'un élément et de ses descendants (`rdf:Seq`, `cc:Agent`…), les valeurs multiples
/// séparées par des virgules.
fn content(node: Node) -> String {
    let parts: Vec<String> = node
        .descendants()
        .filter(Node::is_text)
        .filter_map(|n| n.text())
        .map(|t| t.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|t| !t.is_empty())
        .collect();
    parts.join(", ")
}

fn short(value: &str) -> String {
    value.trim().chars().take(MAX_SHORT).collect()
}

fn notes(value: &str) -> String {
    value.trim().chars().take(MAX_NOTES).collect()
}

/// « https://creativecommons.org/licenses/by-sa/4.0/ » devient « CC BY-SA 4.0 ».
fn license_name(url: &str) -> String {
    let path = url.split_once("creativecommons.org/").map(|(_, p)| p).unwrap_or_default();
    let mut parts = path.split('/').filter(|p| !p.is_empty());
    match (parts.next(), parts.next(), parts.next()) {
        (Some("licenses"), Some(kind), Some(version)) => format!("CC {} {version}", kind.to_uppercase()),
        (Some("publicdomain"), Some("zero"), _) => "CC0 1.0".to_string(),
        _ => url.to_string(),
    }
}

/// Garde AAAA-MM-JJ si la date commence bien ainsi.
fn date(value: &str) -> String {
    let day: String = value.trim().chars().take(10).collect();
    if chrono::NaiveDate::parse_from_str(&day, "%Y-%m-%d").is_ok() {
        day
    } else {
        String::new()
    }
}

/// Signature d'un logiciel (« Created with Sketch. ») : ne dit rien de l'icône.
fn is_generator_note(text: &str) -> bool {
    let text = text.to_lowercase();
    ["created with", "created using", "generator", "generated by", "made with"].iter().any(|p| text.starts_with(p))
}

#[cfg(test)]
mod tests {
    use super::*;

    const INKSCAPE: &str = r#"<?xml version="1.0"?>
<svg xmlns="http://www.w3.org/2000/svg" xmlns:dc="http://purl.org/dc/elements/1.1/"
     xmlns:cc="http://creativecommons.org/ns#" xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" viewBox="0 0 8 8">
  <metadata><rdf:RDF><cc:Work rdf:about="">
    <dc:title>Fusée</dc:title>
    <dc:creator><cc:Agent><dc:title>Ada Lovelace</dc:title></cc:Agent></dc:creator>
    <cc:license rdf:resource="http://creativecommons.org/licenses/by-sa/4.0/"/>
    <dc:source>https://example.org/rocket</dc:source>
    <dc:date>2024-03-09T10:00:00Z</dc:date>
    <dc:description>Une fusée
      qui décolle.</dc:description>
  </cc:Work></rdf:RDF></metadata>
  <rect width="8" height="8"><title>infobulle</title></rect>
</svg>"#;

    #[test]
    fn reads_dublin_core_and_creative_commons() {
        let meta = read(INKSCAPE.as_bytes());
        assert_eq!(meta.title, "Fusée");
        assert_eq!(meta.author, "Ada Lovelace");
        assert_eq!(meta.license, "CC BY-SA 4.0");
        assert_eq!(meta.source, "https://example.org/rocket");
        assert_eq!(meta.created, "2024-03-09");
        assert_eq!(meta.description, "Une fusée qui décolle.");
    }

    #[test]
    fn reads_title_and_desc_and_ignores_generator_notes() {
        let svg = br#"<!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd">
<svg xmlns="http://www.w3.org/2000/svg"><title> Home </title><desc>Created with Sketch.</desc><g><title>x</title></g></svg>"#;
        let meta = read(svg);
        assert_eq!(meta.title, "Home");
        assert_eq!(meta.description, "");
        assert_eq!(read(b"not xml"), SvgMeta::default());
    }

    #[test]
    fn title_replaces_only_meaningless_names() {
        assert!(better_name("icon (3)", "Rocket"));
        assert!(better_name("1234", "Rocket"));
        assert!(better_name("3f2a9c0d-77aa-4b1e-9c2d-0123456789ab", "Rocket"));
        assert!(better_name("Image collée", "Rocket"));
        assert!(!better_name("rocket-filled", "Rocket"));
        assert!(!better_name("icon", "Layer 1"));
    }
}
