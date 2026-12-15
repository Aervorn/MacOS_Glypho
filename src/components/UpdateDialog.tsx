import { useTranslation } from "react-i18next";
import type { UpdateInfo } from "../api";
import { notesFor, parseNotes } from "aervorn-ui";
import { Modal } from "./Dialogs";
import dialogs from "./Dialogs.module.css";
import styles from "./UpdateDialog.module.css";

/** Mise à jour disponible, avec ses notes de version dans la langue de l'interface. */
export default function UpdateDialog({ update, current, onInstall, onClose }: { update: UpdateInfo; current: string | null; onInstall: () => void; onClose: () => void }) {
  const { t, i18n } = useTranslation();
  const blocks = parseNotes(notesFor(update.notes, i18n.language));
  return (
    <Modal onClose={onClose} width={480} label={t("update.title")}>
      <h2 className={dialogs.title}>{t("update.title")}</h2>
      <p className={dialogs.help}>{t("update.message", { version: update.version, current: current ?? "?" })}</p>
      {blocks.length > 0 && (
        <div className={styles.notes}>
          <p className={styles.heading}>{t("update.notes")}</p>
          <ul>
            {blocks.map((b, i) => {
              const content = b.parts.map((part, j) =>
                part.bold ? <strong key={j}>{part.text}</strong> : part.code ? <code key={j}>{part.text}</code> : <span key={j}>{part.text}</span>,
              );
              return b.kind === "item" ? <li key={i}>{content}</li> : <p key={i}>{content}</p>;
            })}
          </ul>
        </div>
      )}
      <div className={dialogs.actions}>
        <button className={dialogs.button} onClick={onClose}>
          {t("update.later")}
        </button>
        <button className={dialogs.primary} autoFocus onClick={onInstall}>
          {t("update.install")}
        </button>
      </div>
    </Modal>
  );
}
