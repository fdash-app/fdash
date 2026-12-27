import type { TextSaidDto, TextValueDto } from "@fdash-app/contracts";
import type { TFunction } from "i18next";
import type { Formatters } from "../../features/panel/format.ts";

export type Say = (said: TextSaidDto) => string;

/** Puts what the shared logic says into the user's words, with numbers and sizes as everywhere in the app. */
export function sayWith(t: TFunction, formats: Pick<Formatters, "size" | "count">): Say {
  const written = (value: TextValueDto) => {
    if (value.is === "count") return formats.count(value.count);
    return value.is === "size" ? formats.size(value.bytes) : value.text;
  };
  return ({ key, values }) => {
    const filled: Record<string, string> = {};
    for (const [name, value] of Object.entries(values)) filled[name] = written(value);
    return t(`textViewer.said.${key}`, filled);
  };
}
