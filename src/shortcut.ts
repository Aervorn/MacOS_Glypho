// Raccourci global de la recherche rapide : saisie dans les réglages et affichage.
//
// Rust attend des touches « physiques » (`KeyQ`), alors qu'un clavier AZERTY affiche « A » à cet
// endroit : on garde donc aussi le nom de la touche tel qu'il est gravé.

export interface Shortcut {
  /** Forme comprise par Rust, par exemple "Alt+Shift+Space". */
  accelerator: string;
  /** Nom de la touche à afficher ("A", "1", ","…) ; vide : déduit de `accelerator`. */
  keyLabel: string;
}

type KeyEvent = Pick<KeyboardEvent, "code" | "keyCode" | "key" | "ctrlKey" | "altKey" | "shiftKey" | "metaKey">;

const NAMED = /^(Space|Enter|Arrow(Up|Down|Left|Right)|F([1-9]|1[0-9]))$/;
const PUNCTUATION = /^(Minus|Equal|Comma|Period|Slash|Semicolon|Quote|BracketLeft|BracketRight|Backslash|Backquote|IntlBackslash)$/;

/** Raccourci tapé, ou `null` s'il n'est pas utilisable : il faut ⌘, ⌥ ou ⌃ (sauf touche de fonction),
 * sans quoi une touche ordinaire serait confisquée à toutes les apps. */
export function shortcutFromEvent(e: KeyEvent): Shortcut | null {
  const { code } = e;
  const letter = /^Key[A-Z]$/.test(code);
  const digit = /^Digit[0-9]$/.test(code);
  if (!letter && !digit && !NAMED.test(code) && !PUNCTUATION.test(code)) return null;
  if (!e.ctrlKey && !e.altKey && !e.metaKey && !/^F\d/.test(code)) return null;
  const parts = [e.ctrlKey && "Control", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Super", code];

  let keyLabel = "";
  // `keyCode` suit la disposition du clavier pour les lettres, même avec ⌥ enfoncé
  if (e.keyCode >= 65 && e.keyCode <= 90) keyLabel = String.fromCharCode(e.keyCode);
  else if (digit) keyLabel = code.slice(5);
  else if (PUNCTUATION.test(code) && e.key.length === 1 && !e.altKey) keyLabel = e.key;
  return { accelerator: parts.filter(Boolean).join("+"), keyLabel };
}

const SYMBOLS: Record<string, string> = { Control: "⌃", Alt: "⌥", Shift: "⇧", Super: "⌘" };
const KEYS: Record<string, string> = {
  Enter: "↩",
  ArrowUp: "↑",
  ArrowDown: "↓",
  ArrowLeft: "←",
  ArrowRight: "→",
  Minus: "-",
  Equal: "=",
  Comma: ",",
  Period: ".",
  Slash: "/",
  Semicolon: ";",
  Quote: "'",
  BracketLeft: "[",
  BracketRight: "]",
  Backslash: "\\",
  Backquote: "`",
  IntlBackslash: "§",
};

/** « ⌥⇧Espace » ; `space` : nom de la barre d'espace dans la langue affichée. */
export function shortcutText({ accelerator, keyLabel }: Shortcut, space: string): string {
  const parts = accelerator.split("+");
  const code = parts.pop() ?? "";
  const key = keyLabel || (code === "Space" ? space : (KEYS[code] ?? code.replace(/^(Key|Digit)/, "")));
  return parts.map((p) => SYMBOLS[p] ?? p).join("") + key;
}
