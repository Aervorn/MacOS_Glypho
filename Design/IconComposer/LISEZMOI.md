# Calque pour Icon Composer

Calque de l'icône de Glypho pour Icon Composer (macOS 26), produit par `../make_icon.py`.
Canevas de 1024 × 1024 à pleine taille.

| Fichier | Contenu | Clair | Sombre |
|---|---|---|---|
| fond (pas de calque) | — | dégradé #2B2D42 → #0B0C14 | dégradé #191A24 → #030305 |
| `1-g.png` | Le G en tube, avec son relief et ses couleurs | inchangé | inchangé |

Le calque est un PNG : le relief est fait de centaines de traits superposés, qu'un moteur SVG autre que
celui du script pourrait rendre différemment. L'effet de verre et la translucidité sont désactivés pour
garder les couleurs telles quelles. Pas de coins arrondis ni d'ombre : macOS les ajoute lui-même.

## Dans l'app

L'icône utilisée est `src-tauri/icons/AppIcon.icon` (même calque, copié dans `Assets/`). Elle est
déclarée dans `bundle.icon` de `src-tauri/tauri.conf.json` ; Tauri la compile en `Assets.car` (Xcode 26
requis) et macOS 26 choisit la variante claire ou sombre tout seul. macOS 14 et 15 gardent l'icône
claire (`icon.icns`, produite par `pnpm tauri icon Design/icon.png`).

Pour modifier l'icône : changer `make_icon.py`, relancer `python3 Design/make_icon.py` depuis la
racine, puis `pnpm tauri icon Design/icon.png` (garder seulement 32x32, 128x128, 128x128@2x,
icon.icns et icon.png dans `src-tauri/icons/`).

Le pack d'icônes Trilium (`Trilium_Color-Icon-Packs/custom/glypho.svg`) reçoit une copie de
`../Glypho-icon-pack.svg`, la version allégée.
