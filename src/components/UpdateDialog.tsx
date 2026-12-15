import { useTranslation } from "react-i18next";
import { UpdateNotes } from "aervorn-ui";
import type { UpdateInfo } from "../api";
import { Modal } from "./Dialogs";
import dialogs from "./Dialogs.module.css";

/** Mise à jour disponible, avec ses notes de version dans la langue de l'interface. */
export default function UpdateDialog({ update, current, onInstall, onClose }: { update: UpdateInfo; current: string | null; onInstall: () => void; onClose: () => void }) {
  const { t, i18n } = useTranslation();
  return (
    <Modal onClose={onClose} width={480} label={t("update.title")}>
      <h2 className={dialogs.title}>{t("update.title")}</h2>
      <p className={dialogs.help}>{t("update.message", { version: update.version, current: current ?? "?" })}</p>
      <UpdateNotes notes={update.notes} lang={i18n.language} title={t("update.notes")} />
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
