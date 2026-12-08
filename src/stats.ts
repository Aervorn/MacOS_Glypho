import type { Icon, Tag } from "./api";
import { countViews, FORMAT_GROUPS, formatGroup, type FormatGroup } from "./library";
import { tagPaths } from "./tags";

export interface Share {
  key: string;
  count: number;
  bytes: number;
}

/** Statistiques de la collection, calculées sur ce que l'interface connaît déjà. */
export function collectionStats(icons: Icon[], tags: Tag[], now = Date.now()) {
  const counts = countViews(icons, tags);
  const sizes = icons.map((i) => i.info.bytes).sort((a, b) => a - b);
  const bytes = sizes.reduce((sum, b) => sum + b, 0);
  const middle = sizes.length >> 1;

  const formats = new Map<FormatGroup, Share>();
  const licenses = new Map<string, Share>();
  let vector = 0;
  let favorites = 0;
  let withAuthor = 0;
  let withLicense = 0;
  let lastMonth = 0;
  const add = <K>(map: Map<K, Share>, id: K, key: string, size: number) => {
    const share = map.get(id) ?? { key, count: 0, bytes: 0 };
    share.count++;
    share.bytes += size;
    map.set(id, share);
  };
  for (const icon of icons) {
    const group = formatGroup(icon.info.format);
    add(formats, group, group, icon.info.bytes);
    if (icon.info.format === "svg") vector++;
    if (icon.favorite) favorites++;
    if (icon.author.trim()) withAuthor++;
    if (icon.license.trim()) {
      withLicense++;
      add(licenses, icon.license.trim(), icon.license.trim(), icon.info.bytes);
    }
    if (now - Date.parse(icon.imported) < 30 * 24 * 3600 * 1000) lastMonth++;
  }
  const byCount = (a: Share, b: Share) => b.count - a.count || a.key.localeCompare(b.key);
  const paths = tagPaths(tags, " / ");

  return {
    count: icons.length,
    bytes,
    average: icons.length ? bytes / icons.length : 0,
    median: !sizes.length ? 0 : sizes.length % 2 ? sizes[middle] : (sizes[middle - 1] + sizes[middle]) / 2,
    formats: FORMAT_GROUPS.flatMap((g) => formats.get(g) ?? []).sort(byCount),
    vector,
    bitmap: icons.length - vector,
    favorites,
    tagged: icons.length - counts.untagged,
    untagged: counts.untagged,
    withAuthor,
    withLicense,
    licenses: [...licenses.values()].sort(byCount).slice(0, 6),
    topTags: tags
      .map((tag) => ({ id: tag.id, name: paths.get(tag.id) ?? tag.name, count: counts.tags.get(tag.id) ?? 0 }))
      .filter((t) => t.count > 0)
      .sort((a, b) => b.count - a.count || a.name.localeCompare(b.name))
      .slice(0, 6),
    largest: [...icons].sort((a, b) => b.info.bytes - a.info.bytes).slice(0, 5),
    lastMonth,
    first: icons.reduce<string>((min, i) => (!min || i.imported < min ? i.imported : min), ""),
    last: icons.reduce<string>((max, i) => (i.imported > max ? i.imported : max), ""),
  };
}
