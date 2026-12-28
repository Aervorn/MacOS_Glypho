import { memo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Star } from "lucide-react";
import { iconUrl, type Icon } from "../api";
import styles from "./IconGrid.module.css";

interface Props {
  icons: Icon[];
  selection: Set<string>;
  thumbSize: number;
  /** Fond de contraste sous les icônes trop sombres ou trop claires (réglage) */
  contrast: boolean;
  emptyText: string;
  emptyHelp?: string;
  onPointerDownIcon: (icon: Icon, e: React.PointerEvent) => void;
  onOpen: (icon: Icon) => void;
  onContextMenu: (icon: Icon, x: number, y: number) => void;
  onBackgroundClick: () => void;
  /** Sélection au cadre : identifiants des icônes touchées (en plus de la sélection de départ avec ⇧ ou ⌘) */
  onMarquee: (ids: string[]) => void;
}

/** Image de la vignette : un SVG est affiché tel quel (net à toutes les tailles), le reste en PNG
 * préparé par Rust au double de la taille affichée (écran Retina). */
export function thumbSrc(icon: Icon, displaySize: number): string {
  if (icon.info.format === "svg") return iconUrl(icon);
  return iconUrl(icon, Math.min(1024, Math.ceil((displaySize * 2) / 64) * 64));
}

/** Une icône surtout très sombre (texte noir…) ou très claire (logo blanc) : elle reçoit un fond de contraste,
 * posé par le CSS seulement dans l'apparence où elle se confondrait avec la grille. */
export function toneOf(icon: Icon): "dark" | "light" | undefined {
  const tone = icon.info.tone;
  // Une icône qui a son propre fond reste lisible telle quelle
  if (!tone || tone.framed) return undefined;
  if (tone.dark >= 0.25 && tone.dark >= tone.light) return "dark";
  if (tone.light >= 0.25) return "light";
  return undefined;
}

/** Une petite image bitmap (16 px…) agrandie reste en pixels nets plutôt que floue. */
export const pixelated = (icon: Icon, displaySize: number) =>
  icon.info.format !== "svg" && Math.max(icon.info.width, icon.info.height) < displaySize;

const Tile = memo(function Tile({
  icon,
  selected,
  size,
  contrast,
  onPointerDown,
  onOpen,
  onContextMenu,
}: {
  icon: Icon;
  selected: boolean;
  size: number;
  contrast: boolean;
  onPointerDown: (icon: Icon, e: React.PointerEvent) => void;
  onOpen: (icon: Icon) => void;
  onContextMenu: (icon: Icon, x: number, y: number) => void;
}) {
  return (
    <div
      className={`${styles.tile} ${selected ? styles.selected : ""}`}
      data-icon-id={icon.id}
      onPointerDown={(e) => onPointerDown(icon, e)}
      onDoubleClick={() => onOpen(icon)}
      onContextMenu={(e) => {
        e.preventDefault();
        e.stopPropagation();
        onContextMenu(icon, e.clientX, e.clientY);
      }}
      title={icon.name}
    >
      <div className={styles.thumb} style={{ width: size, height: size }} data-tone={contrast ? toneOf(icon) : undefined}>
        <img
          src={thumbSrc(icon, size)}
          alt=""
          loading="lazy"
          decoding="async"
          draggable={false}
          className={pixelated(icon, size) ? styles.pixelated : undefined}
        />
        {icon.favorite && <Star size={12} className={styles.star} fill="currentColor" />}
      </div>
      <span className={styles.name}>{icon.name}</span>
      <span className={styles.meta}>{(icon.info.format ?? "?").toUpperCase()}</span>
    </div>
  );
});

export default function IconGrid({ icons, selection, thumbSize, contrast, emptyText, emptyHelp, onPointerDownIcon, onOpen, onContextMenu, onBackgroundClick, onMarquee }: Props) {
  const { t } = useTranslation();
  const scroll = useRef<HTMLDivElement>(null);
  /** Cadre tracé, en coordonnées du contenu (il suit donc le défilement) */
  const [box, setBox] = useState<{ x: number; y: number; w: number; h: number } | null>(null);

  /** Cliquer-glisser sur le fond de la grille trace un cadre : les icônes qu'il touche sont sélectionnées. */
  const startMarquee = (e: React.PointerEvent<HTMLDivElement>) => {
    const target = e.target as HTMLElement;
    if (e.button !== 0 || e.ctrlKey || !(target === e.currentTarget || target.dataset.grid !== undefined)) return;
    const el = scroll.current;
    if (!el) return;
    const additive = e.shiftKey || e.metaKey;
    const base = additive ? [...selection] : [];
    const origin = el.getBoundingClientRect();
    // Position dans le contenu, défilement compris
    const toContent = (clientX: number, clientY: number) => ({ x: clientX - origin.left + el.scrollLeft, y: clientY - origin.top + el.scrollTop });
    const start = toContent(e.clientX, e.clientY);
    let active = false;
    let last = { x: e.clientX, y: e.clientY };

    const update = () => {
      const now = toContent(last.x, last.y);
      const x = Math.min(start.x, now.x);
      const y = Math.min(start.y, now.y);
      const w = Math.abs(now.x - start.x);
      const h = Math.abs(now.y - start.y);
      setBox({ x, y, w, h });
      const hits: string[] = [];
      el.querySelectorAll<HTMLElement>("[data-icon-id]").forEach((tile) => {
        const r = tile.getBoundingClientRect();
        const left = r.left - origin.left + el.scrollLeft;
        const top = r.top - origin.top + el.scrollTop;
        if (left < x + w && left + r.width > x && top < y + h && top + r.height > y) hits.push(tile.dataset.iconId!);
      });
      onMarquee([...new Set([...base, ...hits])]);
    };

    const onMove = (m: PointerEvent) => {
      last = { x: m.clientX, y: m.clientY };
      if (!active && Math.hypot(m.clientX - e.clientX, m.clientY - e.clientY) < 4) return;
      active = true;
      // Près du bord haut ou bas, la grille défile pour atteindre les icônes plus loin
      if (m.clientY < origin.top + 24) el.scrollTop -= 16;
      else if (m.clientY > origin.bottom - 24) el.scrollTop += 16;
      update();
    };
    const end = () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", end);
      window.removeEventListener("pointercancel", end);
      setBox(null);
      // Un simple clic sur le fond désélectionne (sauf avec ⇧ ou ⌘)
      if (!active && !additive) onBackgroundClick();
    };
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", end);
    window.addEventListener("pointercancel", end);
  };

  if (icons.length === 0) {
    return (
      <div className={styles.empty} onMouseDown={onBackgroundClick}>
        <p className={styles.emptyTitle}>{emptyText}</p>
        {emptyHelp && <p className={styles.emptyHelp}>{emptyHelp}</p>}
      </div>
    );
  }
  return (
    <div
      ref={scroll}
      className={styles.scroll}
      onPointerDown={startMarquee}
      role="listbox"
      aria-multiselectable
      aria-label={t("grid.label")}
    >
      <div className={styles.grid} data-grid style={{ gridTemplateColumns: `repeat(auto-fill, minmax(${thumbSize + 28}px, 1fr))` }}>
        {icons.map((icon) => (
          <Tile
            key={icon.id}
            icon={icon}
            selected={selection.has(icon.id)}
            size={thumbSize}
            contrast={contrast}
            onPointerDown={onPointerDownIcon}
            onOpen={onOpen}
            onContextMenu={onContextMenu}
          />
        ))}
      </div>
      {box && <div className={styles.marquee} style={{ left: box.x, top: box.y, width: box.w, height: box.h }} />}
    </div>
  );
}
