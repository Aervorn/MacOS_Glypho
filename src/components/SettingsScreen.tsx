import { useEffect, useRef, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { FolderOpen, Library, RefreshCw, Search, Settings2, type LucideIcon } from "lucide-react";
import { api, type Prefs, type QuickStatus } from "../api";
import { shortcutFromEvent, shortcutText } from "../shortcut";
import type { LangChoice } from "../i18n";
import Segmented from "./Segmented";
import { THEMES, THEME_ACCENTS, type Appearance, type Theme } from "../theme";
import styles from "./SettingsScreen.module.css";

interface Props {
  prefs: Prefs;
  onPrefs: (patch: Partial<Prefs>) => void;
  language: LangChoice;
  onLanguage: (choice: LangChoice) => void;
  version: string | null;
  libraryPath: string | null;
  stats: { icons: number; tags: number };
  onChangeLibrary: () => void;
  onRevealLibrary: () => void;
  onCheckUpdate: () => void;
  onClose: () => void;
}

/** Réglages (⌘,), affichés à la place de la grille comme dans Nuvora : des panneaux côte à côte quand la
 * place le permet. Chaque choix s'applique et s'enregistre tout de suite. */
export default function SettingsScreen(p: Props) {
  const { t } = useTranslation();

  // Échap ferme les réglages (pas pendant la saisie dans une liste déroulante native)
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented) return;
      e.preventDefault();
      p.onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [p]);

  return (
    <div className={styles.screen}>
      <header className={styles.header} data-tauri-drag-region>
        <h2 data-tauri-drag-region>{t("settings.title")}</h2>
        <span className={styles.spacer} data-tauri-drag-region />
        <button className="button" onClick={p.onClose}>
          {t("settings.done")}
        </button>
      </header>
      <div className={styles.body}>
        <div className={styles.columns}>
          <div className={styles.column}>
            <Panel title={t("settings.section_general")} icon={Settings2} tint="var(--settings-blue)">
              <GeneralSettings {...p} />
            </Panel>
            <Panel title={t("settings.section_quick")} icon={Search} tint="var(--settings-blue)">
              <QuickSettings />
            </Panel>
          </div>
          <div className={styles.column}>
            <Panel title={t("settings.section_library")} icon={Library} tint="var(--settings-purple)">
              <LibrarySettings {...p} />
            </Panel>
            <Panel title={t("settings.section_updates")} icon={RefreshCw} tint="var(--settings-green)">
              <UpdateSettings {...p} />
            </Panel>
          </div>
        </div>
      </div>
    </div>
  );
}

/** Un groupe de réglages : une carte avec un titre, dont l'icône prend la teinte du panneau. */
function Panel({ title, icon: Icon, tint, children }: { title: string; icon: LucideIcon; tint: string; children: ReactNode }) {
  return (
    <section className={styles.panel} style={{ "--tint": tint } as React.CSSProperties}>
      <h3>
        <Icon size={17} strokeWidth={1.9} /> {title}
      </h3>
      {children}
    </section>
  );
}

/** Sous-groupe d'un panneau : un petit titre en capitales, des réglages, une explication. */
function Group({ title, footer, children }: { title?: string; footer?: ReactNode; children: ReactNode }) {
  return (
    <div className={styles.group}>
      {title && <div className={styles.groupTitle}>{title}</div>}
      {children}
      {footer && <p className={styles.footer}>{footer}</p>}
    </div>
  );
}

/** Une ligne : libellé à gauche, réglage à droite. */
function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className={styles.row}>
      <span>{label}</span>
      {children}
    </div>
  );
}

/** Liste déroulante de macOS, comme dans les réglages de Nuvora. */
function Choice<T extends string | number>({ value, options, onChange }: { value: T; options: [T, string][]; onChange: (v: T) => void }) {
  return (
    <select
      className={styles.select}
      value={String(value)}
      onChange={(e) => {
        const chosen = options.find(([v]) => String(v) === e.target.value);
        if (chosen) onChange(chosen[0]);
      }}
    >
      {options.map(([v, label]) => (
        <option key={String(v)} value={String(v)}>
          {label}
        </option>
      ))}
    </select>
  );
}

function GeneralSettings({ prefs, onPrefs, language, onLanguage }: Props) {
  const { t } = useTranslation();
  const [fonts, setFonts] = useState<string[] | null>(null);

  useEffect(() => {
    api.fontFamilies().then(setFonts).catch(() => setFonts([]));
  }, []);

  // Police choisie mais absente du Mac : gardée dans la liste, pour ne pas la perdre en ouvrant les réglages
  const families = fonts ?? [];
  const fontList = prefs.uiFont && !families.includes(prefs.uiFont) ? [prefs.uiFont, ...families] : families;
  const themeLabel = (theme: Theme) => t(`settings.theme_${theme}`);

  return (
    <>
      <Group title={t("settings.appearance")} footer={t("settings.appearanceHelp")}>
        <Row label={t("settings.appearance")}>
          <Segmented<Appearance>
            label={t("settings.appearance")}
            value={prefs.appearance}
            options={[
              ["system", t("settings.appearanceSystem")],
              ["light", t("settings.appearanceLight")],
              ["dark", t("settings.appearanceDark")],
            ]}
            onChange={(appearance) => onPrefs({ appearance })}
          />
        </Row>
        <Row label={t("settings.theme")}>
          <span className={styles.themes} role="radiogroup" aria-label={t("settings.theme")}>
            {THEMES.map((theme) => (
              <button
                key={theme}
                role="radio"
                aria-checked={theme === prefs.theme}
                aria-label={themeLabel(theme)}
                title={themeLabel(theme)}
                className={`${styles.themeDot} ${theme === prefs.theme ? styles.themeSelected : ""} ${theme === "system" ? styles.themeSystem : ""}`}
                style={THEME_ACCENTS[theme] ? { background: THEME_ACCENTS[theme]! } : undefined}
                onClick={() => onPrefs({ theme })}
              />
            ))}
            <span className={styles.themeName}>{themeLabel(prefs.theme)}</span>
          </span>
        </Row>
      </Group>

      <Group>
        <Row label={t("settings.language")}>
          <Segmented<LangChoice>
            label={t("settings.language")}
            value={language}
            options={[
              ["system", t("settings.languageSystem")],
              ["fr", "Français"],
              ["en", "English"],
            ]}
            onChange={onLanguage}
          />
        </Row>
      </Group>

      <Group title={t("settings.fonts")}>
        <Row label={t("settings.uiFont")}>
          <Choice<string>
            value={prefs.uiFont}
            options={[["", t("settings.systemFont")], ...fontList.map((f): [string, string] => [f, f])]}
            onChange={(uiFont) => onPrefs({ uiFont })}
          />
        </Row>
        <p className={styles.fontPreview}>{t("settings.fontPreview")}</p>
      </Group>
    </>
  );
}

/** `~/…` plutôt que `/Users/yohan/…` */
const tildePath = (path: string) => path.replace(/^\/Users\/[^/]+/, "~");

function LibrarySettings({ prefs, onPrefs, libraryPath, stats, onChangeLibrary, onRevealLibrary }: Props) {
  const { t } = useTranslation();
  const thumbs = prefs.thumbSize <= 72 ? 64 : prefs.thumbSize >= 136 ? 144 : 96;
  return (
    <>
      <Group title={t("settings.thumbs")} footer={t("settings.thumbsHelp")}>
        <Row label={t("settings.thumbSize")}>
          <Choice<number>
            value={thumbs}
            options={[
              [64, t("settings.thumbsSmall")],
              [96, t("settings.thumbsMedium")],
              [144, t("settings.thumbsLarge")],
            ]}
            onChange={(thumbSize) => onPrefs({ thumbSize })}
          />
        </Row>
        <label className={styles.toggle}>
          <input type="checkbox" checked={prefs.thumbContrast} onChange={(e) => onPrefs({ thumbContrast: e.target.checked })} />
          <span>{t("settings.thumbContrast")}</span>
        </label>
      </Group>

      <Group title={t("settings.libraryFolder")} footer={t("settings.libraryHelp")}>
        <div className={styles.path} title={libraryPath ?? undefined}>
          {libraryPath ? tildePath(libraryPath) : "—"}
        </div>
        <p className={styles.muted}>{t("sidebar.summaryIcons", { count: stats.icons })}, {t("sidebar.summaryTags", { count: stats.tags })}</p>
        <div className={styles.inline}>
          <button className="button" onClick={onRevealLibrary} disabled={!libraryPath}>
            <FolderOpen size={13} /> {t("settings.libraryReveal")}
          </button>
          <button className="button" onClick={onChangeLibrary}>
            {t("settings.libraryChange")}
          </button>
        </div>
      </Group>
    </>
  );
}

const DEFAULT_SHORTCUT = "Alt+Shift+Space";

/** Recherche rapide : activation et raccourci global, enregistrés par Rust. */
function QuickSettings() {
  const { t } = useTranslation();
  const [status, setStatus] = useState<QuickStatus | null>(null);
  const [recording, setRecording] = useState(false);
  const recordingRef = useRef(false);
  recordingRef.current = recording;

  useEffect(() => {
    api.quickStatus().then(setStatus).catch(() => undefined);
    // Réglages fermés pendant la saisie : le raccourci enregistré redevient actif
    return () => {
      if (recordingRef.current) void api.quickSuspend(false).catch(() => undefined);
    };
  }, []);

  if (!status) return null;
  const save = (enabled: boolean, shortcut: string, keyLabel: string) =>
    api.setQuick(enabled, shortcut, keyLabel).then(setStatus).catch(() => undefined);
  const record = (on: boolean) => {
    setRecording(on);
    void api.quickSuspend(on).catch(() => undefined);
  };

  const onKeyDown = (e: React.KeyboardEvent) => {
    if (!recording) return;
    e.preventDefault();
    e.stopPropagation();
    if (e.key === "Escape") return record(false);
    const shortcut = shortcutFromEvent(e.nativeEvent);
    if (!shortcut) return;
    setRecording(false); // `setQuick` réenregistre le raccourci
    void save(status.enabled, shortcut.accelerator, shortcut.keyLabel);
  };

  return (
    <Group footer={t("settings.quickHelp")}>
      <label className={styles.toggle}>
        <input type="checkbox" checked={status.enabled} onChange={(e) => void save(e.target.checked, status.shortcut, status.keyLabel)} />
        <span>{t("settings.quickEnabled")}</span>
      </label>
      <Row label={t("settings.quickShortcut")}>
        <button
          className="button"
          disabled={!status.enabled}
          onClick={() => record(!recording)}
          onKeyDown={onKeyDown}
          onBlur={() => recording && record(false)}
          // WebKit ne donne pas le focus à un bouton cliqué : sans lui, aucune touche n'arriverait
          ref={(el) => {
            if (recording) el?.focus();
          }}
        >
          {recording ? t("settings.quickRecording") : shortcutText({ accelerator: status.shortcut, keyLabel: status.keyLabel }, t("settings.keySpace"))}
        </button>
        {status.shortcut !== DEFAULT_SHORTCUT && (
          <button className="button plain" onClick={() => void save(status.enabled, DEFAULT_SHORTCUT, "")}>
            {t("settings.quickReset")}
          </button>
        )}
      </Row>
      {status.error && <p className={styles.warning}>{t("settings.quickError")}</p>}
    </Group>
  );
}

function UpdateSettings({ prefs, onPrefs, version, onCheckUpdate }: Props) {
  const { t } = useTranslation();
  return (
    <Group footer={t("settings.updatesHelp")}>
      <label className={styles.toggle}>
        <input type="checkbox" checked={prefs.autoCheckUpdates} onChange={(e) => onPrefs({ autoCheckUpdates: e.target.checked })} />
        <span>{t("settings.autoCheck")}</span>
      </label>
      <p className={styles.muted}>{t("settings.version", { version: version ?? "—" })}</p>
      <div className={styles.inline}>
        <button className="button" onClick={onCheckUpdate}>
          {t("settings.checkNow")}
        </button>
      </div>
    </Group>
  );
}
