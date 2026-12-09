//! Barre des menus de macOS, en français ou en anglais selon la langue choisie dans l'app.
//!
//! Les commandes propres à Glypho (À propos, Réglages ⌘,, Importer ⌘O…) sont transmises à
//! l'interface par l'évènement `menu`, avec leur identifiant.

use tauri::menu::{MenuBuilder, MenuItem, SubmenuBuilder};
use tauri::{AppHandle, Runtime};

struct Texts {
    about: &'static str,
    settings: &'static str,
    check_update: &'static str,
    services: &'static str,
    hide: &'static str,
    hide_others: &'static str,
    show_all: &'static str,
    quit: &'static str,
    file: &'static str,
    import: &'static str,
    import_url: &'static str,
    favicons: &'static str,
    optimize: &'static str,
    search_online: &'static str,
    export: &'static str,
    export_pack: &'static str,
    find_duplicates: &'static str,
    quick_search: &'static str,
    new_tag: &'static str,
    save_search: &'static str,
    reveal_library: &'static str,
    choose_library: &'static str,
    close: &'static str,
    edit: &'static str,
    undo: &'static str,
    redo: &'static str,
    cut: &'static str,
    copy: &'static str,
    paste: &'static str,
    select_all: &'static str,
    find: &'static str,
    view: &'static str,
    toggle_sidebar: &'static str,
    statistics: &'static str,
    bigger: &'static str,
    smaller: &'static str,
    fullscreen: &'static str,
    window: &'static str,
    minimize: &'static str,
    zoom: &'static str,
    help: &'static str,
    help_item: &'static str,
}

const EN: Texts = Texts {
    about: "About Glypho",
    settings: "Settings…",
    check_update: "Check for Updates…",
    services: "Services",
    hide: "Hide Glypho",
    hide_others: "Hide Others",
    show_all: "Show All",
    quit: "Quit Glypho",
    file: "File",
    import: "Import Icons…",
    import_url: "Import from URL…",
    favicons: "Download Favicons…",
    optimize: "Optimize Icon Sizes…",
    search_online: "Search Icons Online…",
    export: "Export Selection…",
    export_pack: "Export as Pack…",
    find_duplicates: "Find Duplicates…",
    quick_search: "Quick Search",
    new_tag: "New Tag…",
    save_search: "Save Search as Smart Collection…",
    reveal_library: "Show Library in Finder",
    choose_library: "Change Library Folder…",
    close: "Close Window",
    edit: "Edit",
    undo: "Undo",
    redo: "Redo",
    cut: "Cut",
    copy: "Copy",
    paste: "Paste",
    select_all: "Select All",
    find: "Find…",
    view: "View",
    toggle_sidebar: "Show or Hide Sidebar",
    statistics: "Collection Statistics",
    bigger: "Larger Thumbnails",
    smaller: "Smaller Thumbnails",
    fullscreen: "Enter Full Screen",
    window: "Window",
    minimize: "Minimize",
    zoom: "Zoom",
    help: "Help",
    help_item: "Glypho Help",
};

const FR: Texts = Texts {
    about: "À propos de Glypho",
    settings: "Réglages…",
    check_update: "Rechercher les mises à jour…",
    services: "Services",
    hide: "Masquer Glypho",
    hide_others: "Masquer les autres",
    show_all: "Tout afficher",
    quit: "Quitter Glypho",
    file: "Fichier",
    import: "Importer des icônes…",
    import_url: "Importer depuis une adresse…",
    favicons: "Télécharger des favicons…",
    optimize: "Optimiser la taille des icônes…",
    search_online: "Rechercher des icônes en ligne…",
    export: "Exporter la sélection…",
    export_pack: "Exporter en pack…",
    find_duplicates: "Rechercher les doublons…",
    quick_search: "Recherche rapide",
    new_tag: "Nouveau tag…",
    save_search: "Enregistrer la recherche comme collection…",
    reveal_library: "Afficher la bibliothèque dans le Finder",
    choose_library: "Changer de dossier de bibliothèque…",
    close: "Fermer la fenêtre",
    edit: "Édition",
    undo: "Annuler",
    redo: "Rétablir",
    cut: "Couper",
    copy: "Copier",
    paste: "Coller",
    select_all: "Tout sélectionner",
    find: "Rechercher…",
    view: "Présentation",
    toggle_sidebar: "Afficher ou masquer la barre latérale",
    statistics: "Statistiques de la collection",
    bigger: "Vignettes plus grandes",
    smaller: "Vignettes plus petites",
    fullscreen: "Passer en plein écran",
    window: "Fenêtre",
    minimize: "Réduire",
    zoom: "Agrandir",
    help: "Aide",
    help_item: "Aide de Glypho",
};

/// Construit et installe le menu dans la langue demandée ("fr" ou "en").
pub fn install<R: Runtime>(app: &AppHandle<R>, lang: &str) -> tauri::Result<()> {
    let t = if lang == "fr" { &FR } else { &EN };
    let item = |id: &str, text: &str, accel: Option<&str>| MenuItem::with_id(app, id, text, true, accel);

    let app_menu = SubmenuBuilder::new(app, "Glypho")
        .item(&item("about", t.about, None)?)
        .separator()
        // ⌘, ouvre les réglages, comme dans toutes les apps du Mac
        .item(&item("settings", t.settings, Some("CmdOrCtrl+,"))?)
        .item(&item("check_update", t.check_update, None)?)
        .separator()
        .services_with_text(t.services)
        .separator()
        .hide_with_text(t.hide)
        .hide_others_with_text(t.hide_others)
        .show_all_with_text(t.show_all)
        .separator()
        .quit_with_text(t.quit)
        .build()?;
    let file_menu = SubmenuBuilder::new(app, t.file)
        .item(&item("import", t.import, Some("CmdOrCtrl+O"))?)
        .item(&item("search_online", t.search_online, Some("CmdOrCtrl+Alt+O"))?)
        .item(&item("import_url", t.import_url, Some("CmdOrCtrl+Shift+O"))?)
        .item(&item("favicons", t.favicons, None)?)
        .item(&item("export", t.export, Some("CmdOrCtrl+E"))?)
        .item(&item("export_pack", t.export_pack, Some("CmdOrCtrl+Shift+E"))?)
        .separator()
        .item(&item("new_tag", t.new_tag, Some("CmdOrCtrl+Shift+N"))?)
        .item(&item("save_search", t.save_search, None)?)
        .item(&item("find_duplicates", t.find_duplicates, None)?)
        .item(&item("optimize", t.optimize, None)?)
        // Le raccourci est global (réglable) : pas d'accélérateur propre au menu
        .item(&item("quick_search", t.quick_search, None)?)
        .separator()
        .item(&item("reveal_library", t.reveal_library, None)?)
        .item(&item("choose_library", t.choose_library, None)?)
        .separator()
        .close_window_with_text(t.close)
        .build()?;
    // Couper, Copier, Coller et Tout sélectionner sont gérés par l'interface : sur les icônes de la grille
    // (presse-papiers de macOS, avec fichiers et images), ou sur le texte du champ en cours de saisie.
    // Les commandes natives de la WebView ne s'activent que dans un champ : elles ne suffisent pas.
    let edit_menu = SubmenuBuilder::new(app, t.edit)
        .undo_with_text(t.undo)
        .redo_with_text(t.redo)
        .separator()
        .item(&item("cut", t.cut, Some("CmdOrCtrl+X"))?)
        .item(&item("copy", t.copy, Some("CmdOrCtrl+C"))?)
        .item(&item("paste", t.paste, Some("CmdOrCtrl+V"))?)
        .item(&item("select_all", t.select_all, Some("CmdOrCtrl+A"))?)
        .separator()
        .item(&item("find", t.find, Some("CmdOrCtrl+F"))?)
        .build()?;
    let view_menu = SubmenuBuilder::new(app, t.view)
        // ⌃⌘S, comme dans le Finder et Mail
        .item(&item("toggle_sidebar", t.toggle_sidebar, Some("Ctrl+Cmd+S"))?)
        .item(&item("statistics", t.statistics, None)?)
        .separator()
        .item(&item("bigger", t.bigger, Some("CmdOrCtrl+Plus"))?)
        .item(&item("smaller", t.smaller, Some("CmdOrCtrl+-"))?)
        .separator()
        .fullscreen_with_text(t.fullscreen)
        .build()?;
    let window_menu = SubmenuBuilder::new(app, t.window)
        .minimize_with_text(t.minimize)
        .maximize_with_text(t.zoom)
        .build()?;
    let help_menu = SubmenuBuilder::new(app, t.help).item(&item("help", t.help_item, None)?).build()?;

    let menu = MenuBuilder::new(app)
        .items(&[&app_menu, &file_menu, &edit_menu, &view_menu, &window_menu, &help_menu])
        .build()?;
    app.set_menu(menu)?;
    Ok(())
}
