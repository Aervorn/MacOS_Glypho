import { useTranslation } from "react-i18next";
import { FolderOpen } from "lucide-react";
import icon from "../assets/app-icon.png";
import styles from "./Welcome.module.css";

/** Premier lancement (ou bibliothèque introuvable) : choix du dossier de la bibliothèque. */
export default function Welcome({ missingPath, error, onChoose }: { missingPath: string | null; error: string | null; onChoose: () => void }) {
  const { t } = useTranslation();
  return (
    <div className={styles.welcome} data-tauri-drag-region>
      <div className={styles.card}>
        <img src={icon} alt="" className={styles.icon} draggable={false} />
        <h1>{t("welcome.title")}</h1>
        <p className={styles.subtitle}>{t("welcome.subtitle")}</p>
        {missingPath && <p className={styles.warning}>{t("welcome.missing", { path: missingPath })}</p>}
        {error && <p className={styles.warning}>{error}</p>}
        <p className={styles.text}>{t("welcome.text")}</p>
        <button className={styles.button} onClick={onChoose} autoFocus>
          <FolderOpen size={16} />
          {t("welcome.choose")}
        </button>
        <p className={styles.small}>{t("welcome.structure")}</p>
      </div>
    </div>
  );
}
