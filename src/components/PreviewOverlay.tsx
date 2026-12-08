import { useEffect } from "react";
import { useTranslation } from "react-i18next";
import { ChevronLeft, ChevronRight, X } from "lucide-react";
import { iconUrl, type Icon, type PreviewBg } from "../api";
import { pixelated, toneOf } from "./IconGrid";
import styles from "./PreviewOverlay.module.css";

const SIZES = [16, 32, 64, 128];

/** Grand aperçu (Espace ou double-clic), avec l'icône aux tailles usuelles. ← → passent à la voisine. */
export default function PreviewOverlay({ icon, bg, contrast, onPrev, onNext, onClose }: { icon: Icon; bg: PreviewBg; contrast: boolean; onPrev: () => void; onNext: () => void; onClose: () => void }) {
  const { t } = useTranslation();
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" || e.key === " ") {
        e.preventDefault();
        e.stopPropagation();
        onClose();
      } else if (e.key === "ArrowLeft") {
        e.preventDefault();
        onPrev();
      } else if (e.key === "ArrowRight") {
        e.preventDefault();
        onNext();
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [onClose, onPrev, onNext]);

  const big = icon.info.format === "svg" ? iconUrl(icon) : iconUrl(icon, 1024);
  const surface = bg === "checker" ? "checker" : bg === "light" ? styles.light : styles.dark;
  const tone = contrast ? toneOf(icon) : undefined;
  return (
    <div className={styles.backdrop} onMouseDown={onClose}>
      <div className={styles.panel} onMouseDown={(e) => e.stopPropagation()} role="dialog" aria-label={icon.name}>
        <div className={styles.header}>
          <span className={styles.title}>{icon.name}</span>
          <button onClick={onClose} aria-label={t("dialog.close")}>
            <X size={16} />
          </button>
        </div>
        <div className={`${styles.stage} ${surface}`} data-tone={tone}>
          <button className={styles.nav} onClick={onPrev} aria-label={t("preview.previous")}>
            <ChevronLeft size={20} />
          </button>
          <img src={big} alt="" draggable={false} className={pixelated(icon, 420) ? styles.pixelated : undefined} />
          <button className={styles.nav} onClick={onNext} aria-label={t("preview.next")}>
            <ChevronRight size={20} />
          </button>
        </div>
        <div className={`${styles.sizes} ${surface}`} data-tone={tone}>
          {SIZES.map((s) => (
            <figure key={s}>
              <img src={icon.info.format === "svg" ? iconUrl(icon) : iconUrl(icon, Math.max(32, s * 2))} alt="" style={{ width: s, height: s }} draggable={false} />
              <figcaption>{s}</figcaption>
            </figure>
          ))}
        </div>
      </div>
    </div>
  );
}
