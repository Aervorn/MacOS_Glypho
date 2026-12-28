import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Check } from "lucide-react";
import { iconUrl, type DuplicateGroup, type Icon } from "../api";
import { Modal } from "./Dialogs";
import { pixelated, toneOf } from "./IconGrid";
import styles from "./DuplicatesDialog.module.css";

interface Props {
  groups: DuplicateGroup[];
  icons: Map<string, Icon>;
  /** Ouverte juste après un import (sinon : « Rechercher les doublons ») */
  afterImport: boolean;
  contrast: boolean;
  /** Fusionne ; `false` si ça a échoué (le groupe reste affiché) */
  onMerge: (keep: string, others: string[]) => Promise<boolean>;
  onKeepApart: (ids: string[]) => Promise<boolean>;
  onClose: () => void;
}

/** Icônes identiques ou presque, par groupes : choisir celle à garder, puis fusionner ou laisser séparées. */
export default function DuplicatesDialog(p: Props) {
  const { t } = useTranslation();
  const [groups, setGroups] = useState(() => p.groups.map((g) => ({ ...g, ids: g.ids.filter((id) => p.icons.has(id)) })).filter((g) => g.ids.length > 1));
  const [busy, setBusy] = useState(false);

  const done = (index: number) => setGroups((gs) => gs.filter((_, i) => i !== index));
  const choose = (index: number, keep: string) => setGroups((gs) => gs.map((g, i) => (i === index ? { ...g, keep } : g)));

  const merge = async (index: number) => {
    const g = groups[index];
    setBusy(true);
    if (await p.onMerge(g.keep, g.ids.filter((id) => id !== g.keep))) done(index);
    setBusy(false);
  };

  const mergeAll = async () => {
    setBusy(true);
    // Du dernier au premier : les indices des groupes restants ne bougent pas
    for (let i = groups.length - 1; i >= 0; i--) {
      const g = groups[i];
      if (await p.onMerge(g.keep, g.ids.filter((id) => id !== g.keep))) done(i);
      else break;
    }
    setBusy(false);
  };

  const apart = async (index: number) => {
    setBusy(true);
    if (await p.onKeepApart(groups[index].ids)) done(index);
    setBusy(false);
  };

  const describe = (icon: Icon) =>
    [(icon.info.format ?? "?").toUpperCase(), icon.info.width && icon.info.height ? `${icon.info.width} × ${icon.info.height}` : ""].filter(Boolean).join(" · ");

  return (
    <Modal onClose={busy ? () => undefined : p.onClose} label={t("duplicates.title")} width={760}>
      <div className={styles.dialog}>
        <h2 className={styles.title}>{p.afterImport ? t("duplicates.titleImport") : t("duplicates.title")}</h2>
        <p className={styles.help}>{t("duplicates.help")}</p>
        <div className={styles.list}>
          {groups.length === 0 && <p className={styles.empty}>{p.groups.length ? t("duplicates.allDone") : t("duplicates.none")}</p>}
          {groups.map((group, index) => (
            <section key={group.ids.join()} className={styles.group}>
              <div className={styles.cards}>
                {group.ids.map((id) => {
                  const icon = p.icons.get(id);
                  // Icône retirée entre-temps (fusionnée, ou supprimée dans le Finder)
                  if (!icon) return null;
                  const kept = id === group.keep;
                  return (
                    <button key={id} type="button" className={kept ? styles.cardKept : styles.card} onClick={() => choose(index, id)} aria-pressed={kept} title={icon.name}>
                      <span className={`${styles.thumb} checker`} data-tone={p.contrast ? toneOf(icon) : undefined}>
                        <img src={icon.info.format === "svg" ? iconUrl(icon) : iconUrl(icon, 128)} alt="" draggable={false} className={pixelated(icon, 56) ? styles.pixelated : undefined} />
                      </span>
                      <span className={styles.name}>{icon.name}</span>
                      <span className={styles.meta}>{describe(icon)}</span>
                      {icon.tags.length > 0 && <span className={styles.meta}>{t("duplicates.tags", { count: icon.tags.length })}</span>}
                      {kept && (
                        <span className={styles.badge}>
                          <Check size={10} strokeWidth={3} /> {t("duplicates.keep")}
                        </span>
                      )}
                    </button>
                  );
                })}
              </div>
              <div className={styles.actions}>
                <button type="button" className="button primary" disabled={busy} onClick={() => void merge(index)}>
                  {t("duplicates.merge")}
                </button>
                <button type="button" className="button plain" disabled={busy} onClick={() => void apart(index)}>
                  {t("duplicates.apart")}
                </button>
              </div>
            </section>
          ))}
        </div>
        <div className={styles.footer}>
          <span className={styles.note}>{t("duplicates.trash")}</span>
          <span className={styles.spacer} />
          <button type="button" className="button" onClick={p.onClose} disabled={busy}>
            {groups.length ? t("duplicates.later") : t("dialog.close")}
          </button>
          {groups.length > 1 && (
            <button type="button" className="button primary" onClick={() => void mergeAll()} disabled={busy}>
              {t("duplicates.mergeAll", { count: groups.length })}
            </button>
          )}
        </div>
      </div>
    </Modal>
  );
}
