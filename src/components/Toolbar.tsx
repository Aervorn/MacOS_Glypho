import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { ArrowDownWideNarrow, ArrowUpNarrowWide, BookmarkPlus, CopyCheck, Download, Globe, Link2, Minimize2, Moon, PanelLeft, PanelRight, Plus, Sun } from "lucide-react";
import type { SortKey } from "../api";
import type { Appearance } from "../theme";
import Select from "./Select";
import styles from "./Toolbar.module.css";

interface Props {
  title: string;
  count: number;
  selected: number;
  sort: SortKey;
  sortDesc: boolean;
  thumbSize: number;
  showInspector: boolean;
  canExport: boolean;
  appearance: Appearance;
  onSort: (key: SortKey) => void;
  onSortDesc: (desc: boolean) => void;
  onThumbSize: (size: number) => void;
  onToggleInspector: () => void;
  onAppearance: (appearance: Appearance) => void;
  onImport: () => void;
  onSearchOnline: () => void;
  onFavicons: () => void;
  onOptimize: () => void;
  onExport: () => void;
  /** Barre latérale affichée ; masquée, l'en-tête laisse la place aux boutons de la fenêtre */
  sidebarShown: boolean;
  onToggleSidebar: () => void;
  onFindDuplicates: () => void;
  /** Présent quand une recherche est tapée : l'enregistrer en collection intelligente */
  onSaveSearch?: () => void;
}

export const THUMB_MIN = 56;
export const THUMB_MAX = 200;

/** En-tête de la grille, dans la barre de titre (comme celui du canvas de Nuvora) : nom de la vue et
 * compteurs à gauche, tri et taille au milieu, actions à droite. Sert aussi à déplacer la fenêtre. */
export default function Toolbar(p: Props) {
  const { t } = useTranslation();
  const meta = [t("toolbar.count", { count: p.count }), p.selected > 1 ? t("toolbar.selected", { count: p.selected }) : ""].filter(Boolean).join(" · ");

  return (
    <header className={`${styles.toolbar} ${p.sidebarShown ? "" : styles.alone}`} data-tauri-drag-region>
      <button
        className={`icon-button ${styles.headerIcon} ${p.sidebarShown ? "active" : ""}`}
        onClick={p.onToggleSidebar}
        title={t("toolbar.sidebar")}
        aria-label={t("toolbar.sidebar")}
        aria-pressed={p.sidebarShown}
      >
        <PanelLeft size={16} strokeWidth={1.75} />
      </button>
      <span className={styles.title} data-tauri-drag-region>
        {p.title}
      </span>
      <span className={styles.meta} data-tauri-drag-region>
        {meta}
      </span>
      {p.onSaveSearch && (
        <button className={`icon-button ${styles.headerIcon}`} onClick={p.onSaveSearch} title={t("toolbar.saveSearch")} aria-label={t("toolbar.saveSearch")}>
          <BookmarkPlus size={16} strokeWidth={1.75} />
        </button>
      )}
      <span className={styles.spacer} data-tauri-drag-region />

      <Select
        className={styles.sort}
        value={p.sort}
        onChange={p.onSort}
        options={(["imported", "name", "format", "size"] as SortKey[]).map((k) => ({ value: k, label: t(`toolbar.sort_${k}`) }))}
      />
      <button
        className={`icon-button ${styles.headerIcon}`}
        onClick={() => p.onSortDesc(!p.sortDesc)}
        title={p.sortDesc ? t("toolbar.descending") : t("toolbar.ascending")}
        aria-label={p.sortDesc ? t("toolbar.descending") : t("toolbar.ascending")}
      >
        {p.sortDesc ? <ArrowDownWideNarrow size={16} strokeWidth={1.75} /> : <ArrowUpNarrowWide size={16} strokeWidth={1.75} />}
      </button>
      <input
        className={styles.slider}
        type="range"
        min={THUMB_MIN}
        max={THUMB_MAX}
        step={8}
        value={p.thumbSize}
        onChange={(e) => p.onThumbSize(Number(e.target.value))}
        title={t("toolbar.thumbSize")}
        aria-label={t("toolbar.thumbSize")}
      />

      <button className={`icon-button ${styles.headerIcon}`} onClick={p.onFindDuplicates} title={t("toolbar.duplicates")} aria-label={t("toolbar.duplicates")}>
        <CopyCheck size={16} strokeWidth={1.75} />
      </button>
      <button className={`icon-button ${styles.headerIcon}`} onClick={p.onOptimize} title={t("toolbar.optimize")} aria-label={t("toolbar.optimize")}>
        <Minimize2 size={16} strokeWidth={1.75} />
      </button>
      <button className={`icon-button ${styles.headerIcon}`} onClick={p.onExport} disabled={!p.canExport} title={t("toolbar.export")} aria-label={t("toolbar.export")}>
        <Download size={16} strokeWidth={1.75} />
      </button>
      <button className={`icon-button ${styles.headerIcon}`} onClick={p.onSearchOnline} title={t("toolbar.searchOnline")} aria-label={t("toolbar.searchOnline")}>
        <Globe size={16} strokeWidth={1.75} />
      </button>
      <button className={`icon-button ${styles.headerIcon}`} onClick={p.onFavicons} title={t("toolbar.favicons")} aria-label={t("toolbar.favicons")}>
        <Link2 size={16} strokeWidth={1.75} />
      </button>
      {/* Seul bouton avec texte, comme « Nouvelle note » dans Nuvora */}
      <button className={styles.headerButton} onClick={p.onImport} title={t("toolbar.import")}>
        <Plus size={14} />
        <span className={styles.buttonLabel}>{t("toolbar.import")}</span>
      </button>
      <AppearanceButton appearance={p.appearance} onAppearance={p.onAppearance} />
      <button
        className={`icon-button ${styles.headerIcon} ${p.showInspector ? "active" : ""}`}
        onClick={p.onToggleInspector}
        title={t("toolbar.inspector")}
        aria-label={t("toolbar.inspector")}
        aria-pressed={p.showInspector}
      >
        <PanelRight size={16} strokeWidth={1.75} />
      </button>
    </header>
  );
}

/** Bascule clair / sombre, comme dans Nuvora : l'inverse de ce qui est affiché (en « Automatique », l'apparence
 * de macOS). Le réglage devient alors « Clair » ou « Sombre » ; « Automatique » se choisit dans les réglages. */
function AppearanceButton({ appearance, onAppearance }: { appearance: Appearance; onAppearance: (a: Appearance) => void }) {
  const { t } = useTranslation();
  const [systemDark, setSystemDark] = useState(() => window.matchMedia?.("(prefers-color-scheme: dark)").matches ?? true);
  useEffect(() => {
    const query = window.matchMedia?.("(prefers-color-scheme: dark)");
    if (!query) return;
    const update = () => setSystemDark(query.matches);
    query.addEventListener("change", update);
    return () => query.removeEventListener("change", update);
  }, []);
  const dark = appearance === "dark" || (appearance === "system" && systemDark);
  const label = dark ? t("toolbar.lightMode") : t("toolbar.darkMode");
  return (
    <button className={`icon-button ${styles.headerIcon}`} title={label} aria-label={label} onClick={() => onAppearance(dark ? "light" : "dark")}>
      {dark ? <Sun size={16} strokeWidth={1.75} /> : <Moon size={16} strokeWidth={1.75} />}
    </button>
  );
}
