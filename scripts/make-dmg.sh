#!/bin/bash
#
# Fabrique la release : dist/Glypho-<version>.dmg, prête à publier.
#   1. compile l'app universelle (Apple Silicon + Intel) et signe l'archive de mise à jour ;
#   2. la signe avec le certificat de développement local et vérifie la signature ;
#   3. crée le DMG avec sa fenêtre d'installation (fond, icônes placées, raccourci Applications) ;
#   4. prépare les notes de version (changelogs anglais et français des README + SHA-256) ;
#   5. écrit dist/latest.json (mises à jour Tauri), avec les notes dans les deux langues :
#      l'app n'affiche que celles de la langue choisie.
#
# Prérequis : brew install create-dmg, rustup, pnpm, le certificat « Aervorn Code Signing »
#             et la clé de mise à jour de Tauri (partagée avec Flux, Nuvora et Octopus :
#             ~/.tauri/flux-updater.key, et son mot de passe).
# Usage     : ./scripts/make-dmg.sh   (depuis n'importe où)
#
# Le projet reste compilable par n'importe qui sans certificat : la signature n'est ajoutée
# que par src-tauri/tauri.release.conf.json, utilisé uniquement ici.
#
# La première fois, macOS demande d'autoriser le Terminal à piloter le Finder :
# create-dmg s'en sert pour placer les icônes dans la fenêtre. Accepte.

set -euo pipefail
cd "$(dirname "$0")/.."

IDENTITY="Aervorn Code Signing"
TARGET="universal-apple-darwin"
BUNDLE="target/$TARGET/release/bundle/macos"
STAGE="build/dmg"
BACKGROUND="build/background.tiff"
UPDATER_KEY="${TAURI_SIGNING_PRIVATE_KEY_PATH:-$HOME/.tauri/flux-updater.key}"
REPO="Aervorn/MacOS_Glypho"

step() { printf '\n\033[1;33m▸ %s\033[0m\n' "$1"; }
fail() { printf '\n\033[1;31m✗ %s\033[0m\n' "$1" >&2; exit 1; }

command -v create-dmg >/dev/null || fail "create-dmg est introuvable. Installe-le avec : brew install create-dmg"
command -v pnpm >/dev/null || fail "pnpm est introuvable."
command -v rustup >/dev/null || fail "rustup est introuvable."
security find-identity -p codesigning | grep -q "$IDENTITY" \
    || fail "Certificat « $IDENTITY » introuvable dans le trousseau."
[ -f "$UPDATER_KEY" ] || fail "Clé de mise à jour introuvable ($UPDATER_KEY). Lance d'abord : ./scripts/setup-updater-key.sh"
grep -q "REMPLACER_PAR_LA_CLE_PUBLIQUE" src-tauri/tauri.conf.json \
    && fail "Clé publique absente de tauri.conf.json. Lance d'abord : ./scripts/setup-updater-key.sh"

# Mot de passe de la clé de mise à jour
if [ -z "${TAURI_SIGNING_PRIVATE_KEY_PASSWORD+x}" ]; then
    read -r -s -p "Mot de passe de la clé de mise à jour : " TAURI_SIGNING_PRIVATE_KEY_PASSWORD
    echo
fi
# Selon la version du CLI Tauri, la clé est lue dans l'une ou l'autre de ces variables
export TAURI_SIGNING_PRIVATE_KEY_PATH="$UPDATER_KEY"
export TAURI_SIGNING_PRIVATE_KEY="$(cat "$UPDATER_KEY")"
export TAURI_SIGNING_PRIVATE_KEY_PASSWORD

step "Cibles Rust (Apple Silicon + Intel)"
rustup target add aarch64-apple-darwin x86_64-apple-darwin

step "Dépendances"
pnpm install --frozen-lockfile

step "Vérifications (textes, tests)"
pnpm check:i18n
pnpm test
cargo test -p glypho-core --quiet

step "Compilation de l'app universelle (plusieurs minutes)"
rm -rf "$BUNDLE"
pnpm tauri build --target "$TARGET" --config src-tauri/tauri.release.conf.json

APP="$BUNDLE/Glypho.app"
[ -d "$APP" ] || fail "Glypho.app introuvable dans $BUNDLE."
VERSION=$(/usr/libexec/PlistBuddy -c "Print CFBundleShortVersionString" "$APP/Contents/Info.plist")
BIN="$APP/Contents/MacOS/$(/usr/libexec/PlistBuddy -c 'Print CFBundleExecutable' "$APP/Contents/Info.plist")"
echo "Glypho $VERSION"
echo "Architectures : $(lipo -archs "$BIN")"

step "Vérification de la signature"
codesign --verify --strict --deep "$APP" || fail "La signature de l'app est invalide."
REQUIREMENT=$(codesign -d -r- "$APP" 2>&1 | grep "designated" || true)
echo "$REQUIREMENT"
[[ "$REQUIREMENT" == *"certificate leaf"* ]] \
    || fail "L'app n'est pas signée avec le certificat (signature ad-hoc)."

UPDATE_TAR="$BUNDLE/Glypho.app.tar.gz"
[ -f "$UPDATE_TAR" ] && [ -f "$UPDATE_TAR.sig" ] \
    || fail "Archive de mise à jour absente (createUpdaterArtifacts) dans $BUNDLE."

step "Fond de la fenêtre (1x + Retina)"
mkdir -p build dist
tiffutil -cathidpicheck Design/dmg/background.png Design/dmg/background@2x.png -out "$BACKGROUND"

step "Création du DMG"
rm -rf "$STAGE"
mkdir -p "$STAGE"
ditto "$APP" "$STAGE/Glypho.app"
DMG="dist/Glypho-$VERSION.dmg"
rm -f "$DMG"

VOLICON=()
[ -f "$APP/Contents/Resources/icon.icns" ] && VOLICON=(--volicon "$APP/Contents/Resources/icon.icns")

# Fenêtre de 660 × 400 points de contenu (la hauteur inclut la barre de titre).
# Les positions des icônes correspondent à la flèche dessinée dans le fond.
create-dmg \
    --volname "Glypho $VERSION" \
    ${VOLICON[@]+"${VOLICON[@]}"} \
    --background "$BACKGROUND" \
    --window-pos 200 120 \
    --window-size 660 428 \
    --icon-size 128 \
    --text-size 13 \
    --icon "Glypho.app" 180 200 \
    --hide-extension "Glypho.app" \
    --app-drop-link 480 200 \
    "$DMG" "$STAGE"

step "Signature du DMG"
codesign --sign "$IDENTITY" "$DMG"
codesign --verify "$DMG"

step "Notes de version"
SHA=$(shasum -a 256 "$DMG" | cut -d' ' -f1)
NOTES="dist/Glypho-$VERSION-notes.md"
# Section « ### <version> » du changelog de chaque README
changelog() { awk -v v="### $VERSION" '$0 == v {on=1; next} on && /^##/ {exit} on' "$1"; }
CHANGES_EN=$(changelog README.md)
CHANGES_FR=$(changelog README.fr.md)
[ -n "$CHANGES_EN" ] || fail "Pas de section « ### $VERSION » dans le changelog de README.md."
[ -n "$CHANGES_FR" ] || fail "Pas de section « ### $VERSION » dans le changelog de README.fr.md."
cat > "$NOTES" <<NOTES_EOF
## What's new

$CHANGES_EN

<details>
<summary>🇫🇷 Nouveautés</summary>

$CHANGES_FR

</details>

## Installation

Download \`Glypho-$VERSION.dmg\` below, open it and drag **Glypho** onto **Applications**.

> [!WARNING]
> Glypho isn't notarized by Apple: the first time, macOS blocks it. Open **System Settings › Privacy & Security** and click **Open Anyway** next to the message about Glypho. Details in the [README](https://github.com/$REPO#-installation).

**SHA-256:** \`$SHA\`
NOTES_EOF
echo "$(pwd)/$NOTES"

step "Mises à jour Tauri (latest.json)"
UPDATE_ASSET="dist/Glypho-$VERSION.app.tar.gz"
cp "$UPDATE_TAR" "$UPDATE_ASSET"
CHANGES_EN="$CHANGES_EN" CHANGES_FR="$CHANGES_FR" python3 - "$VERSION" "$REPO" "$UPDATE_TAR.sig" <<'PY'
import json, os, sys, datetime
version, repo, sig_path = sys.argv[1:4]
signature = open(sig_path).read().strip()
# Les deux langues ; l'app affiche la section de la langue choisie (UpdateNotes, aervorn-ui)
notes = f"<!-- lang:en -->\n{os.environ['CHANGES_EN'].strip()}\n<!-- lang:fr -->\n{os.environ['CHANGES_FR'].strip()}\n"
url = f"https://github.com/{repo}/releases/download/v{version}/Glypho-{version}.app.tar.gz"
platform = {"signature": signature, "url": url}
latest = {
    "version": version,
    "notes": notes,
    "pub_date": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    # Le même binaire universel sert les deux architectures
    "platforms": {"darwin-aarch64": platform, "darwin-x86_64": platform},
}
with open("dist/latest.json", "w") as f:
    json.dump(latest, f, indent=2, ensure_ascii=False)
    f.write("\n")
PY
echo "$(pwd)/dist/latest.json"

step "Terminé"
echo "$(pwd)/$DMG"
echo "SHA-256 : $SHA"
echo
echo "Pour publier :"
echo "  gh release create v$VERSION \"$DMG\" \"$UPDATE_ASSET\" dist/latest.json --title \"Glypho $VERSION\" --notes-file \"$NOTES\""
