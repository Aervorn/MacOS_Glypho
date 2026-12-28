import { forwardRef, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { ChartColumn, ChevronDown, ChevronRight, Clock, FolderSearch, FolderOpen, FolderPlus, Hash, LayoutGrid, Plus, RefreshCw, Search, Settings, Star, X } from "lucide-react";
import { updatesEnabled, type Icon, type SavedSearch, type Tag } from "../api";
import { FORMAT_GROUPS, sameView, type countViews, type View } from "../library";
import { dropOnTag, tagRows, type TagDrop, type TagRow } from "../tags";
import TagSymbol from "./TagSymbol";
import { Keys } from "aervorn-ui";
import styles from "./Sidebar.module.css";

/** Écran affiché à la place de la grille */
export type Screen = "settings" | "stats" | null;

interface Props {
  tags: Tag[];
  /** Pour un tag dont le symbole est une icône de la bibliothèque */
  iconById: Map<string, Icon>;
  counts: ReturnType<typeof countViews>;
  view: View;
  libraryName: string;
  query: string;
  version: string | null;
  screen: Screen;
  /** Des icônes sont en train d'être glissées : les tags et les favoris deviennent des cibles. */
  dragging: boolean;
  tagsCollapsed: boolean;
  formatsCollapsed: boolean;
  searches: SavedSearch[];
  searchesCollapsed: boolean;
  onSearchesCollapsed: (collapsed: boolean) => void;
  onSearchMenu: (search: SavedSearch, x: number, y: number) => void;
  collapsedTags: string[];
  onView: (v: View) => void;
  onQuery: (q: string) => void;
  onNewTag: () => void;
  onTagMenu: (tag: Tag, x: number, y: number) => void;
  /** Tag glissé à un autre endroit de la liste */
  onMoveTag: (id: string, drop: TagDrop) => void;
  onTagsCollapsed: (collapsed: boolean) => void;
  onFormatsCollapsed: (collapsed: boolean) => void;
  onToggleTag: (id: string) => void;
  onRevealLibrary: () => void;
  onStats: () => void;
  onSettings: () => void;
  /** Mise à jour trouvée (version), ou null. */
  updateVersion: string | null;
  /** Une recherche vient d'aboutir sans rien trouver. */
  upToDate: boolean;
  onCheckUpdate: () => void;
}

type Where = "before" | "inside" | "after";
/** Glisser d'un tag, suivi à la souris (le glisser-déposer HTML est réservé aux fichiers du Finder). */
type TagDrag = { id: string; startX: number; startY: number; active: boolean; over: { id: string; where: Where | "root" } | null; drop: TagDrop | null };

/** Barre latérale, sur le modèle de Nuvora : recherche en haut, sections en capitales (les tags sont les
 * dossiers de la bibliothèque), et en bas les réglages, la version et un résumé de la bibliothèque. */
const Sidebar = forwardRef<HTMLInputElement, Props>(function Sidebar(p, searchRef) {
  const { t } = useTranslation();
  const [drag, setDrag] = useState<TagDrag | null>(null);
  const dragRef = useRef(drag);
  dragRef.current = drag;
  /** Le clic qui suit un glisser ne doit pas aussi ouvrir le tag */
  const justDragged = useRef(false);
  const latest = useRef(p);
  latest.current = p;

  useEffect(() => {
    if (!drag) return;
    const onMove = (e: PointerEvent) => {
      const d = dragRef.current;
      if (!d) return;
      const active = d.active || Math.hypot(e.clientX - d.startX, e.clientY - d.startY) > 5;
      if (!active) return;
      const { tags, collapsedTags } = latest.current;
      const element = document.elementFromPoint(e.clientX, e.clientY) as HTMLElement | null;
      const row = element?.closest<HTMLElement>("[data-tag-id]");
      let over: TagDrag["over"] = null;
      let drop: TagDrop | null = null;
      if (row) {
        const box = row.getBoundingClientRect();
        const ratio = (e.clientY - box.top) / box.height;
        const where: Where = ratio < 0.28 ? "before" : ratio > 0.72 ? "after" : "inside";
        const id = row.dataset.tagId!;
        drop = dropOnTag(tags, collapsedTags, d.id, id, where);
        if (drop) over = { id, where };
      } else if (element?.closest("[data-tag-root]")) {
        // Sur le titre « Tags » : retour au premier niveau
        drop = { parent: null, before: null };
        over = { id: "", where: "root" };
      }
      setDrag({ ...d, active, over, drop });
    };
    const onUp = () => {
      const d = dragRef.current;
      setDrag(null);
      if (!d?.active) return;
      justDragged.current = true;
      window.setTimeout(() => (justDragged.current = false), 0);
      if (d.drop) latest.current.onMoveTag(d.id, d.drop);
    };
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && setDrag(null);
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
      window.removeEventListener("keydown", onKey);
    };
    // Écouteurs posés une fois par glisser ; l'état courant est relu par référence
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [drag?.id]);

  const row = (v: View, icon: React.ReactNode, label: string, count: number | undefined, extra?: React.ButtonHTMLAttributes<HTMLButtonElement> & Partial<Record<`data-${string}`, string>>) => (
    <button
      key={JSON.stringify(v)}
      onClick={() => !justDragged.current && p.onView(v)}
      {...extra}
      className={`${styles.row} ${!p.screen && sameView(v, p.view) ? styles.selected : ""} ${p.dragging && extra?.["data-drop"] ? styles.dropTarget : ""} ${extra?.className ?? ""}`}
    >
      <span className={styles.icon}>{icon}</span>
      <span className={styles.name}>{label}</span>
      {count !== undefined && count > 0 && <span className={styles.count}>{count}</span>}
    </button>
  );

  const rows = tagRows(p.tags, p.collapsedTags);
  // La place des chevrons n'est réservée que s'il existe des sous-tags
  const nested = rows.some((r) => r.hasChildren);

  const tagRow = ({ tag, depth, hasChildren }: TagRow) => {
    const closed = p.collapsedTags.includes(tag.id);
    const over = drag?.over?.id === tag.id ? drag.over.where : null;
    return (
      <div
        key={tag.id}
        className={`${styles.tagRow} ${over === "before" ? styles.dropBefore : ""} ${over === "after" ? styles.dropAfter : ""}`}
        style={{ "--depth": depth } as React.CSSProperties}
        onContextMenu={(e) => {
          e.preventDefault();
          p.onTagMenu(tag, e.clientX, e.clientY);
        }}
      >
        {row({ kind: "tag", id: tag.id }, <TagSymbol symbol={tag.symbol} color={tag.color} icons={p.iconById} />, tag.name, p.counts.tags.get(tag.id), {
          "data-drop": "tag",
          "data-tag-id": tag.id,
          className: `${nested ? styles.nested : ""} ${over === "inside" ? styles.dropInside : ""} ${drag?.active && drag.id === tag.id ? styles.dragged : ""}`,
          onPointerDown: (e) => {
            if (e.button === 0 && !e.ctrlKey) setDrag({ id: tag.id, startX: e.clientX, startY: e.clientY, active: false, over: null, drop: null });
          },
        })}
        {hasChildren && (
          <button className={styles.disclosure} onClick={() => p.onToggleTag(tag.id)} aria-expanded={!closed} aria-label={t(closed ? "sidebar.expand" : "sidebar.collapse", { name: tag.name })}>
            {closed ? <ChevronRight size={12} /> : <ChevronDown size={12} />}
          </button>
        )}
      </div>
    );
  };

  /** Titre d'une section, qui la replie */
  const heading = (label: string, count: number, collapsed: boolean, onToggle: (collapsed: boolean) => void) => (
    <button className={styles.sectionToggle} onClick={() => onToggle(!collapsed)} aria-expanded={!collapsed}>
      {collapsed ? <ChevronRight size={12} /> : <ChevronDown size={12} />}
      <span className={styles.sectionName}>{label}</span>
      <span className={styles.sectionCount}>{count}</span>
    </button>
  );

  const formats = FORMAT_GROUPS.filter((g) => (p.counts.formats.get(g) ?? 0) > 0);

  return (
    <aside className={`${styles.sidebar} ${drag?.active ? styles.dragging : ""}`}>
      {/* À droite des boutons de la fenêtre (barre de titre transparente) ; sert aussi à la déplacer */}
      <div className={styles.toolbar} data-tauri-drag-region>
        <button className="icon-button" title={t("sidebar.newTag")} aria-label={t("sidebar.newTag")} onClick={p.onNewTag}>
          <FolderPlus size={16} strokeWidth={1.75} />
        </button>
        <button className="icon-button" title={t("sidebar.reveal")} aria-label={t("sidebar.reveal")} onClick={p.onRevealLibrary}>
          <FolderOpen size={16} strokeWidth={1.75} />
        </button>
      </div>

      <div className={styles.heading}>{t("sidebar.library")}</div>

      <label className={styles.search}>
        <Search size={14} />
        <input
          ref={searchRef}
          value={p.query}
          onChange={(e) => p.onQuery(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Escape") {
              p.onQuery("");
              (e.target as HTMLInputElement).blur();
            }
          }}
          placeholder={t("sidebar.search")}
          spellCheck={false}
        />
        {p.query ? (
          <button className={styles.clear} onClick={() => p.onQuery("")} aria-label={t("sidebar.clear")}>
            <X size={11} strokeWidth={2.5} />
          </button>
        ) : (
          <Keys combo="⌘F" />
        )}
      </label>

      <nav className={styles.list}>
        <div className={styles.block}>
          {row({ kind: "all" }, <LayoutGrid size={15} strokeWidth={1.75} />, t("sidebar.all"), p.counts.all)}
          {row({ kind: "favorites" }, <Star size={15} strokeWidth={1.75} />, t("sidebar.favorites"), p.counts.favorites, { "data-drop": "favorites" })}
          {row({ kind: "recent" }, <Clock size={15} strokeWidth={1.75} />, t("sidebar.recent"), p.counts.recent)}
          {row({ kind: "untagged" }, <Hash size={15} strokeWidth={1.75} />, t("sidebar.untagged"), p.counts.untagged)}
        </div>

        {p.searches.length > 0 && (
          <section className={styles.section}>
            <div className={styles.sectionHeader}>{heading(t("sidebar.searches"), p.searches.length, p.searchesCollapsed, p.onSearchesCollapsed)}</div>
            {!p.searchesCollapsed &&
              p.searches.map((search) =>
                row({ kind: "smart", id: search.id }, <FolderSearch size={15} strokeWidth={1.75} />, search.name, p.counts.searches.get(search.id), {
                  onContextMenu: (e) => {
                    e.preventDefault();
                    p.onSearchMenu(search, e.clientX, e.clientY);
                  },
                }),
              )}
          </section>
        )}

        <section className={styles.section}>
          <div className={`${styles.sectionHeader} ${drag?.over?.where === "root" ? styles.dropInside : ""}`} data-tag-root>
            {heading(t("sidebar.tags"), p.tags.length, p.tagsCollapsed, p.onTagsCollapsed)}
            <button className={`icon-button ${styles.sectionAction}`} onClick={p.onNewTag} title={t("sidebar.newTag")} aria-label={t("sidebar.newTag")}>
              <Plus size={13} />
            </button>
          </div>
          {!p.tagsCollapsed && (
            <>
              {p.tags.length === 0 && <p className={styles.empty}>{t("sidebar.noTags")}</p>}
              {rows.map(tagRow)}
            </>
          )}
        </section>

        {formats.length > 0 && (
          <section className={styles.section}>
            <div className={styles.sectionHeader}>{heading(t("sidebar.formats"), formats.length, p.formatsCollapsed, p.onFormatsCollapsed)}</div>
            {!p.formatsCollapsed &&
              formats.map((group) =>
                row(
                  { kind: "format", group },
                  <span className={styles.badge}>{group === "other" ? "…" : group.toUpperCase()}</span>,
                  t(`sidebar.format_${group}`),
                  p.counts.formats.get(group),
                ),
              )}
          </section>
        )}
      </nav>

      {/* Statistiques, réglages, version, puis le résumé de la bibliothèque (un clic l'affiche dans le Finder) */}
      <div className={styles.footer}>
        <button className={`${styles.row} ${styles.footerRow} ${p.screen === "stats" ? styles.selected : ""}`} onClick={p.onStats}>
          <ChartColumn size={15} strokeWidth={1.75} />
          <span className={styles.name}>{t("sidebar.stats")}</span>
        </button>
        <button className={`${styles.row} ${styles.footerRow} ${p.screen === "settings" ? styles.selected : ""}`} onClick={p.onSettings}>
          <Settings size={15} strokeWidth={1.75} />
          <span className={styles.name}>{t("sidebar.settings")}</span>
          <Keys combo="⌘," />
        </button>
        {!updatesEnabled ? (
          <div className={`${styles.row} ${styles.footerRow}`}>
            <RefreshCw size={15} strokeWidth={1.75} />
            <span className={styles.name}>{t("sidebar.version")}</span>
            {p.version && <span className={styles.count}>{p.version}</span>}
          </div>
        ) : (
        <button
          className={`${styles.row} ${styles.footerRow} ${p.updateVersion ? styles.update : ""}`}
          onClick={p.onCheckUpdate}
          title={p.version ? `${t("sidebar.version")} ${p.version}` : t("sidebar.checkUpdates")}
        >
          {p.updateVersion ? <i className={styles.updateDot} /> : <RefreshCw size={15} strokeWidth={1.75} />}
          <span className={styles.name}>
            {p.updateVersion
              ? t("sidebar.updateAvailable", { version: p.updateVersion })
              : p.upToDate
                ? t("sidebar.upToDate")
                : t("sidebar.update")}
          </span>
          {!p.updateVersion && p.version && <span className={styles.count}>{p.version}</span>}
        </button>
        )}
        <button className={styles.summary} onClick={p.onRevealLibrary} title={t("sidebar.reveal")}>
          <span className={styles.summaryBadge}>Gl</span>
          <span className={styles.summaryText}>
            <strong>Glypho</strong>
            <span className={styles.detail}>
              {p.libraryName} · {t("sidebar.summaryIcons", { count: p.counts.all })}
            </span>
          </span>
        </button>
      </div>
    </aside>
  );
});

export default Sidebar;
