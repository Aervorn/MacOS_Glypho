import type { Format, Icon, SavedSearch, SortKey, Tag } from "./api";
import { tagPaths, tagRows, tagScope } from "./tags";

/** Ce qu'affiche la grille : une entrée de la barre latérale. */
export type View =
  | { kind: "all" }
  | { kind: "favorites" }
  | { kind: "recent" }
  | { kind: "untagged" }
  | { kind: "tag"; id: string }
  | { kind: "format"; group: FormatGroup }
  | { kind: "smart"; id: string };

export type FormatGroup = "svg" | "png" | "ico" | "icns" | "other";
export const FORMAT_GROUPS: FormatGroup[] = ["svg", "png", "ico", "icns", "other"];

/** Icônes importées depuis moins de 7 jours. */
const RECENT_MS = 7 * 24 * 3600 * 1000;

export function formatGroup(format: Format | null): FormatGroup {
  return format === "svg" || format === "png" || format === "ico" || format === "icns" ? format : "other";
}

export const sameView = (a: View, b: View) => JSON.stringify(a) === JSON.stringify(b);

/** `scope` : pour la vue d'un tag, le tag et ses sous-tags. */
export function inView(icon: Icon, view: View, now = Date.now(), scope?: Set<string>): boolean {
  switch (view.kind) {
    case "all":
      return true;
    case "favorites":
      return icon.favorite;
    case "recent":
      return now - Date.parse(icon.imported) < RECENT_MS;
    case "untagged":
      return icon.tags.length === 0;
    case "tag":
      return scope ? icon.tags.some((t) => scope.has(t)) : icon.tags.includes(view.id);
    case "format":
      return formatGroup(icon.info.format) === view.group;
    case "smart":
      // Résolue en vue et recherche par `viewFilter`
      return false;
  }
}

/** Vue de départ d'une collection intelligente. */
export function searchView(search: SavedSearch): View {
  if (search.view === "tag") return { kind: "tag", id: search.value ?? "" };
  if (search.view === "format") return { kind: "format", group: (search.value ?? "other") as FormatGroup };
  return { kind: search.view };
}

/** Test d'appartenance à une vue ; une collection intelligente applique sa vue puis sa recherche. */
export function viewFilter(tags: Tag[], view: View, searches: SavedSearch[], tagNames = tagPaths(tags), now = Date.now()): (icon: Icon) => boolean {
  if (view.kind === "smart") {
    const search = searches.find((s) => s.id === view.id);
    if (!search) return () => false;
    const base = viewFilter(tags, searchView(search), searches, tagNames, now);
    return (icon) => base(icon) && matches(icon, search.query, tagNames);
  }
  const scope = view.kind === "tag" ? tagScope(tags, view.id) : undefined;
  return (icon) => inView(icon, view, now, scope);
}

/** Texte comparable : minuscules, sans accents. */
export function fold(text: string): string {
  return text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
}

/** Tous les mots de la recherche doivent se trouver dans le nom, le fichier, les tags, les
 * métadonnées, le format ou les dimensions (« 512x512 »). */
export function matches(icon: Icon, query: string, tagNames: Map<string, string>): boolean {
  const words = fold(query).split(/\s+/).filter(Boolean);
  if (words.length === 0) return true;
  const haystack = fold(
    [
      icon.name,
      icon.file,
      ...icon.tags.map((t) => tagNames.get(t) ?? ""),
      icon.author,
      icon.license,
      icon.source,
      icon.notes,
      icon.info.format ?? "",
      `${icon.info.width}x${icon.info.height}`,
    ].join("\n"),
  );
  return words.every((w) => haystack.includes(w));
}

const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });

export function sortIcons(icons: Icon[], key: SortKey, desc: boolean): Icon[] {
  const compare = (a: Icon, b: Icon): number => {
    switch (key) {
      case "name":
        return collator.compare(a.name, b.name);
      case "imported":
        return a.imported.localeCompare(b.imported) || collator.compare(a.name, b.name);
      case "format":
        return (a.info.format ?? "").localeCompare(b.info.format ?? "") || collator.compare(a.name, b.name);
      case "size":
        return a.info.width * a.info.height - b.info.width * b.info.height || collator.compare(a.name, b.name);
    }
  };
  const sorted = [...icons].sort(compare);
  return desc ? sorted.reverse() : sorted;
}

/** Icônes à afficher : vue de la barre latérale, puis recherche, puis tri. */
export function visibleIcons(icons: Icon[], tags: Tag[], view: View, query: string, key: SortKey, desc: boolean, searches: SavedSearch[] = []): Icon[] {
  const tagNames = tagPaths(tags);
  const shown = viewFilter(tags, view, searches, tagNames);
  return sortIcons(
    icons.filter((i) => shown(i) && matches(i, query, tagNames)),
    key,
    desc,
  );
}

/** Rang d'un résultat de la recherche rapide : plus petit = plus proche du nom tapé. */
function rank(icon: Icon, query: string): number {
  const name = fold(icon.name);
  if (name === query) return 0;
  if (name.startsWith(query)) return 1;
  if (name.split(/[\s_.-]+/).some((word) => word.startsWith(query))) return 2;
  return name.includes(query) ? 3 : 4;
}

/** Résultats du panneau de recherche rapide. Sans recherche : les favoris, puis les derniers ajouts.
 * Avec : le nom d'abord (exact, début, début d'un mot), les favoris en tête à rang égal. */
export function quickResults(icons: Icon[], tags: Tag[], query: string, limit = 96): Icon[] {
  const tagNames = tagPaths(tags);
  const q = fold(query).trim();
  const favorite = (a: Icon, b: Icon) => Number(b.favorite) - Number(a.favorite);
  const found = q
    ? icons
        .filter((i) => matches(i, q, tagNames))
        .sort((a, b) => rank(a, q) - rank(b, q) || favorite(a, b) || collator.compare(a.name, b.name))
    : [...icons].sort((a, b) => favorite(a, b) || b.imported.localeCompare(a.imported));
  return found.slice(0, limit);
}

/** Nombre d'icônes de chaque entrée de la barre latérale. */
export function countViews(icons: Icon[], tagList: Tag[] = [], saved: SavedSearch[] = []) {
  const now = Date.now();
  const tags = new Map<string, number>();
  const formats = new Map<FormatGroup, number>();
  let favorites = 0;
  let recent = 0;
  let untagged = 0;
  // Pour chaque tag : lui-même et ses parents
  const ancestors = new Map<string, string[]>();
  const path: string[] = [];
  for (const { tag, depth } of tagRows(tagList)) {
    path.length = depth;
    path.push(tag.id);
    ancestors.set(tag.id, [...path]);
  }
  for (const icon of icons) {
    if (icon.favorite) favorites++;
    if (now - Date.parse(icon.imported) < RECENT_MS) recent++;
    if (icon.tags.length === 0) untagged++;
    // Une icône compte une fois dans chaque tag qu'elle porte et dans leurs parents
    const counted = new Set(icon.tags.flatMap((t) => ancestors.get(t) ?? [t]));
    for (const t of counted) tags.set(t, (tags.get(t) ?? 0) + 1);
    const g = formatGroup(icon.info.format);
    formats.set(g, (formats.get(g) ?? 0) + 1);
  }
  const tagNames = tagPaths(tagList);
  const searches = new Map(saved.map((s) => [s.id, icons.filter(viewFilter(tagList, { kind: "smart", id: s.id }, saved, tagNames, now)).length]));
  return { all: icons.length, favorites, recent, untagged, tags, formats, searches };
}

/** Taille de fichier lisible (« 12,4 Ko » / « 12.4 KB »). */
export function formatBytes(bytes: number, lang: string): string {
  const units = lang === "fr" ? ["o", "Ko", "Mo", "Go"] : ["B", "KB", "MB", "GB"];
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit++;
  }
  const digits = unit === 0 || value >= 100 ? 0 : 1;
  return `${value.toLocaleString(lang, { maximumFractionDigits: digits })} ${units[unit]}`;
}

/** Couleurs proposées pour les tags (variables CSS --tag-<nom>). */
export const TAG_COLORS = ["gray", "red", "orange", "yellow", "green", "teal", "blue", "violet", "pink"] as const;
export const tagColor = (color: string) => `var(--tag-${(TAG_COLORS as readonly string[]).includes(color) ? color : "gray"})`;
