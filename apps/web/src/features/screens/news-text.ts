import type { NotForgotten, ScreenNews } from "@fdash-app/web-core";
import type { TFunction } from "i18next";
import { draftProblemText } from "./draft-problem.ts";

/** What fdash itself has to tell about a described screen, in the user's language. */
export function newsText(t: TFunction, news: ScreenNews | NotForgotten): string {
  if (news.kind === "pasteCut") return t("screens.pasteCut", { taken: news.taken, lines: news.lines });
  if (news.kind === "openedAgain") return t("screens.openedAgain", { reason: news.reason });
  if (news.kind === "notForgotten") return t("screens.resetFailed", { message: news.reason });
  const { label, text, problem } = news;
  const lost = label === "" ? t("screens.notStored", { text }) : t("screens.notStoredIn", { label, text });
  return problem === undefined ? lost : `${lost} ${draftProblemText(t, problem)}`;
}
