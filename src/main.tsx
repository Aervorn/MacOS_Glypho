import React from "react";
import ReactDOM from "react-dom/client";
import "./i18n";
import "./styles/tokens.css";
import "aervorn-ui/base.css";
import "./styles/global.css";
import { applyTheme, initialTheme } from "./theme";
import App from "./App";
import QuickPanel from "./components/QuickPanel";
import { getCurrentWindow } from "@tauri-apps/api/window";

applyTheme(initialTheme());

// Le menu par défaut de la WebView (Reload, Inspect Element…) n'a rien à faire dans l'app :
// on le bloque, sauf dans les champs de saisie (couper / copier / coller).
window.addEventListener("contextmenu", (e) => {
  const target = e.target as HTMLElement | null;
  if (!target?.closest("input, textarea")) e.preventDefault();
});

/** Même interface compilée pour les deux fenêtres : l'étiquette dit laquelle afficher. */
const isQuickPanel = () => {
  try {
    return getCurrentWindow().label === "quick";
  } catch {
    return false; // hors Tauri
  }
};

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    {isQuickPanel() ? <QuickPanel /> : <App />}
  </React.StrictMode>,
);
