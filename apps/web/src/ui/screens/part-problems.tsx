import type { ScreenElement } from "@fdash-app/contracts";
import type { TFunction } from "i18next";
import { useTranslation } from "react-i18next";
import { draftProblemText } from "../../features/screens/draft-problem.ts";
import { type Drawing, useDrawing } from "./drawing.ts";

/** What is wrong with parts that stand in one line or behind the dots of its menu, where there is no room to say it at each. */
export function PartProblems({ parts }: { readonly parts: readonly ScreenElement[] }) {
  const { t } = useTranslation();
  const drawing = useDrawing();
  const all = (part: ScreenElement): readonly ScreenElement[] =>
    part.type === "menu"
      ? part.children.flatMap((id) => drawing.view.screen.elements.get(id) ?? []).flatMap(all)
      : [part];
  return parts
    .flatMap(all)
    .flatMap((part) => problemOf(part, drawing, t))
    .map(({ id, text }) => (
      <p key={id} role="alert" className="m-0 pb-1 text-meta wrap-anywhere text-danger">
        {text}
      </p>
    ));
}

function problemOf(
  part: ScreenElement,
  { view }: Drawing,
  t: TFunction,
): { readonly id: string; readonly text: string }[] {
  if (part.type === "button")
    return part.error === undefined
      ? []
      : [
          {
            id: part.id,
            text: `${part.name ?? part.label}: ${t("screens.pressFailed", { message: part.error })}`,
          },
        ];
  if (part.type !== "textField" && part.type !== "checkbox" && part.type !== "select") return [];
  const problem = view.drafts.get(part.id)?.problem;
  const text = problem === undefined ? part.error : draftProblemText(t, problem);
  return text === undefined ? [] : [{ id: part.id, text: `${part.label}: ${text}` }];
}
