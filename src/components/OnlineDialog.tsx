import { useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Check, ExternalLink, Search } from "lucide-react";
import { api, isCmdError, type OnlineIcon, type OnlinePick } from "../api";
import { ConfirmDialog, Modal } from "./Dialogs";
import styles from "./OnlineDialog.module.css";

export type OnlineSource = "macosicons" | "selfhst" | "dashboard" | "iconify" | "url";
export const ONLINE_SOURCES: OnlineSource[] = ["macosicons", "selfhst", "dashboard", "iconify", "url"];

type Variant = "default" | "light" | "dark";
type IconColor = "current" | "black" | "white" | "custom";

interface Props {
  initialSource: OnlineSource;
  macosiconsKey: string;
  onSource: (source: OnlineSource) => void;
  onKey: (key: string) => void;
  onImport: (picks: OnlinePick[]) => Promise<boolean>;
  onImportUrls: (urls: string[]) => Promise<boolean>;
  onOpenUrl: (url: string) => void;
  onClose: () => void;
}

/** Adresse d'une icône Iconify dans une couleur (`glypho_core::online::iconify_colored`). */
export function iconifyColored(url: string, color: string | null): string {
  const hex = color?.replace(/^#/, "");
  return hex && /^[0-9a-f]{6}$/i.test(hex) ? `${url}?color=%23${hex}` : url;
}

/** Recherche d'icônes en ligne (macOSicons, selfh.st, Dashboard Icons, Iconify) et import par adresse. */
export default function OnlineDialog(p: Props) {
  const { t } = useTranslation();
  const [source, setSource] = useState<OnlineSource>(p.initialSource);
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<OnlineIcon[]>([]);
  const [searched, setSearched] = useState("");
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [selected, setSelected] = useState<Map<string, OnlineIcon>>(new Map());
  const [variant, setVariant] = useState<Variant>("default");
  const [color, setColor] = useState<IconColor>("current");
  const [custom, setCustom] = useState("#2563eb");
  const [busy, setBusy] = useState(false);
  const [keyDraft, setKeyDraft] = useState("");
  /** « Changer de clé » : l'ancienne reste enregistrée tant qu'une autre ne la remplace pas */
  const [changingKey, setChangingKey] = useState(false);
  const [deletingKey, setDeletingKey] = useState(false);
  const [urls, setUrls] = useState("");
  const input = useRef<HTMLInputElement>(null);
  const request = useRef(0);

  const needsKey = source === "macosicons" && (!p.macosiconsKey || changingKey);
  // macOSicons compte chaque recherche dans un quota : seulement avec Entrée
  const manual = source === "macosicons";

  const errorMessage = (e: unknown) => {
    if (!isCmdError(e)) return t("errors.unknown", { message: String(e) });
    if (e.code === "httpStatus") return t("online.error", { reason: t("errors.httpStatus", { status: e.message }) });
    return t(`online.errors.${e.code}`, { defaultValue: t("online.error", { reason: e.code }) });
  };

  const run = async (q: string) => {
    if (source === "url" || needsKey) return;
    const id = ++request.current;
    if (q.trim().length < 2) {
      setResults([]);
      setSearched("");
      return;
    }
    setLoading(true);
    setError(null);
    try {
      const found = await api.onlineSearch(source, q, p.macosiconsKey);
      if (id !== request.current) return;
      setResults(found);
      setSearched(q);
    } catch (e) {
      if (id !== request.current) return;
      setResults([]);
      setError(errorMessage(e));
    } finally {
      if (id === request.current) setLoading(false);
    }
  };

  // Recherche pendant la frappe (sauf macOSicons), après une courte pause
  useEffect(() => {
    if (manual) return;
    const timer = window.setTimeout(() => void run(query), source === "iconify" ? 400 : 200);
    return () => window.clearTimeout(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [query, source]);

  const pickSource = (next: OnlineSource) => {
    setSource(next);
    setChangingKey(false);
    p.onSource(next);
    setResults([]);
    setSearched("");
    setError(null);
    setSelected(new Map());
    window.setTimeout(() => input.current?.focus(), 0);
  };

  const toggle = (icon: OnlineIcon) =>
    setSelected((s) => {
      const next = new Map(s);
      if (next.has(icon.id)) next.delete(icon.id);
      else next.set(icon.id, icon);
      return next;
    });

  const chosen = [...selected.values()];
  const hasVariants = chosen.some((i) => i.light || i.dark);
  const hasMonochrome = chosen.some((i) => i.monochrome);
  const colorValue = color === "black" ? "#000000" : color === "white" ? "#ffffff" : color === "custom" ? custom : null;

  const importSelected = async () => {
    const picks: OnlinePick[] = chosen.map((icon) => {
      let url = (variant === "light" && icon.light) || (variant === "dark" && icon.dark) || icon.download;
      if (icon.monochrome) url = iconifyColored(url, colorValue);
      return { url, name: icon.name, author: icon.author, license: icon.license, page: icon.page };
    });
    setBusy(true);
    const ok = await p.onImport(picks);
    // Réussi : Glypho ferme la fenêtre et affiche le bilan
    if (!ok) setBusy(false);
  };

  const urlList = useMemo(() => urls.split(/\s+/).filter((u) => /^https?:\/\/\S+/.test(u)), [urls]);
  const importUrls = async () => {
    setBusy(true);
    const ok = await p.onImportUrls(urlList);
    // Réussi : Glypho ferme la fenêtre et affiche le bilan
    if (!ok) setBusy(false);
  };

  return (
    <>
      {/* Échap ne ferme que la confirmation quand elle est ouverte */}
      <Modal onClose={busy || deletingKey ? () => undefined : p.onClose} label={t("online.title")} width={820}>
        <div className={styles.dialog}>
          <div className={styles.top}>
            <h2 className={styles.title}>{t("online.title")}</h2>
            <div className={styles.segmented} role="tablist">
              {ONLINE_SOURCES.map((s) => (
                <button key={s} type="button" role="tab" aria-selected={s === source} className={s === source ? styles.segmentActive : styles.segment} onClick={() => pickSource(s)}>
                  {t(`online.source_${s}`)}
                </button>
              ))}
            </div>
          </div>

          {source === "url" ? (
            <div className={styles.body}>
              <textarea
                autoFocus
                className={`field ${styles.urls}`}
                value={urls}
                onChange={(e) => setUrls(e.target.value)}
                placeholder="https://example.com/icons/star.svg"
                spellCheck={false}
                disabled={busy}
              />
              <p className={styles.note}>{t("urlImport.help")}</p>
            </div>
          ) : needsKey ? (
            <div className={styles.body}>
              <div className={styles.keyPanel}>
                <p>{t("online.keyHelp")}</p>
                <button type="button" className="button" onClick={() => p.onOpenUrl("https://macosicons.com/developers")}>
                  <ExternalLink size={13} /> {t("online.getKey")}
                </button>
                <form
                  className={styles.keyRow}
                  onSubmit={(e) => {
                    e.preventDefault();
                    if (!keyDraft.trim()) return;
                    p.onKey(keyDraft.trim());
                    setChangingKey(false);
                    setError(null); // l'ancienne clé a pu être refusée
                  }}
                >
                  <input className="field" value={keyDraft} onChange={(e) => setKeyDraft(e.target.value)} placeholder={t("online.keyPlaceholder")} spellCheck={false} autoFocus />
                  <button type="submit" className="button primary" disabled={!keyDraft.trim()}>
                    {t("dialog.save")}
                  </button>
                </form>
              </div>
            </div>
          ) : (
            <>
              <form
                className={styles.searchRow}
                onSubmit={(e) => {
                  e.preventDefault();
                  void run(query);
                }}
              >
                <label className={styles.search}>
                  <Search size={14} />
                  <input ref={input} autoFocus value={query} onChange={(e) => setQuery(e.target.value)} placeholder={t(`online.placeholder_${source}`)} spellCheck={false} />
                </label>
                {manual && (
                  <button type="submit" className="button" disabled={query.trim().length < 2 || loading}>
                    {t("online.search")}
                  </button>
                )}
              </form>
              <p className={styles.note}>{t(`online.about_${source}`)}</p>
              <div className={styles.results}>
                {loading && results.length === 0 && <p className={styles.status}>{t("online.loading")}</p>}
                {error && <p className={styles.error}>{error}</p>}
                {!loading && !error && searched && results.length === 0 && <p className={styles.status}>{t("online.none", { query: searched })}</p>}
                {!searched && !loading && !error && <p className={styles.status}>{manual ? t("online.hintManual") : t("online.hint")}</p>}
                {results.length > 0 && (
                  <div className={styles.grid}>
                    {results.map((icon) => {
                      const on = selected.has(icon.id);
                      return (
                        <button
                          key={icon.id}
                          type="button"
                          className={on ? styles.cellOn : styles.cell}
                          onClick={() => toggle(icon)}
                          title={[icon.name, icon.author, icon.license].filter(Boolean).join(" · ")}
                          aria-pressed={on}
                        >
                          <span className={styles.thumb}>
                            <img src={icon.preview} alt="" loading="lazy" draggable={false} />
                          </span>
                          <span className={styles.name}>{icon.name}</span>
                          {on && (
                            <span className={styles.check}>
                              <Check size={11} strokeWidth={3} />
                            </span>
                          )}
                        </button>
                      );
                    })}
                  </div>
                )}
              </div>
            </>
          )}

          <div className={styles.footer}>
            {source !== "url" && !needsKey && (
              <div className={styles.options}>
                {hasVariants && (
                  <label className={styles.option}>
                    {t("online.variant")}
                    <select className={styles.select} value={variant} onChange={(e) => setVariant(e.target.value as Variant)}>
                      <option value="default">{t("online.variant_default")}</option>
                      <option value="light">{t("online.variant_light")}</option>
                      <option value="dark">{t("online.variant_dark")}</option>
                    </select>
                  </label>
                )}
                {hasMonochrome && (
                  <label className={styles.option}>
                    {t("online.color")}
                    <select className={styles.select} value={color} onChange={(e) => setColor(e.target.value as IconColor)}>
                      <option value="current">{t("online.color_current")}</option>
                      <option value="black">{t("online.color_black")}</option>
                      <option value="white">{t("online.color_white")}</option>
                      <option value="custom">{t("online.color_custom")}</option>
                    </select>
                    {color === "custom" && <input type="color" className={styles.colorInput} value={custom} onChange={(e) => setCustom(e.target.value)} />}
                  </label>
                )}
                {source === "macosicons" && (
                  <button
                    type="button"
                    className={styles.link}
                    onClick={() => {
                      setKeyDraft("");
                      setChangingKey(true);
                    }}
                  >
                    {t("online.changeKey")}
                  </button>
                )}
                {source === "macosicons" && (
                  <button type="button" className={styles.link} onClick={() => setDeletingKey(true)}>
                    {t("online.deleteKey")}
                  </button>
                )}
              </div>
            )}
            <span className={styles.spacer} />
            {/* Pendant un changement de clé, Annuler revient à la recherche */}
            <button type="button" className="button" onClick={needsKey && changingKey ? () => setChangingKey(false) : p.onClose} disabled={busy}>
              {t("dialog.cancel")}
            </button>
            {source === "url" ? (
              <button type="button" className="button primary" disabled={!urlList.length || busy} onClick={() => void importUrls()}>
                {busy ? t("urlImport.working") : t("urlImport.import", { count: urlList.length })}
              </button>
            ) : (
              <button type="button" className="button primary" disabled={!chosen.length || busy || needsKey} onClick={() => void importSelected()}>
                {busy ? t("urlImport.working") : t("online.import", { count: chosen.length })}
              </button>
            )}
          </div>
        </div>
      </Modal>
      {deletingKey && (
        <ConfirmDialog
          title={t("online.deleteKeyTitle")}
          message={t("online.deleteKeyMessage")}
          confirmLabel={t("online.deleteKey")}
          danger
          onConfirm={() => {
            p.onKey("");
            setKeyDraft("");
          }}
          onClose={() => setDeletingKey(false)}
        />
      )}
    </>
  );
}
