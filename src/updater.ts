import { getIdentifier, getVersion } from "@tauri-apps/api/app";
import { relaunch } from "@tauri-apps/plugin-process";
import { check } from "@tauri-apps/plugin-updater";
import { createUpdater, pluginBackend } from "aervorn-ui";
import i18n from "./i18n";

let previousAuto: boolean | undefined;

/** Ancien réglage `autoCheckUpdates` (0.3.1 et avant), lu dans settings.json : à donner avant `updater.start()`. */
export const setPreviousAuto = (auto: unknown) => {
  previousAuto = typeof auto === "boolean" ? auto : undefined;
};

/** Mises à jour : logique, textes et interface viennent d'aervorn-ui, comme dans les autres apps. */
export const updater = createUpdater({
  name: "Glypho",
  backend: pluginBackend(check, relaunch),
  version: getVersion,
  identifier: getIdentifier,
  dev: import.meta.env.DEV,
  language: () => i18n.language,
  previousAuto: () => previousAuto,
});
