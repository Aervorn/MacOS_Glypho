import { useTranslation } from "react-i18next";
import type { Progress } from "../api";
import styles from "./ProgressOverlay.module.css";

interface Props {
  progress: Progress;
  cancelling: boolean;
  onCancel: () => void;
}

/** Barre de progression d'une tâche longue (import, favicons, optimisation), avec le bouton Annuler. */
export default function ProgressOverlay({ progress, cancelling, onCancel }: Props) {
  const { t } = useTranslation();
  const { task, phase, done, total, name } = progress;
  // Tant qu'on ne connaît pas le total (démarrage), la barre reste indéterminée
  const known = total > 0;
  const percent = known ? Math.min(100, Math.round((done / total) * 100)) : 0;
  const title = t(`progress.${task}.${phase}`);
  return (
    <div className={styles.backdrop}>
      <div className={styles.dialog} role="dialog" aria-label={title} aria-busy="true">
        <h2 className={styles.title}>{title}</h2>
        <div className={styles.track} role="progressbar" aria-valuemin={0} aria-valuemax={total} aria-valuenow={done}>
          <div className={known ? styles.bar : `${styles.bar} ${styles.indeterminate}`} style={known ? { width: `${percent}%` } : undefined} />
        </div>
        <div className={styles.line}>
          <span className={styles.name}>{cancelling ? t("progress.cancelling") : name}</span>
          {known && (
            <span className={styles.count}>
              {done} / {total}
            </span>
          )}
        </div>
        <div className={styles.actions}>
          <button type="button" className={styles.button} onClick={onCancel} disabled={cancelling}>
            {t("dialog.cancel")}
          </button>
        </div>
      </div>
    </div>
  );
}
