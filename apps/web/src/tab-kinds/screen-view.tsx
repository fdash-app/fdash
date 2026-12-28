import type { ScreenFile } from "@fdash-app/contracts";
import {
  focusFirst,
  focusFrameHeader,
  focusIsFree,
  type IconName,
  useWidthInRem,
  ViewerFrame,
} from "@fdash-app/ui-kit";
import {
  isSureTab,
  type ScreenClient,
  type ScreenOption,
  type ScreenPhase,
  type ScreenSnapshot,
  tabKeys,
} from "@fdash-app/web-core";
import { type KeyboardEvent, type ReactNode, useEffect, useRef, useSyncExternalStore } from "react";
import { useTranslation } from "react-i18next";
import { useDropState } from "../features/drag/drop-zones.ts";
import { useScreenClient, useScreenKeymap } from "../features/screens/screens-context.ts";
import { awayWords, EndedScreen, useAway } from "../ui/screens/screen-away.tsx";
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
  const away = useAway(phase, isReached);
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
        {phase.kind === "ended" && view === undefined ? (
          <EndedScreen client={client} phase={phase} />
        ) : view === undefined || client === undefined || width === undefined ? (
          <div className="grid justify-items-center text-muted-fg">
            <PagePlaceholder name={name} icon={icon} />
            <div role="status">
              {away.isCut ? t("screens.cut") : away.isLate ? t("screens.opening") : null}
            </div>
          </div>
        ) : (
          <DrawnScreen phase={phase} words={awayWords(away, phase, client)}>
            <ScreenBoundary client={client}>
              <ScreenDrawing
                tabId={tab.id}
                screen={screen}
                client={client}
                view={view}
                isActive={active}
                isAway={away.isAway}
                words={awayWords(away, phase, client)}
                width={width}
                keys={keys}
              />
            </ScreenBoundary>
          </DrawnScreen>
        )}
      </div>
    </ViewerFrame>
  );
}

/**
 * The drawing with what fdash says of it. While the plugin is away nothing of it is dimmed, moved or taken away: words for a while lie
 * over its end, and those that stay, after the last attempt, have a place below it.
 */
function DrawnScreen(props: {
  readonly phase: ScreenPhase;
  readonly words: ReactNode;
  readonly children: ReactNode;
}) {
  const { phase, words, children } = props;
  return (
    <div
      className="relative flex min-h-0 min-w-0 flex-1 flex-col"
      aria-busy={phase.kind === "opening" || phase.kind === "moving"}
      // On its way to another window: what were typed now would be lost.
      inert={phase.kind === "moving"}
    >
      {children}
      {words === null ? null : phase.kind === "ended" ? (
        <div className="max-h-1/2 shrink-0 overflow-y-auto p-2">{words}</div>
      ) : (
        <div className="pointer-events-none absolute inset-x-0 bottom-0 z-30 p-2">{words}</div>
      )}
    </div>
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
