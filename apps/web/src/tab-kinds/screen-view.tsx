import type { ScreenFile } from "@fdash-app/contracts";
import {
  Button,
  focusFirst,
  focusFrameHeader,
  focusIsFree,
  type IconName,
  Notice,
  StatusMessage,
  useWidthInRem,
  ViewerFrame,
} from "@fdash-app/ui-kit";
import {
  isSureTab,
  type ScreenClient,
  type ScreenOption,
  type ScreenSnapshot,
  tabKeys,
} from "@fdash-app/web-core";
import { type KeyboardEvent, useEffect, useRef, useSyncExternalStore } from "react";
import { useTranslation } from "react-i18next";
import { useDropState } from "../features/drag/drop-zones.ts";
import { useScreenClient, useScreenKeymap } from "../features/screens/screens-context.ts";
import { useHasLasted } from "../features/use-has-lasted.ts";
import { ROW_OF_CONTROLS } from "../ui/screens/screen-blocks.tsx";
import { ScreenBoundary } from "../ui/screens/screen-boundary.tsx";
import { ScreenDrawing } from "../ui/screens/screen-drawing.tsx";
import { useKeptFocus } from "../ui/screens/use-kept-focus.ts";
import { usePlaceOfUser } from "../ui/screens/use-place-of-user.ts";
import { HeaderTools } from "./header-tools.tsx";
import { PagePlaceholder, type PageViewPlace } from "./page-view.tsx";

export interface ScreenTabProps extends PageViewPlace {
  /** The heading and the accessible name: the file of a viewer, or the title of the page. */
  readonly name: string;
  readonly screen: ScreenOption;
  /** Commands with a button in the header; those that cannot run are left out. */
  readonly buttons: readonly string[];
  readonly icon: IconName;
}

const NOT_STARTED: ScreenSnapshot = { phase: { kind: "opening" }, view: undefined, isReached: true };
/** What is over sooner is not worth words. */
const WORDS_AFTER_MS = 1_000;

/**
 * A tab with a described screen of a plugin (ADR-0050), a viewer's or one of its own: the header as of any page, and the screen
 * drawn by fdash itself.
 */
export function ScreenTab(props: ScreenTabProps) {
  const { tab, form, active, focusToken, onFocus, name, screen, buttons, icon } = props;
  const { t } = useTranslation();
  const client = useScreenClient(tab.id);
  const snapshot = useSyncExternalStore(
    client?.subscribe ?? noChanges,
    client?.snapshot ?? (() => NOT_STARTED),
  );
  const place = useRef<HTMLDivElement>(null);
  const header = useRef<HTMLElement>(null);
  const keys = useRef<(event: KeyboardEvent) => void>(null);
  const width = useWidthInRem(place);
  const { isReached } = snapshot;
  // It is opened at once, and seen when it is known to be the right one for the file.
  const isSure = isSureTab(tab);
  const { phase, view } = isSure ? snapshot : NOT_STARTED;
  const isLate = useHasLasted(phase.kind === "opening", WORDS_AFTER_MS);
  const isCut = useHasLasted(!isReached, WORDS_AFTER_MS);
  const { chordsOf } = useScreenKeymap();
  usePlaceOfUser(tab.id, place);
  const keptFocus = useKeptFocus(place);
  const isDropTarget = useDroppedFiles(tab.id, place, client);
  useFocusToken({ place, header, focusToken, active, isDrawn: view !== undefined });
  return (
    <ViewerFrame
      form={form}
      active={active}
      title={name}
      headerRef={header}
      tools={<HeaderTools tabId={tab.id} commandIds={buttons} />}
      {...(onFocus === undefined ? {} : { onFocus })}
    >
      {/* biome-ignore lint/a11y/useSemanticElements: a fieldset groups the controls of one form; this holds a whole screen. */}
      <div
        ref={place}
        role="group"
        aria-label={name}
        tabIndex={-1}
        {...keptFocus}
        data-drop-over={isDropTarget ? "" : undefined}
        className="relative flex min-h-0 min-w-0 flex-1 flex-col bg-list-bg outline-none data-drop-over:outline-2 data-drop-over:-outline-offset-2 data-drop-over:outline-drop-outline data-drop-over:outline-dashed"
        // Tab goes through the controls of the screen, as in any form. In a viewer it leads to the other panel, but not out of a
        // dialog or a row with a field.
        onKeyDown={(event) => {
          if (event.target === event.currentTarget) keys.current?.(event);
          if (event.key !== "Tab") return;
          if (!tabKeys(tab, chordsOf).has("Tab") || isAmongFields(event.target)) event.stopPropagation();
        }}
      >
        {phase.kind === "ended" ? (
          <EndedScreen client={client} phase={phase} />
        ) : view === undefined || client === undefined || width === undefined ? (
          <div className="grid justify-items-center text-muted-fg">
            <PagePlaceholder name={name} icon={icon} />
            <div role="status">{isCut ? t("screens.cut") : isLate ? t("screens.opening") : null}</div>
          </div>
        ) : (
          // While the plugin comes back buttons do nothing, but fields go on: what is typed is kept for it.
          <div
            className="flex min-h-0 min-w-0 flex-1 flex-col aria-busy:opacity-60"
            aria-busy={phase.kind !== "open"}
            // On its way to another window: what were typed now would be lost.
            inert={phase.kind === "moving"}
          >
            {isCut || isLate ? (
              <div className="p-2">
                <Notice tone="info" text={isCut ? t("screens.cut") : t("screens.startsAgain")} />
              </div>
            ) : null}
            <ScreenBoundary client={client}>
              <ScreenDrawing
                tabId={tab.id}
                screen={screen}
                client={client}
                view={view}
                isActive={active}
                isAway={phase.kind !== "open" || isCut}
                width={width}
                keys={keys}
              />
            </ScreenBoundary>
          </div>
        )}
      </div>
    </ViewerFrame>
  );
}

/** Whether the focus is in a dialog, or in a row of controls that has a field. */
function isAmongFields(target: EventTarget): boolean {
  if (!(target instanceof Element)) return false;
  if (target.closest("[role=dialog], [role=alertdialog]") !== null) return true;
  const row = target.closest(`[${ROW_OF_CONTROLS}]`);
  return row?.querySelector("input:not([type=checkbox]), select, textarea") != null;
}

const noChanges = () => () => undefined;

function EndedScreen({
  client,
  phase,
}: {
  readonly client: ScreenClient | undefined;
  readonly phase: Extract<ScreenSnapshot["phase"], { kind: "ended" }>;
}) {
  const { t } = useTranslation();
  return (
    <div className="grid content-start justify-items-start gap-3 p-4">
      <StatusMessage tone="error" text={t("screens.ended")} detail={phase.error?.message ?? ""} />
      <div className="flex flex-wrap gap-2">
        <Button variant="primary" onClick={() => client?.retry(false)}>
          {t("screens.retry")}
        </Button>
        {phase.mayBeginAnew ? (
          <Button onClick={() => client?.retry(true)}>{t("screens.beginAnew")}</Button>
        ) : null}
      </div>
    </div>
  );
}

type Place = { readonly current: HTMLDivElement | null };

/** Files dropped on the screen go to the plugin. Answers whether some would be dropped now. */
function useDroppedFiles(tabId: string, place: Place, client: ScreenClient | undefined): boolean {
  const { zones, highlight } = useDropState();
  // biome-ignore lint/correctness/useExhaustiveDependencies: `place` is a ref.
  useEffect(() => {
    const element = place.current;
    if (element === null || client === undefined) return undefined;
    const give = (items: readonly ScreenFile[]) =>
      client.tell({
        type: "files",
        files: items.map(({ path, displayName, kind }) => ({ path, displayName, kind })),
      });
    zones.page(tabId, { element, give });
    return () => zones.page(tabId, null);
  }, [zones, tabId, client]);
  return highlight?.kind === "page" && highlight.tabId === tabId;
}

/** The shell asks for the focus with a new token; the header holds it until the screen is drawn. */
function useFocusToken(options: {
  readonly place: Place;
  readonly header: { readonly current: HTMLElement | null };
  readonly focusToken: number;
  readonly active: boolean;
  readonly isDrawn: boolean;
}) {
  const { place, header, focusToken, isDrawn } = options;
  const lastToken = useRef<number | null>(null);
  const isWanted = useRef(false);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new token asks for the focus; `active` only counts then.
  useEffect(() => {
    const [element, top] = [place.current, header.current];
    if (element === null || top === null) return;
    const appears = lastToken.current === null;
    const isNew = lastToken.current !== focusToken;
    lastToken.current = focusToken;
    if (isNew) isWanted.current = focusToken !== 0 && (!appears || focusIsFree(top));
    // Not active: the user went to the other panel while the screen was on its way.
    if (!options.active) isWanted.current = false;
    if (!isWanted.current) return;
    // Until it is drawn keys are not for the list that was left.
    if (!isDrawn) {
      focusFrameHeader(top);
      return;
    }
    isWanted.current = false;
    if (!element.contains(element.ownerDocument.activeElement)) focusFirst(element);
  }, [focusToken, isDrawn]);
}
