import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import { Toaster, showToast } from "aervorn-ui";
import { Copy, CornerLeftUp, Download, Eye, FolderPlus, FolderSearch, Minimize2, Package, Palette, Pencil, Plus, Star, TagIcon, Trash2 } from "lucide-react";
import { api, updatesEnabled, DEFAULT_PREFS, isCmdError, type AppInfo, type ExportOptions, type Icon, type DuplicateGroup, type ImportResult, type MetaPatch, type PackOptions, type Prefs, type Progress, type SavedSearch, type Snapshot, type Tag, type UpdateInfo } from "./api";
import { errorMessage } from "./errors";
import { countViews, formatBytes, sameView, searchView, visibleIcons, type View } from "./library";
import { applyTheme, migrateTheme } from "./theme";
import { initialLangChoice, setLang, type LangChoice } from "./i18n";
import { tagRows, tagScope, type TagDrop } from "./tags";
import Sidebar, { type Screen } from "./components/Sidebar";
import StatsScreen from "./components/StatsScreen";
import Toolbar, { THUMB_MAX, THUMB_MIN } from "./components/Toolbar";
import IconGrid from "./components/IconGrid";
import Inspector from "./components/Inspector";
import Welcome from "./components/Welcome";
import ContextMenu, { type MenuItem } from "./components/ContextMenu";
import { ConfirmDialog, InfoDialog, PromptDialog, SearchDialog, TagDialog } from "./components/Dialogs";
import OptimizeDialog from "./components/OptimizeDialog";
import FaviconDialog from "./components/FaviconDialog";
import ProgressOverlay from "./components/ProgressOverlay";
import OnlineDialog, { type OnlineSource } from "./components/OnlineDialog";
import DuplicatesDialog from "./components/DuplicatesDialog";
import PackDialog, { DEFAULT_PACK, type PackChoices } from "./components/PackDialog";
import TagSymbol from "./components/TagSymbol";
import ExportDialog from "./components/ExportDialog";
import SettingsScreen from "./components/SettingsScreen";
import AboutDialog, { REPOSITORY } from "./components/AboutDialog";
import UpdateDialog from "./components/UpdateDialog";
import PreviewOverlay from "./components/PreviewOverlay";
import styles from "./App.module.css";

const IMPORT_EXTENSIONS = ["svg", "png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff", "ico", "icns"];

type Prompt =
  | { kind: "rename"; icon: Icon }
  | { kind: "newTag"; forIds: string[]; parent?: Tag }
  | { kind: "editTag"; tag: Tag }
  | { kind: "delete"; ids: string[] }
  | { kind: "deleteTag"; tag: Tag }
  | { kind: "saveSearch"; query: string; view: View }
  | { kind: "editSearch"; search: SavedSearch }
  | { kind: "deleteSearch"; search: SavedSearch }
  | { kind: "info"; title: string; message: string }
  | { kind: "existingImages"; path: string; count: number }
  | { kind: "online"; source: OnlineSource }
  | { kind: "favicons" }
  | { kind: "optimize"; ids: string[]; everything: boolean }
  | { kind: "duplicates"; groups: DuplicateGroup[]; afterImport: boolean }
  | { kind: "pack"; ids: string[]; name: string };

/** Glisser d'icônes vers un tag ou les favoris de la barre latérale (suivi à la souris : le
 * glisser-déposer HTML est réservé aux fichiers venus du Finder). */
type Drag = { ids: string[]; startX: number; startY: number; x: number; y: number; active: boolean; icon: Icon };

const isTyping = () => {
  const el = document.activeElement as HTMLElement | null;
  return !!el && (el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.isContentEditable);
};

export default function App() {
  const { t, i18n } = useTranslation();
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [prefs, setPrefs] = useState<Prefs>(DEFAULT_PREFS);
  const [ready, setReady] = useState(false);
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [missingPath, setMissingPath] = useState<string | null>(null);
  const [libraryError, setLibraryError] = useState<string | null>(null);

  const [view, setView] = useState<View>({ kind: "all" });
  const [query, setQuery] = useState("");
  const [selection, setSelection] = useState<Set<string>>(new Set());
  const anchor = useRef<string | null>(null);

  const [menu, setMenu] = useState<{ x: number; y: number; items: MenuItem[] } | null>(null);
  const [prompt, setPrompt] = useState<Prompt | null>(null);
  const [exportIds, setExportIds] = useState<string[] | null>(null);
  const [exporting, setExporting] = useState(false);
  /** Réglages ou statistiques, à la place de la grille */
  const [screen, setScreen] = useState<Screen>(null);
  const [language, setLanguage] = useState<LangChoice>(initialLangChoice);
  const [showAbout, setShowAbout] = useState(false);
  const [update, setUpdate] = useState<UpdateInfo | null>(null);
  // La fenêtre de mise à jour ne s'ouvre que sur demande ; au lancement, seule la barre latérale l'indique.
  const [updateOpen, setUpdateOpen] = useState(false);
  const [upToDate, setUpToDate] = useState(false);
  const [preview, setPreview] = useState<string | null>(null);
  const [dropping, setDropping] = useState(false);
  /** Tâche longue en cours (import, favicons, optimisation) : barre de progression plein écran */
  const [progress, setProgress] = useState<Progress | null>(null);
  const [cancelling, setCancelling] = useState(false);
  const [drag, setDrag] = useState<Drag | null>(null);
  const search = useRef<HTMLInputElement>(null);

  const errorText = useCallback((e: unknown) => errorMessage(e, t), [t]);

  const notify = showToast;

  // --- Démarrage : réglages, bibliothèque, mise à jour ---
  useEffect(() => {
    (async () => {
      try {
        const s = await api.settings();
        const saved = (s.prefs ?? {}) as Partial<Prefs> & { accent?: string };
        const loaded: Prefs = {
          ...DEFAULT_PREFS,
          ...saved,
          // La « couleur d'accent » de la version 0.1 devient un thème de couleur
          theme: migrateTheme(saved.theme, saved.accent),
          export: { ...DEFAULT_PREFS.export, ...(saved.export ?? {}) },
          pack: { ...DEFAULT_PACK, ...(saved.pack ?? {}) },
        };
        setPrefs(loaded);
        applyTheme(loaded);
        // Pas de langue enregistrée : celle du Mac
        const choice: LangChoice = s.language === "fr" || s.language === "en" ? s.language : "system";
        setLanguage(choice);
        setLang(choice, false);
      } catch {
        /* hors Tauri : réglages par défaut */
      }
      api.appInfo().then(setInfo).catch(() => undefined);
      try {
        setSnapshot(await api.librarySnapshot());
      } catch (e) {
        if (isCmdError(e) && e.code === "missingLibrary") setMissingPath(e.message);
        else setLibraryError(errorText(e));
      }
      setReady(true);
    })();
    // une seule fois au lancement
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const prefsRef = useRef(prefs);
  prefsRef.current = prefs;
  const updatePrefs = useCallback((patch: Partial<Prefs>) => {
    const next = { ...prefsRef.current, ...patch };
    setPrefs(next);
    if ("appearance" in patch || "theme" in patch || "uiFont" in patch) applyTheme(next);
    api.savePrefs(next).catch(() => undefined);
  }, []);

  useEffect(() => {
    if (!ready || !prefs.autoCheckUpdates) return;
    const timer = window.setTimeout(() => {
      if (updatesEnabled) api.checkUpdate().then((u) => { setUpdate(u); setUpToDate(!u); }).catch(() => undefined); // silencieux : pas de réseau
    }, 4000);
    return () => window.clearTimeout(timer);
    // vérification au lancement seulement
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [ready]);

  // Fichiers ajoutés ou supprimés dans le Finder : relus quand la fenêtre revient au premier plan
  useEffect(() => {
    const onFocus = () => {
      if (!snapshot) return;
      api.rescan().then((s) => s && setSnapshot(s)).catch(() => undefined);
    };
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, [snapshot]);

  // --- Données affichées ---
  const icons = snapshot?.icons ?? [];
  const tags = snapshot?.tags ?? [];
  const searches = snapshot?.searches ?? [];
  const visible = useMemo(() => visibleIcons(icons, tags, view, query, prefs.sort, prefs.sortDesc, searches), [icons, tags, view, query, prefs.sort, prefs.sortDesc, searches]);
  const counts = useMemo(() => countViews(icons, tags, searches), [icons, tags, searches]);
  const selected = useMemo(() => visible.filter((i) => selection.has(i.id)), [visible, selection]);
  const byId = useMemo(() => new Map(icons.map((i) => [i.id, i])), [icons]);

  // La vue d'un tag ou d'une collection supprimés revient à « Toutes »
  useEffect(() => {
    if ((view.kind === "tag" && !tags.some((tag) => tag.id === view.id)) || (view.kind === "smart" && !searches.some((s) => s.id === view.id))) setView({ kind: "all" });
  }, [tags, searches, view]);

  const viewTitle = (() => {
    switch (view.kind) {
      case "all":
        return t("sidebar.all");
      case "favorites":
        return t("sidebar.favorites");
      case "recent":
        return t("sidebar.recent");
      case "untagged":
        return t("sidebar.untagged");
      case "tag":
        return tags.find((tag) => tag.id === view.id)?.name ?? "";
      case "format":
        return t(`sidebar.format_${view.group}`);
      case "smart":
        return searches.find((s) => s.id === view.id)?.name ?? "";
    }
  })();

  const replaceIcon = (icon: Icon) => setSnapshot((s) => (s ? { ...s, icons: s.icons.map((i) => (i.id === icon.id ? icon : i)) } : s));

  /** Relit l'état de la bibliothèque : après un échec, une partie du travail a pu être faite */
  const refresh = () => void api.librarySnapshot().then((s) => s && setSnapshot(s)).catch(() => undefined);

  const run = async <T,>(work: Promise<T>): Promise<T | undefined> => {
    try {
      return await work;
    } catch (e) {
      if (snapshot) refresh();
      setPrompt({ kind: "info", title: t("errors.title"), message: errorText(e) });
      return undefined;
    }
  };

  // --- Bibliothèque ---
  const chooseLibrary = async () => {
    const path = await open({ directory: true, multiple: false, canCreateDirectories: true, title: t("welcome.choose") }).catch(() => null);
    if (typeof path === "string") await openLibrary(path);
  };

  const openLibrary = async (path: string, confirmed = false) => {
    try {
      const s = await api.openLibrary(path, confirmed);
      setSnapshot(s);
      setMissingPath(null);
      setLibraryError(null);
      setView({ kind: "all" });
      setSelection(new Set());
      setScreen(null);
    } catch (e) {
      // Le dossier a déjà des images dans Icons (un projet ?) : les renommer se demande
      if (isCmdError(e) && e.code === "existingImages") setPrompt({ kind: "existingImages", path, count: Number(e.message) });
      // Une bibliothèque est déjà ouverte : elle le reste, l'écran d'accueil (qui montre l'erreur) n'apparaît pas
      else if (snapshot) setPrompt({ kind: "info", title: t("errors.title"), message: errorText(e) });
      else setLibraryError(errorText(e));
    }
  };

  /** Tags donnés aux icônes importées : celui de la vue affichée */
  const importTags = () => (view.kind === "tag" ? [view.id] : []);

  /** Doublons à proposer quand la fenêtre du bilan d'import sera fermée */
  const pendingDuplicates = useRef<DuplicateGroup[] | null>(null);

  /** Bilan d'un import (fichiers, adresses ou presse-papiers) : un message, ou une fenêtre s'il y a des échecs. */
  const showImport = ({ report, snapshot: s, similar }: ImportResult) => {
    setSnapshot(s);
    if (report.added.length) {
      setSelection(new Set(report.added));
      anchor.current = report.added[0];
      document.querySelector(`[data-icon-id="${CSS.escape(report.added[0])}"]`)?.scrollIntoView({ block: "nearest" });
    }
    const lines = [
      report.added.length ? t("import.done", { count: report.added.length }) : t("import.none"),
      report.duplicates.length ? t("import.duplicates", { count: report.duplicates.length }) : "",
      report.cancelled ? t("import.cancelled") : "",
    ].filter(Boolean);
    if (report.failed.length) {
      lines.push("", t("import.failedList"), ...report.failed.map(([name, code]) => `• ${name} — ${failureText(code)}`));
      setPrompt({ kind: "info", title: t("import.title"), message: lines.join("\n") });
      // Les doublons viendront après le bilan
      pendingDuplicates.current = similar.length ? similar : null;
    } else {
      notify(lines.join(" "));
      if (similar.length) setPrompt({ kind: "duplicates", groups: similar, afterImport: true });
    }
  };

  /** Raison d'un échec d'import (code renvoyé par Rust, `httpStatus:404` pour une erreur HTTP). */
  const failureText = (code: string) => {
    if (code.startsWith("httpStatus:")) return t("errors.httpStatus", { status: code.slice(11) });
    if (code === "io") return t("errors.fileAccess");
    // Codes propres au téléchargement ; le reste (format inconnu, image abîmée…) a la même explication
    return ["network", "webPage", "tooLarge", "noFavicon", "badImage"].includes(code) ? t(`errors.${code}`) : t("errors.unreadable");
  };

  /** Une tâche longue est en cours. Une seule à la fois ; un avancement arrivé après la fin est ignoré. */
  const busy = useRef(false);

  /** Suit une tâche longue : la barre de progression s'affiche tout de suite, et disparaît à la fin (réussie ou non).
   * `undefined` si une autre est déjà en cours. */
  const tracked = async <T,>(task: Progress["task"], start: () => Promise<T>): Promise<T | undefined> => {
    if (busy.current) return undefined;
    busy.current = true;
    setCancelling(false);
    setProgress({ task, phase: "download", done: 0, total: 0, name: "" });
    try {
      return await start();
    } finally {
      busy.current = false;
      setProgress(null);
      setCancelling(false);
    }
  };

  const cancelTask = () => {
    setCancelling(true);
    void api.cancelTask().catch(() => undefined);
  };

  const importPaths = async (paths: string[]) => {
    if (!snapshot || paths.length === 0) return;
    const result = await run(tracked("import", () => api.importIcons(paths, importTags())));
    if (result) showImport(result);
  };

  /** Import depuis la fenêtre « Rechercher en ligne » : `true` si elle peut se fermer */
  const importFrom = async (start: () => Promise<ImportResult>) => {
    const result = await run(tracked("import", start));
    if (!result) return false;
    setPrompt(null);
    showImport(result);
    return true;
  };

  // --- Collections intelligentes ---
  const askSaveSearch = () => {
    const typed = query.trim();
    if (!typed) {
      notify(t("toast.typeSearch"));
      return;
    }
    // Depuis une collection, la nouvelle ajoute les mots tapés à la sienne
    const current = view.kind === "smart" ? searches.find((s) => s.id === view.id) : undefined;
    setScreen(null);
    setPrompt(current ? { kind: "saveSearch", query: `${current.query} ${typed}`.trim(), view: searchView(current) } : { kind: "saveSearch", query: typed, view });
  };

  const saveSearch = async (name: string, saved: string, from: View) => {
    const kind = from.kind === "smart" ? "all" : from.kind;
    const value = from.kind === "tag" ? from.id : from.kind === "format" ? from.group : "";
    const s = await run(api.createSearch(name, saved, kind, value));
    if (!s) return;
    setSnapshot(s);
    updatePrefs({ searchesCollapsed: false });
    const created = s.searches[s.searches.length - 1];
    if (created) {
      setView({ kind: "smart", id: created.id });
      setQuery("");
    }
  };

  const searchMenu = (search: SavedSearch, x: number, y: number) =>
    setMenu({
      x,
      y,
      items: [
        { label: t("menu.editSearch"), icon: <Pencil size={16} />, onClick: () => setPrompt({ kind: "editSearch", search }) },
        "separator",
        { label: t("menu.deleteSearch"), icon: <Trash2 size={16} />, danger: true, onClick: () => setPrompt({ kind: "deleteSearch", search }) },
      ],
    });

  // --- Doublons et export en pack ---
  const findDuplicates = async () => {
    const groups = await run(api.findDuplicates());
    if (!groups) return;
    if (groups.length) setPrompt({ kind: "duplicates", groups, afterImport: false });
    else notify(t("duplicates.none"));
  };

  /** Pack des icônes données ; le nom proposé est celui de la vue (tag…) */
  const openPack = (ids: string[]) => {
    if (!ids.length) return;
    setPrompt({ kind: "pack", ids, name: view.kind === "all" ? "Glypho" : viewTitle });
  };

  const [packing, setPacking] = useState(false);
  const doPack = async (ids: string[], options: PackOptions, choices: PackChoices) => {
    const dest = await open({ directory: true, multiple: false, canCreateDirectories: true, title: t("pack.destination") }).catch(() => null);
    if (typeof dest !== "string") return;
    updatePrefs({ pack: choices });
    setPacking(true);
    const report = await run(api.exportPack(ids, options, dest));
    setPacking(false);
    if (!report) return;
    const folder = report.folder.split("/").pop() ?? "";
    if (report.failed.length) {
      setPrompt({
        kind: "info",
        title: t("pack.label"),
        message: [t("pack.done", { folder, count: report.files }), "", t("import.failedList"), ...report.failed.map(([name]) => `• ${name}`)].join("\n"),
      });
    } else {
      setPrompt(null);
      notify(t("pack.done", { folder, count: report.files }));
    }
    void api.revealPath(report.folder).catch(() => undefined);
  };

  // --- Presse-papiers (menus Couper / Copier / Coller de Glypho) ---
  /** Champ de texte en cours de saisie, s'il y en a un */
  const textField = () => {
    const el = document.activeElement;
    return el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement ? el : null;
  };

  const clipboardCommand = async (command: "cut" | "copy" | "paste") => {
    const field = textField();
    if (field) {
      // Dans un champ : le texte, comme partout sur le Mac
      if (command === "paste") {
        const text = await api.clipboardText().catch(() => "");
        if (text) document.execCommand("insertText", false, text);
        return;
      }
      const selectedText = field.value.slice(field.selectionStart ?? 0, field.selectionEnd ?? 0);
      if (!selectedText) return;
      await api.setClipboardText(selectedText).catch(() => undefined);
      if (command === "cut") document.execCommand("delete");
      return;
    }
    if (!snapshot || dialogOpen) return;
    if (command === "paste") {
      try {
        const result = await tracked("import", () => api.pasteIcons(importTags(), t("import.pastedName")));
        if (result) showImport(result);
      } catch (e) {
        if (isCmdError(e) && e.code === "emptyClipboard") notify(t("errors.emptyClipboard"));
        else setPrompt({ kind: "info", title: t("errors.title"), message: errorText(e) });
      }
    } else if (command === "copy" && selected.length) {
      // Couper des icônes n'a pas de sens : seul Copier agit sur la grille
      const count = await run(api.copyIcons(selected.map((i) => i.id)));
      if (count) notify(t("toast.copiedIcons", { count }));
    }
  };

  const importDialog = async () => {
    if (!snapshot) return;
    const paths = await open({ multiple: true, title: t("import.title"), filters: [{ name: t("import.filter"), extensions: IMPORT_EXTENSIONS }] }).catch(() => null);
    if (Array.isArray(paths)) await importPaths(paths);
  };

  /** Glisser natif en cours, parti de la grille (`ids` : les icônes emportées) */
  const outgoing = useRef<string[] | null>(null);

  // Fichiers déposés depuis le Finder
  const importRef = useRef(importPaths);
  importRef.current = importPaths;
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    getCurrentWebview()
      .onDragDropEvent((event) => {
        const p = event.payload;
        // Nos propres icônes qui repassent sur la fenêtre ne sont pas à importer
        if (outgoing.current) return;
        if (p.type === "enter" || p.type === "over") setDropping(true);
        else if (p.type === "leave") setDropping(false);
        else if (p.type === "drop") {
          setDropping(false);
          void importRef.current(p.paths);
        }
      })
      .then((u) => (unlisten = u))
      .catch(() => undefined);
    return () => unlisten?.();
  }, []);

  // --- Actions sur les icônes ---
  const setTag = async (ids: string[], tag: string, on: boolean) => {
    const s = await run(api.setTag(ids, tag, on));
    if (s) setSnapshot(s);
  };

  const setMeta = async (icon: Icon, patch: MetaPatch) => {
    const updated = await run(api.updateMeta(icon.id, patch));
    if (updated) replaceIcon(updated);
  };

  /** Éditeur de masse : mêmes propriétés pour plusieurs icônes */
  const setMetaMany = async (ids: string[], patch: MetaPatch) => {
    const s = await run(api.updateMetaMany(ids, patch));
    if (s) setSnapshot(s);
  };

  const rename = async (icon: Icon, name: string) => {
    const updated = await run(api.renameIcon(icon.id, name));
    if (updated) replaceIcon(updated);
  };

  const copySvg = async (icon: Icon) => {
    const text = await run(api.svgText(icon.id));
    if (text === undefined) return;
    // Par Rust : la WebView n'autorise l'accès au presse-papiers que pendant le clic lui-même
    await run(api.setClipboardText(text));
    notify(t("toast.copied"));
  };

  const doExport = async (options: ExportOptions) => {
    if (!exportIds) return;
    const dest = await open({ directory: true, multiple: false, canCreateDirectories: true, title: t("export.destination") }).catch(() => null);
    if (typeof dest !== "string") return;
    updatePrefs({ export: options });
    setExporting(true);
    const report = await run(api.exportIcons(exportIds, options, dest));
    setExporting(false);
    if (!report) return;
    setExportIds(null);
    const lines = [
      t("export.done", { count: report.files }),
      report.notVectorized.length ? t("export.notVectorized", { names: report.notVectorized.join(", ") }) : "",
      report.failed.length ? t("export.failed", { names: report.failed.map(([n]) => n).join(", ") }) : "",
    ].filter(Boolean);
    if (lines.length > 1) setPrompt({ kind: "info", title: t("export.title"), message: lines.join("\n") });
    else notify(lines[0]);
  };

  // --- Sélection et glisser vers la barre latérale ---
  const select = (icon: Icon, e: { metaKey: boolean; shiftKey: boolean }) => {
    if (e.metaKey) {
      setSelection((s) => {
        const next = new Set(s);
        if (next.has(icon.id)) next.delete(icon.id);
        else next.add(icon.id);
        return next;
      });
      anchor.current = icon.id;
    } else if (e.shiftKey && anchor.current) {
      const a = visible.findIndex((i) => i.id === anchor.current);
      const b = visible.findIndex((i) => i.id === icon.id);
      if (a >= 0 && b >= 0) setSelection(new Set(visible.slice(Math.min(a, b), Math.max(a, b) + 1).map((i) => i.id)));
    } else {
      setSelection(new Set([icon.id]));
      anchor.current = icon.id;
    }
  };

  /** Rangement d'icônes lâchées sur un tag ou les favoris */
  const dropOn = (ids: string[], x: number, y: number) => {
    const target = (document.elementFromPoint(x, y) as HTMLElement | null)?.closest<HTMLElement>("[data-drop]");
    if (!target) return;
    if (target.dataset.drop === "tag" && target.dataset.tagId) void setTag(ids, target.dataset.tagId, true);
    if (target.dataset.drop === "favorites") void setMetaMany(ids, { favorite: true });
  };

  // Fin d'un glisser natif : lâché sur la fenêtre, il range comme un glisser interne
  const dragEnded = useRef<(point: [number, number] | null) => void>(() => undefined);
  dragEnded.current = (point) => {
    const ids = outgoing.current;
    outgoing.current = null;
    if (ids && point) dropOn(ids, point[0], point[1]);
  };

  /** Copies des fichiers glissés, préparées dès le début du glisser pour sortir sans attendre */
  const prepared = useRef<Promise<string[]> | null>(null);

  const dragOutside = async (d: Drag) => {
    outgoing.current = d.ids;
    setDrag(null);
    try {
      const paths = await (prepared.current ?? api.prepareDrag(d.ids));
      if (!(await api.startDrag(d.icon.id, paths))) outgoing.current = null;
    } catch (e) {
      outgoing.current = null;
      notify(errorText(e));
    }
  };

  const onPointerDownIcon = (icon: Icon, e: React.PointerEvent) => {
    // Ctrl-clic : le menu contextuel, comme un clic droit
    if (e.button !== 0 || e.ctrlKey) return;
    outgoing.current = null;
    prepared.current = null;
    const already = selection.has(icon.id);
    if (!already || e.metaKey || e.shiftKey) select(icon, e);
    const ids = already && !e.metaKey && !e.shiftKey ? selected.map((i) => i.id) : [icon.id];
    setDrag({ ids, startX: e.clientX, startY: e.clientY, x: e.clientX, y: e.clientY, active: false, icon });
  };

  useEffect(() => {
    if (!drag) return;
    const onMove = (e: PointerEvent) => {
      const d = drag;
      const active = d.active || Math.hypot(e.clientX - d.startX, e.clientY - d.startY) > 6;
      if (active && !prepared.current) {
        prepared.current = api.prepareDrag(d.ids);
        // L'erreur éventuelle n'est montrée que si le glisser sort de la fenêtre
        prepared.current.catch(() => undefined);
      }
      // Sorti de la fenêtre : macOS prend le relais avec les fichiers
      if (active && (e.clientX < 0 || e.clientY < 0 || e.clientX >= window.innerWidth || e.clientY >= window.innerHeight)) {
        window.removeEventListener("pointermove", onMove);
        void dragOutside(d);
        return;
      }
      setDrag((current) => (current ? { ...current, x: e.clientX, y: e.clientY, active } : current));
    };
    const onUp = (e: PointerEvent) => {
      const d = drag;
      setDrag(null);
      if (!d.active) {
        // Simple clic sur une icône déjà sélectionnée (sans glisser) : elle seule reste sélectionnée
        if (!e.metaKey && !e.shiftKey && selection.size > 1 && selection.has(d.icon.id)) setSelection(new Set([d.icon.id]));
        return;
      }
      dropOn(d.ids, e.clientX, e.clientY);
    };
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp, { once: true });
    return () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
    };
    // Écouteurs posés au début du glisser ; `drag` est relu à la fin
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [drag?.icon.id, drag?.startX, drag?.startY, drag?.active]);

  // --- Menus contextuels ---
  /** Optimisation de la taille : la sélection, sinon toute la bibliothèque */
  const openOptimize = (ids?: string[]) => {
    const chosen = ids ?? (selected.length ? selected.map((i) => i.id) : icons.map((i) => i.id));
    if (chosen.length === 0) {
      notify(t("optimize.nothing"));
      return;
    }
    setPrompt({ kind: "optimize", ids: chosen, everything: !ids && selected.length === 0 });
  };

  const optimize = async (ids: string[], maxSide: number) => {
    setPrompt(null);
    const result = await run(tracked("optimize", () => api.optimize(ids, maxSide)));
    if (!result) return;
    const { report, snapshot: s } = result;
    setSnapshot(s);
    const lines = [
      report.optimized.length ? t("optimize.done", { count: report.optimized.length, size: formatBytes(report.saved, i18n.language) }) : t("optimize.nothingGained"),
      report.cancelled ? t("optimize.cancelled") : "",
    ].filter(Boolean);
    if (report.failed.length) {
      lines.push("", t("optimize.failedList"), ...report.failed.map(([name, code]) => `• ${name} — ${failureText(code)}`));
      setPrompt({ kind: "info", title: t("optimize.title"), message: lines.join("\n") });
    } else notify(lines.join(" "));
  };

  const iconMenu = (icon: Icon, x: number, y: number) => {
    if (!selection.has(icon.id)) {
      setSelection(new Set([icon.id]));
      anchor.current = icon.id;
    }
    // Seulement ce qui se voit : des icônes sélectionnées dans une autre vue ne doivent pas être supprimées avec
    const ids = selection.has(icon.id) ? selected.map((i) => i.id) : [icon.id];
    const group = ids.map((id) => byId.get(id)).filter((i): i is Icon => !!i);
    const single = group.length === 1;
    const tagItems: MenuItem[] = [
      ...tagRows(tags).map(({ tag, depth }) => {
        const on = group.every((i) => i.tags.includes(tag.id));
        return { label: tag.name, indent: depth, checked: on, icon: <TagSymbol symbol={tag.symbol} color={tag.color} icons={byId} size={14} />, onClick: () => void setTag(ids, tag.id, !on) };
      }),
      ...(tags.length ? (["separator"] as MenuItem[]) : []),
      { label: t("menu.newTag"), icon: <Plus size={16} />, onClick: () => setPrompt({ kind: "newTag", forIds: ids }) },
    ];
    const allFavorite = group.every((i) => i.favorite);
    const items: MenuItem[] = [
      ...(single
        ? ([
            { label: t("menu.preview"), icon: <Eye size={16} />, onClick: () => setPreview(icon.id) },
            { label: t("menu.rename"), icon: <Pencil size={16} />, onClick: () => setPrompt({ kind: "rename", icon }) },
          ] as MenuItem[])
        : []),
      {
        label: allFavorite ? t("menu.unfavorite") : t("menu.favorite"),
        icon: <Star size={16} />,
        onClick: () => void setMetaMany(ids, { favorite: !allFavorite }),
      },
      { label: t("menu.tags"), icon: <TagIcon size={16} />, submenu: tagItems },
      "separator",
      { label: single ? t("menu.export") : t("menu.exportCount", { count: ids.length }), icon: <Download size={16} />, onClick: () => setExportIds(ids) },
      { label: t("menu.exportPack"), icon: <Package size={16} />, onClick: () => openPack(ids) },
      { label: t("menu.optimize"), icon: <Minimize2 size={16} />, onClick: () => openOptimize(ids) },
      ...(single && icon.info.format === "svg" ? ([{ label: t("menu.copySvg"), icon: <Copy size={16} />, onClick: () => void copySvg(icon) }] as MenuItem[]) : []),
      ...(single ? ([{ label: t("menu.reveal"), icon: <FolderSearch size={16} />, onClick: () => void run(api.reveal(icon.id)) }] as MenuItem[]) : []),
      "separator",
      { label: single ? t("menu.delete") : t("menu.deleteCount", { count: ids.length }), icon: <Trash2 size={16} />, danger: true, onClick: () => setPrompt({ kind: "delete", ids }) },
    ];
    setMenu({ x, y, items });
  };

  const tagMenu = (tag: Tag, x: number, y: number) => {
    // Les icônes des sous-tags comptent aussi, comme dans la grille
    const scope = tagScope(tags, tag.id);
    const inTag = icons.filter((i) => i.tags.some((t) => scope.has(t))).map((i) => i.id);
    setMenu({
      x,
      y,
      items: [
        { label: t("menu.editTag"), icon: <Palette size={16} />, onClick: () => setPrompt({ kind: "editTag", tag }) },
        { label: t("menu.newSubtag"), icon: <FolderPlus size={16} />, onClick: () => setPrompt({ kind: "newTag", forIds: [], parent: tag }) },
        ...(tag.parent ? ([{ label: t("menu.tagToRoot"), icon: <CornerLeftUp size={16} />, onClick: () => void moveTag(tag.id, { parent: null, before: null }) }] as MenuItem[]) : []),
        { label: t("menu.exportCount", { count: inTag.length }), icon: <Download size={16} />, disabled: inTag.length === 0, onClick: () => setExportIds(inTag) },
        { label: t("menu.exportPack"), icon: <Package size={16} />, disabled: inTag.length === 0, onClick: () => setPrompt({ kind: "pack", ids: inTag, name: tag.name }) },
        "separator",
        { label: t("menu.deleteTag"), icon: <Trash2 size={16} />, danger: true, onClick: () => setPrompt({ kind: "deleteTag", tag }) },
      ],
    });
  };

  /** Déplie un tag (et la section) pour montrer ce qu'on vient d'y ranger */
  const expandTag = (id: string) => updatePrefs({ tagsCollapsed: false, collapsedTags: prefsRef.current.collapsedTags.filter((t) => t !== id) });

  const moveTag = async (id: string, drop: TagDrop) => {
    const s = await run(api.moveTag(id, drop.parent, drop.before));
    if (!s) return;
    setSnapshot(s);
    if (drop.parent) expandTag(drop.parent);
  };

  // Barre latérale toujours là sur les réglages et les statistiques : c'est par elle qu'on revient aux icônes
  const sidebarShown = prefs.showSidebar || screen !== null;
  const toggleSidebar = () => updatePrefs({ showSidebar: !prefsRef.current.showSidebar });

  // --- Menus de macOS et raccourcis clavier ---
  const moveSelection = (delta: "left" | "right" | "up" | "down", extend: boolean) => {
    if (visible.length === 0) return;
    const grid = document.querySelector<HTMLElement>("[data-grid]");
    const columns = grid ? getComputedStyle(grid).gridTemplateColumns.split(" ").length : 1;
    const current = visible.findIndex((i) => i.id === anchor.current);
    const step = { left: -1, right: 1, up: -columns, down: columns }[delta];
    const next = current < 0 ? 0 : Math.max(0, Math.min(visible.length - 1, current + step));
    const icon = visible[next];
    if (extend && anchor.current) setSelection((s) => new Set([...s, icon.id]));
    else setSelection(new Set([icon.id]));
    anchor.current = icon.id;
    document.querySelector(`[data-icon-id="${CSS.escape(icon.id)}"]`)?.scrollIntoView({ block: "nearest" });
  };

  const dialogOpen = !!(progress || menu || prompt || exportIds || screen || showAbout || updateOpen || preview);

  const handleMenu = (id: string) => {
    // La barre de progression couvre la fenêtre : les commandes du menu attendent aussi
    if (busy.current) return;
    switch (id) {
      case "about":
        setShowAbout(true);
        break;
      case "settings":
        setScreen("settings");
        break;
      case "statistics":
        if (snapshot) setScreen("stats");
        break;
      case "toggle_sidebar":
        if (snapshot) toggleSidebar();
        break;
      case "check_update":
        void checkUpdateNow(true);
        break;
      case "import":
        void importDialog();
        break;
      case "import_url":
        if (snapshot) setPrompt({ kind: "online", source: "url" });
        break;
      case "optimize":
        if (snapshot) openOptimize();
        break;
      case "favicons":
        if (snapshot) setPrompt({ kind: "favicons" });
        break;
      case "search_online":
        if (snapshot) setPrompt({ kind: "online", source: prefs.onlineSource === "url" ? "selfhst" : prefs.onlineSource });
        break;
      case "cut":
      case "copy":
      case "paste":
        void clipboardCommand(id as "cut" | "copy" | "paste");
        break;
      case "export_pack":
        if (snapshot) openPack(selected.length ? selected.map((i) => i.id) : visible.map((i) => i.id));
        break;
      case "save_search":
        if (snapshot && !dialogOpen) askSaveSearch();
        break;
      case "find_duplicates":
        if (snapshot) void findDuplicates();
        break;
      case "export":
        if (selected.length) setExportIds(selected.map((i) => i.id));
        break;
      case "new_tag":
        if (snapshot) setPrompt({ kind: "newTag", forIds: [] });
        break;
      case "reveal_library":
        if (snapshot) void run(api.reveal());
        break;
      case "choose_library":
        void chooseLibrary();
        break;
      case "select_all":
        if (isTyping()) document.execCommand("selectAll");
        else if (!dialogOpen) setSelection(new Set(visible.map((i) => i.id)));
        break;
      case "find": {
        setScreen(null);
        const focus = () => {
          search.current?.focus();
          search.current?.select();
        };
        if (prefs.showSidebar) focus();
        else {
          // La barre masquée réapparaît ; le champ n'existe qu'au rendu suivant
          updatePrefs({ showSidebar: true });
          window.setTimeout(focus, 50);
        }
        break;
      }
      case "bigger":
        updatePrefs({ thumbSize: Math.min(THUMB_MAX, prefs.thumbSize + 16) });
        break;
      case "smaller":
        updatePrefs({ thumbSize: Math.max(THUMB_MIN, prefs.thumbSize - 16) });
        break;
      case "help":
        void api.openUrl(`${REPOSITORY}#readme`);
        break;
    }
  };
  /** « Ouvrir dans Glypho » depuis la recherche rapide : l'icône est sélectionnée parmi toutes */
  const reveal = (id: string) => {
    setScreen(null);
    setPreview(null);
    setMenu(null);
    setView({ kind: "all" });
    setQuery("");
    setSelection(new Set([id]));
    anchor.current = id;
    // La grille n'affiche l'icône qu'au rendu suivant
    window.setTimeout(() => document.querySelector(`[data-icon-id="${CSS.escape(id)}"]`)?.scrollIntoView({ block: "center" }), 50);
  };
  const revealRef = useRef(reveal);
  revealRef.current = reveal;

  const menuRef = useRef(handleMenu);
  menuRef.current = handleMenu;
  useEffect(() => {
    // Écoute propre à cette fenêtre : le panneau de recherche rapide a ses propres évènements
    let stop: Promise<() => void>[] = [];
    try {
      const window = getCurrentWebviewWindow();
      stop = [
        window.listen<string>("menu", (e) => menuRef.current(e.payload)),
        window.listen<Progress>("progress", (e) => busy.current && setProgress(e.payload)),
        window.listen<Snapshot>("library-changed", (e) => setSnapshot(e.payload)),
        window.listen<string>("quick-reveal", (e) => revealRef.current(e.payload)),
        window.listen<[number, number] | null>("icons-drag-ended", (e) => dragEnded.current(e.payload)),
      ];
    } catch {
      /* hors Tauri */
    }
    return () => stop.forEach((pending) => void pending.then((u) => u()).catch(() => undefined));
  }, []);

  const keyRef = useRef<(e: KeyboardEvent) => void>(() => undefined);
  keyRef.current = (e: KeyboardEvent) => {
    if (e.defaultPrevented || dialogOpen || isTyping() || !snapshot) return;
    // ⌘, : déjà géré par le menu de macOS ; ce raccourci sert hors Tauri (navigateur, tests)
    if (e.metaKey && e.key === ",") {
      e.preventDefault();
      setScreen("settings");
      return;
    }
    if (e.metaKey || e.ctrlKey || e.altKey) return;
    const single = selected.length === 1 ? selected[0] : null;
    switch (e.key) {
      case " ":
        if (single) {
          e.preventDefault();
          setPreview(single.id);
        }
        break;
      case "Enter":
        if (single) {
          e.preventDefault();
          setPrompt({ kind: "rename", icon: single });
        }
        break;
      case "Backspace":
      case "Delete":
        if (selected.length) {
          e.preventDefault();
          setPrompt({ kind: "delete", ids: selected.map((i) => i.id) });
        }
        break;
      case "Escape":
        setSelection(new Set());
        break;
      case "ArrowLeft":
      case "ArrowRight":
      case "ArrowUp":
      case "ArrowDown":
        e.preventDefault();
        moveSelection(e.key.slice(5).toLowerCase() as "left" | "right" | "up" | "down", e.shiftKey);
        break;
    }
  };
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => keyRef.current(e);
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  // --- Mises à jour ---
  /** `announce` : recherche demandée par un menu ou les réglages, le résultat s'affiche ; sinon, seule la barre latérale change. */
  const checkUpdateNow = async (announce = false) => {
    if (!updatesEnabled) {
      if (announce) notify(t("update.disabled"));
      return;
    }
    try {
      const u = await api.checkUpdate();
      setUpdate(u);
      setUpToDate(!u);
      if (u) {
        if (announce) setUpdateOpen(true);
      } else if (announce) notify(t("update.upToDate", { version: info?.version ?? "" }));
    } catch (e) {
      notify(t("update.error", { message: errorText(e) }));
    }
  };

  const installUpdate = async () => {
    setUpdateOpen(false);
    notify(t("update.installing"));
    try {
      await api.installUpdate(); // relance l'app en cas de succès
    } catch (e) {
      notify(t("update.installError", { message: errorText(e) }));
    }
  };

  // --- Rendu ---
  if (!ready) return <div className={styles.loading} data-tauri-drag-region />;

  const libraryName = snapshot?.root.split("/").filter(Boolean).pop() ?? "";
  const previewIndex = preview ? visible.findIndex((i) => i.id === preview) : -1;
  const previewIcon = preview ? byId.get(preview) : undefined;

  return (
    <>
      {!snapshot ? (
        <Welcome missingPath={missingPath} error={libraryError} onChoose={() => void chooseLibrary()} />
      ) : (
        <div className={styles.app} style={{ gridTemplateColumns: sidebarShown ? "var(--sidebar-width) minmax(0, 1fr)" : "minmax(0, 1fr)" }}>
          {sidebarShown && <Sidebar
            ref={search}
            tags={tags}
            counts={counts}
            view={view}
            libraryName={libraryName}
            query={query}
            version={info?.version ?? null}
            screen={screen}
            tagsCollapsed={prefs.tagsCollapsed}
            formatsCollapsed={prefs.formatsCollapsed}
            collapsedTags={prefs.collapsedTags}
            searches={searches}
            searchesCollapsed={prefs.searchesCollapsed}
            onSearchesCollapsed={(searchesCollapsed) => updatePrefs({ searchesCollapsed })}
            onSearchMenu={searchMenu}
            onMoveTag={(id, drop) => void moveTag(id, drop)}
            onTagsCollapsed={(tagsCollapsed) => updatePrefs({ tagsCollapsed })}
            onFormatsCollapsed={(formatsCollapsed) => updatePrefs({ formatsCollapsed })}
            onToggleTag={(id) =>
              updatePrefs({ collapsedTags: prefs.collapsedTags.includes(id) ? prefs.collapsedTags.filter((t) => t !== id) : [...prefs.collapsedTags, id] })
            }
            dragging={!!drag?.active}
            onView={(v) => {
              setScreen(null);
              if (!sameView(v, view)) setView(v);
            }}
            onQuery={(q) => {
              setScreen(null);
              setQuery(q);
            }}
            onNewTag={() => setPrompt({ kind: "newTag", forIds: [] })}
            onTagMenu={tagMenu}
            iconById={byId}
            onRevealLibrary={() => void run(api.reveal())}
            onStats={() => setScreen(screen === "stats" ? null : "stats")}
            onSettings={() => setScreen(screen === "settings" ? null : "settings")}
            updateVersion={update?.version ?? null}
            upToDate={upToDate}
            onCheckUpdate={() => (update ? setUpdateOpen(true) : void checkUpdateNow())}
          />}
          {screen === "settings" ? (
            <main className={styles.main}>
              <SettingsScreen
                prefs={prefs}
                onPrefs={updatePrefs}
                language={language}
                onLanguage={(choice) => {
                  setLanguage(choice);
                  setLang(choice);
                }}
                version={info?.version ?? null}
                libraryPath={snapshot?.root ?? null}
                stats={{ icons: icons.length, tags: tags.length }}
                onChangeLibrary={() => void chooseLibrary()}
                onRevealLibrary={() => void run(api.reveal())}
                onCheckUpdate={() => void checkUpdateNow(true)}
                onClose={() => setScreen(null)}
              />
            </main>
          ) : screen === "stats" ? (
            <main className={styles.main}>
              <StatsScreen icons={icons} tags={tags} onOpenIcon={reveal} onClose={() => setScreen(null)} />
            </main>
          ) : (
            /* L'en-tête court sur toute la largeur : le panneau de droite s'arrête dessous (comme Nuvora) */
            <div className={styles.content}>
                <Toolbar
                  sidebarShown={sidebarShown}
                  onToggleSidebar={toggleSidebar}
                  onFindDuplicates={() => void findDuplicates()}
                  onSaveSearch={query.trim() ? askSaveSearch : undefined}
                  title={viewTitle}
                  count={visible.length}
                  selected={selected.length}
                  sort={prefs.sort}
                  sortDesc={prefs.sortDesc}
                  thumbSize={prefs.thumbSize}
                  showInspector={prefs.showInspector}
                  canExport={selected.length > 0}
                  appearance={prefs.appearance}
                  onSort={(sort) => updatePrefs({ sort })}
                  onSortDesc={(sortDesc) => updatePrefs({ sortDesc })}
                  onThumbSize={(thumbSize) => updatePrefs({ thumbSize })}
                  onToggleInspector={() => updatePrefs({ showInspector: !prefs.showInspector })}
                  onAppearance={(appearance) => updatePrefs({ appearance })}
                  onImport={() => void importDialog()}
                  onSearchOnline={() => setPrompt({ kind: "online", source: prefs.onlineSource })}
                  onExport={() => setExportIds(selected.map((i) => i.id))}
                  onFavicons={() => setPrompt({ kind: "favicons" })}
                  onOptimize={() => openOptimize()}
                />
              <div className={styles.body} style={{ gridTemplateColumns: prefs.showInspector ? "minmax(0, 1fr) var(--inspector-width)" : "minmax(0, 1fr)" }}>
                <main className={styles.main}>
                <IconGrid
                  icons={visible}
                  selection={selection}
                  thumbSize={prefs.thumbSize}
                  contrast={prefs.thumbContrast}
                  emptyText={query ? t("grid.noResults", { query }) : icons.length === 0 ? t("grid.emptyLibrary") : t("grid.empty")}
                  emptyHelp={icons.length === 0 ? t("grid.emptyLibraryHelp") : view.kind === "tag" && !query ? t("grid.emptyTagHelp") : undefined}
                  onPointerDownIcon={onPointerDownIcon}
                  onOpen={(icon) => setPreview(icon.id)}
                  onContextMenu={iconMenu}
                  onBackgroundClick={() => setSelection(new Set())}
                  onMarquee={(ids) => setSelection(new Set(ids))}
                />
                </main>
          {prefs.showInspector && (
            <Inspector
              icons={selected}
              tags={tags}
              previewBg={prefs.previewBg}
              onPreviewBg={(previewBg) => updatePrefs({ previewBg })}
              onRename={(icon, name) => void rename(icon, name)}
              onMeta={(icon, patch) => void setMeta(icon, patch)}
              onMetaMany={(ids, patch) => void setMetaMany(ids, patch)}
              onSetTag={(ids, tag, on) => void setTag(ids, tag, on)}
              iconById={byId}
              contrast={prefs.thumbContrast}
              onNewTagFor={(ids) => setPrompt({ kind: "newTag", forIds: ids })}
              onExport={setExportIds}
              onCopySvg={(icon) => void copySvg(icon)}
              onReveal={(icon) => void run(api.reveal(icon.id))}
              onDelete={(ids) => setPrompt({ kind: "delete", ids })}
              onOpenUrl={(url) => void run(api.openUrl(url))}
            />
          )}
              </div>
            </div>
          )}
        </div>
      )}

      {dropping && snapshot && (
        <div className={styles.drop}>
          <div className={styles.dropCard}>
            <p className={styles.dropTitle}>{t("drop.title")}</p>
            <p className={styles.dropHelp}>{view.kind === "tag" ? t("drop.intoTag", { tag: viewTitle }) : t("drop.help")}</p>
          </div>
        </div>
      )}

      {drag?.active && (
        <div className={styles.ghost} style={{ left: drag.x + 12, top: drag.y + 12 }}>
          {drag.ids.length === 1 ? drag.icon.name : t("drag.count", { count: drag.ids.length })}
        </div>
      )}

      {menu && <ContextMenu x={menu.x} y={menu.y} items={menu.items} onClose={() => setMenu(null)} />}

      {prompt?.kind === "rename" && (
        <PromptDialog title={t("dialog.renameTitle")} initial={prompt.icon.name} confirmLabel={t("dialog.rename")} onSubmit={(name) => void rename(prompt.icon, name)} onClose={() => setPrompt(null)} />
      )}
      {prompt?.kind === "newTag" && (
        <TagDialog
          title={prompt.parent ? t("dialog.newSubtagTitle", { name: prompt.parent.name }) : t("dialog.newTagTitle")}
          initialColor={prompt.parent?.color}
          confirmLabel={t("dialog.create")}
          icons={icons}
          onSubmit={async (name, color, symbol) => {
            const s = await run(api.createTag(name, color, symbol, prompt.parent?.id));
            if (!s) return;
            setSnapshot(s);
            if (prompt.parent) expandTag(prompt.parent.id);
            else updatePrefs({ tagsCollapsed: false });
            const created = s.tags[s.tags.length - 1];
            if (prompt.forIds.length && created) await setTag(prompt.forIds, created.id, true);
          }}
          onClose={() => setPrompt(null)}
        />
      )}
      {prompt?.kind === "editTag" && (
        <TagDialog
          title={t("dialog.editTagTitle")}
          initialName={prompt.tag.name}
          initialColor={prompt.tag.color}
          initialSymbol={prompt.tag.symbol ?? ""}
          icons={icons}
          confirmLabel={t("dialog.save")}
          onSubmit={async (name, color, symbol) => {
            const s = await run(api.updateTag(prompt.tag.id, { name, color, symbol }));
            if (s) setSnapshot(s);
          }}
          onClose={() => setPrompt(null)}
        />
      )}
      {prompt?.kind === "delete" && (
        <ConfirmDialog
          title={t("dialog.deleteTitle", { count: prompt.ids.length })}
          message={prompt.ids.length === 1 ? t("dialog.deleteOne", { name: byId.get(prompt.ids[0])?.name ?? "" }) : t("dialog.deleteMany", { count: prompt.ids.length })}
          confirmLabel={t("dialog.deleteConfirm")}
          danger
          onConfirm={async () => {
            const s = await run(api.deleteIcons(prompt.ids));
            if (!s) return;
            setSnapshot(s);
            setSelection(new Set());
          }}
          onClose={() => setPrompt(null)}
        />
      )}
      {prompt?.kind === "deleteTag" && (
        <ConfirmDialog
          title={t("dialog.deleteTagTitle", { name: prompt.tag.name })}
          message={tags.some((tag) => tag.parent === prompt.tag.id) ? `${t("dialog.deleteTagMessage")} ${t("dialog.deleteTagChildren")}` : t("dialog.deleteTagMessage")}
          confirmLabel={t("dialog.deleteTagConfirm")}
          danger
          onConfirm={async () => {
            const s = await run(api.deleteTag(prompt.tag.id));
            if (s) setSnapshot(s);
          }}
          onClose={() => setPrompt(null)}
        />
      )}
      {prompt?.kind === "saveSearch" && (
        <PromptDialog
          title={t("dialog.saveSearchTitle")}
          initial={prompt.query}
          placeholder={t("dialog.searchName")}
          confirmLabel={t("dialog.create")}
          onSubmit={(name) => void saveSearch(name, prompt.query, prompt.view)}
          onClose={() => setPrompt(null)}
        />
      )}
      {prompt?.kind === "editSearch" && (
        <SearchDialog
          initialName={prompt.search.name}
          initialQuery={prompt.search.query}
          onSubmit={async (name, saved) => {
            const s = await run(api.updateSearch(prompt.search.id, name, saved));
            if (s) setSnapshot(s);
          }}
          onClose={() => setPrompt(null)}
        />
      )}
      {prompt?.kind === "deleteSearch" && (
        <ConfirmDialog
          title={t("dialog.deleteSearchTitle", { name: prompt.search.name })}
          message={t("dialog.deleteSearchMessage")}
          confirmLabel={t("dialog.deleteSearchConfirm")}
          danger
          onConfirm={async () => {
            const s = await run(api.deleteSearch(prompt.search.id));
            if (s) setSnapshot(s);
          }}
          onClose={() => setPrompt(null)}
        />
      )}
      {prompt?.kind === "online" && (
        <OnlineDialog
          initialSource={prompt.source}
          macosiconsKey={prefs.macosiconsKey}
          onSource={(onlineSource) => updatePrefs({ onlineSource })}
          onKey={(macosiconsKey) => updatePrefs({ macosiconsKey })}
          onImport={(picks) => importFrom(() => api.importOnline(picks, importTags()))}
          onImportUrls={(urls) => importFrom(() => api.importUrls(urls, importTags()))}
          onOpenUrl={(url) => void run(api.openUrl(url))}
          onClose={() => setPrompt(null)}
        />
      )}
      {progress && <ProgressOverlay progress={progress} cancelling={cancelling} onCancel={cancelTask} />}
      {prompt?.kind === "optimize" && (
        <OptimizeDialog
          icons={prompt.ids.map((id) => byId.get(id)).filter((i): i is Icon => !!i)}
          everything={prompt.everything}
          onOptimize={(maxSide) => void optimize(prompt.ids, maxSide)}
          onClose={() => setPrompt(null)}
        />
      )}
      {prompt?.kind === "favicons" && (
        <FaviconDialog
          onImport={(sites) => {
            setPrompt(null);
            void run(tracked("favicons", () => api.importFavicons(sites, importTags()))).then((result) => result && showImport(result));
          }}
          onClose={() => setPrompt(null)}
        />
      )}
      {prompt?.kind === "existingImages" && (
        <ConfirmDialog
          title={t("dialog.existingImagesTitle")}
          message={t("dialog.existingImagesMessage", { count: prompt.count })}
          confirmLabel={t("dialog.existingImagesConfirm")}
          danger
          focusCancel
          onConfirm={() => void openLibrary(prompt.path, true)}
          onClose={() => setPrompt(null)}
        />
      )}
      {prompt?.kind === "info" && (
        <InfoDialog
          title={prompt.title}
          message={prompt.message}
          onClose={() => {
            const groups = pendingDuplicates.current;
            pendingDuplicates.current = null;
            setPrompt(groups ? { kind: "duplicates", groups, afterImport: true } : null);
          }}
        />
      )}
      {prompt?.kind === "duplicates" && (
        <DuplicatesDialog
          groups={prompt.groups}
          icons={byId}
          afterImport={prompt.afterImport}
          contrast={prefs.thumbContrast}
          onMerge={async (keep, others) => {
            try {
              setSnapshot(await api.mergeDuplicates(keep, others));
              setSelection((sel) => new Set([...sel].filter((id) => !others.includes(id))));
              return true;
            } catch (e) {
              refresh();
              notify(errorText(e));
              return false;
            }
          }}
          onKeepApart={async (ids) => {
            try {
              await api.keepApart(ids);
              return true;
            } catch (e) {
              notify(errorText(e));
              return false;
            }
          }}
          onClose={() => setPrompt(null)}
        />
      )}
      {prompt?.kind === "pack" && (
        <PackDialog
          count={prompt.ids.length}
          initialName={prompt.name}
          initial={prefs.pack}
          busy={packing}
          onExport={(options, choices) => void doPack(prompt.ids, options, choices)}
          onClose={() => setPrompt(null)}
        />
      )}

      {exportIds && (
        <ExportDialog
          icons={exportIds.map((id) => byId.get(id)).filter((i): i is Icon => !!i)}
          initial={prefs.export}
          busy={exporting}
          onExport={(o) => void doExport(o)}
          onClose={() => setExportIds(null)}
        />
      )}
      {showAbout && <AboutDialog version={info?.version ?? null} onClose={() => setShowAbout(false)} />}
      {update && updateOpen && <UpdateDialog update={update} current={info?.version ?? null} onInstall={() => void installUpdate()} onClose={() => setUpdateOpen(false)} />}
      {previewIcon && (
        <PreviewOverlay
          icon={previewIcon}
          bg={prefs.previewBg}
          contrast={prefs.thumbContrast}
          onPrev={() => previewIndex > 0 && setPreview(visible[previewIndex - 1].id)}
          onNext={() => previewIndex >= 0 && previewIndex < visible.length - 1 && setPreview(visible[previewIndex + 1].id)}
          onClose={() => setPreview(null)}
        />
      )}
      <Toaster />
    </>
  );
}
