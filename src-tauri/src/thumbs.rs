//! Images des icônes servies à l'interface par `glypho://localhost/<id>?v=…&s=<taille>`.
//!
//! - sans `s`, un format que la WebView sait afficher (SVG, PNG, JPEG, GIF, WebP) est servi tel quel ;
//! - sinon (ICO, ICNS, BMP, TIFF, ou une taille demandée), un PNG carré est rendu puis gardé en
//!   cache dans `~/Library/Caches/io.github.aervorn.glypho/thumbs/`.

use std::borrow::Cow;
use std::collections::HashSet;
use std::path::Path;

use glypho_core::format::{self, Format};
use glypho_core::model::Icon;
use tauri::http::{Request, Response, StatusCode};
use tauri::Manager;

use crate::AppState;

/// Taille des aperçus quand l'interface n'en demande pas.
const DEFAULT_SIZE: u32 = 512;
const MAX_SIZE: u32 = 2048;
/// À changer quand le rendu change : les vignettes d'avant sont alors refaites (« 2 » : sens des photos).
const VERSION: &str = "2";

/// Début du nom des vignettes d'une icône, pour la version actuelle de son fichier.
fn prefix(id: &str, modified_ms: i64) -> String {
    format!("{VERSION}-{id}-{modified_ms}")
}

/// Retire du cache les vignettes des icônes supprimées ou modifiées depuis, en arrière-plan.
pub fn clean(dir: &Path, icons: &[Icon]) {
    let current: HashSet<String> = icons.iter().map(|i| prefix(&i.id, i.info.modified_ms)).collect();
    let dir = dir.to_path_buf();
    std::thread::spawn(move || {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let used = name.strip_suffix(".png").and_then(|n| n.rsplit_once('-')).is_some_and(|(start, _size)| current.contains(start));
            if !used {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    });
}

pub fn serve(app: &tauri::AppHandle, request: &Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    match render(app, request) {
        Ok((bytes, mime)) => Response::builder()
            .header("Content-Type", mime)
            // L'adresse change avec la date de modification du fichier (paramètre v)
            .header("Cache-Control", "max-age=31536000, immutable")
            .body(Cow::Owned(bytes))
            .unwrap(),
        Err(status) => Response::builder().status(status).body(Cow::Borrowed(&[][..])).unwrap(),
    }
}

fn render(app: &tauri::AppHandle, request: &Request<Vec<u8>>) -> Result<(Vec<u8>, &'static str), StatusCode> {
    let id = request.uri().path().trim_start_matches('/').to_string();
    let size: Option<u32> = request
        .uri()
        .query()
        .and_then(|q| q.split('&').find_map(|p| p.strip_prefix("s=")))
        .and_then(|s| s.parse().ok())
        .map(|s: u32| s.clamp(16, MAX_SIZE));

    let state = app.state::<AppState>();
    // Lecture sous verrou (rapide), rendu ensuite
    let (bytes, format, modified) = {
        let guard = crate::lock(&state.library);
        let library = guard.as_ref().ok_or(StatusCode::NOT_FOUND)?;
        let icon = library.icon(&id).ok_or(StatusCode::NOT_FOUND)?;
        let modified = icon.info.modified_ms;
        let (bytes, format) = library.read(&id).map_err(|_| StatusCode::NOT_FOUND)?;
        (bytes, format, modified)
    };

    if size.is_none() && format.web_native() {
        return Ok((bytes, format.mime()));
    }
    let size = size.unwrap_or(DEFAULT_SIZE);
    let cached = state.thumbs_dir.join(format!("{}-{size}.png", prefix(&id, modified)));
    if let Ok(data) = std::fs::read(&cached) {
        return Ok((data, "image/png"));
    }
    let png = thumbnail(&bytes, format, size).map_err(|_| StatusCode::UNPROCESSABLE_ENTITY)?;
    let _ = std::fs::write(&cached, &png);
    Ok((png, "image/png"))
}

fn thumbnail(bytes: &[u8], format: Format, size: u32) -> glypho_core::Result<Vec<u8>> {
    // Une petite image bitmap n'est pas agrandie : l'interface l'affiche en pixels nets
    let img = if format.is_vector() {
        format::render_square(bytes, format, size)?
    } else {
        let img = format::decode(bytes, format)?;
        let longest = img.width().max(img.height());
        format::fit_square(&img, size.min(longest.max(1)))
    };
    format::png_bytes(&img)
}
