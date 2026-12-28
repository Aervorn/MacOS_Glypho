import { invoke } from "@tauri-apps/api/core";
import type { Appearance, Theme } from "./theme";
import { DEFAULT_PACK, type PackChoices } from "./components/PackDialog";

// --- Données de la bibliothèque (voir crates/glypho-core/src/model.rs) ---

export type Format = "svg" | "png" | "jpeg" | "gif" | "webp" | "bmp" | "tiff" | "ico" | "icns";

export interface FileInfo {
  format: Format | null;
  width: number;
  height: number;
  sizes: number[];
  bytes: number;
  modifiedMs: number;
  sha256: string;
  /** Part des pixels visibles très sombres / très clairs (absente pendant la première ouverture) */
  /** `framed` : l'icône a son propre fond, sans besoin d'un fond de contraste */
  tone?: { dark: number; light: number; framed?: boolean };
}

export interface Icon {
  id: string;
  file: string;
  name: string;
  tags: string[];
  favorite: boolean;
  author: string;
  license: string;
  source: string;
  notes: string;
  created: string;
  imported: string;
  info: FileInfo;
}

export interface Tag {
  id: string;
  name: string;
  color: string;
  /** `emoji:🎨`, `lucide:<Nom>` ou `icon:<id>` ; absent : l'étiquette de couleur */
  symbol?: string;
  /** Tag parent (sous-catégorie) ; absent : premier niveau */
  parent?: string;
}

/** Collection intelligente : une recherche enregistrée, dans une vue de la barre latérale. */
export interface SavedSearch {
  id: string;
  name: string;
  query: string;
  view: "all" | "favorites" | "recent" | "untagged" | "tag" | "format";
  /** Identifiant du tag ou groupe de formats, selon `view` */
  value?: string;
}

export interface Snapshot {
  root: string;
  icons: Icon[];
  tags: Tag[];
  searches: SavedSearch[];
}

export interface ImportReport {
  added: string[];
  duplicates: string[];
  /** (nom du fichier ou adresse, code d'erreur) */
  failed: [string, string][];
  /** Import arrêté avant la fin (bouton « Annuler ») */
  cancelled: boolean;
}

/** Résultat d'une recherche en ligne (`glypho_core::online::OnlineIcon`) */
export interface OnlineIcon {
  id: string;
  name: string;
  preview: string;
  download: string;
  light: string | null;
  dark: string | null;
  author: string;
  license: string;
  page: string;
  monochrome: boolean;
}

/** Fichier choisi dans une recherche en ligne, à importer */
export interface OnlinePick {
  url: string;
  name: string;
  author: string;
  license: string;
  page: string;
}

/** Avancement d'une tâche longue (événement « progress » de Rust) */
export interface Progress {
  task: "import" | "favicons" | "optimize";
  /** « download » : téléchargement ; « import » : analyse et copie dans la bibliothèque */
  phase: "download" | "import";
  done: number;
  total: number;
  name: string;
}

/** Bilan d'une optimisation de taille (`glypho_core::model::OptimizeReport`) */
export interface OptimizeReport {
  optimized: string[];
  unchanged: number;
  /** Octets gagnés en tout */
  saved: number;
  failed: [string, string][];
  cancelled: boolean;
}

export interface OptimizeResult {
  report: OptimizeReport;
  snapshot: Snapshot;
}

export interface ImportResult {
  report: ImportReport;
  snapshot: Snapshot;
  /** Icônes importées qui ressemblent à d'autres : proposées à la fusion */
  similar: DuplicateGroup[];
}

/** Icônes identiques ou presque, et celle que Glypho propose de garder */
export interface DuplicateGroup {
  ids: string[];
  keep: string;
}

export type XcassetsMode = "vector" | "png";
export type ReactFlavor = "tsxCurrentColor" | "tsx" | "jsx";

/** `glypho_core::pack::PackOptions` */
export interface PackOptions {
  name: string;
  sprite: boolean;
  xcassets: XcassetsMode | null;
  xcassetsSize: number;
  react: ReactFlavor | null;
}

export interface PackReport {
  folder: string;
  files: number;
  failed: [string, string][];
}

export interface MetaPatch {
  author?: string;
  license?: string;
  source?: string;
  notes?: string;
  created?: string;
  favorite?: boolean;
}

export interface ExportOptions {
  svg: boolean;
  pngSizes: number[];
  ico: boolean;
  icns: boolean;
  /** SVG d'une image monochrome : la tracer au lieu de l'intégrer */
  vectorize: boolean;
}

export interface ExportReport {
  files: number;
  /** Images demandées en tracé mais intégrées (pas monochromes) */
  notVectorized: string[];
  failed: [string, string][];
}

// --- Réglages ---

export type SortKey = "name" | "imported" | "format" | "size";
export type PreviewBg = "checker" | "light" | "dark";

/** Réglages de l'interface, enregistrés par Rust tels quels (settings.json). */
export interface Prefs {
  appearance: Appearance;
  /** Thème de couleur (ceux de Nuvora). */
  theme: Theme;
  /** Police de l'interface ; vide : celle de macOS. */
  uiFont: string;
  thumbSize: number;
  sort: SortKey;
  sortDesc: boolean;
  previewBg: PreviewBg;
  showInspector: boolean;
  showSidebar: boolean;
  /** Sections « Tags » et « Formats » de la barre latérale repliées */
  tagsCollapsed: boolean;
  formatsCollapsed: boolean;
  searchesCollapsed: boolean;
  /** Tags dont les sous-tags sont masqués */
  collapsedTags: string[];
  /** Fond de contraste sous les icônes qui se confondraient avec l'apparence */
  thumbContrast: boolean;
  /** Dernière source de la recherche en ligne */
  onlineSource: "macosicons" | "selfhst" | "dashboard" | "iconify" | "url";
  /** Clé personnelle de l'API de macOSicons.com */
  macosiconsKey: string;
  /** Derniers choix de l'export en pack */
  pack: PackChoices;
  autoCheckUpdates: boolean;
  export: ExportOptions;
}

export const DEFAULT_PREFS: Prefs = {
  appearance: "system",
  theme: "system",
  uiFont: "",
  thumbSize: 96,
  sort: "imported",
  sortDesc: true,
  previewBg: "checker",
  showInspector: true,
  showSidebar: true,
  tagsCollapsed: false,
  formatsCollapsed: false,
  searchesCollapsed: false,
  collapsedTags: [],
  thumbContrast: true,
  onlineSource: "selfhst",
  macosiconsKey: "",
  pack: DEFAULT_PACK,
  autoCheckUpdates: true,
  export: { svg: false, pngSizes: [256], ico: false, icns: false, vectorize: false },
};

export interface Settings {
  libraryPath: string | null;
  language: string | null;
  prefs: Partial<Prefs> | null;
}

/** Format du fichier remis depuis la recherche rapide (`glypho_core::handoff::HandoffFormat`) */
export type HandoffFormat = "original" | "svg" | "png" | "ico" | "icns";

export interface QuickStatus {
  enabled: boolean;
  shortcut: string;
  keyLabel: string;
  /** Message technique si macOS a refusé le raccourci */
  error: string | null;
}

export interface AppInfo {
  name: string;
  version: string;
}

export interface UpdateInfo {
  version: string;
  notes: string;
}

/** Erreur renvoyée par Rust : `code` est traduit (errors.<code>), `message` est technique. */
export interface CmdError {
  code: string;
  message: string;
}

export const isCmdError = (e: unknown): e is CmdError =>
  typeof e === "object" && e !== null && "code" in e && typeof (e as CmdError).code === "string";

/** Adresse de l'image d'une icône. `size` : PNG carré de cette taille ; sinon le fichier lui-même
 * quand la WebView sait l'afficher. `v` change avec le fichier (cache du navigateur). */
export function iconUrl(icon: Icon, size?: number): string {
  const query = `v=${icon.info.modifiedMs}${size ? `&s=${size}` : ""}`;
  return `glypho://localhost/${encodeURIComponent(icon.id)}?${query}`;
}

/** Pas de recherche de mise à jour en développement : l'app lancée par `tauri dev` ne doit pas se faire remplacer par la release. */
export const updatesEnabled = !import.meta.env.DEV;

export const api = {
  appInfo: () => invoke<AppInfo>("app_info"),
  settings: () => invoke<Settings>("get_settings"),
  savePrefs: (prefs: Prefs) => invoke<void>("save_prefs", { prefs }),
  openUrl: (url: string) => invoke<void>("open_url", { url }),
  fontFamilies: () => invoke<string[]>("font_families"),

  /** `confirmed` : accepte que les images déjà dans `Icons/` soient renommées (sinon, erreur `existingImages`) */
  openLibrary: (path: string, confirmed = false) => invoke<Snapshot>("open_library", { path, confirmed }),
  librarySnapshot: () => invoke<Snapshot | null>("library_snapshot"),
  rescan: () => invoke<Snapshot | null>("rescan_library"),
  importIcons: (paths: string[], tags: string[]) => invoke<ImportResult>("import_icons", { paths, tags }),
  importFavicons: (sites: string[], tags: string[]) => invoke<ImportResult>("import_favicons", { sites, tags }),
  cancelTask: () => invoke<void>("cancel_task"),
  importUrls: (urls: string[], tags: string[]) => invoke<ImportResult>("import_urls", { urls, tags }),
  onlineSearch: (source: string, query: string, key: string) => invoke<OnlineIcon[]>("online_search", { source, query, key }),
  importOnline: (picks: OnlinePick[], tags: string[]) => invoke<ImportResult>("import_online", { picks, tags }),
  /** Colle le presse-papiers (fichiers, images, SVG, adresses) ; `name` : nom d'une image collée sans nom */
  pasteIcons: (tags: string[], name: string) => invoke<ImportResult>("paste_icons", { tags, name }),
  copyIcons: (ids: string[]) => invoke<number>("copy_icons", { ids }),
  clipboardText: () => invoke<string>("clipboard_text"),
  setClipboardText: (text: string) => invoke<void>("set_clipboard_text", { text }),
  renameIcon: (id: string, name: string) => invoke<Icon>("rename_icon", { id, name }),
  deleteIcons: (ids: string[]) => invoke<Snapshot>("delete_icons", { ids }),
  updateMeta: (id: string, patch: MetaPatch) => invoke<Icon>("update_icon_meta", { id, patch }),
  /** Mêmes propriétés pour plusieurs icônes (éditeur de masse) */
  updateMetaMany: (ids: string[], patch: MetaPatch) => invoke<Snapshot>("update_icons_meta", { ids, patch }),
  optimize: (ids: string[], maxSide: number) => invoke<OptimizeResult>("optimize_icons", { ids, maxSide }),
  setTag: (ids: string[], tag: string, on: boolean) => invoke<Snapshot>("set_icon_tag", { ids, tag, on }),
  createTag: (name: string, color: string, symbol: string, parent?: string) => invoke<Snapshot>("create_tag", { name, color, symbol, parent: parent ?? null }),
  updateTag: (id: string, patch: { name?: string; color?: string; symbol?: string }) => invoke<Snapshot>("update_tag", { id, ...patch }),
  deleteTag: (id: string) => invoke<Snapshot>("delete_tag", { id }),
  /** Range un tag sous `parent` (`null` : premier niveau), avant `before` (`null` : à la fin) */
  moveTag: (id: string, parent: string | null, before: string | null) => invoke<Snapshot>("move_tag", { id, parent, before }),
  createSearch: (name: string, query: string, view: SavedSearch["view"], value: string) => invoke<Snapshot>("create_search", { name, query, view, value }),
  updateSearch: (id: string, name: string, query: string) => invoke<Snapshot>("update_search", { id, name, query }),
  deleteSearch: (id: string) => invoke<Snapshot>("delete_search", { id }),
  /** Copie les fichiers à glisser hors de la fenêtre ; renvoie leurs chemins */
  prepareDrag: (ids: string[]) => invoke<string[]>("prepare_drag", { ids }),
  /** `false` : la souris a été relâchée avant le début du glisser */
  startDrag: (id: string, paths: string[]) => invoke<boolean>("start_drag", { id, paths }),
  svgText: (id: string) => invoke<string>("icon_svg_text", { id }),
  reveal: (id?: string) => invoke<void>("reveal_in_finder", { id: id ?? null }),
  /** Montre un fichier ou un dossier créé par Glypho (pack exporté) dans le Finder */
  revealPath: (path: string) => invoke<void>("reveal_path", { path }),
  exportIcons: (ids: string[], options: ExportOptions, dest: string) => invoke<ExportReport>("export_icons", { ids, options, dest }),

  findDuplicates: () => invoke<DuplicateGroup[]>("find_duplicates"),
  mergeDuplicates: (keep: string, others: string[]) => invoke<Snapshot>("merge_duplicates", { keep, others }),
  keepApart: (ids: string[]) => invoke<void>("keep_apart", { ids }),
  exportPack: (ids: string[], options: PackOptions, dest: string) => invoke<PackReport>("export_pack", { ids, options, dest }),

  quickStatus: () => invoke<QuickStatus>("quick_status"),
  setQuick: (enabled: boolean, shortcut: string, keyLabel: string) => invoke<QuickStatus>("set_quick", { enabled, shortcut, keyLabel }),
  quickSuspend: (suspended: boolean) => invoke<void>("quick_suspend", { suspended }),
  quickSnapshot: () => invoke<Snapshot | null>("quick_snapshot"),
  quickHide: () => invoke<void>("quick_hide"),
  quickOpen: (id?: string) => invoke<void>("quick_open", { id: id ?? null }),
  /** Prépare la copie d'une icône au format voulu ; renvoie son chemin */
  quickPrepare: (id: string, format: HandoffFormat, pngSize: number) => invoke<string>("quick_prepare", { id, format, pngSize }),
  quickDrag: (id: string, path: string) => invoke<void>("quick_drag", { id, path }),
  quickCopy: (path: string) => invoke<void>("quick_copy", { path }),

  checkUpdate: () => invoke<UpdateInfo | null>("check_update"),
  installUpdate: () => invoke<void>("install_update"),
};
