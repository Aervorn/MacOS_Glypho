import { useState } from "react";
import { useTranslation } from "react-i18next";
import type { Icon } from "../api";
import { formatBytes } from "../library";
import { Modal } from "./Dialogs";
import styles from "./Dialogs.module.css";

/** Plus grands côtés proposés (pixels) ; 1024 est la taille d'une icône d'app macOS. */
const SIDES = [512, 1024, 2048];

/** Formats que l'optimisation sait alléger (comme `glypho_core::optimize`) : pas les GIF, ICO ni ICNS. */
const OPTIMIZABLE = new Set(["svg", "png", "jpeg", "webp", "bmp", "tiff"]);

interface Props {
  icons: Icon[];
  /** Vrai quand l'optimisation porte sur toute la bibliothèque (rien n'était sélectionné) */
  everything: boolean;
  onOptimize: (maxSide: number) => void;
  onClose: () => void;
}

/** Allège les icônes trop lourdes : images réduites, PNG compactés, SVG nettoyés. Les originaux vont à la Corbeille. */
export default function OptimizeDialog({ icons, everything, onOptimize, onClose }: Props) {
  const { t, i18n } = useTranslation();
  const [side, setSide] = useState(1024);
  const candidates = icons.filter((i) => i.info.format && OPTIMIZABLE.has(i.info.format));
  const oversized = candidates.filter((i) => i.info.format !== "svg" && Math.max(i.info.width, i.info.height) > side);
  const weight = candidates.reduce((sum, i) => sum + i.info.bytes, 0);
  const title = t("optimize.title");
  return (
    <Modal onClose={onClose} width={440} label={title}>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (candidates.length) onOptimize(side);
        }}
      >
        <h2 className={styles.title}>{title}</h2>
        <p className={styles.help}>{everything ? t("optimize.helpAll") : t("optimize.help")}</p>
        <label style={{ display: "flex", alignItems: "center", gap: 8, marginTop: 14 }}>
          <span>{t("optimize.maxSide")}</span>
          <select className="field" style={{ width: "auto" }} value={side} onChange={(e) => setSide(Number(e.target.value))}>
            {SIDES.map((s) => (
              <option key={s} value={s}>
                {s} px
              </option>
            ))}
          </select>
        </label>
        <p className={styles.help} style={{ marginTop: 12 }}>
          {t("optimize.summary", { count: candidates.length, size: formatBytes(weight, i18n.language), big: oversized.length })}
        </p>
        <p className={styles.help} style={{ marginTop: 8 }}>
          {t("optimize.trash")}
        </p>
        <div className={styles.actions}>
          <button type="button" className={styles.button} onClick={onClose}>
            {t("dialog.cancel")}
          </button>
          <button type="submit" className={styles.primary} disabled={candidates.length === 0} autoFocus>
            {t("optimize.run")}
          </button>
        </div>
      </form>
    </Modal>
  );
}
