<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="Design/Glypho-icon-dark.svg" />
    <img src="Design/Glypho-icon.svg" width="128" alt="Icône de Glypho" />
  </picture>
</p>

<h1 align="center">Glypho</h1>

<p align="center">
  <a href="https://github.com/Aervorn/MacOS_Glypho/releases/latest"><img src="https://img.shields.io/github/v/release/Aervorn/MacOS_Glypho?label=version&color=2DD4BF" alt="Dernière version" /></a>
  <img src="https://img.shields.io/badge/macOS-14%2B-0F1B2D?logo=apple&logoColor=white" alt="macOS 14+" />
  <img src="https://img.shields.io/badge/Apple%20Silicon%20%26%20Intel-universelle-2563EB" alt="App universelle" />
  <img src="https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white" alt="Tauri 2" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-MIT-14B8A6" alt="Licence MIT" /></a>
</p>

<p align="center">
  <a href="README.md">🇬🇧 English</a> · 🇫🇷 Français
</p>

---

Glypho est un gestionnaire d'icônes pour macOS.

Dépose-y tes fichiers SVG, PNG, ICO ou ICNS, range-les avec des tags, retrouve n'importe lequel en une seconde, prévisualise-les sur un fond clair, sombre ou transparent, et exporte-les dans le format dont tu as besoin — PNG à n'importe quelle taille, ICO multi-tailles pour Windows, ICNS pour macOS. Ta bibliothèque est un simple dossier que tu choisis : les fichiers des icônes restent lisibles dans le Finder, et la bibliothèque peut vivre sur iCloud Drive pour te suivre d'un Mac à l'autre.

Glypho est une app [Tauri](https://tauri.app) (cœur en Rust, interface en React), en français et en anglais, avec une apparence claire, sombre ou celle du système.

> [!NOTE]
> **Réalisé avec l'aide d'une IA.** Glypho est un projet personnel que j'ai construit avec [Claude](https://claude.ai), l'assistant IA d'Anthropic : mes compétences seules n'auraient pas suffi à le coder entièrement moi-même. J'ai décidé de ce que l'app devait faire, fait les choix de design et je teste chaque version ; Claude a écrit une grande partie du code. Autant le dire franchement.

## 📸 Captures d'écran

<p align="center">
  <img src="docs/home_grid_fr.png" width="800" alt="Fenêtre principale de Glypho" />
</p>

| | |
|:---:|:---:|
| <img src="docs/preview_fr.png" width="400" alt="Coup d'œil" /> | <img src="docs/quick_search_fr.png" width="400" alt="Panneau de recherche rapide" /> |
| <img src="docs/export_fr.png" width="400" alt="Fenêtre d'export" /> | <img src="docs/online_search_fr.png" width="400" alt="Recherche en ligne" /> |
| <img src="docs/statistics_fr.png" width="400" alt="Statistiques de la collection" /> |  |

## ✨ Fonctionnalités

### 📥 Import

- **Glisser-déposer** des fichiers — ou des dossiers entiers, sous-dossiers compris — sur la fenêtre, ou bouton **Importer** (⌘O).
- Formats : **SVG**, **PNG**, **ICO**, **ICNS**, **JPEG**, **GIF**, **WebP**, **BMP** et **TIFF**. Le format est reconnu d'après le contenu du fichier, pas seulement son extension.
- **Rechercher en ligne** (⌥⌘O, ou le globe de l'en-tête) et importer plusieurs résultats d'un coup, avec leur auteur, leur licence et leur page d'origine :
  - **[macOSicons](https://macosicons.com)** : icônes d'apps façon macOS, en ICNS (clé personnelle gratuite à saisir, 50 recherches par mois) ;
  - **[selfh.st/icons](https://selfh.st/icons/)** et **[Dashboard Icons](https://github.com/homarr-labs/dashboard-icons)** : logos de services et de logiciels auto-hébergés, avec leurs variantes claire et sombre ;
  - **[Iconify](https://iconify.design)** : plus de 200 000 icônes libres en SVG, dans la couleur de ton choix.
- **Depuis une adresse web** (⇧⌘O) : une adresse par ligne ; chacune est gardée comme source de l'icône.
- **Favicons** (Fichier › Télécharger des favicons…, ou le bouton en forme de lien de l'en-tête) : indique un ou plusieurs sites, un par ligne (`github.com`, `https://www.apple.com`…). Glypho cherche l'icône de chaque site dans sa page d'accueil — le SVG d'abord, puis la plus grande taille — et garde le site comme source de l'icône.
- **Barre de progression** : les imports, les téléchargements de favicons et les optimisations de taille affichent leur avancement et peuvent être **annulés** ; ce qui est déjà fait est conservé.
- **Coller** (⌘V) des fichiers copiés dans le Finder, une image, du code SVG ou une adresse.
- **Pas de doublons** : un fichier dont le contenu est déjà dans la bibliothèque n'est pas importé une deuxième fois, quel que soit son nom.
- **Informations des SVG** : le titre, la description, l'auteur, la licence et la source écrits dans le fichier remplissent les champs vides ; le titre sert de nom à un fichier au nom passe-partout (`icon.svg`…).
- **Doublons presque identiques** : après un import (ou avec le bouton de l'en-tête, ou Fichier › Rechercher les doublons), Glypho repère les icônes au même dessin — autre taille ou autre format — et propose de les **fusionner** (deux icônes ne sont groupées que si elles se ressemblent vraiment, jamais « de proche en proche ») : celle que tu gardes reçoit les tags, le favori et les informations des autres, qui vont à la Corbeille. « Pas des doublons » est retenu.
- Importer pendant qu'un tag est sélectionné donne directement ce tag aux nouvelles icônes.

### 🗂️ Ranger avec des tags

- Les **tags** apparaissent comme des dossiers dans la barre latérale, chacun avec sa couleur et, si tu veux, un **symbole** : un emoji, une icône Lucide ou une icône de ta propre bibliothèque. Une icône peut avoir **autant de tags que tu veux** : elle se retrouve alors dans plusieurs dossiers à la fois.
- **Glisse des icônes sur un tag** (ou sur Favoris) dans la barre latérale, ou passe par l'inspecteur et le menu du clic droit.
- **Réorganise les tags** en les glissant dans la barre latérale, et glisse un tag sur un autre pour créer des **sous-catégories** (ou clic droit › Nouveau sous-tag). Un tag montre aussi les icônes de ses sous-tags.
- Les sections **Tags** et **Formats** se replient, comme chaque tag qui a des sous-tags, et la barre latérale se masque (⌃⌘S).
- **Renommer** une icône (↩ ou clic droit) : plusieurs icônes peuvent porter le même nom (« VS Code », « VS Code »…), car les fichiers eux-mêmes ont des noms aléatoires.
- **Sélectionner au cadre** : clique et glisse sur le fond de la grille pour tracer un cadre de sélection (⇧ ou ⌘ pour l'ajouter à la sélection).
- **Favoris**, **Ajoutées récemment** (7 jours), **Sans tag**, et une entrée par **format** (SVG, PNG, ICO, ICNS, autres images).
- **Supprimer** met les fichiers à la **Corbeille** : tu peux toujours les récupérer depuis le Finder.

### 🔎 Recherche

- Recherche instantanée (⌘F) dans le nom, les tags, l'auteur, la licence, la source, les notes, le format et les dimensions (`512x512`).
- Majuscules et accents sont ignorés ; plusieurs mots affinent les résultats.
- Tri par date d'ajout, nom, format ou dimensions, croissant ou décroissant.

### 🧠 Collections intelligentes

Tape une recherche, puis clique sur le **marque-page** de l'en-tête (ou Fichier › Enregistrer la recherche comme collection…) : elle reste dans la barre latérale et **se met à jour toute seule**. La collection retient aussi la vue de départ (un tag, les favoris, un format…). Clic droit pour la modifier ou la supprimer, sans toucher aux icônes.

### ⚡ Recherche rapide

**⌥⇧Espace**, depuis n'importe quelle app, ouvre un panneau de recherche façon Spotlight sans faire passer Glypho devant.

- **Glisse** une icône vers Figma, Xcode ou le Finder, dans son format d'origine ou en SVG, PNG (taille au choix), ICO ou ICNS (Tab change de format).
- **↩** copie l'icône, **⌘↩** la montre dans Glypho, **Échap** referme le panneau.
- Le raccourci se change (ou la fonction se coupe) dans les réglages.

> [!NOTE]
> La destination reçoit toujours une copie : le fichier de ta bibliothèque n'est ni déplacé ni modifié. Tant que la recherche rapide est active, fermer la fenêtre laisse Glypho tourner ; ⌘Q le quitte.

### 🖱️ Glisser vers d'autres apps

**Glisse une ou plusieurs icônes hors de la fenêtre**, vers le Finder, Figma, Xcode… La destination reçoit des copies dans leur format d'origine ; ta bibliothèque ne change pas.

### 👁️ Aperçu

- **Grille de vignettes** réglable (curseur, ⌘+ / ⌘−). Les SVG restent nets à toutes les tailles ; les petites icônes bitmap sont affichées en pixels nets au lieu d'être floues.
- **Inspecteur** avec un grand aperçu sur fond **damier**, **clair** ou **sombre** — pratique pour vérifier une icône dans les deux apparences.
- **Coup d'œil** (Espace ou double-clic) : un grand aperçu et l'icône à 16, 32, 64 et 128 px ; ← → passent aux icônes voisines.
- Pour un fichier ICO ou ICNS, l'inspecteur liste toutes les tailles qu'il contient.

### 📊 Statistiques

**Statistiques**, en bas de la barre latérale : nombre d'icônes, taille totale et moyenne, répartition par format, part vectorielle, rangement (tags, auteur, licence), tags les plus fournis et fichiers les plus lourds.

### 🏷️ Métadonnées

Chaque icône garde son **auteur**, sa **licence** (avec des suggestions courantes : MIT, Apache-2.0, CC0, CC BY…), son adresse **source** (qui s'ouvre dans ton navigateur), sa **date de création** et des **notes** libres, ainsi que les informations du fichier : format, dimensions, tailles contenues, poids et date d'ajout. Tout est cherchable. Sélectionne plusieurs icônes pour modifier ces propriétés **en une fois** : un champ que tu modifies s'applique à toutes les icônes sélectionnées, les autres ne changent pas.

### 🗜️ Optimiser la taille

Certaines icônes pèsent plusieurs mégaoctets sans raison. **Fichier › Optimiser la taille…** (ou le bouton de l'en-tête, ou le clic droit) réduit les images trop grandes (512, 1024 ou 2048 px au plus), recompresse les PNG et nettoie les SVG (commentaires, métadonnées). Un fichier n'est remplacé que s'il devient au moins 5 % plus léger, et l'original va à la **Corbeille**. Sans sélection, toute la bibliothèque est optimisée. Les GIF, ICO et ICNS ne sont pas modifiés.

### 🔄 Conversion et export

Sélectionne une ou plusieurs icônes, puis **Exporter** (⌘E) et choisis les formats :

| Format | Ce que tu obtiens |
|---|---|
| **SVG** | Le fichier d'origine pour une icône SVG. Pour une icône bitmap, un SVG qui contient l'image, ou son tracé si elle est monochrome et que tu le demandes |
| **PNG** | Au choix 16, 24, 32, 48, 64, 128, 256, 512, 1024 px, ou la taille d'origine |
| **ICO** | Une icône Windows avec toutes les tailles de 16 à 256 px |
| **ICNS** | Une icône macOS avec toutes les tailles de 16 à 1024 px, Retina compris |

Les icônes SVG sont dessinées directement à chaque taille (nettes, jamais agrandies depuis une petite image). Une image qui n'est pas carrée est centrée sur un carré transparent. Un fichier existant n'est **jamais écrasé** : un numéro est ajouté au nom.

> [!IMPORTANT]
> Exportée en SVG, une image bitmap (PNG, ICO…) est **intégrée** dans le fichier SVG. L'option **Vectoriser les images monochromes** trace en vrais chemins les pictogrammes d'une seule couleur ; le résultat est une approximation, et les images en plusieurs couleurs restent intégrées. Utilise le SVG d'origine quand tu l'as.

**Exporter en pack** (⇧⌘E, ou clic droit sur des icônes ou un tag) crée un nouveau dossier prêt à l'emploi avec, au choix :

- un **sprite SVG** (un `<symbol>` par icône, les icônes d'une seule couleur en `currentColor`) ;
- un **catalogue d'assets Xcode** (`.xcassets`), en SVG vectoriel ou en PNG @1x/@2x/@3x ;
- des **composants React** (TypeScript en `currentColor` ou aux couleurs d'origine, ou JavaScript), avec un `index`.

**Copier** (⌘C) met les icônes sélectionnées dans le presse-papiers à la fois comme fichiers, en PNG et en SVG : colle-les dans le Finder, Figma, Keynote… Tu peux aussi copier seulement le **code SVG** (clic droit › Copier le code SVG), ou afficher le fichier dans le Finder.

### 🎨 Apparence et langues

- Apparence **Système** (suit macOS, y compris quand il bascule en cours de journée), **Clair** ou **Sombre**, avec un bouton soleil / lune dans l'en-tête pour basculer vite, sept thèmes de couleur (couleur d'accentuation de macOS par défaut) et choix de la police de l'interface.
- Interface en **français** et en **anglais**, barre des menus et notes de version des mises à jour comprises.
- **⌘,** ouvre les réglages ; la fenêtre retient sa taille et sa position.

## 📁 Ta bibliothèque

Au premier lancement, Glypho demande le dossier qui contiendra ta bibliothèque. Choisis un dossier vide pour en commencer une nouvelle, ou un dossier qui contient déjà une bibliothèque Glypho. Si le dossier contient déjà un sous-dossier `Icons` avec d'autres images, Glypho demande confirmation avant de les ajouter et de renommer leurs fichiers.

```
Mes icônes/
├── Icons/              ← tes fichiers d'icônes (noms aléatoires, comme 3f9c0a1b52d4.svg)
│   ├── 3f9c0a1b52d4.svg
│   ├── a81e07c4d9b6.png
│   └── …
└── .glypho/            ← les informations de Glypho (caché)
    ├── library.json
    ├── tags.json
    └── icons/<id>.json ← tags et métadonnées, un petit fichier par icône
```

> [!NOTE]
> Les fichiers ont des **noms aléatoires** pour que plusieurs icônes puissent porter le même nom. Le nom que tu vois dans Glypho est gardé dans le fichier d'informations de chaque icône. Les bibliothèques créées par une version précédente sont converties automatiquement à l'ouverture.

> [!TIP]
> **Mets la bibliothèque sur iCloud Drive** pour t'en servir sur plusieurs Mac. Chaque icône a son propre fichier d'informations : deux Mac qui modifient des icônes différentes ne touchent jamais le même fichier. Les changements faits sur un autre Mac (tags, noms, informations) sont repris quand tu reviens dans Glypho.

Les fichiers ajoutés au dossier `Icons` ou retirés depuis le Finder sont pris en compte quand tu reviens dans Glypho. Tu peux changer de dossier à tout moment (Fichier › Changer de dossier de bibliothèque…, ou Réglages › Bibliothèque).

## 🧩 Compatibilité

**macOS 14 (Sonoma) ou plus récent**, sur Mac Apple Silicon et Intel. Sous macOS 26, l'icône de l'app suit l'apparence claire ou sombre du Dock.

## 🔒 Confidentialité

Glypho ne collecte rien et n'envoie rien sur toi : pas de compte, pas de statistiques, pas de pistage. Les seules requêtes réseau sont la recherche d'une nouvelle version sur GitHub (désactivable dans Réglages › Mises à jour) et celles que tu déclenches : recherche en ligne (envoyée au service choisi), import depuis une adresse et téléchargement de favicons. Tes icônes restent dans le dossier que tu as choisi ; les réglages de Glypho sont dans `~/Library/Application Support/io.github.aervorn.glypho/` et son cache de vignettes dans `~/Library/Caches/io.github.aervorn.glypho/`.

## 📥 Installation

1. Télécharge `Glypho-x.y.z.dmg` depuis la [dernière version](https://github.com/Aervorn/MacOS_Glypho/releases/latest).
2. Ouvre-le et glisse **Glypho** sur le dossier **Applications**.
3. Lance Glypho depuis ton dossier Applications.

> [!WARNING]
> **Glypho n'est pas notarisé par Apple.** Il est signé avec le certificat personnel de l'auteur, pas avec un compte Apple Developer payant : macOS le bloque donc à la première ouverture. C'est normal, il suffit de l'autoriser une fois :
>
> 1. Ouvre Glypho : macOS indique qu'il ne peut pas le vérifier. Clique sur **OK**.
> 2. Ouvre **Réglages Système › Confidentialité et sécurité** et descends jusqu'à la section **Sécurité**.
> 3. À côté du message concernant Glypho, clique sur **Ouvrir quand même**, puis confirme avec ton mot de passe.
>
> Sous macOS 14 (Sonoma), tu peux aussi faire un clic droit sur l'app et choisir **Ouvrir**.
>
> Depuis le Terminal : `xattr -dr com.apple.quarantine /Applications/Glypho.app`
>
> Tu peux vérifier que le téléchargement est authentique en comparant son empreinte SHA-256 (`shasum -a 256 Glypho-x.y.z.dmg`) avec celle indiquée dans les notes de version.

## 🔄 Mises à jour

Glypho cherche une nouvelle version à chaque lancement, puis toutes les 24 heures. Aucune fenêtre ne s'ouvre toute seule : la ligne **Mises à jour**, en bas de la barre latérale, affiche un point et le numéro de la nouvelle version. Clique dessus pour lire les nouveautés **dans la langue que tu as choisie**, puis sur **Installer et relancer**.

Pour chercher toi-même, clique sur cette ligne, passe par le menu Glypho › **Rechercher les mises à jour…**, ou par **Rechercher maintenant** dans Réglages › Mises à jour, où tu peux aussi couper la recherche automatique.

> [!NOTE]
> Rien ne s'installe sans ton accord. Les mises à jour sont signées, et Glypho refuse tout fichier qui n'a pas été signé par l'auteur.

## ⌨️ Raccourcis clavier

| Raccourci | Action |
|---|---|
| ⌘O | Importer des icônes |
| ⌥⌘O | Rechercher des icônes en ligne |
| ⇧⌘O | Importer depuis une adresse |
| ⌘C / ⌘V | Copier les icônes sélectionnées / coller des icônes |
| ⌘E | Exporter la sélection |
| ⇧⌘E | Exporter en pack |
| ⌘F | Rechercher |
| ⌥⇧Espace | Recherche rapide, depuis n'importe quelle app (réglable) |
| ⌘A | Tout sélectionner |
| ⇧⌘N | Nouveau tag |
| ⌘+ / ⌘− | Vignettes plus grandes / plus petites |
| ⌃⌘S | Afficher ou masquer la barre latérale |
| ⌘, | Réglages |
| Espace | Coup d'œil |
| ↩ | Renommer |
| ⌫ | Mettre à la Corbeille |
| ← → ↑ ↓ | Se déplacer dans la grille (⇧ pour étendre la sélection) |
| ⌘-clic / ⇧-clic | Ajouter à la sélection / sélectionner une plage |

## 📝 Historique des versions

### 0.4.1
- Correction : dans la recherche en ligne, cliquer sur **Changer de clé** puis **Annuler** effaçait la clé de macOSicons. Elle est maintenant gardée tant que tu n'en enregistres pas une autre.
- Nouveau : un lien **Supprimer la clé** retire la clé de macOSicons de Glypho, après une confirmation.

### 0.4.0
- **Mises à jour** : Glypho cherche maintenant une nouvelle version à chaque lancement, puis toutes les 24 heures, même après une veille du Mac. Ton ancien choix pour la recherche automatique est gardé.
- **Mises à jour** : la ligne de la barre latérale montre l'avancement du téléchargement, et les Réglages affichent la date de la dernière recherche.
- Amélioration : **Rechercher les mises à jour…** est maintenant juste sous **À propos de Glypho** dans le menu.
- **Sécurité** : l'interface ne peut charger que son propre code et ne communique qu'avec l'app. Les aperçus de la recherche en ligne viennent toujours directement de leurs sites.

### 0.3.1
- Nouveau : dans les Réglages, l'**Apparence** et la **Langue** se choisissent d'un clic. Le premier choix s'appelle **Système** dans les deux : il suit macOS (français, sinon anglais pour la langue).
- Nouveau : choisir comme bibliothèque un dossier qui contient déjà des images dans `Icons` demande une **confirmation**, car leurs fichiers seraient renommés.
- Correction avec iCloud Drive : les tags, noms et informations modifiés sur un autre Mac pouvaient être écrasés. Ils sont maintenant repris au retour dans Glypho et avant chaque modification.
- Correction : le menu du clic droit et le glisser agissaient aussi sur des icônes sélectionnées dans une autre vue, donc invisibles ; elles pouvaient partir à la Corbeille avec les autres.
- Correction : un champ modifié dans l'inspecteur était perdu en cliquant directement sur une autre icône.
- Correction : **Optimiser la taille** ne touche plus aux PNG et WebP animés (ils perdaient leur animation) et garde le profil de couleur des images.
- Correction : une partie des variantes claires et sombres de **Dashboard Icons** ne pouvait pas être importée.
- Correction : les icônes copiées avec ⌘C et collées dans le Finder portent leur nom, et non plus un nom aléatoire.
- Correction : le texte des SVG disparaissait dans l'export en pack, et les photos prises en portrait s'affichaient couchées.
- Correction : Glypho pouvait se figer en revenant dans la fenêtre pendant un import, et la barre de progression rester affichée après la fin.
- Amélioration : les messages d'erreur des mises à jour sont traduits, les symboles des tags ont un nom en français, et les fenêtres fournies par macOS suivent la langue du Mac.
- Limite : certaines erreurs gardent entre parenthèses un détail technique en anglais.

### 0.3.0
- Un **look commun** avec mes autres apps (Navloom, Nuvora, Flux, Vestora) : mêmes boutons, fenêtres, boîte À propos, menus et couleurs.
- Les **Réglages** et le **pied de la barre latérale** suivent la même disposition que les autres apps.
- **Mises à jour** : la ligne de la barre latérale affiche un point quand une nouvelle version existe, et les **notes de version** s'affichent dans la langue de l'app.

### 0.2.1
- Correction de la perte des tags et des informations avec iCloud Drive : quand le fichier d'une icône n'était pas encore arrivé, ses tags, son nom et ses informations étaient effacés.
- Une icône supprimée dans le Finder puis remise en place retrouve ses tags et ses informations.

### 0.2.0
- Téléchargement des favicons d'un ou plusieurs sites (Fichier › Télécharger des favicons…, ou le nouveau bouton de l'en-tête).
- Nouvelle fonction **Optimiser la taille** (menu, bouton de l'en-tête et clic droit) : réduit les images trop grandes, recompresse les PNG et nettoie les SVG ; les originaux vont à la Corbeille.
- Barre de progression avec bouton Annuler pour les imports, les téléchargements de favicons et l'optimisation (importer un dossier de 250 icônes ne ressemble plus à un plantage).
- Les fichiers de la bibliothèque ont maintenant des noms aléatoires : plusieurs icônes peuvent porter le même nom, et le nom du fichier n'apparaît plus dans l'inspecteur. Les bibliothèques existantes sont converties à l'ouverture.
- Correction de la recherche de doublons, qui pouvait grouper des icônes sans rapport : empreinte plus fine et regroupement strict.
- Correction du cadre blanc autour de certaines icônes : meilleure détection des icônes qui ont leur propre fond, et plaque grise neutre et discrète à la place du quasi-blanc.
- Sélection des icônes en traçant un cadre sur la grille.
- Modification de l'auteur, de la licence, de la source, de la date de création et des notes de plusieurs icônes à la fois.

### 0.1.0
- Première version : bibliothèque dans le dossier de ton choix (iCloud Drive bienvenu), import par glisser-déposer de fichiers et de dossiers (SVG, PNG, ICO, ICNS, JPEG, GIF, WebP, BMP, TIFF) avec détection des doublons, tags multiples affichés comme des dossiers dans la barre latérale (réorganisables, avec sous-tags), statistiques de la collection, recherche instantanée, panneau de recherche rapide avec raccourci global et glisser vers Figma, Xcode ou le Finder (comme depuis la grille), collections intelligentes (recherches enregistrées), lecture des informations incluses dans les SVG, vectorisation optionnelle des images monochromes, aperçu sur fond damier / clair / sombre et Coup d'œil, métadonnées (auteur, licence, source, date, notes), export en SVG, PNG (16 à 1024 px), ICO et ICNS, français et anglais, apparence claire / sombre / automatique, mises à jour automatiques signées.

## 🛠️ Compiler depuis les sources

Prérequis : macOS 14 ou plus récent, [Rust](https://rustup.rs) (stable), Node.js et [pnpm](https://pnpm.io), et Xcode 26 pour compiler l'icône claire / sombre du Dock (avec un Xcode plus ancien, retire `icons/AppIcon.icon` de `bundle.icon` dans `src-tauri/tauri.conf.json`).

```bash
git clone https://github.com/Aervorn/MacOS_Glypho.git
cd MacOS_Glypho
pnpm install
pnpm tauri dev      # lance l'app en développement
```

`cargo test -p glypho-core` lance les tests du cœur Rust, `pnpm test` ceux de l'interface, et `pnpm check:i18n` vérifie que les deux langues ont les mêmes textes et que chaque erreur est traduite, `pnpm lint:css` que les styles utilisent les variables communes d'`aervorn-ui`. `pnpm tauri build` compile l'app ; aucun compte développeur Apple ni certificat n'est nécessaire.

```
crates/glypho-core/  cœur Rust sans Tauri : bibliothèque, formats, conversion et export
src-tauri/           coque Tauri : commandes, menus, vignettes, mises à jour, bundle
src/                 interface React (composants, langues fr / en)
Design/              icône de l'app (make_icon.py, calques Icon Composer) et fond du DMG
scripts/             make-dmg.sh (release), make-test-dmg.sh, setup-updater-key.sh, check-i18n.mjs
```

Pour fabriquer un DMG comme ceux publiés, `scripts/make-dmg.sh` compile l'app universelle, vérifie sa signature, puis crée l'image disque et `latest.json` (mises à jour Tauri). Il faut [create-dmg](https://github.com/create-dmg/create-dmg), un certificat de signature dont le nom est indiqué en haut du script, et la clé de mise à jour de Tauri (sa clé publique est dans `src-tauri/tauri.conf.json` ; pour signer avec ta propre clé, lance `scripts/setup-updater-key.sh` avec `TAURI_SIGNING_PRIVATE_KEY_PATH`).

## 🤝 Contribuer et signaler un problème

Les signalements de bugs, les idées et les pull requests sont les bienvenus !

- **Une icône qui s'importe ou s'exporte mal ?** [Ouvre une issue](https://github.com/Aervorn/MacOS_Glypho/issues/new) avec le fichier (si tu peux le partager), ta version de macOS, ce que tu attendais et ce qui s'est passé.
- **Une idée ?** Ouvre une issue pour en discuter d'abord.
- **Une pull request ?** Garde-la centrée sur un seul changement. Les textes de l'interface sont dans `src/locales/fr.json` et `src/locales/en.json` : tout nouveau texte doit exister dans les deux.

## ⚠️ Avertissement

Glypho est fourni **« tel quel », sans aucune garantie**. L'auteur ne peut être tenu responsable d'une perte de données ou de tout autre dommage. Utilisation à tes risques.

Les icônes que tu importes gardent leur propre licence : vérifie que tu as le droit de les utiliser et de les redistribuer. Les logos de marques restent la propriété de leurs détenteurs.

## 📄 Licence

Glypho est publié sous [licence MIT](LICENSE). Il s'appuie sur [resvg](https://github.com/linebender/resvg) pour le rendu des SVG et sur [image-rs](https://github.com/image-rs/image), [ico](https://github.com/mdsteele/rust-ico) et [icns](https://github.com/mdsteele/rust-icns) pour les formats bitmap, et sur [visioncortex](https://github.com/visioncortex/visioncortex) pour la vectorisation.
