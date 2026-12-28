import type { TFunction } from "i18next";
import { errorText } from "aervorn-ui";
import { isCmdError } from "./api";

/** Texte d'une erreur dans la langue de l'interface. Rust envoie un code, traduit par `errors.<code>` ; une erreur
 * sans code connu garde son message technique. */
export function errorMessage(error: unknown, t: TFunction): string {
  const message = errorText(error);
  const unknown = t("errors.unknown", { message });
  return isCmdError(error) ? t(`errors.${error.code}`, { defaultValue: unknown, message }) : unknown;
}
