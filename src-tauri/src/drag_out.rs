//! Glisser des fichiers vers une autre app (Figma, Xcode, Finder), avec AppKit : le glisser HTML de la
//! WebView ne sait pas remettre un fichier.
//!
//! Seule la copie est proposée, jamais le déplacement. Depuis le panneau de recherche rapide, dès que la
//! souris en sort, il devient transparent pour ne pas masquer la destination ; il se ferme après le dépôt,
//! et réapparaît si le glisser est abandonné. La fenêtre principale, elle, reste en place et apprend où le
//! glisser s'est terminé : lâché dessus, il vise un tag ou les favoris.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::WebviewWindow;

static DRAGGING: AtomicBool = AtomicBool::new(false);

/// Fin d'un glisser de la fenêtre principale : le point de lâcher dans la page (pixels CSS), ou `None`
/// s'il a été lâché ailleurs.
pub type OnEnd = Box<dyn Fn(Option<(f64, f64)>)>;

/// Oublie un glisser qui n'aurait jamais signalé sa fin (sinon le panneau ne se refermerait plus seul).
pub fn reset() {
    DRAGGING.store(false, Ordering::SeqCst);
}

/// Un glisser est-il en cours ?
pub fn dragging() -> bool {
    DRAGGING.load(Ordering::SeqCst)
}

#[cfg(target_os = "macos")]
mod mac {
    use super::{OnEnd, DRAGGING};
    use std::path::PathBuf;
    use std::sync::atomic::Ordering;

    use objc2::rc::Retained;
    use objc2::runtime::ProtocolObject;
    use objc2::{define_class, msg_send, AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly};
    use objc2_app_kit::{
        NSApplication, NSDragOperation, NSDraggingContext, NSDraggingItem, NSDraggingSession, NSDraggingSource,
        NSEvent, NSEventModifierFlags, NSEventType, NSImage, NSWindow,
    };
    use objc2_foundation::{NSArray, NSData, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString, NSURL};

    const IMAGE_SIDE: f64 = 64.0;

    struct Ivars {
        window: Retained<NSWindow>,
        /// `None` : le panneau de recherche rapide, qui s'efface pendant le glisser
        on_end: Option<OnEnd>,
    }

    define_class!(
        // SAFETY : objet ordinaire, utilisé seulement sur le fil principal
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "GlyphoDragSource"]
        #[ivars = Ivars]
        struct DragSource;

        unsafe impl NSObjectProtocol for DragSource {}

        unsafe impl NSDraggingSource for DragSource {
            #[unsafe(method(draggingSession:sourceOperationMaskForDraggingContext:))]
            fn operations(&self, _session: &NSDraggingSession, _context: NSDraggingContext) -> NSDragOperation {
                NSDragOperation::Copy
            }

            #[unsafe(method(draggingSession:movedToPoint:))]
            fn moved(&self, _session: &NSDraggingSession, point: NSPoint) {
                if self.ivars().on_end.is_some() {
                    return;
                }
                let window = &self.ivars().window;
                let f = window.frame();
                let outside = point.x < f.origin.x
                    || point.x > f.origin.x + f.size.width
                    || point.y < f.origin.y
                    || point.y > f.origin.y + f.size.height;
                if outside {
                    window.setAlphaValue(0.0);
                    window.setIgnoresMouseEvents(true);
                }
            }

            #[unsafe(method(draggingSession:endedAtPoint:operation:))]
            fn ended(&self, _session: &NSDraggingSession, point: NSPoint, operation: NSDragOperation) {
                DRAGGING.store(false, Ordering::SeqCst);
                let window = &self.ivars().window;
                if let Some(on_end) = &self.ivars().on_end {
                    on_end(page_point(window, point));
                    return;
                }
                if operation == NSDragOperation::None {
                    window.setAlphaValue(1.0);
                    window.setIgnoresMouseEvents(false);
                    window.makeKeyWindow();
                } else {
                    window.orderOut(None);
                }
            }
        }
    );

    /// Point de l'écran ramené dans la page (origine en haut à gauche), s'il tombe dans la fenêtre.
    fn page_point(window: &NSWindow, screen: NSPoint) -> Option<(f64, f64)> {
        let frame = window.frame();
        let height = window.contentView()?.frame().size.height;
        let (x, y) = (screen.x - frame.origin.x, screen.y - frame.origin.y);
        (x >= 0.0 && x <= frame.size.width && y >= 0.0 && y <= height).then_some((x, height - y))
    }

    pub fn start(window: Retained<NSWindow>, paths: &[PathBuf], png: &[u8], on_end: Option<OnEnd>, mtm: MainThreadMarker) -> Result<(), String> {
        let view = window.contentView().ok_or("no content view")?;
        let image = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(png)).ok_or("bad drag image")?;
        image.setSize(NSSize::new(IMAGE_SIDE, IMAGE_SIDE));
        let mouse = window.mouseLocationOutsideOfEventStream();
        let frame = NSRect::new(
            NSPoint::new(mouse.x - IMAGE_SIDE / 2.0, mouse.y - IMAGE_SIDE / 2.0),
            NSSize::new(IMAGE_SIDE, IMAGE_SIDE),
        );

        let items: Vec<Retained<NSDraggingItem>> = paths
            .iter()
            .map(|path| {
                let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
                let item = NSDraggingItem::initWithPasteboardWriter(NSDraggingItem::alloc(), &ProtocolObject::from_retained(url));
                // SAFETY : le contenu d'un élément glissé peut être une NSImage
                unsafe { item.setDraggingFrame_contents(frame, Some(&image)) };
                item
            })
            .collect();

        // L'appel vient de la WebView, après coup : on reconstitue l'évènement « souris glissée »
        let timestamp = NSApplication::sharedApplication(mtm).currentEvent().map(|e| e.timestamp()).unwrap_or(0.0);
        let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            NSEventType::LeftMouseDragged,
            mouse,
            NSEventModifierFlags::empty(),
            timestamp,
            window.windowNumber(),
            None,
            0,
            1,
            1.0,
        )
        .ok_or("no drag event")?;

        let source = DragSource::alloc(mtm).set_ivars(Ivars { window: window.clone(), on_end });
        let source: Retained<DragSource> = unsafe { msg_send![super(source), init] };
        DRAGGING.store(true, Ordering::SeqCst);
        view.beginDraggingSessionWithItems_event_source(
            &NSArray::from_retained_slice(&items),
            &event,
            ProtocolObject::from_ref(&*source),
        );
        Ok(())
    }
}

/// Commence à glisser `paths`, avec `png` sous le pointeur. À appeler sur le fil principal.
/// Renvoie `false` si le bouton de la souris a déjà été relâché.
#[cfg(target_os = "macos")]
pub fn start(window: &WebviewWindow, paths: &[PathBuf], png: &[u8], on_end: Option<OnEnd>) -> Result<bool, String> {
    use objc2::rc::Retained;
    use objc2_app_kit::{NSEvent, NSWindow};

    let mtm = objc2::MainThreadMarker::new().ok_or("not on the main thread")?;
    // Bouton relâché avant la fin de la préparation : plus rien à glisser
    if NSEvent::pressedMouseButtons() & 1 == 0 || paths.is_empty() {
        return Ok(false);
    }
    let pointer = window.ns_window().map_err(|e| e.to_string())?;
    // SAFETY : `ns_window` renvoie la NSWindow de cette fenêtre
    let ns = unsafe { Retained::retain(pointer.cast::<NSWindow>()) }.ok_or("no window")?;
    mac::start(ns, paths, png, on_end, mtm)?;
    Ok(true)
}

#[cfg(not(target_os = "macos"))]
pub fn start(_window: &WebviewWindow, _paths: &[PathBuf], _png: &[u8], _on_end: Option<OnEnd>) -> Result<bool, String> {
    Err("drag is only available on macOS".into())
}
