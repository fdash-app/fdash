import type { ScreenKeyAct } from "@fdash-app/contracts";
import { useUnitInRem } from "@fdash-app/ui-kit";
import type {
  ByKey,
  MovedBorders,
  ScreenClient,
  ScreenOption,
  ScreenView,
  UsefulActs,
  UserAction,
} from "@fdash-app/web-core";
import {
  actOf,
  arranged,
  elementOf,
  frontOf,
  panelInFront,
  repeatsHeld,
  type ShortcutAct,
  shortcutAct,
  shortcutKeys,
  shortcutOf,
  shortcutOfEnter,
  standing,
  withTextActs,
} from "@fdash-app/web-core";
import {
  type KeyboardEvent,
  type ReactNode,
  type Ref,
  useCallback,
  useImperativeHandle,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import { createPortal } from "react-dom";
import { useScreenKeymap } from "../../features/screens/screens-context.ts";
import { useScreenPictures } from "../../features/screens/use-screen-pictures.ts";
import { openExternalPage } from "../../infrastructure/external-page.ts";
import { type Drawing, DrawingProvider, type Press } from "./drawing.ts";
import { FocusKeeper } from "./focus-keeper.tsx";
import { PartProblems } from "./part-problems.tsx";
import { partsOf } from "./screen-bar.tsx";
import { ConfirmPress } from "./screen-buttons.tsx";
import { ScreenDialog } from "./screen-frame.tsx";
import { ScreenHeader } from "./screen-header.tsx";
import { DroppedQuestion, ScreenNotices } from "./screen-notices.tsx";
import { Area } from "./screen-parts.tsx";
import { ScreenDetails } from "./screen-row.tsx";
import { ShownTexts } from "./shown-texts.ts";
import { shownValue } from "./shown-value.ts";
import { SnippetFields } from "./snippet-fields.ts";
import { handFromButton } from "./text-keys.ts";
import { useFocusOfUser } from "./use-asked-focus.ts";
import { useHeldKey } from "./use-held-key.ts";
import { useQuestion } from "./use-question.ts";
import { useSplitters } from "./use-splitters.ts";

const isTyping = (target: EventTarget) =>
  target instanceof Element && target.closest("input:not([type=checkbox]), textarea, select") !== null;
const isOnButton = (target: EventTarget) => target instanceof Element && target.closest("button") !== null;
/** What the key that closed something is held for, so that it closes nothing else. */
const CLOSED = "closed";
/** An open menu walks by letters and arrows itself. */
const isInMenu = (target: EventTarget) =>
  target instanceof Element && target.closest("[role=menu], [role=listbox]") !== null;

/** Draws a described screen (ADR-0050): what stands where and what a key does comes from web-core, the controls from ui-kit. */
export function ScreenDrawing(props: {
  readonly tabId: string;
  readonly screen: ScreenOption;
  readonly client: ScreenClient;
  readonly view: ScreenView;
  readonly isActive: boolean;
  readonly isAway: boolean;
  /** What fdash says while it is so, if anything. */
  readonly words: ReactNode;
  /** The width of the tab in rem. */
  readonly width: number;
  /** The place in the header of the tab for what the plugin arranges there; `null` until there is one. */
  readonly header?: HTMLElement | null;
  /** It goes to another window, and nothing in it can be used. */
  readonly isLeaving?: boolean;
  /** Takes the keys that are pressed while the focus is on the place around the screen. */
  readonly keys?: Ref<(event: KeyboardEvent) => void>;
}) {
  const {
    tabId,
    screen,
    client,
    isActive,
    isAway,
    words,
    width,
    header: headerPlace,
    isLeaving = false,
  } = props;
  const keymap = useScreenKeymap();
  const probe = useRef<HTMLDivElement>(null);
  const unit = useUnitInRem(probe);
  const heldKey = useHeldKey(probe);
  const session = useCallback(() => client.session, [client]);
  const typing = useCallback(() => client.typing, [client]);
  const focusOfUser = useFocusOfUser(typing, props.view);
  const [texts] = useState(() => new ShownTexts());
  const useful = useSyncExternalStore(texts.subscribe, texts.useful);
  const described = useMemo(
    () => withTextActs(props.view.screen, JSON.parse(useful) as UsefulActs),
    [props.view.screen, useful],
  );
  const { moved, splitterOf } = useSplitters(props.view, tabId, () => client.typing);
  // By what they say, as they are made anew each time.
  const borders = JSON.stringify(moved);
  const stands = useMemo(
    () => standing(described, { rem: width, unit, borders: JSON.parse(borders) as MovedBorders }),
    [described, width, unit, borders],
  );
  const view = { ...props.view, screen: stands.screen };
  const picture = useScreenPictures(screen);
  const [snippets] = useState(() => new SnippetFields());
  const question = useQuestion(session);
  const { header, dialog, covering } = arranged(view.screen);
  const front = frontOf(view.screen, { widthInRem: width, folded: view.folded });
  const { numbered } = front;
  const place = { screen: view.screen, front, screenId: screen.id, keymap };
  const act = (action: UserAction, seen?: number) => {
    if (!isAway) session()?.act(action, seen);
  };
  /** The plugin has answered everything: a held key gets no further ahead of it than one step. */
  const canFollow = () => session()?.isSettled === true;
  /** Does something with a text, also while the plugin hears nothing. */
  const actInText = (act: ScreenKeyAct, by: ByKey) => {
    const now = isAway ? undefined : session();
    if (now !== undefined) now.actInText(act, by);
    // What was typed counts only once the plugin has it.
    else if (view.drafts.size === 0) texts.act(act.view, actOf(act));
  };
  /** `seen`: the drawing the user pressed it in, when that is not the last one. */
  const say = ({ id, row, action, held, button }: Press, seen?: number) => {
    if (button.act !== undefined) {
      actInText(button.act, { id, isHeld: held, seen });
      return;
    }
    act(
      {
        type: "press",
        id,
        ...(row === undefined ? {} : { row }),
        ...(action === undefined ? {} : { action }),
        ...(held === true ? { held } : {}),
      },
      seen,
    );
  };
  const drawing: Drawing = {
    tabId,
    pluginId: screen.pluginId,
    plugin: screen.pluginName,
    view,
    rows: stands.rows,
    moved,
    splitterOf,
    unit,
    session,
    heldKey,
    typing,
    act,
    dismiss: (id) => {
      heldKey.begin(CLOSED);
      const now = session();
      if (now === undefined) client.typing?.hide(id);
      else now.act({ type: "dismiss", id });
    },
    closeByEscape: (id) => drawing.dismiss(panelInFront(view.screen, front) ?? id),
    front,
    isActive,
    isAway,
    words,
    width,
    picture,
    snippets,
    texts,
    press: (press) => {
      if (press.held === true) {
        // fdash does an act itself, so there is nothing to get ahead of.
        if (repeatsHeld(press.button) && (press.button.act !== undefined || canFollow())) say(press);
      } else if (press.button.confirm === undefined) say(press);
      else if (!isAway) question.ask(press);
    },
    submit: ({ id, repeats, act: own }, held) => {
      if (own !== undefined) {
        if (!held || repeatsHeld({ repeats })) actInText(own, { id, isHeld: held });
      } else if (!held) act({ type: "submit", id });
      else if (repeatsHeld({ repeats }) && canFollow()) act({ type: "submit", id, held });
    },
    enterOfShortcut: (event, field) => {
      const name = shortcutOfEnter(event.nativeEvent, field, place);
      const act = name === undefined ? undefined : shortcutAct(place, name);
      if (name === undefined || act === undefined) return false;
      take(event, name, act);
      return true;
    },
    keysOf: (shortcut) => shortcutKeys(shortcut, screen.id, keymap),
  };
  const does = (act: ShortcutAct, held: boolean) => {
    if (act.do === "tell" && (!held || (act.repeats === true && canFollow())))
      drawing.act({ type: "shortcut", id: "root", name: act.name, ...(held ? { held } : {}) });
    // At once, whatever the plugin is doing: the next letter is for the field already.
    if (act.do === "goTo" && !held) client.typing?.goTo(act.id);
    if (act.do === "open" && !held) openExternalPage(elementOf(view.screen, act.id, "link")?.url ?? "");
    if (act.do !== "press" && act.do !== "toggle") return;
    const button = elementOf(view.screen, act.id, "button");
    if (button !== undefined) drawing.press({ id: button.id, button, held });
    const checkbox = elementOf(view.screen, act.id, "checkbox");
    if (checkbox !== undefined && !held) client.typing?.change(act.id, !shownValue(view, checkbox));
  };
  /** The press is the screen's, and does what its shortcut does. */
  const take = (event: KeyboardEvent, shortcut: string, act: ShortcutAct) => {
    event.preventDefault();
    event.stopPropagation();
    // Held since before the focus came here, it is the screen's too, but does nothing.
    if (!event.repeat) heldKey.beginShortcut(shortcut);
    if (heldKey.isForShortcut(shortcut)) does(act, event.repeat);
  };
  const onKeyDown = (event: KeyboardEvent) => {
    const { nativeEvent, target } = event;
    if (event.defaultPrevented || nativeEvent.isComposing || question.asked !== null || isInMenu(target))
      return;
    const shortcut = shortcutOf(nativeEvent, isTyping(target), place);
    const act = shortcut === undefined ? undefined : shortcutAct(place, shortcut);
    if (shortcut !== undefined && act !== undefined) {
      take(event, shortcut, act);
      return;
    }
    // It led into this field and is held still: the field would type it over its text.
    if (event.repeat && heldKey.isForShortcut()) {
      event.preventDefault();
      event.stopPropagation();
      return;
    }
    const text = dialog === undefined && covering.length === 0 ? texts.filling : undefined;
    if (text !== undefined && isOnButton(target)) handFromButton(text, event);
    if (event.isPropagationStopped()) return;
    // Before it closes the viewer, wherever the focus is.
    const panel = event.repeat ? undefined : panelInFront(view.screen, front);
    if (event.key === "Escape" && (panel !== undefined || (event.repeat && heldKey.isFor(CLOSED)))) {
      event.preventDefault();
      event.stopPropagation();
      if (panel !== undefined) drawing.dismiss(panel);
      return;
    }
    // A button of a row: a held Enter counts once, as every key.
    if (event.repeat && event.key === "Enter" && isOnButton(target)) event.preventDefault();
    if (event.repeat || event.altKey || event.ctrlKey || event.metaKey || isTyping(target)) return;
    const card = elementOf(view.screen, numbered ?? "", "cards")?.items[Number(event.key) - 1];
    if (numbered === undefined || !/^[1-9]$/.test(event.key) || card === undefined) return;
    event.preventDefault();
    event.stopPropagation();
    drawing.act({ type: "open", id: numbered, row: card.key });
  };
  useImperativeHandle(props.keys, () => onKeyDown);
  const inHeader = elementOf(view.screen, header ?? "", "bar");
  const open = elementOf(view.screen, dialog ?? "", "dialog");
  const dropped =
    question.dropped === null ? null : (
      <DroppedQuestion press={question.dropped} onClose={question.forgetDropped} />
    );
  return (
    <DrawingProvider value={drawing}>
      {/* biome-ignore lint/a11y/noStaticElementInteractions: it only hears what the parts inside leave over. */}
      <div className="contents" onKeyDown={onKeyDown} {...focusOfUser}>
        <div ref={probe} aria-hidden="true" className="invisible absolute h-unit w-0" />
        {inHeader === undefined || headerPlace == null
          ? null
          : createPortal(
              <ScreenHeader element={inHeader} inert={isLeaving || covering.length > 0} />,
              headerPlace,
            )}
        <FocusKeeper arrangement={stands.arrangement}>
          <div className="contents" inert={covering.length > 0}>
            <Area ids={elementOf(view.screen, "root", "screen")?.children ?? []} place="screen" name="/main">
              {open === undefined ? dropped : null}
              <ScreenNotices />
              {inHeader === undefined ? null : <PartProblems parts={partsOf(inHeader, view.screen)} />}
            </Area>
          </div>
          {covering.map((id) => {
            const element = elementOf(view.screen, id, "details");
            return element === undefined ? null : (
              <div key={id} className="contents" inert={id !== covering.at(-1)}>
                <ScreenDetails element={element} covers area={(ids) => <Area ids={ids} />} />
              </div>
            );
          })}
        </FocusKeeper>
        {open === undefined ? null : <ScreenDialog key={open.id} element={open} told={dropped} />}
        {question.asked === null ? null : (
          <ConfirmPress
            press={question.asked}
            onClose={question.close}
            onConfirm={() => {
              // The question stays, as the answer would reach nobody.
              const confirmed = isAway ? undefined : question.confirm();
              if (confirmed !== undefined) say(confirmed.press, confirmed.seen);
            }}
          />
        )}
      </div>
    </DrawingProvider>
  );
}
