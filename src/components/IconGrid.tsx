import { memo } from "react";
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

export default function IconGrid({ icons, selection, thumbSize, contrast, emptyText, emptyHelp, onPointerDownIcon, onOpen, onContextMenu, onBackgroundClick }: Props) {
  const { t } = useTranslation();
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
      className={styles.scroll}
      onPointerDown={(e) => {
        if (e.target === e.currentTarget || (e.target as HTMLElement).dataset.grid !== undefined) onBackgroundClick();
      }}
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
    </div>
  );
}
