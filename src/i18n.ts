import { invoke } from "@tauri-apps/api/core";
import i18n from "i18next";
import { initReactI18next } from "react-i18next";
import fr from "./locales/fr.json";
import en from "./locales/en.json";

export type Lang = "fr" | "en";
/** Langue choisie dans les réglages : français, anglais, ou celle du Mac (comme Nuvora). */
export type LangChoice = Lang | "system";
const STORAGE_KEY = "glypho.lang";

const systemLang = (): Lang => (navigator.language.toLowerCase().startsWith("fr") ? "fr" : "en");

/** Langue affichée pour un choix. */
export const resolveLang = (choice: LangChoice): Lang => (choice === "fr" || choice === "en" ? choice : systemLang());

/** Dernier choix connu (avant la lecture des réglages), sinon la langue du système. */
export function initialLangChoice(): LangChoice {
  try {
    const saved = localStorage.getItem(STORAGE_KEY);
    if (saved === "fr" || saved === "en" || saved === "system") return saved;
  } catch {
    /* stockage indisponible : on retombe sur la langue du système */
  }
  return "system";
}

void i18n.use(initReactI18next).init({
  resources: { fr: { translation: fr }, en: { translation: en } },
  lng: resolveLang(initialLangChoice()),
  fallbackLng: "en",
  interpolation: { escapeValue: false },
});

export function currentLang(): Lang {
  return i18n.language === "fr" ? "fr" : "en";
}

/** Applique une langue à l'interface (sans relancer). `save` : l'enregistre aussi et refait les menus de macOS. */
export function setLang(choice: LangChoice, save = true) {
  const lang = resolveLang(choice);
  if (i18n.language !== lang) void i18n.changeLanguage(lang);
  document.documentElement.lang = lang;
  if (save) invoke("set_ui_language", { lang: choice }).catch(() => undefined); // hors Tauri : sans effet
  try {
    localStorage.setItem(STORAGE_KEY, choice);
  } catch {
    /* sans importance */
  }
}

document.documentElement.lang = i18n.language;
export default i18n;
