import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { Modal } from "./Dialogs";
import styles from "./Dialogs.module.css";

/** Sites d'un texte (un par ligne, ou séparés par des espaces ou des virgules) ; même règle que `glypho_core::favicon::sites_in_text`. */
export function sitesIn(text: string): string[] {
  const seen = new Set<string>();
  const out: string[] = [];
  for (const word of text.split(/[\s,;]+/)) {
    const w = word.replace(/^[<>"',]+|[<>"',]+$/g, "");
    if (!w) continue;
    const withScheme = w.includes("://") ? w : `https://${w}`;
    let host = "";
    try {
      const url = new URL(withScheme);
      if (url.protocol !== "http:" && url.protocol !== "https:") continue;
      host = url.hostname;
    } catch {
      continue;
    }
    if (!host.includes(".") || seen.has(w)) continue;
    seen.add(w);
    out.push(w);
  }
  return out;
}

interface Props {
  onImport: (sites: string[]) => void;
  onClose: () => void;
}

/** Télécharge les favicons de plusieurs sites : un nom de domaine ou une adresse par ligne. */
export default function FaviconDialog({ onImport, onClose }: Props) {
  const { t } = useTranslation();
  const [text, setText] = useState("");
  const sites = useMemo(() => sitesIn(text), [text]);
  const title = t("favicons.title");
  return (
    <Modal onClose={onClose} width={440} label={title}>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (sites.length) onImport(sites);
        }}
      >
        <h2 className={styles.title}>{title}</h2>
        <p className={styles.help}>{t("favicons.help")}</p>
        <textarea className="field" style={{ marginTop: 12, minHeight: 120, resize: "vertical" }} value={text} onChange={(e) => setText(e.target.value)} placeholder={t("favicons.placeholder")} aria-label={title} spellCheck={false} autoFocus />
        <div className={styles.actions}>
          <button type="button" className={styles.button} onClick={onClose}>
            {t("dialog.cancel")}
          </button>
          <button type="submit" className={styles.primary} disabled={sites.length === 0}>
            {t("favicons.download", { count: sites.length })}
          </button>
        </div>
      </form>
    </Modal>
  );
}
