# Glypho — notes de développement

App Tauri 2 + Rust + React + TypeScript, sur le modèle de Flux (mêmes conventions : cœur Rust
séparé, i18n FR/EN, thèmes, fenêtre À propos, scripts de release).

## Prérequis
Rust (rustup, cibles `aarch64-apple-darwin` et `x86_64-apple-darwin`), Node, pnpm, Xcode 26
(pour l'icône Icon Composer).

## Commandes
```bash
pnpm install                       # dépendances du front
pnpm tauri dev                     # lance l'app en développement
cargo test -p glypho-core          # tests du cœur Rust
pnpm test                          # tests de l'interface (recherche, tri, notes de version)
pnpm check:i18n                    # fr.json et en.json ont les mêmes clés
python3 Design/make_icon.py        # régénère l'icône (SVG, PNG, calques, AppIcon.icon)
pnpm tauri icon Design/icon.png    # régénère src-tauri/icons ; garder seulement 32x32, 128x128, 128x128@2x, icon.icns, icon.png
./scripts/make-test-dmg.sh         # « Glypho Test » signé, installable à côté de l'app finale
./scripts/make-dmg.sh              # release (DMG signé + latest.json)
```

## Organisation
- `crates/glypho-core/` : logique métier, sans Tauri.
  - `library.rs` : bibliothèque dans un dossier choisi (`Icons/` + `.glypho/`), import, renommage, tags, resynchronisation avec le Finder.
  - `format.rs` : reconnaissance des formats (par le contenu), dimensions, rendu RGBA (resvg pour SVG, image-rs, ico, icns).
  - `export.rs` : SVG (original ; pour une image bitmap, PNG intégré ou tracé sur demande), PNG multi-tailles, ICO 16–256, ICNS 16–1024.
  - `svgmeta.rs` : informations décrites dans un SVG (titre, Dublin Core / Creative Commons).
  - `trace.rs` : vectorisation des images monochromes (visioncortex).
  - `fonts.rs` : familles des polices installées (table `name` des fichiers, comme Nuvora), pour le réglage « Police de l'interface ».
- `src-tauri/` : commandes (`lib.rs`), menus FR/EN (`menu.rs`), vignettes servies par `glypho://` (`thumbs.rs`), réglages (`settings.rs`).
- `src/` : interface React ; `src/library.ts` = filtrage, recherche et tri, `src/tags.ts` = arbre des tags, `src/stats.ts` = statistiques (testés) ; `src/notes.ts` = notes de version par langue ; `src/theme.ts` = apparence, thème de couleur et police.

## Choix
- **Bibliothèque = dossier choisi par l'utilisateur.** Fichiers lisibles dans `Icons/` (renommer une icône renomme son fichier), métadonnées dans `.glypho/icons/<id>.json` (un fichier par icône, pour que la synchro iCloud Drive ne mélange pas deux Mac). Un fichier ajouté ou supprimé dans le Finder est repris au retour au premier plan (`rescan`).
- **Tags multiples** par icône, affichés comme des dossiers dans la barre latérale.
- **Sous-tags** : champ `parent` de `Tag` (absent : premier niveau), profondeur libre ; l'ordre dans `tags.json` donne l'ordre entre frères. `Library::move_tag` refuse les boucles, supprimer un tag remonte ses sous-tags. Un tag montre (et compte une fois, exporte) les icônes de ses sous-tags ; la recherche trouve aussi le nom des parents. Un parent disparu ou une boucle (synchro iCloud) renvoie le tag au premier niveau côté interface. Réorganisation à la souris dans la barre latérale (haut de la ligne : avant ; milieu : dedans ; bas : après ; titre « Tags » : premier niveau).
- **Bitmap → SVG** : par défaut, le PNG est intégré (data URL) dans le SVG. La case « Vectoriser les images monochromes » (`ExportOptions.vectorize`) trace avec `visioncortex`, le moteur de VTracer (MIT / Apache ; potrace est écarté, sa GPL ne va pas avec la licence MIT). Seules les images d'une encre (sur transparence, ou sur un fond uni gardé en `<rect>`) sont tracées ; les autres restent intégrées et sont citées dans le bilan (`ExportReport.not_vectorized`). L'export en pack n'est pas concerné.
- **Métadonnées des SVG** (`svgmeta.rs`) : à l'import, `<title>`, `<desc>` et `<metadata>` remplissent auteur, licence, source, notes et date, **seulement les champs vides** (une recherche en ligne garde ses propres valeurs). Le titre ne remplace le nom du fichier que si celui-ci est passe-partout (`icon`, chiffres, identifiant hexadécimal…). Les mentions d'outils (« Created with… ») sont ignorées. Le fichier n'est jamais modifié.
- **Collections intelligentes** : `.glypho/searches.json`, une recherche (`query`) dans une vue de départ (`view` + `value` : tag ou format). Le contenu est recalculé par l'interface (`viewFilter` dans `library.ts`), rien n'est figé. Supprimer le tag d'une collection la ramène sur toutes les icônes (ou la retire si elle n'avait pas de mots). Ordre de création.
- **Doublons** : empreinte SHA-256 du contenu, à l'import.
- **Suppression** : Corbeille (crate `trash`), jamais de suppression définitive.
- **Glisser des icônes vers un tag** : suivi à la souris (pointer events). Le glisser-déposer HTML de la WebView est indisponible quand le dépôt de fichiers du Finder est activé (même limite que Flux).
- **Glisser hors de la fenêtre** : le même glisser à la souris ; dès que le pointeur sort de la fenêtre, `drag_out.rs` prend le relais avec un glisser AppKit d'un élément par fichier (copies préparées par `prepare_drag` dès le début du geste, 200 au plus). Si on revient lâcher sur la fenêtre, AppKit rend la position (évènement `icons-drag-ended`) et l'interface range comme d'habitude, sans surlignage des cibles pendant ce temps ; le dépôt de fichiers du Finder est ignoré pour ne pas réimporter ses propres icônes.
- **Réglages** : `~/Library/Application Support/io.github.aervorn.glypho/settings.json` (dossier de la bibliothèque, langue, réglages de l'interface). Vignettes PNG en cache dans `~/Library/Caches/io.github.aervorn.glypho/thumbs/` (clé : id + date de modification + taille).
- **Apparence : celle de Nuvora** (décembre 2026). Police du système en 13 px (plus d'Inter embarquée), tailles `--text-xs/s/m/l`, petits titres en capitales espacées, couleurs `light-dark()` dans `tokens.css` (`data-appearance` sur `<html>` force le clair ou le sombre, sinon `color-scheme` suit macOS). Barre latérale : recherche (⌘F) en haut, les quatre vues principales à la couleur du thème puis un séparateur, sections Tags / Formats repliables, en bas Statistiques, Réglages, Version et un résumé de la bibliothèque. Barre masquable (⌃⌘S ou bouton de l'en-tête, qui laisse alors la place aux boutons de la fenêtre) ; elle reste affichée sur les réglages et les statistiques. L'en-tête court sur la grille et l'inspecteur, qui s'arrête dessous : barre latérale, nom de la vue, compteurs, tri, taille, doublons, Exporter, « + Importer », bascule clair / sombre, inspecteur. Réglages (⌘,) affichés à la place de la grille, en panneaux : apparence (Automatique / Clair / Sombre), les 7 thèmes de couleur de Nuvora (« Couleur de macOS » par défaut ; l'ancienne couleur d'accent est reprise au premier lancement), langue (dont « Langue du système » : `language` absent de `settings.json`), police de l'interface. La fenêtre suit l'apparence choisie (`setTheme`).
- **Fond de contraste des vignettes** : `FileInfo.tone` = part des pixels visibles très sombres / très clairs (L* < 25 / > 92, rendu de 48 px), calculée à l'import et, pour les fiches plus anciennes, une fois à l'ouverture de la bibliothèque. `tone.framed` (forme pleine remplissant au moins 74 % de son rectangle, avec 8 % de pixels détachés) écarte les icônes qui ont leur propre fond. Sinon, au-delà de 25 %, la vignette reçoit un fond clair en mode sombre (ou sombre en mode clair) par `light-dark()` ; réglage « Fond de contraste » dans Réglages › Bibliothèque.
- **Doublons presque identiques** : `FileInfo.fingerprint` = dHash 64 bits (icône posée sur du blanc, 9×8) + silhouette 64 bits (alpha 8×8), sur le rendu de 48 px qui sert aussi à la clarté. Semblables si même SHA-256, ou ≤ 6 bits d'écart sur chacun et clarté proche (`duplicates.rs`, testé). Proposés après chaque import (`ImportResult.similar`) et par Fichier › Rechercher les doublons. Fusion (`Library::merge`) : tags réunis, favori, informations vides complétées, date de création la plus ancienne, autres fichiers à la Corbeille. « Pas des doublons » : paires dans `.glypho/duplicates.json`. Glypho propose de garder le SVG, sinon la plus grande, sinon la plus ancienne.
- **Export en pack** (⇧⌘E, clic droit sur des icônes ou un tag) : `pack.rs`, testé. Les SVG sont d'abord réécrits par usvg (`Tree::to_string`, identifiants préfixés) : plus de CSS ni de `<use>`, ce qui rend sûrs le sprite et le JSX ; une image bitmap est intégrée en PNG. Sprite : un `<symbol>` par icône (pas de `display:none`, qui casse les dégradés dans Chrome), icônes monochromes en `currentColor`. Xcode : un imageset par icône, SVG « Preserve Vector Data » ou PNG @1x/@2x/@3x à une taille de base. React : TSX (currentColor ou couleurs d'origine) ou JSX, props `size` et `title`, `index`. Tout va dans un nouveau dossier (`<nom>`, `<nom> 2`…), jamais d'écrasement.
- **Recherche en ligne** (⌥⌘O, bouton globe ; onglet « Adresse web » = ⇧⌘O) : `glypho_core::online` lit les réponses et cherche dans les catalogues (testé) ; `src-tauri/src/online.rs` fait le réseau. selfh.st (`index.json`) et Dashboard Icons (`metadata.json` + `tree.json`) : catalogues lus sur GitHub, gardés une semaine dans `~/Library/Caches/io.github.aervorn.glypho/online/` (l'ancien sert hors ligne), fichiers servis par jsDelivr, variantes claire / sombre. Iconify : API `/search` publique ; les jeux sans palette sont en `currentColor`, couleur choisie à l'import (`?color=`). macOSicons : `POST https://api.macosicons.com/api/v1/search` avec la clé personnelle (`x-api-key`, réglage `macosiconsKey`), 50 recherches par mois en gratuit : recherche seulement sur Entrée ; l'ICNS est importé. Les aperçus sont chargés directement par la WebView (CSP nulle). `import_online` remplit Source, Auteur et Licence.
- **Statistiques** : écran à la place de la grille (pied de la barre latérale, menu Présentation), calculé dans l'interface à partir de la bibliothèque chargée ; rien n'est enregistré ni envoyé.
- **Symbole des tags** : champ `symbol` de `Tag` (`emoji:🎨`, `lucide:<Nom>` ou `icon:<id>` d'une icône de la bibliothèque), choisi dans la fenêtre du tag (`TagSymbol.tsx`). Vide, ou icône disparue : l'étiquette de couleur.
- **Import depuis une adresse** : `import_urls` télécharge avec `ureq` (TLS en Rust, 25 Mo au plus, 6 téléchargements à la fois), puis `Library::import_data` (même règles que l'import de fichiers : format reconnu d'après le contenu, doublons ignorés). L'adresse remplit le champ « Source ». Une page HTML est refusée.
- **Presse-papiers** : Couper / Copier / Coller sont des commandes de Glypho (menu Édition), pas celles de la WebView, qui ne s'activent que dans un champ. Dans un champ, l'interface lit et écrit le texte (`clipboard_text`, `set_clipboard_text`, `execCommand("insertText")`). Sur la grille, ⌘V colle des fichiers du Finder, une image (SVG, PNG, TIFF), du code SVG ou des adresses ; ⌘C copie le fichier, un PNG de 512 px et le SVG (Finder, Figma, Keynote). Lecture et écriture par NSPasteboard (`src-tauri/src/clipboard.rs`, objc2 sans types : les pointeurs de `bytes` / `dataWithBytes:` doivent rester en `c_void` pour les vérifications d'objc2 en debug).
- **Recherche rapide** (⌥⇧Espace, réglable) : deuxième fenêtre `quick` (même bundle, `main.tsx` choisit `QuickPanel` d'après l'étiquette), transformée en `NSPanel` non activant (`quick.rs`) pour recevoir le clavier sans activer Glypho et s'afficher au-dessus d'une app en plein écran ; pour la même raison, ne pas appeler `set_focus` de Tauri dessus. Raccourci global : `tauri-plugin-global-shortcut`, réglages `quickDisabled`, `quickShortcut` (touches physiques) et `quickKeyLabel` (lettre affichée, AZERTY). Glisser : `drag_out.rs`, AppKit direct, copie seulement ; la crate `drag` n'est pas utilisée car son GTK 0.18 ferait redescendre tout Tauri. L'app remet toujours une copie préparée dans le cache `handoff/` (`glypho_core::handoff`, testé), jamais le fichier de la bibliothèque. Quand la recherche rapide est active, fermer la fenêtre principale la cache (clic sur le Dock pour la rouvrir, ⌘Q pour quitter). Le format choisi dans le panneau est dans `localStorage` (la fenêtre principale réécrit `prefs` en entier).
- **Menus** : construits en Rust dans la langue choisie, reconstruits à chaque changement de langue ; chaque commande est envoyée à l'interface par l'évènement `menu`. ⌘, ouvre les réglages.
- **Mises à jour** : plugin updater de Tauri, `latest.json` de la dernière release GitHub. Le champ `notes` contient les deux langues (`<!-- lang:en -->` / `<!-- lang:fr -->`), tirées des changelogs des deux README ; l'app affiche celles de la langue choisie.

## Release
1. Clé de mise à jour : celle partagée par les apps Tauri (Flux, Nuvora, Octopus), `~/.tauri/flux-updater.key`, déjà inscrite dans `tauri.conf.json`. Ne jamais la changer après la première release.
2. Monter la version dans `package.json`, `Cargo.toml` (workspace) et `src-tauri/tauri.conf.json` (+ `bundleVersion`, toujours croissant).
3. Ajouter la section `### x.y.z` au changelog de `README.md` **et** de `README.fr.md`.
4. `./scripts/make-dmg.sh`, puis la commande `gh release create …` affichée à la fin.
5. Mettre à jour le site https://aervorn.github.io/ (dépôt `aervorn.github.io`).

> Tant que le dépôt est privé, l'adresse de `latest.json` n'est pas accessible : les mises à jour automatiques ne fonctionneront qu'une fois le dépôt public.

## À faire / idées
- Captures d'écran pour les README (`docs/*_en.png`, `docs/*_fr.png`).
