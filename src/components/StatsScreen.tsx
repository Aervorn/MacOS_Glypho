import { useEffect, useMemo } from "react";
import { useTranslation } from "react-i18next";
import { ChartColumn, FileType2, Scale, Tags, Weight, type LucideIcon } from "lucide-react";
import { iconUrl, type Icon, type Tag } from "../api";
import { formatBytes } from "../library";
import { collectionStats } from "../stats";
import styles from "./StatsScreen.module.css";

interface Props {
  icons: Icon[];
  tags: Tag[];
  onOpenIcon: (id: string) => void;
  onClose: () => void;
}

/** Statistiques de la collection, à la place de la grille comme les réglages. */
export default function StatsScreen({ icons, tags, onOpenIcon, onClose }: Props) {
  const { t, i18n } = useTranslation();
  const s = useMemo(() => collectionStats(icons, tags), [icons, tags]);
  const size = (bytes: number) => formatBytes(Math.round(bytes), i18n.language);
  const number = (n: number) => n.toLocaleString(i18n.language);
  const percent = (n: number) => (s.count ? n / s.count : 0).toLocaleString(i18n.language, { style: "percent" });
  const date = (iso: string) => (iso ? new Date(iso).toLocaleDateString(i18n.language, { dateStyle: "medium" }) : "—");

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented) return;
      e.preventDefault();
      onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  const tiles: [string, string, string?][] = [
    [t("stats.icons"), number(s.count), t("stats.lastMonth", { count: s.lastMonth })],
    [t("stats.totalSize"), size(s.bytes)],
    [t("stats.average"), size(s.average), t("stats.median", { size: size(s.median) })],
    [t("stats.tags"), number(tags.length), t("stats.favorites", { count: s.favorites })],
  ];

  return (
    <div className={styles.screen}>
      <header className={styles.header} data-tauri-drag-region>
        <h2 data-tauri-drag-region>{t("stats.title")}</h2>
        <span className={styles.spacer} data-tauri-drag-region />
        <button className="button" onClick={onClose}>
          {t("settings.done")}
        </button>
      </header>
      <div className={styles.body}>
        {s.count === 0 ? (
          <p className={styles.empty}>{t("grid.emptyLibrary")}</p>
        ) : (
          <>
            <div className={styles.tiles}>
              {tiles.map(([label, value, detail]) => (
                <div key={label} className={styles.tile}>
                  <span className={styles.label}>{label}</span>
                  <strong>{value}</strong>
                  <span className={styles.detail}>{detail ?? " "}</span>
                </div>
              ))}
            </div>

            <div className={styles.columns}>
              <Card title={t("stats.byFormat")} icon={FileType2}>
                <Bars
                  max={s.count}
                  rows={s.formats.map((f) => ({ id: f.key, label: t(`sidebar.format_${f.key}`), value: f.count, text: number(f.count), extra: size(f.bytes) }))}
                />
                <p className={styles.detail}>{t("stats.vectorBitmap", { vector: percent(s.vector), bitmap: percent(s.bitmap) })}</p>
              </Card>

              <Card title={t("stats.organization")} icon={Tags}>
                <Bars
                  max={s.count}
                  rows={[
                    { id: "tagged", label: t("stats.tagged"), value: s.tagged, text: number(s.tagged), extra: percent(s.tagged) },
                    { id: "author", label: t("stats.withAuthor"), value: s.withAuthor, text: number(s.withAuthor), extra: percent(s.withAuthor) },
                    { id: "license", label: t("stats.withLicense"), value: s.withLicense, text: number(s.withLicense), extra: percent(s.withLicense) },
                  ]}
                />
                <p className={styles.detail}>{t("stats.imports", { first: date(s.first), last: date(s.last) })}</p>
              </Card>

              {s.topTags.length > 0 && (
                <Card title={t("stats.topTags")} icon={ChartColumn}>
                  <Bars max={s.topTags[0].count} rows={s.topTags.map((tag) => ({ id: tag.id, label: tag.name, value: tag.count, text: number(tag.count) }))} />
                </Card>
              )}

              {s.licenses.length > 0 && (
                <Card title={t("stats.licenses")} icon={Scale}>
                  <Bars max={s.licenses[0].count} rows={s.licenses.map((l) => ({ id: l.key, label: l.key, value: l.count, text: number(l.count) }))} />
                </Card>
              )}

              <Card title={t("stats.largest")} icon={Weight}>
                <ul className={styles.files}>
                  {s.largest.map((icon) => (
                    <li key={icon.id}>
                      <button onClick={() => onOpenIcon(icon.id)} title={t("stats.show")}>
                        <img src={icon.info.format === "svg" ? iconUrl(icon) : iconUrl(icon, 64)} alt="" draggable={false} />
                        <span className={styles.name}>{icon.name}</span>
                        <span className={styles.extra}>{(icon.info.format ?? "?").toUpperCase()}</span>
                        <span className={styles.value}>{size(icon.info.bytes)}</span>
                      </button>
                    </li>
                  ))}
                </ul>
              </Card>
            </div>
          </>
        )}
      </div>
    </div>
  );
}

function Card({ title, icon: Symbol, children }: { title: string; icon: LucideIcon; children: React.ReactNode }) {
  return (
    <section className={styles.card}>
      <h3>
        <Symbol size={16} strokeWidth={1.9} /> {title}
      </h3>
      {children}
    </section>
  );
}

/** Barres horizontales d'une seule série (couleur du thème) ; les valeurs sont écrites en clair. */
function Bars({ rows, max }: { rows: { id: string; label: string; value: number; text: string; extra?: string }[]; max: number }) {
  return (
    <ul className={styles.bars}>
      {rows.map((r) => (
        <li key={r.id}>
          <span className={styles.name} title={r.label}>
            {r.label}
          </span>
          <span className={styles.value}>{r.text}</span>
          {r.extra && <span className={styles.extra}>{r.extra}</span>}
          <span className={styles.track}>
            <span style={{ width: `${max ? (r.value / max) * 100 : 0}%` }} />
          </span>
        </li>
      ))}
    </ul>
  );
}
