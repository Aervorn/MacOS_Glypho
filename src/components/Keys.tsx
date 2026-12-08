// Raccourci clavier dessiné en touches séparées, comme dans Nuvora : « ⌘F » → ⌘ F, « ⌘, » → ⌘ ,

const MODIFIERS = new Set(["⌘", "⇧", "⌥", "⌃"]);

export default function Keys({ combo }: { combo: string }) {
  const chars = [...combo];
  // Un mot (« esc ») reste une seule touche
  const keys = chars.some((c) => MODIFIERS.has(c)) ? chars : [combo];
  return (
    <span className="keys" aria-hidden>
      {keys.map((key, i) => (
        <kbd key={i} className="keycap">
          {key}
        </kbd>
      ))}
    </span>
  );
}
