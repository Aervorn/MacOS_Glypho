import { useState } from "react";
import { useTranslation } from "react-i18next";
import type { ExportOptions, Icon } from "../api";
import { Modal } from "./Dialogs";
import dialogs from "./Dialogs.module.css";
import styles from "./ExportDialog.module.css";

/** Tailles PNG proposées (0 = taille d'origine). */
const PNG_SIZES = [16, 24, 32, 48, 64, 128, 256, 512, 1024, 0];

interface Props {
  icons: Icon[];
  initial: ExportOptions;
  busy: boolean;
  /** Choisit le dossier puis exporte ; les options sont retenues pour la prochaine fois. */
  onExport: (options: ExportOptions) => void;
  onClose: () => void;
}

export default function ExportDialog({ icons, initial, busy, onExport, onClose }: Props) {
  const { t } = useTranslation();
  const [options, setOptions] = useState<ExportOptions>(initial);
  const [png, setPng] = useState(initial.pngSizes.length > 0);
  const bitmaps = icons.filter((i) => i.info.format !== "svg").length;
  const final: ExportOptions = { ...options, pngSizes: png ? options.pngSizes : [] };
  const empty = !final.svg && final.pngSizes.length === 0 && !final.ico && !final.icns;

  const toggleSize = (size: number) =>
    setOptions((o) => ({ ...o, pngSizes: o.pngSizes.includes(size) ? o.pngSizes.filter((s) => s !== size) : [...o.pngSizes, size].sort((a, b) => a - b) }));

  const check = (label: string, help: string | null, value: boolean, onChange: (v: boolean) => void) => (
    <label className={styles.check}>
      <input type="checkbox" checked={value} onChange={(e) => onChange(e.target.checked)} />
      <span>
        <span className={styles.checkLabel}>{label}</span>
        {help && <span className={styles.help}>{help}</span>}
      </span>
    </label>
  );

  return (
    <Modal onClose={busy ? () => undefined : onClose} width={460} label={t("export.title")}>
      <h2 className={dialogs.title}>{icons.length === 1 ? t("export.titleOne", { name: icons[0].name }) : t("export.titleCount", { count: icons.length })}</h2>

      {check(t("export.svg"), bitmaps > 0 ? t("export.svgHelp") : null, options.svg, (svg) => setOptions((o) => ({ ...o, svg })))}
      {options.svg && bitmaps > 0 && (
        <div className={styles.nested}>{check(t("export.vectorize"), t("export.vectorizeHelp"), options.vectorize, (vectorize) => setOptions((o) => ({ ...o, vectorize })))}</div>
      )}
      {check(t("export.png"), null, png, setPng)}
      {png && (
        <div className={styles.sizes}>
          {PNG_SIZES.map((size) => (
            <button key={size} className={options.pngSizes.includes(size) ? styles.sizeOn : styles.size} onClick={() => toggleSize(size)} aria-pressed={options.pngSizes.includes(size)}>
              {size === 0 ? t("export.original") : size}
            </button>
          ))}
        </div>
      )}
      {check(t("export.ico"), t("export.icoHelp"), options.ico, (ico) => setOptions((o) => ({ ...o, ico })))}
      {check(t("export.icns"), t("export.icnsHelp"), options.icns, (icns) => setOptions((o) => ({ ...o, icns })))}

      <p className={styles.note}>{t("export.noOverwrite")}</p>

      <div className={dialogs.actions}>
        <button className={dialogs.button} onClick={onClose} disabled={busy}>
          {t("dialog.cancel")}
        </button>
        <button className={dialogs.primary} disabled={empty || busy || (png && options.pngSizes.length === 0)} onClick={() => onExport(final)}>
          {busy ? t("export.working") : t("export.choose")}
        </button>
      </div>
    </Modal>
  );
}
