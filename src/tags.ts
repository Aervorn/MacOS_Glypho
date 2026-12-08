import type { Tag } from "./api";

// Arbre des tags (sous-catégories). Le fichier peut venir d'un autre Mac par iCloud : un parent disparu ou
// une boucle ne doivent pas faire disparaître un tag, qui revient alors au premier niveau.

/** Parent réellement utilisable d'un tag (chaîne vide : premier niveau). */
function parentId(tag: Tag, byId: Map<string, Tag>): string {
  const parent = tag.parent ?? "";
  if (!byId.has(parent)) return "";
  const seen = new Set([tag.id]);
  for (let current: Tag | undefined = byId.get(parent); current; current = byId.get(current.parent ?? "")) {
    if (current.id === tag.id) return "";
    if (seen.has(current.id)) break;
    seen.add(current.id);
  }
  return parent;
}

/** Sous-tags de chaque parent (`""` : premier niveau), dans l'ordre choisi. */
export function childrenOf(tags: Tag[]): Map<string, Tag[]> {
  const byId = new Map(tags.map((t) => [t.id, t]));
  const children = new Map<string, Tag[]>();
  for (const tag of tags) {
    const parent = parentId(tag, byId);
    children.set(parent, [...(children.get(parent) ?? []), tag]);
  }
  return children;
}

export interface TagRow {
  tag: Tag;
  depth: number;
  parent: string;
  hasChildren: boolean;
}

/** Tags dans l'ordre d'affichage : chaque tag suivi de ses sous-tags, sauf ceux des tags repliés. */
export function tagRows(tags: Tag[], collapsed: readonly string[] = []): TagRow[] {
  const children = childrenOf(tags);
  const closed = new Set(collapsed);
  const rows: TagRow[] = [];
  const walk = (parent: string, depth: number) => {
    for (const tag of children.get(parent) ?? []) {
      const hasChildren = children.has(tag.id);
      rows.push({ tag, depth, parent, hasChildren });
      if (hasChildren && !closed.has(tag.id)) walk(tag.id, depth + 1);
    }
  };
  walk("", 0);
  return rows;
}

/** Un tag et tous ses sous-tags : une icône rangée dans l'un d'eux apparaît dans le tag. */
export function tagScope(tags: Tag[], id: string): Set<string> {
  const children = childrenOf(tags);
  const scope = new Set<string>();
  const walk = (current: string) => {
    if (scope.has(current)) return;
    scope.add(current);
    for (const child of children.get(current) ?? []) walk(child.id);
  };
  walk(id);
  return scope;
}

/** Nom de chaque tag précédé de ceux de ses parents, pour la recherche (« Marques Réseaux »). */
export function tagPaths(tags: Tag[], separator = " "): Map<string, string> {
  const paths = new Map<string, string>();
  const names: string[] = [];
  for (const { tag, depth } of tagRows(tags)) {
    names.length = depth;
    names.push(tag.name);
    paths.set(tag.id, names.join(separator));
  }
  return paths;
}

/** Où un tag glissé dans la barre latérale serait rangé. */
export interface TagDrop {
  parent: string | null;
  before: string | null;
}

/** Position de dépôt sur un tag : le haut de la ligne le place avant, le milieu dedans, le bas après (ou en
 * premier sous-tag si ses sous-tags sont affichés). `null` : dépôt impossible (sur lui-même ou un des siens). */
export function dropOnTag(tags: Tag[], collapsed: readonly string[], dragged: string, target: string, where: "before" | "inside" | "after"): TagDrop | null {
  if (tagScope(tags, dragged).has(target)) return null;
  const row = tagRows(tags).find((r) => r.tag.id === target);
  if (!row) return null;
  if (where === "inside") return { parent: target, before: null };
  if (where === "before") return { parent: row.parent || null, before: target };
  const children = childrenOf(tags);
  const own = (children.get(target) ?? []).filter((t) => t.id !== dragged);
  if (own.length && !collapsed.includes(target)) return { parent: target, before: own[0].id };
  const siblings = (children.get(row.parent) ?? []).filter((t) => t.id !== dragged);
  return { parent: row.parent || null, before: siblings[siblings.findIndex((t) => t.id === target) + 1]?.id ?? null };
}
