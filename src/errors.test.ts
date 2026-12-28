import { createInstance } from "i18next";
import { describe, expect, it } from "vitest";
import { errorMessage } from "./errors";
import en from "./locales/en.json";
import fr from "./locales/fr.json";

const translator = (lng: "fr" | "en") => {
  const i = createInstance();
  void i.init({ lng, resources: { fr: { translation: fr }, en: { translation: en } }, interpolation: { escapeValue: false }, initAsync: false });
  return i.t;
};

describe("erreurs", () => {
  it("traduit le code envoyé par Rust", () => {
    expect(errorMessage({ code: "tagNotFound", message: "tag not found: x" }, translator("fr"))).toBe(fr.errors.tagNotFound);
    expect(errorMessage({ code: "io", message: "disk full" }, translator("en"))).toContain("disk full");
  });

  it("garde le message technique d'une erreur inconnue", () => {
    expect(errorMessage({ code: "nouveau", message: "détail" }, translator("fr"))).toBe("Erreur inattendue : détail");
    expect(errorMessage(new Error("Oups"), translator("fr"))).toBe("Erreur inattendue : Oups");
  });
});
