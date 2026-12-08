import { getCurrentWindow } from "@tauri-apps/api/window";

/** Apparence : claire, sombre ou automatique (suit macOS, y compris le changement en cours de journée). */
export type Appearance = "system" | "light" | "dark";
/** Thèmes de couleur, les mêmes que Nuvora. */
export type Theme = "system" | "aurora" | "ocean" | "forest" | "sunset" | "rose" | "graphite";

export const APPEARANCES: Appearance[] = ["system", "light", "dark"];

/** Teinte de chaque thème ; `null` : la couleur d'accentuation de macOS. */
export const THEME_ACCENTS: Record<Theme, string | null> = {
  system: null,
  aurora: "rgb(107 77 245)",
  ocean: "rgb(18 153 199)",
  forest: "rgb(51 158 107)",
  sunset: "rgb(237 120 46)",
  rose: "rgb(230 84 140)",
  graphite: "rgb(115 122 138)",
};

export const THEMES = Object.keys(THEME_ACCENTS) as Theme[];

export interface ThemeChoice {
  appearance: Appearance;
  theme: Theme;
  /** Famille de police de l'interface ; vide : celle de macOS. */
  uiFont: string;
}

/** Couleurs d'accent de la version 0.1 de Glypho, ramenées au thème le plus proche. */
const OLD_ACCENTS: Record<string, Theme> = {
  default: "system",
  teal: "ocean",
  violet: "aurora",
  pink: "rose",
  orange: "sunset",
  green: "forest",
};

/** Thème valide, en reprenant au besoin l'ancien réglage « Couleur d'accent ». */
export function migrateTheme(theme: unknown, oldAccent: unknown): Theme {
  if (typeof theme === "string" && THEMES.includes(theme as Theme)) return theme as Theme;
  if (typeof oldAccent === "string" && oldAccent in OLD_ACCENTS) return OLD_ACCENTS[oldAccent];
  return "system";
}

/** Pile de polices CSS : la famille choisie, puis celle de macOS. */
export function fontStack(family: string): string {
  const clean = family.replace(/["\\]/g, "").trim();
  return clean ? `"${clean}", var(--font-system)` : "var(--font-system)";
}

const STORAGE_KEY = "glypho.theme";
const FALLBACK: ThemeChoice = { appearance: "system", theme: "system", uiFont: "" };

let applied: ThemeChoice | null = null;

/** Applique l'apparence, le thème et la police, sans relancer. Le clair / sombre est fait par le CSS
 * (`light-dark()` et `color-scheme`, d'après `data-appearance`) : rien à suivre ici. */
export function applyTheme(choice: ThemeChoice) {
  const next: ThemeChoice = {
    appearance: APPEARANCES.includes(choice.appearance) ? choice.appearance : "system",
    theme: THEMES.includes(choice.theme) ? choice.theme : "system",
    uiFont: choice.uiFont ?? "",
  };
  const root = document.documentElement;
  root.dataset.appearance = next.appearance;
  const accent = THEME_ACCENTS[next.theme];
  if (accent) root.style.setProperty("--accent", accent);
  else root.style.removeProperty("--accent");
  root.style.setProperty("--font-ui", fontStack(next.uiFont));

  if (!applied || applied.appearance !== next.appearance) {
    // La fenêtre aussi (boutons rouge / jaune / vert, menus) ; `null` : suit macOS
    const theme = next.appearance === "system" ? null : next.appearance;
    try {
      void getCurrentWindow().setTheme(theme).catch(() => undefined);
    } catch {
      /* hors Tauri */
    }
  }
  applied = next;
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
  } catch {
    /* sans importance */
  }
}

/** Dernier choix connu, pour le premier affichage avant la lecture des réglages. */
export function initialTheme(): ThemeChoice {
  try {
    const saved = localStorage.getItem(STORAGE_KEY);
    if (saved) {
      const parsed = JSON.parse(saved) as Partial<ThemeChoice> & { accent?: string };
      return { ...FALLBACK, ...parsed, theme: migrateTheme(parsed.theme, parsed.accent) };
    }
  } catch {
    /* ignoré */
  }
  return FALLBACK;
}
