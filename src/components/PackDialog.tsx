import { useState } from "react";
import { useTranslation } from "react-i18next";
import type { PackOptions, ReactFlavor, XcassetsMode } from "../api";
import { Modal } from "./Dialogs";
import dialogs from "./Dialogs.module.css";
import styles from "./PackDialog.module.css";

/** Réglages de la fenêtre, retenus d'un export à l'autre (sans le nom du pack) */
export interface PackChoices {
  sprite: boolean;
  xcassets: boolean;
  xcassetsMode: XcassetsMode;
  xcassetsSize: number;
  react: boolean;
  reactFlavor: ReactFlavor;
}

export const DEFAULT_PACK: PackChoices = { sprite: true, xcassets: false, xcassetsMode: "vector", xcassetsSize: 32, react: false, reactFlavor: "tsxCurrentColor" };

const BASE_SIZES = [16, 20, 24, 28, 32, 40, 48, 64];

interface Props {
  count: number;
  initialName: string;
  initial: PackChoices;
  busy: boolean;
  onExport: (options: PackOptions, choices: PackChoices) => void;
  onClose: () => void;
}

/** Export en pack : sprite SVG, catalogue d'assets Xcode, composants React, dans un nouveau dossier. */
export default function PackDialog({ count, initialName, initial, busy, onExport, onClose }: Props) {
  const { t } = useTranslation();
  const [name, setName] = useState(initialName);
  const [c, setC] = useState<PackChoices>(initial);
  const set = (patch: Partial<PackChoices>) => setC((v) => ({ ...v, ...patch }));
  const empty = !c.sprite && !c.xcassets && !c.react;

  const submit = () =>
    onExport(
      {
        name: name.trim() || "Glypho",
        sprite: c.sprite,
        xcassets: c.xcassets ? c.xcassetsMode : null,
        xcassetsSize: c.xcassetsSize,
        react: c.react ? c.reactFlavor : null,
      },
      c,
    );

  return (
    <Modal onClose={busy ? () => undefined : onClose} label={t("pack.label")} width={500}>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (!empty && !busy) submit();
        }}
      >
        <h2 className={dialogs.title}>{t("pack.title", { count })}</h2>
        <label className={styles.nameRow}>
          <span>{t("pack.name")}</span>
          <input className="field" value={name} onChange={(e) => setName(e.target.value)} spellCheck={false} />
        </label>

        <label className={styles.check}>
          <input type="checkbox" checked={c.sprite} onChange={(e) => set({ sprite: e.target.checked })} />
          <span>
            <span className={styles.label}>{t("pack.sprite")}</span>
            <span className={styles.help}>{t("pack.spriteHelp")}</span>
          </span>
        </label>

        <label className={styles.check}>
          <input type="checkbox" checked={c.xcassets} onChange={(e) => set({ xcassets: e.target.checked })} />
          <span>
            <span className={styles.label}>{t("pack.xcassets")}</span>
            <span className={styles.help}>{t("pack.xcassetsHelp")}</span>
          </span>
        </label>
        {c.xcassets && (
          <div className={styles.sub}>
            <select className={styles.select} value={c.xcassetsMode} onChange={(e) => set({ xcassetsMode: e.target.value as XcassetsMode })}>
              <option value="vector">{t("pack.xcassets_vector")}</option>
              <option value="png">{t("pack.xcassets_png")}</option>
            </select>
            <label className={styles.inline}>
              {c.xcassetsMode === "vector" ? t("pack.baseSizeBitmaps") : t("pack.baseSize")}
              <select className={styles.select} value={c.xcassetsSize} onChange={(e) => set({ xcassetsSize: Number(e.target.value) })}>
                {BASE_SIZES.map((s) => (
                  <option key={s} value={s}>
                    {t("pack.points", { size: s })}
                  </option>
                ))}
              </select>
            </label>
          </div>
        )}

        <label className={styles.check}>
          <input type="checkbox" checked={c.react} onChange={(e) => set({ react: e.target.checked })} />
          <span>
            <span className={styles.label}>{t("pack.react")}</span>
            <span className={styles.help}>{t("pack.reactHelp")}</span>
          </span>
        </label>
        {c.react && (
          <div className={styles.sub}>
            <select className={styles.select} value={c.reactFlavor} onChange={(e) => set({ reactFlavor: e.target.value as ReactFlavor })}>
              <option value="tsxCurrentColor">{t("pack.react_tsxCurrentColor")}</option>
              <option value="tsx">{t("pack.react_tsx")}</option>
              <option value="jsx">{t("pack.react_jsx")}</option>
            </select>
          </div>
        )}

        <p className={styles.note}>{t("pack.note")}</p>
        <div className={dialogs.actions}>
          <button type="button" className={dialogs.button} onClick={onClose} disabled={busy}>
            {t("dialog.cancel")}
          </button>
          <button type="submit" className={dialogs.primary} disabled={empty || busy}>
            {busy ? t("export.working") : t("export.choose")}
          </button>
        </div>
      </form>
    </Modal>
  );
}
