import { describe, expect, it } from "vitest";
import type { Icon } from "./api";
import { countViews, fold, formatBytes, matches, quickResults, visibleIcons } from "./library";
import { notesFor, parseNotes } from "aervorn-ui";
import { fontStack, migrateTheme } from "./theme";
import { shortcutFromEvent, shortcutText } from "./shortcut";
import { dropOnTag, tagPaths, tagRows, tagScope } from "./tags";
import { collectionStats } from "./stats";
import { SYMBOLS } from "./components/TagSymbol";
import en from "./locales/en.json";
import fr from "./locales/fr.json";

const icon = (patch: Partial<Icon> & { id: string }): Icon => ({
  file: `${patch.id}.svg`,
  name: patch.id,
  tags: [],
  favorite: false,
  author: "",
  license: "",
  source: "",
  notes: "",
  created: "2026-01-01",
  imported: "2026-01-01T00:00:00.000Z",
  info: { format: "svg", width: 24, height: 24, sizes: [], bytes: 100, modifiedMs: 1, sha256: "" },
  ...patch,
});

describe("recherche", () => {
  const tags = new Map([["t1", "Réseaux sociaux"]]);
  it("ignore la casse et les accents, et cherche dans les tags", () => {
    const i = icon({ id: "github", name: "GitHub Mark", tags: ["t1"] });
    expect(fold("Éclair")).toBe("eclair");
    expect(matches(i, "github reseaux", tags)).toBe(true);
    expect(matches(i, "mark twitter", tags)).toBe(false);
    expect(matches(i, "24x24", tags)).toBe(true);
    expect(matches(i, "   ", tags)).toBe(true);
  });

  it("filtre par vue puis trie", () => {
    const icons = [
      icon({ id: "b", favorite: true }),
      icon({ id: "a", tags: ["t1"] }),
      icon({ id: "c", info: { format: "png", width: 512, height: 512, sizes: [], bytes: 1, modifiedMs: 1, sha256: "" } }),
    ];
    const ids = (list: Icon[]) => list.map((i) => i.id);
    expect(ids(visibleIcons(icons, [], { kind: "all" }, "", "name", false))).toEqual(["a", "b", "c"]);
    expect(ids(visibleIcons(icons, [], { kind: "favorites" }, "", "name", false))).toEqual(["b"]);
    expect(ids(visibleIcons(icons, [], { kind: "untagged" }, "", "name", true))).toEqual(["c", "b"]);
    expect(ids(visibleIcons(icons, [], { kind: "format", group: "png" }, "", "name", false))).toEqual(["c"]);
    expect(ids(visibleIcons(icons, [], { kind: "all" }, "", "size", true))[0]).toBe("c");
    const counts = countViews(icons);
    expect(counts.tags.get("t1")).toBe(1);
    expect(counts.formats.get("svg")).toBe(2);
  });
});

describe("notes de version", () => {
  const notes = "<!-- lang:en -->\n- **Fix**: thumbnails\n<!-- lang:fr -->\n- **Correction** : vignettes";
  it("choisit la langue, avec l'anglais par défaut", () => {
    expect(notesFor(notes, "fr")).toBe("- **Correction** : vignettes");
    expect(notesFor(notes, "de")).toBe("- **Fix**: thumbnails");
    expect(notesFor("plain", "fr")).toBe("plain");
  });
  it("lit les listes, le gras et le code", () => {
    const blocks = parseNotes("- **Bold** and `code`\nText");
    expect(blocks[0].kind).toBe("item");
    expect(blocks[0].parts).toEqual([{ text: "Bold", bold: true }, { text: " and " }, { text: "code", code: true }]);
    expect(blocks[1].kind).toBe("para");
  });
});

describe("divers", () => {
  it("formate les tailles de fichier", () => {
    expect(formatBytes(512, "en")).toBe("512 B");
    expect(formatBytes(1536, "en")).toBe("1.5 KB");
    expect(formatBytes(1536, "fr")).toBe("1,5 Ko");
  });
  it("reprend l'ancienne couleur d'accent comme thème", () => {
    expect(migrateTheme("ocean", "pink")).toBe("ocean");
    expect(migrateTheme(undefined, "pink")).toBe("rose");
    expect(migrateTheme(undefined, "default")).toBe("system");
    expect(migrateTheme("inconnu", undefined)).toBe("system");
  });
  it("compose la pile de polices", () => {
    expect(fontStack("")).toBe("var(--font-system)");
    expect(fontStack('Avenir "Next"')).toBe('"Avenir Next", var(--font-system)');
  });
});

describe("recherche rapide", () => {
  const icons = [
    icon({ id: "a", name: "Logo Git", imported: "2026-01-03T00:00:00.000Z" }),
    icon({ id: "b", name: "Digital", imported: "2026-01-04T00:00:00.000Z" }),
    icon({ id: "c", name: "Git", imported: "2026-01-01T00:00:00.000Z" }),
    icon({ id: "d", name: "GitHub", favorite: true, imported: "2026-01-02T00:00:00.000Z" }),
  ];
  const ids = (query: string) => quickResults(icons, [], query).map((i) => i.id);

  it("classe d'abord le nom exact, puis les débuts, puis le reste", () => {
    expect(ids("git")).toEqual(["c", "d", "a", "b"]);
    expect(ids("zzz")).toEqual([]);
  });

  it("montre les favoris puis les derniers ajouts quand rien n'est tapé", () => {
    expect(ids("")).toEqual(["d", "b", "a", "c"]);
    expect(quickResults(icons, [], "", 2)).toHaveLength(2);
  });
});

describe("raccourci global", () => {
  const press = (patch: Partial<KeyboardEvent>) =>
    shortcutFromEvent({ code: "Space", keyCode: 32, key: " ", ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, ...patch });

  it("demande ⌘, ⌥ ou ⌃, sauf pour une touche de fonction", () => {
    expect(press({})).toBeNull();
    expect(press({ shiftKey: true })).toBeNull();
    expect(press({ code: "AltLeft", altKey: true })).toBeNull();
    expect(press({ altKey: true, shiftKey: true })?.accelerator).toBe("Alt+Shift+Space");
    expect(press({ code: "F13", keyCode: 124 })?.accelerator).toBe("F13");
  });

  it("garde la touche physique et affiche la lettre gravée (AZERTY)", () => {
    const shortcut = press({ code: "KeyQ", keyCode: 65, key: "æ", altKey: true, metaKey: true })!;
    expect(shortcut).toEqual({ accelerator: "Alt+Super+KeyQ", keyLabel: "A" });
    expect(shortcutText(shortcut, "Espace")).toBe("⌥⌘A");
    expect(shortcutText({ accelerator: "Alt+Shift+Space", keyLabel: "" }, "Espace")).toBe("⌥⇧Espace");
  });
});

describe("sous-tags", () => {
  const tags = [
    { id: "a", name: "Marques", color: "red" },
    { id: "b", name: "Réseaux", color: "red", parent: "a" },
    { id: "c", name: "Interface", color: "blue" },
    { id: "d", name: "Vidéo", color: "red", parent: "b" },
  ];

  it("range l'arbre, replie et remonte les orphelins et les boucles", () => {
    expect(tagRows(tags).map((r) => `${r.depth}${r.tag.id}`)).toEqual(["0a", "1b", "2d", "0c"]);
    expect(tagRows(tags, ["a"]).map((r) => r.tag.id)).toEqual(["a", "c"]);
    expect(tagPaths(tags, "/").get("d")).toBe("Marques/Réseaux/Vidéo");
    const broken = [{ id: "x", name: "X", color: "", parent: "y" }, { id: "y", name: "Y", color: "", parent: "x" }, { id: "z", name: "Z", color: "", parent: "absent" }];
    expect(tagRows(broken).map((r) => `${r.depth}${r.tag.id}`)).toEqual(["0x", "0y", "0z"]);
  });

  it("un tag montre aussi les icônes de ses sous-tags, comptées une fois", () => {
    const icons = [icon({ id: "youtube", tags: ["d", "a"] }), icon({ id: "gear", tags: ["c"] })];
    expect([...tagScope(tags, "a")]).toEqual(["a", "b", "d"]);
    expect(visibleIcons(icons, tags, { kind: "tag", id: "a" }, "", "name", false).map((i) => i.id)).toEqual(["youtube"]);
    expect(visibleIcons(icons, tags, { kind: "all" }, "réseaux", "name", false).map((i) => i.id)).toEqual(["youtube"]);
    const counts = countViews(icons, tags).tags;
    expect([counts.get("a"), counts.get("b"), counts.get("d"), counts.get("c")]).toEqual([1, 1, 1, 1]);
  });

  it("calcule la position d'un tag glissé", () => {
    expect(dropOnTag(tags, [], "c", "a", "before")).toEqual({ parent: null, before: "a" });
    expect(dropOnTag(tags, [], "c", "a", "inside")).toEqual({ parent: "a", before: null });
    expect(dropOnTag(tags, [], "c", "a", "after")).toEqual({ parent: "a", before: "b" });
    expect(dropOnTag(tags, ["a"], "c", "a", "after")).toEqual({ parent: null, before: null });
    expect(dropOnTag(tags, [], "a", "d", "inside")).toBeNull();
  });
});

describe("statistiques", () => {
  it("compte les formats, les tailles et le rangement", () => {
    const sized = (id: string, format: "svg" | "png", bytes: number) => icon({ id, info: { format, width: 1, height: 1, sizes: [], bytes, modifiedMs: 1, sha256: "" } });
    const icons = [sized("a", "svg", 100), sized("b", "svg", 300), { ...sized("c", "png", 800), tags: ["t"], favorite: true, license: "MIT" }];
    const s = collectionStats(icons, [{ id: "t", name: "T", color: "red" }], Date.parse("2026-01-10T00:00:00Z"));
    expect([s.count, s.bytes, s.average, s.median, s.vector, s.bitmap]).toEqual([3, 1200, 400, 300, 2, 1]);
    expect(s.formats.map((f) => [f.key, f.count, f.bytes])).toEqual([["svg", 2, 400], ["png", 1, 800]]);
    expect([s.tagged, s.untagged, s.favorites, s.withLicense, s.lastMonth]).toEqual([1, 2, 1, 1, 3]);
    expect(s.largest[0].id).toBe("c");
    expect(collectionStats([], []).average).toBe(0);
  });
});

describe("collections intelligentes", () => {
  const tags = [
    { id: "t1", name: "Marques", color: "blue" },
    { id: "t2", name: "Réseaux", color: "red", parent: "t1" },
  ];
  const icons = [icon({ id: "github", tags: ["t2"] }), icon({ id: "gitlab", tags: ["t1"] }), icon({ id: "gitea" })];
  const searches = [{ id: "s1", name: "Forges", query: "git", view: "tag" as const, value: "t1" }];
  const view = { kind: "smart" as const, id: "s1" };

  it("applique la vue enregistrée (sous-tags compris) puis la recherche", () => {
    expect(visibleIcons(icons, tags, view, "", "name", false, searches).map((i) => i.id)).toEqual(["github", "gitlab"]);
    expect(visibleIcons(icons, tags, view, "lab", "name", false, searches).map((i) => i.id)).toEqual(["gitlab"]);
    expect(countViews(icons, tags, searches).searches.get("s1")).toBe(2);
  });

  it("n'affiche rien pour une collection disparue", () => {
    expect(visibleIcons(icons, tags, { kind: "smart", id: "??" }, "", "name", false, searches)).toEqual([]);
  });
});

describe("symboles des tags", () => {
  it("ont tous un nom dans les deux langues, sans nom en trop", () => {
    const keys = SYMBOLS.map(([key]) => key).sort();
    expect(Object.keys(fr.symbols).sort()).toEqual(keys);
    expect(Object.keys(en.symbols).sort()).toEqual(keys);
  });
});
