import { afterEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/app", () => ({ getVersion: async () => "1.0.0", getIdentifier: async () => "io.github.aervorn.glypho" }));

/** Un lancement de l'app : module neuf, `localStorage` gardé. */
async function launch(saved: unknown) {
  vi.resetModules();
  const { setPreviousAuto, updater } = await import("./updater");
  setPreviousAuto(saved);
  updater.start()();
  return updater;
}

afterEach(() => localStorage.clear());

describe("mises à jour", () => {
  it("reprend l'ancien réglage de recherche automatique", async () => {
    expect((await launch(false)).getState().auto).toBe(false);
  });

  it("cherche automatiquement sans ancien réglage", async () => {
    expect((await launch(undefined)).getState().auto).toBe(true);
  });

  it("ne reprend l'ancien réglage qu'une fois", async () => {
    (await launch(false)).setAuto(true);
    expect((await launch(false)).getState().auto).toBe(true);
  });
});
