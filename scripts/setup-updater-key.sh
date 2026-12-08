#!/bin/bash
#
# Inscrit dans src-tauri/tauri.conf.json la clé publique de la clé de mise à jour partagée par
# les apps Tauri (Flux, Nuvora, Octopus, Glypho) : ~/.tauri/flux-updater.key.
#
# Glypho est déjà configuré avec cette clé : ce script ne sert que si elle change, ou pour
# reconstruire la configuration. Il ne crée jamais de clé : une clé publiée ne doit plus changer,
# sinon les apps installées refusent les mises à jour suivantes.
#
# Usage : ./scripts/setup-updater-key.sh

set -euo pipefail
cd "$(dirname "$0")/.."

KEY="${TAURI_SIGNING_PRIVATE_KEY_PATH:-$HOME/.tauri/flux-updater.key}"
CONF="src-tauri/tauri.conf.json"

[ -f "$KEY.pub" ] || { echo "✗ $KEY.pub introuvable (clé partagée avec Flux)." >&2; exit 1; }

PUB=$(tr -d '\n' < "$KEY.pub")
python3 - "$CONF" "$PUB" <<'PY'
import json, sys
path, pub = sys.argv[1], sys.argv[2]
conf = json.load(open(path))
conf["plugins"]["updater"]["pubkey"] = pub
with open(path, "w") as f:
    json.dump(conf, f, indent=2, ensure_ascii=False)
    f.write("\n")
PY
echo "✓ Clé publique inscrite dans $CONF"
