import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Check, Copy, Download, ExternalLink, FolderSearch, Plus, Star, Trash2, X } from "lucide-react";
import { iconUrl, type Icon, type MetaPatch, type PreviewBg, type Tag } from "../api";
import { formatBytes } from "../library";
import TagSymbol from "./TagSymbol";
import { tagPaths, tagRows } from "../tags";
import ContextMenu, { type MenuItem } from "./ContextMenu";
import { pixelated, toneOf } from "./IconGrid";
import styles from "./Inspector.module.css";

/** Licences proposées dans le champ « Licence » (on peut en saisir une autre). */
const LICENSES = ["MIT", "Apache-2.0", "CC0-1.0", "CC-BY-4.0", "CC-BY-SA-4.0", "GPL-3.0", "ISC", "OFL-1.1", "Proprietary"];

interface Props {
  icons: Icon[];
  tags: Tag[];
  previewBg: PreviewBg;
  onPreviewBg: (bg: PreviewBg) => void;
  onRename: (icon: Icon, name: string) => void;
  onMeta: (icon: Icon, patch: MetaPatch) => void;
  /** Mêmes propriétés pour toute la sélection */
  onMetaMany: (ids: string[], patch: MetaPatch) => void;
  onSetTag: (ids: string[], tag: string, on: boolean) => void;
  onNewTagFor: (ids: string[]) => void;
  onExport: (ids: string[]) => void;
  onCopySvg: (icon: Icon) => void;
  onReveal: (icon: Icon) => void;
  onDelete: (ids: string[]) => void;
  onOpenUrl: (url: string) => void;
  /** Fond de contraste sous les icônes trop sombres ou trop claires (réglage) */
  contrast: boolean;
  /** Toute la bibliothèque, pour les tags dont le symbole est une icône */
  iconById: Map<string, Icon>;
}

/** Panneau de droite : aperçu et informations de la sélection. */
export default function Inspector(p: Props) {
  const { t } = useTranslation();
  if (p.icons.length === 0) {
    return (
      <aside className={styles.inspector}>
        <p className={styles.none}>{t("inspector.none")}</p>
      </aside>
    );
  }
  return <aside className={styles.inspector}>{p.icons.length === 1 ? <Single {...p} icon={p.icons[0]} /> : <Multiple {...p} />}</aside>;
}

function Preview({ icon, bg, size, contrast }: { icon: Icon; bg: PreviewBg; size: number; contrast: boolean }) {
  const src = icon.info.format === "svg" ? iconUrl(icon) : iconUrl(icon, 512);
  return (
    <div className={`${styles.preview} ${bg === "checker" ? "checker" : bg === "light" ? styles.bgLight : styles.bgDark}`} data-tone={contrast ? toneOf(icon) : undefined}>
      <img src={src} alt="" draggable={false} style={{ width: size, height: size }} className={pixelated(icon, size) ? styles.pixelated : undefined} />
    </div>
  );
}

function BackgroundSwitch({ value, onChange }: { value: PreviewBg; onChange: (bg: PreviewBg) => void }) {
  const { t } = useTranslation();
  return (
    <div className={styles.bgSwitch} role="radiogroup" aria-label={t("inspector.background")}>
      {(["checker", "light", "dark"] as PreviewBg[]).map((bg) => (
        <button
          key={bg}
          role="radio"
          aria-checked={value === bg}
          title={t(`inspector.bg_${bg}`)}
          className={`${styles.bgDot} ${bg === "checker" ? "checker" : bg === "light" ? styles.bgLight : styles.bgDark} ${value === bg ? styles.bgActive : ""}`}
          onClick={() => onChange(bg)}
        />
      ))}
    </div>
  );
}

/** Champ modifiable, enregistré quand il perd le focus (ou avec Entrée pour une ligne), et aussi quand il disparaît :
 * cliquer sur une autre icône remplace le panneau avant que le champ ait pu perdre le focus. */
function Field({
  label,
  value,
  placeholder,
  multiline,
  type = "text",
  list,
  required,
  onCommit,
  after,
}: {
  label: string;
  value: string;
  placeholder?: string;
  multiline?: boolean;
  type?: string;
  list?: string;
  /** Vidé, le champ reprend sa valeur */
  required?: boolean;
  onCommit: (v: string) => void;
  after?: React.ReactNode;
}) {
  const [draft, setDraft] = useState(value);
  useEffect(() => setDraft(value), [value]);
  /** Dernière valeur envoyée, pour ne pas l'envoyer deux fois si le champ disparaît juste après */
  const sent = useRef<string | null>(null);
  const commit = () => {
    const next = draft.trim();
    if (next === value) return;
    if (required && !next) return setDraft(value);
    sent.current = next;
    onCommit(next);
  };
  const leave = useRef(() => undefined as void);
  leave.current = () => {
    if (draft.trim() !== sent.current) commit();
  };
  useEffect(() => () => leave.current(), []);
  return (
    <label className={styles.field}>
      <span className={styles.fieldLabel}>{label}</span>
      <span className={styles.fieldRow}>
        {multiline ? (
          <textarea className="field" rows={3} value={draft} placeholder={placeholder} onChange={(e) => setDraft(e.target.value)} onBlur={commit} />
        ) : (
          <input
            className="field"
            type={type}
            list={list}
            value={draft}
            placeholder={placeholder}
            spellCheck={false}
            onChange={(e) => setDraft(e.target.value)}
            onBlur={commit}
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                // Marqué comme traité : sinon, le champ ayant perdu le focus, la grille recevait aussi
                // Entrée et ouvrait « Renommer » avec l'ancien nom
                e.preventDefault();
                (e.target as HTMLInputElement).blur();
              }
              if (e.key === "Escape") {
                setDraft(value);
                e.stopPropagation();
              }
            }}
          />
        )}
        {after}
      </span>
    </label>
  );
}

function TagChips({ ids, icons, tags, iconById, onSetTag, onNewTagFor }: { ids: string[]; icons: Icon[]; tags: Tag[]; iconById: Map<string, Icon>; onSetTag: Props["onSetTag"]; onNewTagFor: Props["onNewTagFor"] }) {
  const { t } = useTranslation();
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);
  // Tags portés par toutes les icônes sélectionnées
  const rows = tagRows(tags);
  const paths = tagPaths(tags, " / ");
  const common = rows.map((r) => r.tag).filter((tag) => icons.every((i) => i.tags.includes(tag.id)));
  const items: MenuItem[] = [
    ...rows.map(({ tag, depth }) => {
      const on = common.some((c) => c.id === tag.id);
      return { label: tag.name, indent: depth, checked: on, icon: <TagSymbol symbol={tag.symbol} color={tag.color} icons={iconById} size={14} />, onClick: () => onSetTag(ids, tag.id, !on) };
    }),
    ...(tags.length ? (["separator"] as MenuItem[]) : []),
    { label: t("menu.newTag"), icon: <Plus size={16} />, onClick: () => onNewTagFor(ids) },
  ];
  return (
    <div className={styles.chips}>
      {common.map((tag) => (
        <span key={tag.id} className={styles.chip} title={paths.get(tag.id)}>
          <TagSymbol symbol={tag.symbol} color={tag.color} icons={iconById} size={12} />
          {tag.name}
          <button onClick={() => onSetTag(ids, tag.id, false)} aria-label={t("inspector.removeTag", { name: tag.name })}>
            <X size={11} />
          </button>
        </span>
      ))}
      <button
        className={styles.addChip}
        onClick={(e) => {
          const r = e.currentTarget.getBoundingClientRect();
          setMenu({ x: r.left, y: r.bottom + 4 });
        }}
      >
        <Plus size={12} />
        {t("inspector.addTag")}
      </button>
      {menu && <ContextMenu x={menu.x} y={menu.y} items={items} onClose={() => setMenu(null)} />}
    </div>
  );
}

function Single(p: Props & { icon: Icon }) {
  const { t, i18n } = useTranslation();
  const { icon } = p;
  const info = icon.info;
  const dims = info.width && info.height ? `${info.width} × ${info.height}` : "—";
  const imported = icon.imported ? new Date(icon.imported).toLocaleDateString(i18n.language, { dateStyle: "medium" }) : "—";
  const set = (patch: MetaPatch) => p.onMeta(icon, patch);

  return (
    <div className={styles.scroll} key={icon.id}>
      <Preview icon={icon} bg={p.previewBg} size={168} contrast={p.contrast} />
      <BackgroundSwitch value={p.previewBg} onChange={p.onPreviewBg} />

      <Field
        label={t("inspector.name")}
        value={icon.name}
        required
        onCommit={(v) => p.onRename(icon, v)}
        after={
          <button
            type="button"
            className={`${styles.inline} ${icon.favorite ? styles.starOn : ""}`}
            onClick={() => set({ favorite: !icon.favorite })}
            title={icon.favorite ? t("menu.unfavorite") : t("menu.favorite")}
            aria-label={icon.favorite ? t("menu.unfavorite") : t("menu.favorite")}
            aria-pressed={icon.favorite}
          >
            <Star size={16} fill={icon.favorite ? "currentColor" : "none"} />
          </button>
        }
      />

      <section>
        <h3 className={styles.heading}>{t("inspector.tags")}</h3>
        <TagChips ids={[icon.id]} icons={[icon]} tags={p.tags} iconById={p.iconById} onSetTag={p.onSetTag} onNewTagFor={p.onNewTagFor} />
      </section>

      <section>
        <h3 className={styles.heading}>{t("inspector.file")}</h3>
        <dl className={styles.facts}>
          <dt>{t("inspector.format")}</dt>
          <dd>{(info.format ?? "?").toUpperCase()}</dd>
          <dt>{t("inspector.dimensions")}</dt>
          <dd>{dims}</dd>
          {info.sizes.length > 0 && (
            <>
              <dt>{t("inspector.sizes")}</dt>
              <dd>{info.sizes.join(", ")}</dd>
            </>
          )}
          <dt>{t("inspector.fileSize")}</dt>
          <dd>{formatBytes(info.bytes, i18n.language)}</dd>
          <dt>{t("inspector.imported")}</dt>
          <dd>{imported}</dd>
        </dl>
      </section>

      <section>
        <h3 className={styles.heading}>{t("inspector.metadata")}</h3>
        <Field label={t("inspector.author")} value={icon.author} placeholder={t("inspector.placeholderAuthor")} onCommit={(v) => set({ author: v })} />
        <Field label={t("inspector.license")} value={icon.license} placeholder={t("inspector.placeholderLicense")} list="glypho-licenses" onCommit={(v) => set({ license: v })} />
        <datalist id="glypho-licenses">
          {LICENSES.map((l) => (
            <option key={l} value={l} />
          ))}
        </datalist>
        <Field
          label={t("inspector.source")}
          value={icon.source}
          placeholder="https://…"
          onCommit={(v) => set({ source: v })}
          after={
            /^https?:\/\//.test(icon.source) && (
              <button className={styles.inline} onClick={() => p.onOpenUrl(icon.source)} title={t("inspector.openSource")} aria-label={t("inspector.openSource")}>
                <ExternalLink size={14} />
              </button>
            )
          }
        />
        <Field label={t("inspector.created")} type="date" value={icon.created} onCommit={(v) => set({ created: v })} />
        <Field label={t("inspector.notes")} value={icon.notes} placeholder={t("inspector.placeholderNotes")} multiline onCommit={(v) => set({ notes: v })} />
      </section>

      <div className={styles.actions}>
        <button onClick={() => p.onExport([icon.id])}>
          <Download size={15} />
          {t("menu.export")}
        </button>
        {info.format === "svg" && (
          <button onClick={() => p.onCopySvg(icon)}>
            <Copy size={15} />
            {t("menu.copySvg")}
          </button>
        )}
        <button onClick={() => p.onReveal(icon)}>
          <FolderSearch size={15} />
          {t("menu.reveal")}
        </button>
        <button className={styles.danger} onClick={() => p.onDelete([icon.id])}>
          <Trash2 size={15} />
          {t("menu.delete")}
        </button>
      </div>
    </div>
  );
}

/** Valeur commune d'un champ à toutes les icônes ; `""` et `mixed` si elles diffèrent. */
function common(icons: Icon[], pick: (icon: Icon) => string): { value: string; mixed: boolean } {
  const first = pick(icons[0]);
  const mixed = icons.some((i) => pick(i) !== first);
  return { value: mixed ? "" : first, mixed };
}

/** Éditeur de masse : un champ modifié est appliqué à toutes les icônes sélectionnées, les autres ne bougent pas. */
function MassFields({ icons, onApply }: { icons: Icon[]; onApply: (patch: MetaPatch) => void }) {
  const { t } = useTranslation();
  const field = (key: "author" | "license" | "source" | "created" | "notes", label: string, extra: { placeholder?: string; type?: string; multiline?: boolean; list?: string } = {}) => {
    const { value, mixed } = common(icons, (i) => i[key]);
    return <Field label={label} value={value} placeholder={mixed ? t("inspector.mixed") : extra.placeholder} type={extra.type} multiline={extra.multiline} list={extra.list} onCommit={(v) => onApply({ [key]: v })} />;
  };
  return (
    <section>
      <h3 className={styles.heading}>{t("inspector.metadata")}</h3>
      <p className={styles.hint}>{t("inspector.massHint", { count: icons.length })}</p>
      {field("author", t("inspector.author"), { placeholder: t("inspector.placeholderAuthor") })}
      {field("license", t("inspector.license"), { placeholder: t("inspector.placeholderLicense"), list: "glypho-licenses" })}
      <datalist id="glypho-licenses">
        {LICENSES.map((l) => (
          <option key={l} value={l} />
        ))}
      </datalist>
      {field("source", t("inspector.source"), { placeholder: "https://…" })}
      {field("created", t("inspector.created"), { type: "date" })}
      {field("notes", t("inspector.notes"), { placeholder: t("inspector.placeholderNotes"), multiline: true })}
    </section>
  );
}

function Multiple(p: Props) {
  const { t } = useTranslation();
  const ids = p.icons.map((i) => i.id);
  return (
    <div className={styles.scroll}>
      <div className={`${styles.stack} ${p.previewBg === "checker" ? "checker" : p.previewBg === "light" ? styles.bgLight : styles.bgDark}`}>
        {p.icons.slice(0, 9).map((icon) => (
          <img key={icon.id} src={icon.info.format === "svg" ? iconUrl(icon) : iconUrl(icon, 128)} alt="" draggable={false} />
        ))}
      </div>
      <p className={styles.count}>{t("inspector.multiple", { count: p.icons.length })}</p>
      <section>
        <h3 className={styles.heading}>{t("inspector.tags")}</h3>
        <TagChips ids={ids} icons={p.icons} tags={p.tags} iconById={p.iconById} onSetTag={p.onSetTag} onNewTagFor={p.onNewTagFor} />
      </section>
      {/* La clé remet les champs à zéro quand la sélection change */}
      <MassFields key={ids.join(",")} icons={p.icons} onApply={(patch) => p.onMetaMany(ids, patch)} />
      <div className={styles.actions}>
        <button onClick={() => p.onExport(ids)}>
          <Download size={15} />
          {t("menu.exportCount", { count: ids.length })}
        </button>
        <button onClick={() => p.onMetaMany(ids, { favorite: true })}>
          <Check size={15} />
          {t("menu.favoriteAll")}
        </button>
        <button className={styles.danger} onClick={() => p.onDelete(ids)}>
          <Trash2 size={15} />
          {t("menu.deleteCount", { count: ids.length })}
        </button>
      </div>
    </div>
  );
}
