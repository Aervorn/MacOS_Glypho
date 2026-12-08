//! Presse-papiers de macOS (NSPasteboard).
//!
//! La WebView ne voit ni les fichiers copiés dans le Finder (seulement leur contenu, sans chemin)
//! ni ce qu'elle n'a pas écrit elle-même : on passe donc par AppKit, pour coller des fichiers,
//! des images, du code SVG ou des adresses, et pour copier des icônes que le Finder, Figma ou
//! Xcode savent coller.

use std::path::PathBuf;

/// Ce que contient le presse-papiers, du plus précis au plus vague.
#[derive(Debug, Default)]
pub struct Contents {
    /// Fichiers copiés dans le Finder.
    pub files: Vec<PathBuf>,
    /// Images (SVG, PNG ou TIFF) : (nom proposé, contenu).
    pub images: Vec<(String, Vec<u8>)>,
    /// Texte brut (code SVG ou adresses web).
    pub text: Option<String>,
}

/// Une icône à copier : son fichier, et son rendu PNG pour les apps qui n'acceptent pas les fichiers.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub struct Copied {
    pub path: PathBuf,
    pub png: Option<Vec<u8>>,
    /// Code SVG, pour les apps qui collent du texte SVG (Figma).
    pub svg: Option<String>,
}

#[cfg(target_os = "macos")]
mod mac {
    use super::{Contents, Copied};
    use std::ffi::c_void;
    use objc2::rc::autoreleasepool;
    use objc2::runtime::{AnyObject, Bool};
    use objc2::{class, msg_send};
    use objc2_foundation::NSString;

    const FILE_URL: &str = "public.file-url";
    const SVG: &str = "public.svg-image";
    const PNG: &str = "public.png";
    const TIFF: &str = "public.tiff";
    const TEXT: &str = "public.utf8-plain-text";

    fn general() -> *mut AnyObject {
        // SAFETY : classe d'AppKit, toujours chargée dans une app Tauri pour macOS
        unsafe { msg_send![class!(NSPasteboard), generalPasteboard] }
    }

    /// Chaîne d'un élément pour ce type (`None` si absent).
    unsafe fn string(item: *mut AnyObject, ty: &str) -> Option<String> {
        let ty = NSString::from_str(ty);
        let value: *mut NSString = msg_send![item, stringForType: &*ty];
        value.as_ref().map(|s| s.to_string())
    }

    /// Données d'un élément pour ce type (`None` si absent).
    unsafe fn data(item: *mut AnyObject, ty: &str) -> Option<Vec<u8>> {
        let ty = NSString::from_str(ty);
        let value: *mut AnyObject = msg_send![item, dataForType: &*ty];
        if value.is_null() {
            return None;
        }
        let len: usize = msg_send![value, length];
        // `const void *` : le type exact compte pour les vérifications d'objc2 en mode debug
        let bytes: *const c_void = msg_send![value, bytes];
        (!bytes.is_null() && len > 0).then(|| std::slice::from_raw_parts(bytes.cast::<u8>(), len).to_vec())
    }

    /// `file:///Users/…/a%20b.svg` → `/Users/…/a b.svg`
    fn path_from_file_url(url: &str) -> Option<std::path::PathBuf> {
        let rest = url.strip_prefix("file://")?;
        let rest = rest.strip_prefix("localhost").unwrap_or(rest);
        let mut out = Vec::new();
        let b = rest.as_bytes();
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'%' && i + 2 < b.len() {
                if let (Some(h), Some(l)) = ((b[i + 1] as char).to_digit(16), (b[i + 2] as char).to_digit(16)) {
                    out.push((h * 16 + l) as u8);
                    i += 3;
                    continue;
                }
            }
            out.push(b[i]);
            i += 1;
        }
        Some(std::path::PathBuf::from(String::from_utf8_lossy(&out).into_owned()))
    }

    pub fn read() -> Contents {
        autoreleasepool(|_| unsafe {
            let mut contents = Contents::default();
            let items: *mut AnyObject = msg_send![general(), pasteboardItems];
            if items.is_null() {
                return contents;
            }
            let count: usize = msg_send![items, count];
            for i in 0..count {
                let item: *mut AnyObject = msg_send![items, objectAtIndex: i];
                if let Some(path) = string(item, FILE_URL).as_deref().and_then(path_from_file_url) {
                    contents.files.push(path);
                } else if let Some(svg) = data(item, SVG) {
                    contents.images.push((format!("image {}.svg", i + 1), svg));
                } else if let Some(png) = data(item, PNG) {
                    contents.images.push((format!("image {}.png", i + 1), png));
                } else if let Some(tiff) = data(item, TIFF) {
                    contents.images.push((format!("image {}.tiff", i + 1), tiff));
                }
                if contents.text.is_none() {
                    contents.text = string(item, TEXT);
                }
            }
            contents
        })
    }

    pub fn write_text(text: &str) {
        autoreleasepool(|_| unsafe {
            let pb = general();
            let _: isize = msg_send![pb, clearContents];
            let text = NSString::from_str(text);
            let ty = NSString::from_str(TEXT);
            let _: Bool = msg_send![pb, setString: &*text, forType: &*ty];
        })
    }

    /// Un élément par icône : le fichier (le Finder le copie), le PNG et, pour la première icône
    /// seulement, le code SVG en texte (un seul texte a du sens dans un presse-papiers).
    pub fn write_icons(icons: &[Copied]) {
        autoreleasepool(|_| unsafe {
            let pb = general();
            let _: isize = msg_send![pb, clearContents];
            let mut items: Vec<*mut AnyObject> = Vec::new();
            for (i, icon) in icons.iter().enumerate() {
                let item: *mut AnyObject = msg_send![class!(NSPasteboardItem), new];
                let url: *mut AnyObject = msg_send![class!(NSURL), fileURLWithPath: &*NSString::from_str(&icon.path.to_string_lossy())];
                let url_string: *mut NSString = msg_send![url, absoluteString];
                if let Some(url_string) = url_string.as_ref() {
                    let _: Bool = msg_send![item, setString: url_string, forType: &*NSString::from_str(FILE_URL)];
                }
                if let Some(png) = &icon.png {
                    let data: *mut AnyObject = msg_send![class!(NSData), dataWithBytes: png.as_ptr().cast::<c_void>(), length: png.len()];
                    let _: Bool = msg_send![item, setData: data, forType: &*NSString::from_str(PNG)];
                }
                if let Some(svg) = &icon.svg {
                    let data: *mut AnyObject = msg_send![class!(NSData), dataWithBytes: svg.as_ptr().cast::<c_void>(), length: svg.len()];
                    let _: Bool = msg_send![item, setData: data, forType: &*NSString::from_str(SVG)];
                    if i == 0 {
                        let _: Bool = msg_send![item, setString: &*NSString::from_str(svg), forType: &*NSString::from_str(TEXT)];
                    }
                }
                items.push(item);
            }
            let array: *mut AnyObject = msg_send![class!(NSArray), arrayWithObjects: items.as_ptr(), count: items.len()];
            let _: Bool = msg_send![pb, writeObjects: array];
            for item in items {
                // `new` a rendu l'élément avec une référence : le tableau garde la sienne
                let _: () = msg_send![item, release];
            }
        })
    }
}

#[cfg(target_os = "macos")]
pub use mac::{read, write_icons, write_text};

// Hors macOS (vérifications de compilation sous Linux) : presse-papiers vide.
#[cfg(not(target_os = "macos"))]
pub fn read() -> Contents {
    Contents::default()
}

#[cfg(not(target_os = "macos"))]
pub fn write_text(_text: &str) {}

#[cfg(not(target_os = "macos"))]
pub fn write_icons(_icons: &[Copied]) {}
