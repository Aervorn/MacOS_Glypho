// Vérifie que fr.json et en.json ont exactement les mêmes clés, et que chaque code d'erreur du Rust a sa traduction.
import { readdirSync, readFileSync } from "node:fs";

const load = (lang) => JSON.parse(readFileSync(new URL(`../src/locales/${lang}.json`, import.meta.url), "utf8"));
const keys = (obj, prefix = "") =>
  Object.entries(obj).flatMap(([k, v]) =>
    typeof v === "object" && v !== null ? keys(v, `${prefix}${k}.`) : [`${prefix}${k}`],
  );

const fr = new Set(keys(load("fr")));
const en = new Set(keys(load("en")));
const missingEn = [...fr].filter((k) => !en.has(k));
const missingFr = [...en].filter((k) => !fr.has(k));

if (missingEn.length || missingFr.length) {
  if (missingEn.length) console.error("Clés absentes de en.json :", missingEn.join(", "));
  if (missingFr.length) console.error("Clés absentes de fr.json :", missingFr.join(", "));
  process.exit(1);
}
console.log(`i18n OK : ${fr.size} clés dans chaque langue.`);

// Codes de `Error::code()` (cœur) et de `CmdError::new("<code>")` (coque) ↔ `errors.<code>`
const root = new URL("../", import.meta.url);
const rust = (path) => readFileSync(new URL(path, root), "utf8");
const codes = new Set([...rust("crates/glypho-core/src/error.rs").matchAll(/Error::\w+(?:\(_\))? => "(\w+)"/g)].map((m) => m[1]));
for (const file of readdirSync(new URL("src-tauri/src/", root))) {
  if (!file.endsWith(".rs")) continue;
  for (const m of rust(`src-tauri/src/${file}`).matchAll(/CmdError::new\("(\w+)"/g)) codes.add(m[1]);
}
const untranslated = [...codes].filter((c) => !fr.has(`errors.${c}`));
if (untranslated.length) {
  console.error("Codes d'erreur sans traduction :", untranslated.join(", "));
  process.exit(1);
}
console.log(`Erreurs OK : ${codes.size} codes traduits.`);
