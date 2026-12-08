//! Images des icônes servies à l'interface par `glypho://localhost/<id>?v=…&s=<taille>`.
//!
//! - sans `s`, un format que la WebView sait afficher (SVG, PNG, JPEG, GIF, WebP) est servi tel quel ;
//! - sinon (ICO, ICNS, BMP, TIFF, ou une taille demandée), un PNG carré est rendu puis gardé en
//!   cache dans `~/Library/Caches/io.github.aervorn.glypho/thumbs/`.

use std::borrow::Cow;

use glypho_core::format::{self, Format};
use tauri::http::{Request, Response, StatusCode};
use tauri::Manager;

use crate::AppState;

/// Taille des aperçus quand l'interface n'en demande pas.
const DEFAULT_SIZE: u32 = 512;
const MAX_SIZE: u32 = 2048;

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
        let guard = state.library.lock().unwrap();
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
    let cached = state.thumbs_dir.join(format!("{id}-{modified}-{size}.png"));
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
