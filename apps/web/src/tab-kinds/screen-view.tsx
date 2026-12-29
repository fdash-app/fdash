import type { ScreenFile } from "@fdash-app/contracts";
import {
  cn,
  focusFirst,
  focusFrameHeader,
  focusIsFree,
  type IconName,
  isLastControl,
  SELECTION_REGION,
  useWidthInRem,
  ViewerFrame,
} from "@fdash-app/ui-kit";
import {
  arranged,
  isSureTab,
  keysOfWaitingTab,
  type ScreenClient,
  type ScreenOption,
  type ScreenSnapshot,
  tabKeys,
} from "@fdash-app/web-core";
import {
  type KeyboardEvent,
  type ReactNode,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import { useTranslation } from "react-i18next";
import { useDropState } from "../features/drag/drop-zones.ts";
import { useScreenClient, useScreenKeymap } from "../features/screens/screens-context.ts";
import { useViewersView } from "../features/viewers/viewers-context.ts";
import { awayWords, EndedScreen, useAway } from "../ui/screens/screen-away.tsx";
import { ROW_OF_CONTROLS } from "../ui/screens/screen-blocks.tsx";
import { ScreenBoundary } from "../ui/screens/screen-boundary.tsx";
import { ScreenDrawing } from "../ui/screens/screen-drawing.tsx";
import { useEarlyKey } from "../ui/screens/use-early-key.ts";
import { useKeptFocus } from "../ui/screens/use-kept-focus.ts";
import { usePlaceOfUser } from "../ui/screens/use-place-of-user.ts";
import { HeaderTools } from "./header-tools.tsx";
import { PagePlaceholder, type PageViewPlace } from "./page-view.tsx";

export interface ScreenTabProps extends PageViewPlace {
  /** The heading and the accessible name: the file of a viewer, or the title of the page. */
  readonly name: string;
  readonly screen: ScreenOption;
  readonly icon: IconName;
}

const NOT_STARTED: ScreenSnapshot = { phase: { kind: "opening" }, view: undefined, isReached: true };

/**
 * A tab with a described screen of a plugin (ADR-0050), a viewer's or one of its own, drawn by fdash itself, with the header that the
 * plugin writes. Until it has drawn something the header is fdash's.
 */
export function ScreenTab(props: ScreenTabProps) {
  const { tab, form, active, focusToken, onFocus, name, screen, icon } = props;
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
  const [titlePlace, setTitlePlace] = useState<HTMLElement | null>(null);
  const { isReached } = snapshot;
  // It is opened at once, and seen when it is known to be the right one for the file.
  const isSure = isSureTab(tab);
  const { phase, view } = isSure ? snapshot : NOT_STARTED;
  const hasHeader = view !== undefined && arranged(view.screen).header !== undefined;
  const away = useAway(phase, isReached);
  const keymap = useScreenKeymap();
  const { chordsOf } = keymap;
  const { commandOn, menu } = useViewersView();
  const hasOther = commandOn(tab.id, "panel.focusOther") !== undefined;
  usePlaceOfUser(tab.id, place);
  const keptFocus = useKeptFocus(place);
  const isDropTarget = useDroppedFiles({
    tabId: tab.id,
    place,
    client,
    rests: away.isAway,
    onRefused: away.sayNow,
  });
  useFocusToken({ place, focusToken, active, isDrawn: view !== undefined });
  const isDrawn = view !== undefined && width !== undefined;
  const takeEarly = useEarlyKey({
    ...{ place, screen, keymap, drawing: view?.screen },
    kept: keysOfWaitingTab(tab, chordsOf),
    state: isDrawn ? "drawn" : phase.kind === "ended" ? "ended" : "opening",
  });
  return (
    <ViewerFrame
      form={form}
      active={active}
      title={name}
      headerRef={header}
      titlePlace={hasHeader ? setTitlePlace : undefined}
      isBare={view !== undefined && !hasHeader}
      menu={menu}
      tools={<HeaderTools tabId={tab.id} />}
      {...(onFocus === undefined ? {} : { onFocus })}
    >
      {/* biome-ignore lint/a11y/useSemanticElements: a fieldset groups the controls of one form; this holds a whole screen. */}
      <div
        ref={place}
        role="group"
        aria-label={name}
        tabIndex={-1}
        {...keptFocus}
        {...SELECTION_REGION}
        data-drop-over={isDropTarget ? "" : undefined}
        className="relative flex min-h-0 min-w-0 flex-1 flex-col bg-list-bg outline-none data-drop-over:outline-2 data-drop-over:-outline-offset-2 data-drop-over:outline-drop-outline data-drop-over:outline-dashed"
        // Tab goes through the controls of the screen, as in any form. In a viewer it leads to the other panel, but not out of a
        // dialog or a row with a field.
        onKeyDown={(event) => {
          if (takeEarly(event)) {
            event.preventDefault();
            event.stopPropagation();
            return;
          }
          if (event.target === event.currentTarget) keys.current?.(event);
          if (event.key !== "Tab") return;
          const isInViewer = tabKeys(tab, chordsOf).has("Tab");
          if (!isInViewer || isAmongFields(event.target)) event.stopPropagation();
          if (!isInViewer || event.shiftKey || hasOther || !(event.target instanceof Element)) return;
          // Without another panel Tab goes from the end of a viewer back to its header, as from a page, or to its beginning.
          if (!isLastControl(event.currentTarget, event.target)) return;
          event.preventDefault();
          event.stopPropagation();
          if (header.current === null) focusFirst(event.currentTarget);
          else focusFrameHeader(header.current);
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
          <DrawnScreen phase={phase.kind} isBelow={away.isBelow} words={awayWords(away, phase, client)}>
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
                header={titlePlace}
                isLeaving={phase.kind === "moving"}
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
 * over its end, and those that stay have a place below it.
 */
function DrawnScreen(props: {
  readonly phase: ScreenSnapshot["phase"]["kind"];
  readonly isBelow: boolean;
  readonly words: ReactNode;
  readonly children: ReactNode;
}) {
  const { phase, isBelow, words, children } = props;
  const drawn = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const focused = drawn.current?.ownerDocument.activeElement;
    // The field at the end that somebody types in stays in view above the words.
    if (isBelow && focused?.matches("input, textarea") === true && drawn.current?.contains(focused) === true)
      focused.scrollIntoView({ block: "nearest" });
  }, [isBelow]);
  return (
    <div className="relative flex min-h-0 min-w-0 flex-1 flex-col">
      <div
        ref={drawn}
        data-testid="screen-drawing"
        className="flex min-h-0 min-w-0 flex-1 flex-col"
        // The words stand outside: what is busy is not read out.
        aria-busy={phase === "opening" || phase === "moving"}
        // On its way to another window: what were typed now would be lost.
        inert={phase === "moving"}
      >
        {children}
      </div>
      {words === null ? null : (
        <div
          className={cn(
            "p-2",
            isBelow
              ? "max-h-1/2 shrink-0 overflow-y-auto"
              : "pointer-events-none absolute inset-x-0 bottom-0 z-30",
          )}
        >
          {words}
        </div>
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

/** Files dropped on the screen go to the plugin, unless it is away. Answers whether some would be dropped now. */
function useDroppedFiles(options: {
  readonly tabId: string;
  readonly place: Place;
  readonly client: ScreenClient | undefined;
  readonly rests: boolean;
  readonly onRefused: () => void;
}): boolean {
  const { tabId, place, client, rests } = options;
  const refused = useRef(options.onRefused);
  refused.current = options.onRefused;
  const { zones, highlight } = useDropState();
  // biome-ignore lint/correctness/useExhaustiveDependencies: `place` is a ref.
  useEffect(() => {
    const element = place.current;
    if (element === null || client === undefined) return undefined;
    const give = (items: readonly ScreenFile[]) => {
      const files = items.map(({ path, displayName, kind }) => ({ path, displayName, kind }));
      if (rests) refused.current();
      else client.tell({ type: "files", files });
    };
    zones.page(tabId, { element, give, rests });
    return () => zones.page(tabId, null);
  }, [zones, tabId, client, rests]);
  return highlight?.kind === "page" && highlight.tabId === tabId;
}

/**
 * The shell asks for the focus with a new token. Until the screen is drawn its place holds it, where nothing can be pressed: the user may
 * still hold the Enter that opened it.
 */
function useFocusToken(options: {
  readonly place: Place;
  readonly focusToken: number;
  readonly active: boolean;
  readonly isDrawn: boolean;
}) {
  const { place, focusToken, isDrawn } = options;
  const lastToken = useRef<number | null>(null);
  const isWanted = useRef(false);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new token asks for the focus; `active` only counts then.
  useEffect(() => {
    const element = place.current;
    if (element === null) return;
    const appears = lastToken.current === null;
    const isNew = lastToken.current !== focusToken;
    lastToken.current = focusToken;
    if (isNew) isWanted.current = focusToken !== 0 && (!appears || focusIsFree(element));
    // Not active: the user went to the other panel while the screen was on its way.
    if (!options.active) isWanted.current = false;
    if (!isWanted.current) return;
    // Until it is drawn keys are not for the list that was left.
    if (!isDrawn) {
      element.focus({ preventScroll: true });
      return;
    }
    isWanted.current = false;
    const focused = element.ownerDocument.activeElement;
    if (focused === element || !element.contains(focused)) focusFirst(element);
  }, [focusToken, isDrawn]);
}
