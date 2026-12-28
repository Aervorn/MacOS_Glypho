//! Recherche rapide : un panneau façon Spotlight, appelé de n'importe quelle app par un raccourci
//! global, d'où l'on copie une icône ou la glisse vers Figma, Xcode ou le Finder.
//!
//! La fenêtre est transformée en `NSPanel` « non activant » : elle reçoit le clavier sans que Glypho
//! passe devant l'app en cours, et s'affiche aussi au-dessus d'une app en plein écran.

use std::path::PathBuf;
use std::sync::Mutex;

use glypho_core::handoff::HandoffFormat;
use glypho_core::model::Snapshot;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::{clipboard, drag_out, lock, with_library, AppState, CmdError, CmdResult};

pub const LABEL: &str = "quick";
const MAIN: &str = "main";
pub const DEFAULT_SHORTCUT: &str = "Alt+Shift+Space";
const WIDTH: f64 = 680.0;
const HEIGHT: f64 = 460.0;

/// Dernière erreur d'enregistrement du raccourci, montrée dans les réglages.
#[derive(Default)]
struct ShortcutError(Mutex<Option<String>>);

/// Dossier des copies préparées pour le glisser et la copie.
pub(crate) fn handoff_dir(app: &AppHandle) -> CmdResult<PathBuf> {
    Ok(app.path().app_cache_dir().map_err(|e| CmdError::new("io", e))?.join("handoff"))
}

/// Crée le panneau (caché) et enregistre le raccourci.
pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    app.manage(ShortcutError::default());
    // Copies des sessions précédentes : un cache fabriqué par Glypho, pas des fichiers de l'utilisateur
    if let Ok(dir) = handoff_dir(app) {
        let _ = std::fs::remove_dir_all(dir);
    }

    let builder = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
        .title("Glypho")
        .inner_size(WIDTH, HEIGHT)
        .resizable(false)
        .visible(false)
        .focused(false)
        .accept_first_mouse(true)
        .disable_drag_drop_handler();
    // Barre de titre transparente : on garde les coins arrondis et l'ombre de macOS
    #[cfg(target_os = "macos")]
    let builder = builder.title_bar_style(tauri::TitleBarStyle::Overlay).hidden_title(true);
    let window = builder.build()?;
    panel::setup(&window);

    let panel = window.clone();
    window.on_window_event(move |event| match event {
        // ⌘W : le panneau se cache, il n'est jamais détruit
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            panel::hide(&panel);
        }
        // Clic ailleurs : il se referme, comme Spotlight (sauf pendant un glisser)
        WindowEvent::Focused(false) if !drag_out::dragging() => panel::hide(&panel),
        _ => {}
    });

    register_saved(app);
    Ok(())
}

/// Fermer la fenêtre principale la cache quand la recherche rapide est active (le raccourci reste
/// disponible, ⌘Q quitte) ; sinon Glypho quitte, comme avant.
pub fn keep_running_on_close(window: &WebviewWindow) {
    let main = window.clone();
    window.on_window_event(move |event| {
        let WindowEvent::CloseRequested { api, .. } = event else { return };
        api.prevent_close();
        let app = main.app_handle();
        if lock(&app.state::<AppState>().settings).quick_disabled {
            app.exit(0);
        } else if main.is_fullscreen().unwrap_or(false) {
            // Cacher une fenêtre en plein écran laisserait un bureau noir : on masque l'app
            #[cfg(target_os = "macos")]
            let _ = app.hide();
        } else {
            let _ = main.hide();
        }
    });
}

/// Clic sur l'icône du Dock : la fenêtre principale revient.
pub fn run_event(app: &AppHandle, event: &RunEvent) {
    #[cfg(target_os = "macos")]
    if let RunEvent::Reopen { .. } = event {
        show_main(app);
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (app, event);
}

fn show_main(app: &AppHandle) {
    if let Some(main) = app.get_webview_window(MAIN) {
        let _ = main.unminimize();
        let _ = main.show();
        let _ = main.set_focus();
    }
}

/// Commandes de menu : celles d'édition vont au panneau quand il a le clavier, le reste à la
/// fenêtre principale.
pub fn menu_event(app: &AppHandle, id: &str) {
    if id == "quick_search" {
        toggle(app);
        return;
    }
    let panel = app.get_webview_window(LABEL);
    let in_panel = panel.as_ref().is_some_and(|w| w.is_focused().unwrap_or(false));
    if in_panel && matches!(id, "cut" | "copy" | "paste" | "select_all") {
        let _ = app.emit_to(LABEL, "menu", id);
        return;
    }
    if let Some(panel) = &panel {
        panel::hide(panel);
    }
    show_main(app);
    let _ = app.emit_to(MAIN, "menu", id);
}

// --- Raccourci global ----------------------------------------------------------------------

pub fn shortcut_plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, _shortcut, event| {
            if event.state() == ShortcutState::Pressed {
                let handle = app.clone();
                // AppKit : uniquement sur le fil principal
                let _ = app.run_on_main_thread(move || toggle(&handle));
            }
        })
        .build()
}

/// (Ré)enregistre le raccourci d'après les réglages.
fn register_saved(app: &AppHandle) {
    let (disabled, shortcut) = {
        let state = app.state::<AppState>();
        let settings = lock(&state.settings);
        (settings.quick_disabled, settings.quick_shortcut.clone().unwrap_or_else(|| DEFAULT_SHORTCUT.into()))
    };
    let shortcuts = app.global_shortcut();
    let _ = shortcuts.unregister_all();
    let error = if disabled { None } else { shortcuts.register(shortcut.as_str()).err().map(|e| e.to_string()) };
    *lock(&app.state::<ShortcutError>().0) = error;
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuickStatus {
    enabled: bool,
    shortcut: String,
    key_label: String,
    /// Message technique si macOS a refusé le raccourci.
    error: Option<String>,
}

#[tauri::command]
pub fn quick_status(app: AppHandle, state: State<'_, AppState>) -> QuickStatus {
    let settings = lock(&state.settings);
    QuickStatus {
        enabled: !settings.quick_disabled,
        shortcut: settings.quick_shortcut.clone().unwrap_or_else(|| DEFAULT_SHORTCUT.into()),
        key_label: settings.quick_key_label.clone(),
        error: lock(&app.state::<ShortcutError>().0).clone(),
    }
}

#[tauri::command]
pub fn set_quick(app: AppHandle, state: State<'_, AppState>, enabled: bool, shortcut: String, key_label: String) -> CmdResult<QuickStatus> {
    {
        let mut settings = lock(&state.settings);
        settings.quick_disabled = !enabled;
        settings.quick_shortcut = (shortcut != DEFAULT_SHORTCUT).then_some(shortcut);
        settings.quick_key_label = key_label;
        settings.save(&state.config_dir)?;
    }
    register_saved(&app);
    Ok(quick_status(app.clone(), state))
}

/// Suspend le raccourci pendant qu'on en saisit un nouveau (sinon il ouvrirait le panneau).
#[tauri::command]
pub fn quick_suspend(app: AppHandle, suspended: bool) {
    if suspended {
        let _ = app.global_shortcut().unregister_all();
    } else {
        register_saved(&app);
    }
}

// --- Panneau -------------------------------------------------------------------------------

fn toggle(app: &AppHandle) {
    let Some(window) = app.get_webview_window(LABEL) else { return };
    if window.is_visible().unwrap_or(false) {
        panel::hide(&window);
    } else {
        drag_out::reset();
        // L'interface relit la bibliothèque et les réglages, et vide la recherche
        let _ = app.emit_to(LABEL, "quick-show", ());
        panel::show(&window);
    }
}

/// Bibliothèque pour le panneau. Les changements faits dans le Finder sont repris ici aussi, et
/// signalés à la fenêtre principale. Hors du fil principal : un import en cours ne doit pas figer Glypho.
#[tauri::command]
pub async fn quick_snapshot(app: AppHandle) -> CmdResult<Option<Snapshot>> {
    crate::blocking(move || {
        let state = app.state::<AppState>();
        if crate::current_snapshot(&state)?.is_none() {
            return Ok(None);
        }
        with_library(&state, |lib| {
            let changed = lib.rescan()?;
            let snapshot = lib.snapshot();
            if changed {
                let _ = app.emit_to(MAIN, "library-changed", &snapshot);
            }
            Ok(Some(snapshot))
        })
    })
    .await
}

#[tauri::command]
pub fn quick_hide(app: AppHandle) {
    if let Some(window) = app.get_webview_window(LABEL) {
        panel::hide(&window);
    }
}

/// Montre l'icône dans la fenêtre principale ; sans `id`, ouvre simplement Glypho.
#[tauri::command]
pub fn quick_open(app: AppHandle, id: Option<String>) {
    quick_hide(app.clone());
    show_main(&app);
    if let Some(id) = id {
        let _ = app.emit_to(MAIN, "quick-reveal", id);
    }
}

/// Prépare la copie à glisser ou à copier, dès l'appui sur la souris.
#[tauri::command]
pub async fn quick_prepare(app: AppHandle, state: State<'_, AppState>, id: String, format: HandoffFormat, png_size: u32) -> CmdResult<String> {
    let (bytes, source, name, modified) = with_library(&state, |lib| {
        let icon = lib.icon(&id).ok_or_else(|| CmdError::new("iconNotFound", &id))?;
        let (name, modified) = (icon.name.clone(), icon.info.modified_ms);
        let (bytes, source) = lib.read(&id)?;
        Ok((bytes, source, name, modified))
    })?;
    // Un dossier par version de l'icône, format et taille : le fichier garde le nom de l'icône
    let size = if format == HandoffFormat::Png { png_size.min(4096) } else { 0 };
    let dir = handoff_dir(&app)?.join(format!("{id}-{modified}-{format:?}-{size}"));
    let path = tauri::async_runtime::spawn_blocking(move || {
        glypho_core::handoff::handoff_file(&bytes, source, &name, format, size, &dir)
    })
    .await
    .map_err(|e| CmdError::new("io", e))??;
    Ok(path.to_string_lossy().into_owned())
}

/// Refuse tout fichier qui ne vient pas de [`quick_prepare`].
pub(crate) fn prepared(app: &AppHandle, path: &str) -> CmdResult<PathBuf> {
    let path = PathBuf::from(path);
    let inside = path.starts_with(handoff_dir(app)?) && !path.components().any(|c| c == std::path::Component::ParentDir);
    if inside && path.is_file() {
        Ok(path)
    } else {
        Err(CmdError::new("io", "unknown file"))
    }
}

/// Commence le glisser (commande synchrone : sur le fil principal, bouton de la souris enfoncé).
#[tauri::command]
pub fn quick_drag(app: AppHandle, state: State<'_, AppState>, id: String, path: String) -> CmdResult<()> {
    let path = prepared(&app, &path)?;
    let window = app.get_webview_window(LABEL).ok_or_else(|| CmdError::new("io", "no panel"))?;
    let (bytes, format) = with_library(&state, |lib| Ok(lib.read(&id)?))?;
    // 128 px affichés en 64 points : net sur un écran Retina
    let image = glypho_core::format::render_square(&bytes, format, 128).and_then(|img| glypho_core::format::png_bytes(&img))?;
    drag_out::start(&window, &[path], &image, None).map_err(|e| CmdError::new("io", e))?;
    Ok(())
}

/// Copie le fichier préparé (format autre que l'original) : fichier, PNG et code SVG.
#[tauri::command]
pub async fn quick_copy(app: AppHandle, path: String) -> CmdResult<()> {
    let path = prepared(&app, &path)?;
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = std::fs::read(&path)?;
        let format = glypho_core::format::Format::detect(&bytes, &path);
        let png = format.and_then(|f| match f {
            glypho_core::format::Format::Png => Some(bytes.clone()),
            _ => glypho_core::format::render_square(&bytes, f, 512).and_then(|img| glypho_core::format::png_bytes(&img)).ok(),
        });
        let svg = format.filter(|f| f.is_vector()).and_then(|_| String::from_utf8(bytes).ok());
        clipboard::write_icons(&[clipboard::Copied { path, png, svg }]);
        Ok::<_, std::io::Error>(())
    })
    .await
    .map_err(|e| CmdError::new("io", e))??;
    Ok(())
}

#[cfg(target_os = "macos")]
mod panel {
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Bool, Sel};
    use objc2::{define_class, msg_send, sel, ClassType, MainThreadMarker, MainThreadOnly};
    use objc2_app_kit::{
        NSEvent, NSPanel, NSResponder, NSScreen, NSStatusWindowLevel, NSWindow, NSWindowButton,
        NSWindowCollectionBehavior, NSWindowStyleMask,
    };
    use objc2_foundation::{NSObject, NSPoint};
    use tauri::WebviewWindow;

    define_class!(
        // SAFETY : sous-classe sans variables d'instance, qui ne fait que répondre à deux questions
        #[unsafe(super(NSPanel, NSWindow, NSResponder, NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "GlyphoQuickPanel"]
        struct QuickPanel;

        impl QuickPanel {
            #[unsafe(method(canBecomeKeyWindow))]
            fn can_become_key(&self) -> bool {
                true
            }

            #[unsafe(method(canBecomeMainWindow))]
            fn can_become_main(&self) -> bool {
                false
            }
        }
    );

    fn ns_window(window: &WebviewWindow) -> Option<Retained<NSWindow>> {
        let pointer = window.ns_window().ok()?;
        // SAFETY : `ns_window` renvoie la NSWindow de cette fenêtre
        unsafe { Retained::retain(pointer.cast::<NSWindow>()) }
    }

    pub fn setup(window: &WebviewWindow) {
        let Some(ns) = ns_window(window) else { return };
        let object: &AnyObject = &ns;
        let class = QuickPanel::class();
        // Changer de classe n'est sûr que si la nouvelle tient dans la mémoire déjà réservée
        if class.instance_size() <= object.class().instance_size() {
            // Pas `AnyObject::set_class` : en mode debug il exige deux tailles identiques, et s'arrête
            // puisque la fenêtre de Tauri (tao) ajoute des champs à NSWindow
            // SAFETY : taille vérifiée, NSPanel est une sous-classe de NSWindow, et la nouvelle classe
            // n'ajoute aucune variable d'instance
            unsafe { objc2::ffi::object_setClass((object as *const AnyObject).cast_mut(), class) };
            ns.setStyleMask(ns.styleMask() | NSWindowStyleMask::NonactivatingPanel);
            // AppKit n'applique pas toujours « non activant » ajouté après la création de la
            // fenêtre : cette méthode (privée, vérifiée avant l'appel) le fait vraiment
            let prevents: Sel = sel!(_setPreventsActivation:);
            let responds: Bool = unsafe { msg_send![&*ns, respondsToSelector: prevents] };
            if responds.as_bool() {
                let _: () = unsafe { msg_send![&*ns, _setPreventsActivation: true] };
            }
        }
        ns.setLevel(NSStatusWindowLevel);
        ns.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Transient,
        );
        ns.setHidesOnDeactivate(false);
        ns.setCanHide(false);
        ns.setMovableByWindowBackground(false);
        for button in [NSWindowButton::CloseButton, NSWindowButton::MiniaturizeButton, NSWindowButton::ZoomButton] {
            if let Some(button) = ns.standardWindowButton(button) {
                button.setHidden(true);
            }
        }
    }

    /// Affiche le panneau sur l'écran de la souris, au tiers haut, et lui donne le clavier.
    pub fn show(window: &WebviewWindow) {
        let (Some(ns), Some(mtm)) = (ns_window(window), MainThreadMarker::new()) else { return };
        let mouse = NSEvent::mouseLocation();
        let screens = NSScreen::screens(mtm);
        let screen = screens
            .iter()
            .find(|s| {
                let f = s.frame();
                mouse.x >= f.origin.x
                    && mouse.x < f.origin.x + f.size.width
                    && mouse.y >= f.origin.y
                    && mouse.y < f.origin.y + f.size.height
            })
            .or_else(|| NSScreen::mainScreen(mtm));
        if let Some(screen) = screen {
            let area = screen.visibleFrame();
            let size = ns.frame().size;
            ns.setFrameOrigin(NSPoint::new(
                area.origin.x + (area.size.width - size.width) / 2.0,
                area.origin.y + (area.size.height - size.height) * 0.7,
            ));
        }
        // Après un glisser, le panneau avait été rendu transparent
        ns.setAlphaValue(1.0);
        ns.setIgnoresMouseEvents(false);
        // Pas de `set_focus` de Tauri : il activerait Glypho et ferait passer sa fenêtre devant
        ns.orderFrontRegardless();
        ns.makeKeyWindow();
        let _ = window.with_webview(|webview| {
            // SAFETY : la WKWebView du panneau et la fenêtre qui la contient
            let (view, ns) = unsafe {
                (webview.inner().cast::<NSResponder>().as_ref(), webview.ns_window().cast::<NSWindow>().as_ref())
            };
            if let (Some(view), Some(ns)) = (view, ns) {
                ns.makeFirstResponder(Some(view));
            }
        });
    }

    pub fn hide(window: &WebviewWindow) {
        if let Some(ns) = ns_window(window) {
            ns.orderOut(None);
        }
    }
}

// Hors macOS (vérifications de compilation sous Linux) : une fenêtre ordinaire.
#[cfg(not(target_os = "macos"))]
mod panel {
    use tauri::WebviewWindow;

    pub fn setup(_window: &WebviewWindow) {}

    pub fn show(window: &WebviewWindow) {
        let _ = window.show();
        let _ = window.set_focus();
    }

    pub fn hide(window: &WebviewWindow) {
        let _ = window.hide();
    }
}
