import { useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { iconUrl, type Icon } from "../api";
import { TAG_COLORS, tagColor } from "../library";
import TagSymbol, { EMOJIS, SYMBOLS } from "./TagSymbol";
import styles from "./Dialogs.module.css";

/** Ferme la fenêtre avec Échap. */
export function useEscape(onClose: () => void) {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.stopPropagation();
      onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);
}

/** Fond assombri et cadre d'une petite fenêtre. */
export function Modal({ onClose, children, width, label }: { onClose: () => void; children: React.ReactNode; width?: number; label?: string }) {
  useEscape(onClose);
  return (
    <div className={styles.backdrop} onMouseDown={onClose}>
      <div className={styles.dialog} style={width ? { width } : undefined} role="dialog" aria-label={label} onMouseDown={(e) => e.stopPropagation()}>
        {children}
      </div>
    </div>
  );
}

interface PromptProps {
  title: string;
  initial?: string;
  placeholder?: string;
  confirmLabel: string;
  onSubmit: (value: string) => void;
  onClose: () => void;
}

/** Petite fenêtre avec un champ de texte (renommer…). */
export function PromptDialog({ title, initial = "", placeholder, confirmLabel, onSubmit, onClose }: PromptProps) {
  const { t } = useTranslation();
  const [value, setValue] = useState(initial);
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => {
    input.current?.focus();
    input.current?.select();
  }, [initial]);
  const valid = value.trim().length > 0;
  return (
    <Modal onClose={onClose} label={title}>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (!valid) return;
          onSubmit(value.trim());
          onClose();
        }}
      >
        <h2 className={styles.title}>{title}</h2>
        <input ref={input} className="field" value={value} onChange={(e) => setValue(e.target.value)} placeholder={placeholder} spellCheck={false} />
        <div className={styles.actions}>
          <button type="button" className={styles.button} onClick={onClose}>
            {t("dialog.cancel")}
          </button>
          <button type="submit" className={styles.primary} disabled={!valid}>
            {confirmLabel}
          </button>
        </div>
      </form>
    </Modal>
  );
}

/** Modification d'une collection intelligente : son nom et la recherche qu'elle retient. */
export function SearchDialog({ initialName, initialQuery, onSubmit, onClose }: { initialName: string; initialQuery: string; onSubmit: (name: string, query: string) => void; onClose: () => void }) {
  const { t } = useTranslation();
  const [name, setName] = useState(initialName);
  const [query, setQuery] = useState(initialQuery);
  const title = t("dialog.editSearchTitle");
  const valid = name.trim().length > 0;
  return (
    <Modal onClose={onClose} label={title}>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (!valid) return;
          onSubmit(name.trim(), query.trim());
          onClose();
        }}
      >
        <h2 className={styles.title}>{title}</h2>
        <input className="field" value={name} onChange={(e) => setName(e.target.value)} placeholder={t("dialog.searchName")} aria-label={t("dialog.searchName")} spellCheck={false} autoFocus />
        <input className="field" value={query} onChange={(e) => setQuery(e.target.value)} placeholder={t("dialog.searchQuery")} aria-label={t("dialog.searchQuery")} spellCheck={false} />
        <div className={styles.actions}>
          <button type="button" className={styles.button} onClick={onClose}>
            {t("dialog.cancel")}
          </button>
          <button type="submit" className={styles.primary} disabled={!valid}>
            {t("dialog.save")}
          </button>
        </div>
      </form>
    </Modal>
  );
}

interface TagDialogProps {
  title: string;
  initialName?: string;
  initialColor?: string;
  initialSymbol?: string;
  /** Icônes de la bibliothèque, proposées comme symbole */
  icons: Icon[];
  confirmLabel: string;
  onSubmit: (name: string, color: string, symbol: string) => void;
  onClose: () => void;
}

type SymbolTab = "symbols" | "emoji" | "library";

/** Dernier caractère visible d'un texte (un emoji composé compte pour un). */
function lastGrapheme(text: string): string | null {
  const parts = [...new Intl.Segmenter(undefined, { granularity: "grapheme" }).segment(text)].map((p) => p.segment);
  const last = parts.at(-1);
  return last && last.trim() ? last : null;
}

/** Nom, couleur et symbole d'un tag (création ou modification). */
export function TagDialog({ title, initialName = "", initialColor = "blue", initialSymbol = "", icons, confirmLabel, onSubmit, onClose }: TagDialogProps) {
  const { t } = useTranslation();
  const [name, setName] = useState(initialName);
  const [color, setColor] = useState(initialColor);
  const [symbol, setSymbol] = useState(initialSymbol);
  const [tab, setTab] = useState<SymbolTab>(initialSymbol.startsWith("emoji:") ? "emoji" : initialSymbol.startsWith("icon:") ? "library" : "symbols");
  const [query, setQuery] = useState("");
  const valid = name.trim().length > 0;
  const byId = useMemo(() => new Map(icons.map((i) => [i.id, i])), [icons]);
  const found = useMemo(() => {
    const q = query.trim().toLowerCase();
    return (q ? icons.filter((i) => i.name.toLowerCase().includes(q)) : icons).slice(0, 120);
  }, [icons, query]);

  const cell = (key: string, value: string, content: React.ReactNode, label?: string) => (
    <button
      key={key}
      type="button"
      className={value === symbol ? styles.cellActive : styles.cell}
      title={label}
      aria-label={label}
      aria-pressed={value === symbol}
      onClick={() => setSymbol(value)}
    >
      {content}
    </button>
  );

  return (
    <Modal onClose={onClose} label={title} width={440}>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (!valid) return;
          onSubmit(name.trim(), color, symbol);
          onClose();
        }}
      >
        <h2 className={styles.title}>{title}</h2>
        <div className={styles.nameRow}>
          <span className={styles.symbolPreview}>
            <TagSymbol symbol={symbol} color={color} icons={byId} size={18} />
          </span>
          <input autoFocus className="field" value={name} onChange={(e) => setName(e.target.value)} placeholder={t("dialog.tagName")} spellCheck={false} />
        </div>
        <div className={styles.swatches} role="radiogroup" aria-label={t("dialog.tagColor")}>
          {TAG_COLORS.map((c) => (
            <button
              key={c}
              type="button"
              role="radio"
              aria-checked={c === color}
              title={t(`colors.${c}`)}
              className={c === color ? styles.swatchActive : styles.swatch}
              style={{ background: tagColor(c) }}
              onClick={() => setColor(c)}
            />
          ))}
        </div>

        <div className={styles.symbolHeader}>
          <span className={styles.sectionLabel}>{t("dialog.tagSymbol")}</span>
          <div className={styles.segmented} role="tablist">
            {(["symbols", "emoji", "library"] as SymbolTab[]).map((v) => (
              <button key={v} type="button" role="tab" aria-selected={tab === v} className={tab === v ? styles.segmentActive : styles.segment} onClick={() => setTab(v)}>
                {t(`dialog.symbols_${v}`)}
              </button>
            ))}
          </div>
          <button type="button" className={styles.link} onClick={() => setSymbol("")} disabled={!symbol}>
            {t("dialog.noSymbol")}
          </button>
        </div>

        {tab === "symbols" && (
          <div className={styles.symbolGrid}>
            {SYMBOLS.map(([key, Lucide]) => cell(key, `lucide:${key}`, <Lucide size={16} strokeWidth={1.75} style={{ color: tagColor(color) }} />, t(`symbols.${key}`)))}
          </div>
        )}
        {tab === "emoji" && (
          <>
            <div className={styles.symbolGrid}>{EMOJIS.map((e) => cell(e, `emoji:${e}`, <span className={styles.emoji}>{e}</span>))}</div>
            <input
              className={`field ${styles.below}`}
              placeholder={t("dialog.otherEmoji")}
              onChange={(e) => {
                // Le dernier caractère tapé devient le symbole (⌃⌘Espace ouvre tous les emoji de macOS)
                const last = lastGrapheme(e.target.value);
                if (last) setSymbol(`emoji:${last}`);
              }}
            />
          </>
        )}
        {tab === "library" && (
          <>
            <input className={`field ${styles.below}`} placeholder={t("dialog.searchIcons")} value={query} onChange={(e) => setQuery(e.target.value)} spellCheck={false} />
            {found.length === 0 ? (
              <p className={styles.help}>{t("dialog.noIcons")}</p>
            ) : (
              <div className={styles.symbolGrid}>
                {found.map((icon) =>
                  cell(icon.id, `icon:${icon.id}`, <img src={icon.info.format === "svg" ? iconUrl(icon) : iconUrl(icon, 64)} alt="" draggable={false} className={styles.thumb} />, icon.name),
                )}
              </div>
            )}
          </>
        )}

        <div className={styles.actions}>
          <button type="button" className={styles.button} onClick={onClose}>
            {t("dialog.cancel")}
          </button>
          <button type="submit" className={styles.primary} disabled={!valid}>
            {confirmLabel}
          </button>
        </div>
      </form>
    </Modal>
  );
}

interface ConfirmProps {
  title: string;
  message: string;
  confirmLabel: string;
  danger?: boolean;
  /** Entrée annule : pour une action qu'on ne doit pas confirmer par réflexe */
  focusCancel?: boolean;
  onConfirm: () => void;
  onClose: () => void;
}

export function ConfirmDialog({ title, message, confirmLabel, danger, focusCancel, onConfirm, onClose }: ConfirmProps) {
  const { t } = useTranslation();
  return (
    <Modal onClose={onClose} label={title}>
      <h2 className={styles.title}>{title}</h2>
      <p className={styles.help}>{message}</p>
      <div className={styles.actions}>
        <button type="button" className={styles.button} autoFocus={focusCancel} onClick={onClose}>
          {t("dialog.cancel")}
        </button>
        <button
          type="button"
          className={danger ? styles.danger : styles.primary}
          autoFocus={!focusCancel}
          onClick={() => {
            onConfirm();
            onClose();
          }}
        >
          {confirmLabel}
        </button>
      </div>
    </Modal>
  );
}

/** Message avec un seul bouton. */
export function InfoDialog({ title, message, onClose }: { title: string; message: string; onClose: () => void }) {
  const { t } = useTranslation();
  return (
    <Modal onClose={onClose} label={title}>
      <h2 className={styles.title}>{title}</h2>
      <p className={styles.help}>{message}</p>
      <div className={styles.actions}>
        <button type="button" className={styles.primary} autoFocus onClick={onClose}>
          {t("dialog.ok")}
        </button>
      </div>
    </Modal>
  );
}
