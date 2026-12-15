import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { Search } from "lucide-react";
import { api, isCmdError, type HandoffFormat, type Icon, type Prefs, type Snapshot } from "../api";
import { quickResults } from "../library";
import { applyTheme, migrateTheme } from "../theme";
import { setLang } from "../i18n";
import { pixelated, thumbSrc, toneOf } from "./IconGrid";
import { Keys } from "aervorn-ui";
import styles from "./QuickPanel.module.css";

const COLUMNS = 6;
const THUMB = 56;
const FORMATS: HandoffFormat[] = ["original", "svg", "png", "ico", "icns"];
const PNG_SIZES = [0, 16, 32, 64, 128, 256, 512, 1024];
const STORAGE_KEY = "glypho.quick";

/** Dernier format choisi. Gardé à part des réglages de l'interface, que la fenêtre principale réécrit
 * en entier à chaque changement. */
function savedChoice(): { format: HandoffFormat; pngSize: number } {
  try {
    const saved = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "") as { format?: HandoffFormat; pngSize?: number };
    return {
      format: saved.format && FORMATS.includes(saved.format) ? saved.format : "original",
      pngSize: saved.pngSize !== undefined && PNG_SIZES.includes(saved.pngSize) ? saved.pngSize : 256,
    };
  } catch {
    return { format: "original", pngSize: 256 };
  }
}

/** Panneau de recherche rapide, dans sa propre fenêtre (voir src-tauri/src/quick.rs). */
export default function QuickPanel() {
  const { t } = useTranslation();
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [loaded, setLoaded] = useState(false);
  const [contrast, setContrast] = useState(true);
  const [query, setQuery] = useState("");
  const [index, setIndex] = useState(0);
  const [choice, setChoice] = useState(savedChoice);
  const [error, setError] = useState<string | null>(null);
  const input = useRef<HTMLInputElement>(null);

  const results = useMemo(() => (snapshot ? quickResults(snapshot.icons, snapshot.tags, query) : []), [snapshot, query]);
  const current: Icon | undefined = results[Math.min(index, results.length - 1)];

  const fail = (e: unknown) => setError(isCmdError(e) ? t("errors.unknown", { message: e.message }) : String(e));

  /** À chaque ouverture : réglages, langue, apparence et bibliothèque peuvent avoir changé */
  const refresh = useCallback(async () => {
    setQuery("");
    setIndex(0);
    setError(null);
    input.current?.focus();
    try {
      const settings = await api.settings();
      const prefs = (settings.prefs ?? {}) as Partial<Prefs> & { accent?: string };
      applyTheme({ appearance: prefs.appearance ?? "system", theme: migrateTheme(prefs.theme, prefs.accent), uiFont: prefs.uiFont ?? "" });
      setContrast(prefs.thumbContrast ?? true);
      setLang(settings.language === "fr" || settings.language === "en" ? settings.language : "system", false);
      setSnapshot(await api.quickSnapshot());
    } catch {
      setSnapshot(null); // dossier introuvable : le panneau propose d'ouvrir Glypho
    }
    setLoaded(true);
  }, []);

  /** Copie l'icône au format choisi, puis referme le panneau */
  const copy = async (icon: Icon) => {
    try {
      if (choice.format === "original") await api.copyIcons([icon.id]);
      else await api.quickCopy(await api.quickPrepare(icon.id, choice.format, choice.pngSize));
      await api.quickHide();
    } catch (e) {
      fail(e);
    }
  };

  const pick = (patch: Partial<typeof choice>) => {
    const next = { ...choice, ...patch };
    setChoice(next);
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
    } catch {
      /* sans importance */
    }
  };

  // --- Menu Édition de macOS (envoyé ici quand le panneau a le clavier) ---
  const menu = async (command: string) => {
    const field = input.current;
    if (!field) return;
    const selected = field.value.slice(field.selectionStart ?? 0, field.selectionEnd ?? 0);
    if (command === "select_all") field.select();
    else if (command === "paste") {
      const text = await api.clipboardText().catch(() => "");
      field.focus();
      if (text) document.execCommand("insertText", false, text);
    } else if (selected) {
      await api.setClipboardText(selected).catch(() => undefined);
      if (command === "cut") document.execCommand("delete");
    } else if (command === "copy" && current) void copy(current);
  };
  const menuRef = useRef(menu);
  menuRef.current = menu;

  useEffect(() => {
    void refresh();
    let stop: Promise<() => void>[] = [];
    try {
      const window = getCurrentWebviewWindow();
      stop = [window.listen("quick-show", () => void refresh()), window.listen<string>("menu", (e) => void menuRef.current(e.payload))];
    } catch {
      /* hors Tauri */
    }
    return () => stop.forEach((pending) => void pending.then((u) => u()).catch(() => undefined));
  }, [refresh]);

  // La sélection reste visible quand on la déplace au clavier
  useEffect(() => {
    document.querySelector(`[data-quick-index="${index}"]`)?.scrollIntoView({ block: "nearest" });
  }, [index]);

  const onKeyDown = (e: React.KeyboardEvent) => {
    if (e.nativeEvent.isComposing) return;
    const step = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -COLUMNS, ArrowDown: COLUMNS }[e.key];
    // Avec ⌘ ou ⌥, les flèches déplacent le curseur dans le texte, comme partout
    if (step !== undefined && !e.metaKey && !e.altKey) {
      e.preventDefault();
      setIndex((i) => Math.max(0, Math.min(results.length - 1, i + step)));
    } else if (e.key === "Enter" && current) {
      e.preventDefault();
      if (e.metaKey) void api.quickOpen(current.id);
      else void copy(current);
    } else if (e.key === "Escape") {
      e.preventDefault();
      if (query) {
        setQuery("");
        setIndex(0);
      } else void api.quickHide();
    } else if (e.key === "Tab") {
      e.preventDefault();
      const next = (FORMATS.indexOf(choice.format) + (e.shiftKey ? -1 : 1) + FORMATS.length) % FORMATS.length;
      pick({ format: FORMATS[next] });
    }
  };

  /** Glisser : la copie est préparée dès l'appui, le glisser natif commence après quelques pixels */
  const onPointerDown = (icon: Icon, i: number, e: React.PointerEvent) => {
    e.preventDefault(); // le champ de recherche garde le clavier
    if (e.button !== 0) return;
    setIndex(i);
    setError(null);
    const { clientX, clientY } = e;
    const prepared = api.quickPrepare(icon.id, choice.format, choice.pngSize);
    prepared.catch(fail);
    const stop = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", stop);
    };
    const move = (m: PointerEvent) => {
      if (!(m.buttons & 1)) return stop();
      if (Math.hypot(m.clientX - clientX, m.clientY - clientY) < 5) return;
      stop();
      void prepared.then((path) => api.quickDrag(icon.id, path)).catch(fail);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", stop);
  };

  const emptyText = !loaded
    ? ""
    : !snapshot
      ? t("quick.noLibrary")
      : snapshot.icons.length === 0
        ? t("quick.emptyLibrary")
        : t("quick.empty", { query });

  return (
    <div className={styles.panel} onKeyDown={onKeyDown}>
      <header className={styles.search}>
        <Search size={18} />
        <input
          ref={input}
          autoFocus
          value={query}
          placeholder={t("quick.placeholder")}
          aria-label={t("quick.placeholder")}
          spellCheck={false}
          autoCorrect="off"
          autoCapitalize="off"
          onChange={(e) => {
            setQuery(e.target.value);
            setIndex(0);
          }}
        />
      </header>

      {results.length ? (
        <div className={styles.results} role="listbox" aria-label={t("grid.label")}>
          <div className={styles.grid} style={{ gridTemplateColumns: `repeat(${COLUMNS}, minmax(0, 1fr))` }}>
            {results.map((icon, i) => (
              <div
                key={icon.id}
                role="option"
                aria-selected={icon === current}
                data-quick-index={i}
                className={`${styles.tile} ${icon === current ? styles.selected : ""}`}
                title={icon.name}
                onPointerDown={(e) => onPointerDown(icon, i, e)}
                onDoubleClick={() => void copy(icon)}
              >
                <div className={styles.thumb} data-tone={contrast ? toneOf(icon) : undefined}>
                  <img src={thumbSrc(icon, THUMB)} alt="" draggable={false} loading="lazy" className={pixelated(icon, THUMB) ? styles.pixelated : undefined} />
                </div>
                <span className={styles.name}>{icon.name}</span>
              </div>
            ))}
          </div>
        </div>
      ) : (
        <div className={styles.empty}>
          <p>{emptyText}</p>
          {loaded && !snapshot && (
            <button className="button primary" onClick={() => void api.quickOpen()}>
              {t("quick.openApp")}
            </button>
          )}
        </div>
      )}

      {error && <p className={styles.error}>{error}</p>}

      <footer className={styles.footer}>
        <div className={styles.formats} role="radiogroup" aria-label={t("quick.format")}>
          {FORMATS.map((format) => (
            <button
              key={format}
              role="radio"
              aria-checked={format === choice.format}
              className={format === choice.format ? styles.active : undefined}
              // Le clic ne retire pas le clavier au champ de recherche
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => pick({ format })}
            >
              {format === "original" ? t("quick.formatOriginal") : format.toUpperCase()}
            </button>
          ))}
        </div>
        {choice.format === "png" && (
          <select
            className={styles.size}
            aria-label={t("quick.pngSize")}
            value={choice.pngSize}
            onChange={(e) => {
              pick({ pngSize: Number(e.target.value) });
              input.current?.focus();
            }}
          >
            {PNG_SIZES.map((size) => (
              <option key={size} value={size}>
                {size ? `${size} px` : t("quick.originalSize")}
              </option>
            ))}
          </select>
        )}
        <span className={styles.hints}>
          <span>
            <Keys combo="↩" /> {t("quick.copy")}
          </span>
          <span>
            <Keys combo="⌘↩" /> {t("quick.open")}
          </span>
          <span>
            <Keys combo="esc" /> {t("quick.close")}
          </span>
        </span>
      </footer>
    </div>
  );
}
