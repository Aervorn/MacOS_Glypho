//! Export en pack prêt à l'emploi : sprite SVG, catalogue d'assets Xcode (`.xcassets`) et composants React.
//!
//! Les SVG sont d'abord réécrits par usvg : styles CSS, `<use>`, texte et transformations deviennent de
//! simples chemins avec des attributs explicites. C'est ce qui rend sûrs le sprite (identifiants préfixés,
//! sans collision entre icônes) et la conversion en JSX. Une image bitmap est intégrée en PNG.

use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use base64::Engine;
use resvg::usvg;
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::format::{self, Format};
use crate::names;

/// Une icône à mettre dans le pack.
pub struct PackIcon {
    pub name: String,
    pub bytes: Vec<u8>,
    pub format: Format,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum XcassetsMode {
    /// SVG avec « Preserve Vector Data » (les images bitmap en PNG @1x/@2x/@3x).
    Vector,
    /// Toujours des PNG @1x/@2x/@3x.
    Png,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ReactFlavor {
    /// TypeScript ; une icône d'une seule couleur prend la couleur du texte (`currentColor`).
    TsxCurrentColor,
    /// TypeScript, couleurs d'origine.
    Tsx,
    /// JavaScript, couleurs d'origine.
    Jsx,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackOptions {
    /// Nom du pack : nom du dossier créé, du sprite et du catalogue.
    pub name: String,
    pub sprite: bool,
    pub xcassets: Option<XcassetsMode>,
    /// Taille de base (points) des PNG du catalogue Xcode.
    #[serde(default = "default_base")]
    pub xcassets_size: u32,
    pub react: Option<ReactFlavor>,
}

fn default_base() -> u32 {
    32
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackReport {
    /// Dossier créé.
    pub folder: String,
    pub files: usize,
    /// Icônes écartées (nom, raison).
    pub failed: Vec<(String, String)>,
}

/// Une icône prête à être assemblée : taille et contenu de son `<svg>`, sans la balise elle-même.
struct Svg {
    width: f32,
    height: f32,
    inner: String,
}

/// Réécrit une icône en SVG simple. `prefix` préfixe tous ses identifiants (dégradés, masques…).
fn simple_svg(icon: &PackIcon, prefix: &str) -> Result<Svg> {
    if icon.format == Format::Svg {
        // Avec les polices du Mac : sans elles, le texte d'un logo disparaîtrait
        let tree = format::parse_svg(&icon.bytes)?;
        let options = usvg::WriteOptions {
            id_prefix: Some(prefix.to_string()),
            coordinates_precision: 3,
            transforms_precision: 5,
            ..Default::default()
        };
        let text = tree.to_string(&options);
        let size = tree.size();
        let start = text.find("<svg").ok_or_else(|| Error::Decode("svg".into()))?;
        let open_end = start + text[start..].find('>').ok_or_else(|| Error::Decode("svg".into()))? + 1;
        let close = text.rfind("</svg>").unwrap_or(open_end);
        // `<svg …/>` vide : pas de contenu
        let inner = if text[..open_end].ends_with("/>") { String::new() } else { text[open_end..close].to_string() };
        return Ok(Svg { width: size.width(), height: size.height(), inner: dedent(&inner) });
    }
    // Image bitmap : PNG intégré, à sa taille (512 px au plus, assez pour une icône)
    let img = format::decode(&icon.bytes, icon.format)?;
    let img = if img.width().max(img.height()) > 512 { format::fit_square(&img, 512) } else { img };
    let png = format::png_bytes(&img)?;
    let data = base64::engine::general_purpose::STANDARD.encode(png);
    Ok(Svg {
        width: img.width() as f32,
        height: img.height() as f32,
        inner: format!("<image width=\"{}\" height=\"{}\" href=\"data:image/png;base64,{data}\"/>", img.width(), img.height()),
    })
}

/// Retire l'indentation d'usvg (4 espaces par niveau) et garde une ligne par élément.
fn dedent(inner: &str) -> String {
    inner.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}

fn number(v: f32) -> String {
    let s = format!("{v:.3}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// `Home Assistant (2)` → `home-assistant-2`
pub fn kebab(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if let Some(a) = ascii_of(c) {
            out.push(a);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-').to_string();
    if out.is_empty() {
        "icon".into()
    } else {
        out
    }
}

/// Lettres accentuées courantes → ASCII (`é` → `e`), pour des identifiants et des noms de composants sûrs.
fn ascii_of(c: char) -> Option<char> {
    Some(match c.to_lowercase().next()? {
        'à' | 'â' | 'ä' | 'á' | 'ã' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' | 'í' => 'i',
        'ô' | 'ö' | 'ó' | 'õ' => 'o',
        'ù' | 'û' | 'ü' | 'ú' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        _ => return None,
    })
}

/// `home-assistant` → `HomeAssistant` ; un nom qui commence par un chiffre devient `Icon2fa`.
pub fn pascal(name: &str) -> String {
    let out: String = kebab(name)
        .split('-')
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_ascii_uppercase().to_string() + c.as_str()).unwrap_or_default()
        })
        .collect();
    if out.starts_with(|c: char| c.is_ascii_digit()) {
        format!("Icon{out}")
    } else {
        out
    }
}

/// Rend chaque nom unique (`home`, `home-2`…), dans l'ordre.
fn unique(names: impl Iterator<Item = String>, sep: &str) -> Vec<String> {
    let mut taken = HashSet::new();
    names
        .map(|base| {
            let mut name = base.clone();
            let mut n = 2;
            while !taken.insert(name.to_lowercase()) {
                name = format!("{base}{sep}{n}");
                n += 1;
            }
            name
        })
        .collect()
}

// --- Sprite SVG ------------------------------------------------------------------------------

/// Sprite : un `<symbol>` par icône, à utiliser avec `<svg><use href="sprite.svg#home"/></svg>`. Les icônes
/// d'une seule couleur y sont en `currentColor`.
/// Renvoie le sprite et les identifiants, dans l'ordre des icônes (`None` pour une icône écartée).
pub fn sprite(icons: &[PackIcon]) -> (String, Vec<std::result::Result<String, String>>) {
    let ids = unique(icons.iter().map(|i| kebab(&i.name)), "-");
    // Pas de `display:none` : les dégradés d'un sprite masqué ainsi ne s'affichent pas dans Chrome
    let mut out = String::from("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"0\" height=\"0\" style=\"position:absolute\" aria-hidden=\"true\">\n");
    out.push_str("<!-- Glypho : <svg width=\"24\" height=\"24\"><use href=\"#id\"/></svg> (ou \"sprite.svg#id\") -->\n");
    let mut result = Vec::new();
    for (icon, id) in icons.iter().zip(ids) {
        match simple_svg(icon, &format!("{id}-")) {
            Ok(svg) => {
                // Une icône d'une seule couleur prend la couleur du texte (`color` en CSS), comme dans les sprites usuels
                let inner = recolor(&svg.inner, "currentColor").unwrap_or(svg.inner);
                out.push_str(&format!("<symbol id=\"{id}\" viewBox=\"0 0 {} {}\">\n{inner}\n</symbol>\n", number(svg.width), number(svg.height)));
                result.push(Ok(id));
            }
            Err(e) => result.push(Err(e.code().to_string())),
        }
    }
    out.push_str("</svg>\n");
    (out, result)
}

// --- Catalogue Xcode ---------------------------------------------------------------------------

/// Écrit un catalogue `dir` (`<nom>.xcassets`, qui ne doit pas exister) : un imageset par icône.
/// Renvoie le nombre de fichiers écrits et les icônes écartées.
pub fn write_xcassets(dir: &Path, icons: &[PackIcon], mode: XcassetsMode, base: u32) -> Result<(usize, Vec<(String, String)>)> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join("Contents.json"), "{\n  \"info\" : {\n    \"author\" : \"xcode\",\n    \"version\" : 1\n  }\n}\n")?;
    let mut files = 1;
    let mut failed = Vec::new();
    let names = unique(icons.iter().map(|i| kebab(&i.name)), "-");
    let base = base.clamp(8, 512);
    for (icon, name) in icons.iter().zip(names) {
        let set = dir.join(format!("{name}.imageset"));
        let written = (|| -> Result<usize> {
            std::fs::create_dir_all(&set)?;
            if mode == XcassetsMode::Vector && icon.format == Format::Svg {
                let svg = simple_svg(icon, &format!("{name}-"))?;
                std::fs::write(set.join(format!("{name}.svg")), standalone(&svg, None))?;
                std::fs::write(
                    set.join("Contents.json"),
                    format!(
                        "{{\n  \"images\" : [\n    {{\n      \"filename\" : \"{name}.svg\",\n      \"idiom\" : \"universal\"\n    }}\n  ],\n  \"info\" : {{\n    \"author\" : \"xcode\",\n    \"version\" : 1\n  }},\n  \"properties\" : {{\n    \"preserves-vector-representation\" : true\n  }}\n}}\n"
                    ),
                )?;
                return Ok(2);
            }
            let mut images = Vec::new();
            for scale in 1..=3u32 {
                let file = if scale == 1 { format!("{name}.png") } else { format!("{name}@{scale}x.png") };
                let img = format::render_square(&icon.bytes, icon.format, base * scale)?;
                std::fs::write(set.join(&file), format::png_bytes(&img)?)?;
                images.push(format!("    {{\n      \"filename\" : \"{file}\",\n      \"idiom\" : \"universal\",\n      \"scale\" : \"{scale}x\"\n    }}"));
            }
            std::fs::write(
                set.join("Contents.json"),
                format!("{{\n  \"images\" : [\n{}\n  ],\n  \"info\" : {{\n    \"author\" : \"xcode\",\n    \"version\" : 1\n  }}\n}}\n", images.join(",\n")),
            )?;
            Ok(4)
        })();
        match written {
            Ok(n) => files += n,
            Err(e) => failed.push((icon.name.clone(), e.code().to_string())),
        }
    }
    Ok((files, failed))
}

/// Fichier SVG complet. `color` : remplace la couleur unique d'une icône monochrome.
fn standalone(svg: &Svg, color: Option<&str>) -> String {
    let inner = match color {
        Some(c) => recolor(&svg.inner, c).unwrap_or_else(|| svg.inner.clone()),
        None => svg.inner.clone(),
    };
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">\n{inner}\n</svg>\n",
        w = number(svg.width),
        h = number(svg.height)
    )
}

// --- Composants React ----------------------------------------------------------------------------

/// Couleurs utilisées par un SVG simple (`fill`, `stroke`, `stop-color`), sans `none` ni les références.
fn colors(inner: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for attr in ["fill=\"", "stroke=\"", "stop-color=\""] {
        let mut rest = inner;
        while let Some(i) = rest.find(attr) {
            rest = &rest[i + attr.len()..];
            let value = &rest[..rest.find('"').unwrap_or(0)];
            if value != "none" && !value.starts_with("url(") {
                found.insert(value.to_lowercase());
            }
        }
    }
    found
}

/// Icône d'une seule couleur (sans dégradé ni image) : cette couleur remplacée par `color`.
fn recolor(inner: &str, color: &str) -> Option<String> {
    let found = colors(inner);
    if found.len() != 1 || inner.contains("<image") || inner.contains("Gradient") {
        return None;
    }
    let old = found.into_iter().next()?;
    let mut out = inner.to_string();
    for attr in ["fill", "stroke"] {
        out = out.replace(&format!("{attr}=\"{old}\""), &format!("{attr}=\"{color}\""));
        out = out.replace(&format!("{attr}=\"{}\"", old.to_uppercase()), &format!("{attr}=\"{color}\""));
    }
    Some(out)
}

/// Attributs SVG → JSX : `stroke-width` → `strokeWidth`, `xlink:href` → `href`, `class` → `className`,
/// `style="a-b:c"` → `style={{ aB: "c" }}`.
fn to_jsx(inner: &str) -> String {
    let mut out = String::with_capacity(inner.len());
    let mut rest = inner;
    // On ne touche qu'aux noms d'attributs : ce qui précède `="` dans une balise
    while let Some(eq) = rest.find("=\"") {
        let (before, after) = rest.split_at(eq);
        let start = before.rfind(|c: char| c.is_whitespace()).map_or(0, |i| i + 1);
        let name = &before[start..];
        out.push_str(&before[..start]);
        let value_end = after[2..].find('"').map_or(after.len(), |i| i + 2);
        let value = &after[2..value_end];
        match name {
            "style" => {
                let props: Vec<String> = value
                    .split(';')
                    .filter_map(|decl| decl.split_once(':'))
                    .map(|(k, v)| format!("{}: \"{}\"", camel(k.trim()), v.trim().replace('"', "'")))
                    .collect();
                out.push_str(&format!("style={{{{ {} }}}}", props.join(", ")));
            }
            _ => {
                let jsx = match name {
                    "class" => "className".to_string(),
                    "xlink:href" => "href".to_string(),
                    n if n.starts_with("data-") || n.starts_with("aria-") => n.to_string(),
                    n => camel(n),
                };
                out.push_str(&format!("{jsx}=\"{value}\""));
            }
        }
        rest = &after[(value_end + 1).min(after.len())..];
    }
    out.push_str(rest);
    out
}

fn camel(name: &str) -> String {
    let mut out = String::new();
    let mut upper = false;
    for c in name.chars() {
        if c == '-' || c == ':' {
            upper = true;
        } else if upper {
            out.push(c.to_ascii_uppercase());
            upper = false;
        } else {
            out.push(c);
        }
    }
    out
}

/// Code d'un composant React.
fn component(name: &str, svg: &Svg, flavor: ReactFlavor) -> String {
    let inner = if flavor == ReactFlavor::TsxCurrentColor { recolor(&svg.inner, "currentColor").unwrap_or_else(|| svg.inner.clone()) } else { svg.inner.clone() };
    let body: String = to_jsx(&inner).lines().map(|l| format!("      {l}\n")).collect();
    let (w, h) = (number(svg.width), number(svg.height));
    // `size` fixe la hauteur ; la largeur suit les proportions de l'icône
    let width = if svg.width == svg.height { "size".to_string() } else { format!("typeof size === \"number\" ? (size * {w}) / {h} : undefined") };
    match flavor {
        ReactFlavor::Jsx => format!(
            "// Généré par Glypho\n\nexport default function {name}({{ size = 24, title, ...props }}) {{\n  return (\n    <svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\" width={{{width}}} height={{size}} role={{title ? \"img\" : undefined}} aria-hidden={{title ? undefined : true}} {{...props}}>\n      {{title && <title>{{title}}</title>}}\n{body}    </svg>\n  );\n}}\n"
        ),
        _ => format!(
            "// Généré par Glypho\nimport type {{ SVGProps }} from \"react\";\n\nexport interface {name}Props extends SVGProps<SVGSVGElement> {{\n  size?: number | string;\n  title?: string;\n}}\n\nexport default function {name}({{ size = 24, title, ...props }}: {name}Props) {{\n  return (\n    <svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\" width={{{width}}} height={{size}} role={{title ? \"img\" : undefined}} aria-hidden={{title ? undefined : true}} {{...props}}>\n      {{title && <title>{{title}}</title>}}\n{body}    </svg>\n  );\n}}\n"
        ),
    }
}

/// Écrit un dossier de composants (`dir`, qui ne doit pas exister) et son `index`.
pub fn write_react(dir: &Path, icons: &[PackIcon], flavor: ReactFlavor) -> Result<(usize, Vec<(String, String)>)> {
    std::fs::create_dir_all(dir)?;
    let ext = if flavor == ReactFlavor::Jsx { "jsx" } else { "tsx" };
    let names = unique(icons.iter().map(|i| pascal(&i.name)), "");
    let mut exports = Vec::new();
    let mut failed = Vec::new();
    for (icon, name) in icons.iter().zip(names) {
        match simple_svg(icon, &format!("{}-", kebab(&name))) {
            Ok(svg) => {
                std::fs::write(dir.join(format!("{name}.{ext}")), component(&name, &svg, flavor))?;
                exports.push(format!("export {{ default as {name} }} from \"./{name}\";"));
            }
            Err(e) => failed.push((icon.name.clone(), e.code().to_string())),
        }
    }
    let index = if flavor == ReactFlavor::Jsx { "index.js" } else { "index.ts" };
    std::fs::write(dir.join(index), format!("// Généré par Glypho\n{}\n", exports.join("\n")))?;
    Ok((exports.len() + 1, failed))
}

// --- Pack complet --------------------------------------------------------------------------------

/// Crée `dest/<nom>` (ou `<nom> 2`… : rien n'est jamais écrasé) avec les formats demandés.
pub fn export_pack(icons: &[PackIcon], options: &PackOptions, dest: &Path) -> Result<PackReport> {
    let name = names::sanitize(if options.name.trim().is_empty() { "Glypho" } else { options.name.trim() });
    let folder: PathBuf = names::unique_path(dest, &name, "", |_| false);
    std::fs::create_dir_all(&folder)?;
    let mut report = PackReport { folder: folder.to_string_lossy().into_owned(), ..Default::default() };
    let mut failed: Vec<(String, String)> = Vec::new();
    if options.sprite {
        let (text, ids) = sprite(icons);
        std::fs::write(folder.join(format!("{}.svg", kebab(&name))), text)?;
        report.files += 1;
        failed.extend(icons.iter().zip(ids).filter_map(|(i, r)| r.err().map(|e| (i.name.clone(), e))));
    }
    if let Some(mode) = options.xcassets {
        let (files, f) = write_xcassets(&folder.join(format!("{name}.xcassets")), icons, mode, options.xcassets_size)?;
        report.files += files;
        failed.extend(f);
    }
    if let Some(flavor) = options.react {
        let (files, f) = write_react(&folder.join("react"), icons, flavor)?;
        report.files += files;
        failed.extend(f);
    }
    // Une icône écartée par plusieurs formats n'est signalée qu'une fois
    let mut seen = HashSet::new();
    report.failed = failed.into_iter().filter(|(n, _)| seen.insert(n.clone())).collect();
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::tests::{red_png, STAR};

    const LUCIDE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M3 9l9-7 9 7v11H3z"/></svg>"##;
    const GRADIENT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><defs><linearGradient id="g"><stop offset="0" stop-color="#f00"/><stop offset="1" stop-color="#00f"/></linearGradient><style>.a{fill:url(#g)}</style></defs><circle class="a" cx="12" cy="12" r="10"/></svg>"##;

    fn icons() -> Vec<PackIcon> {
        vec![
            PackIcon { name: "Maison".into(), bytes: LUCIDE.as_bytes().to_vec(), format: Format::Svg },
            PackIcon { name: "Dégradé".into(), bytes: GRADIENT.as_bytes().to_vec(), format: Format::Svg },
            PackIcon { name: "maison".into(), bytes: STAR.as_bytes().to_vec(), format: Format::Svg },
            PackIcon { name: "2FA".into(), bytes: red_png(16, 16), format: Format::Png },
        ]
    }

    #[test]
    fn names_for_code() {
        assert_eq!(kebab("Home Assistant (2)"), "home-assistant-2");
        assert_eq!(kebab("Éclair ⚡"), "eclair");
        assert_eq!(pascal("home-assistant"), "HomeAssistant");
        assert_eq!(pascal("2FA auth"), "Icon2faAuth");
        assert_eq!(unique(["a".to_string(), "A".into(), "b".into()].into_iter(), "-"), ["a", "A-2", "b"]);
    }

    #[test]
    fn sprite_has_one_symbol_per_icon_with_prefixed_ids() {
        let (text, ids) = sprite(&icons());
        let ids: Vec<String> = ids.into_iter().map(|r| r.unwrap()).collect();
        assert_eq!(ids, ["maison", "degrade", "maison-2", "2fa"]);
        assert_eq!(text.matches("<symbol ").count(), 4);
        assert!(text.contains("<symbol id=\"maison\" viewBox=\"0 0 24 24\">"));
        // Le dégradé est préfixé : deux icônes ne peuvent pas se voler leurs définitions
        assert!(text.contains("id=\"degrade-g\"") && text.contains("url(#degrade-g)"));
        assert!(text.contains("data:image/png;base64,"));
        assert!(!text.contains("<style"));
        assert!(text.contains("stroke=\"currentColor\"") && !text.contains("display:none"));
    }

    #[test]
    fn react_components_are_valid_jsx() {
        let dir = tempfile::tempdir().unwrap();
        let (files, failed) = write_react(&dir.path().join("react"), &icons(), ReactFlavor::TsxCurrentColor).unwrap();
        assert_eq!((files, failed.len()), (5, 0));
        let maison = std::fs::read_to_string(dir.path().join("react/Maison.tsx")).unwrap();
        assert!(maison.contains("export default function Maison({ size = 24, title, ...props }: MaisonProps)"));
        assert!(maison.contains("stroke=\"currentColor\"") && maison.contains("strokeWidth=\"2\"") && maison.contains("strokeLinecap"));
        assert!(!maison.contains("stroke-width"));
        // Plusieurs couleurs : gardées telles quelles
        let degrade = std::fs::read_to_string(dir.path().join("react/Degrade.tsx")).unwrap();
        assert!(degrade.contains("stopColor=\"#ff0000\"") && !degrade.contains("currentColor"));
        assert!(dir.path().join("react/Maison2.tsx").exists());
        let index = std::fs::read_to_string(dir.path().join("react/index.ts")).unwrap();
        assert!(index.contains("export { default as Icon2fa } from \"./Icon2fa\";"));

        write_react(&dir.path().join("js"), &icons(), ReactFlavor::Jsx).unwrap();
        let js = std::fs::read_to_string(dir.path().join("js/Maison.jsx")).unwrap();
        assert!(!js.contains("SVGProps") && js.contains("stroke=\"#000000\""));
        assert!(dir.path().join("js/index.js").exists());
    }

    #[test]
    fn jsx_conversion() {
        assert_eq!(
            to_jsx(r##"<path class="a" fill-rule="evenodd" xlink:href="#x" style="mix-blend-mode:multiply;opacity: 0.5" data-x="1"/>"##),
            r##"<path className="a" fillRule="evenodd" href="#x" style={{ mixBlendMode: "multiply", opacity: "0.5" }} data-x="1"/>"##
        );
    }

    #[test]
    fn xcassets_in_vector_and_png() {
        let dir = tempfile::tempdir().unwrap();
        let (files, failed) = write_xcassets(&dir.path().join("V.xcassets"), &icons(), XcassetsMode::Vector, 24).unwrap();
        assert!(failed.is_empty());
        // 1 + 3 SVG (2 fichiers chacun) + 1 PNG (4 fichiers)
        assert_eq!(files, 1 + 3 * 2 + 4);
        let contents = std::fs::read_to_string(dir.path().join("V.xcassets/maison.imageset/Contents.json")).unwrap();
        assert!(contents.contains("\"preserves-vector-representation\" : true"));
        let png = image::open(dir.path().join("V.xcassets/2fa.imageset/2fa@3x.png")).unwrap();
        assert_eq!(png.width(), 72);

        let (files, _) = write_xcassets(&dir.path().join("P.xcassets"), &icons(), XcassetsMode::Png, 32).unwrap();
        assert_eq!(files, 1 + 4 * 4);
        assert!(dir.path().join("P.xcassets/maison.imageset/maison@2x.png").exists());
    }

    #[test]
    fn a_pack_never_overwrites() {
        let dir = tempfile::tempdir().unwrap();
        let options = PackOptions { name: "Mes icônes".into(), sprite: true, xcassets: Some(XcassetsMode::Vector), xcassets_size: 32, react: Some(ReactFlavor::Tsx) };
        let first = export_pack(&icons(), &options, dir.path()).unwrap();
        let second = export_pack(&icons(), &options, dir.path()).unwrap();
        assert!(first.folder.ends_with("Mes icônes") && second.folder.ends_with("Mes icônes 2"));
        assert!(dir.path().join("Mes icônes/mes-icones.svg").exists());
        assert!(dir.path().join("Mes icônes/Mes icônes.xcassets/Contents.json").exists());
        assert!(dir.path().join("Mes icônes/react/index.ts").exists());
    }

    #[test]
    fn text_becomes_paths() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 60 20"><text x="0" y="15" font-family="sans-serif" font-size="16">Abc</text></svg>"##;
        let icon = PackIcon { name: "Texte".into(), bytes: svg.to_vec(), format: Format::Svg };
        let inner = simple_svg(&icon, "t-").unwrap().inner;
        assert!(inner.contains("<path"), "{inner}");
    }
}
