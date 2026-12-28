import type { ScreenClient, ScreenOption, ScreenView } from "@fdash-app/web-core";
import {
  arranged,
  elementOf,
  isCovered,
  numberedCards,
  type ShortcutAct,
  shortcutAct,
  shortcutKeys,
  shortcutOf,
} from "@fdash-app/web-core";
import { type KeyboardEvent, type Ref, useCallback, useImperativeHandle, useState } from "react";
import { useScreenKeymap } from "../../features/screens/screens-context.ts";
import { useScreenPictures } from "../../features/screens/use-screen-pictures.ts";
import { type Drawing, DrawingProvider, type Press } from "./drawing.ts";
import { ConfirmPress } from "./screen-buttons.tsx";
import { ScreenNotices } from "./screen-notices.tsx";
import { Blocks, ScreenDialog, ScreenFooter } from "./screen-parts.tsx";
import { ScrolledParts } from "./scrolled-parts.tsx";
import { shownValue } from "./shown-value.ts";
import { SnippetFields } from "./snippet-fields.ts";
import { useFocusOfUser } from "./use-asked-focus.ts";

const isTyping = (target: EventTarget) =>
  target instanceof Element && target.closest("input:not([type=checkbox]), textarea, select") !== null;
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
  /** The width of the tab in rem. */
  readonly width: number;
  /** Takes the keys that are pressed while the focus is on the place around the screen. */
  readonly keys?: Ref<(event: KeyboardEvent) => void>;
}) {
  const { tabId, screen, client, view, isActive, width } = props;
  const keymap = useScreenKeymap();
  const picture = useScreenPictures(screen);
  const [snippets] = useState(() => new SnippetFields());
  const [asked, setAsked] = useState<Press | null>(null);
  const session = useCallback(() => client.session, [client]);
  const focusOfUser = useFocusOfUser(session, view);
  const { blocks, footer, dialog, primary } = arranged(view.screen);
  const numbered = numberedCards(view.screen);
  const say = ({ id, row, action }: Press) =>
    session()?.act({
      type: "press",
      id,
      ...(row === undefined ? {} : { row }),
      ...(action === undefined ? {} : { action }),
    });
  const drawing: Drawing = {
    tabId,
    screenKey: `${screen.pluginId}/${screen.id}`,
    plugin: screen.pluginName,
    view,
    session,
    typing: () => client.typing,
    primary,
    numbered,
    isActive,
    width,
    picture,
    snippets,
    press: (press) => (press.button.confirm === undefined ? say(press) : setAsked(press)),
    keysOf: (shortcut) => shortcutKeys(shortcut, screen.id, keymap),
  };
  const bar = isCovered(view.screen, width) ? undefined : elementOf(view.screen, footer ?? "", "footer");
  const does = (act: ShortcutAct) => {
    if (act.do === "tell") session()?.act({ type: "shortcut", id: "root", name: act.name });
    if (act.do === "nothing" || act.do === "tell") return;
    const button = elementOf(view.screen, act.id, "button");
    if (button !== undefined) drawing.press({ id: button.id, button });
    const checkbox = elementOf(view.screen, act.id, "checkbox");
    if (checkbox !== undefined) client.typing?.change(act.id, !shownValue(view, checkbox));
  };
  const onKeyDown = (event: KeyboardEvent) => {
    const { nativeEvent, target } = event;
    if (event.defaultPrevented || nativeEvent.isComposing || asked !== null || isInMenu(target)) return;
    const shortcut = shortcutOf(nativeEvent, isTyping(target), screen.id, keymap);
    const act = shortcut === undefined ? undefined : shortcutAct(view.screen, shortcut);
    if (act !== undefined) {
      event.preventDefault();
      event.stopPropagation();
      if (!event.repeat) does(act);
      return;
    }
    if (event.repeat || event.altKey || event.ctrlKey || event.metaKey || isTyping(target)) return;
    const card = elementOf(view.screen, numbered ?? "", "cards")?.items[Number(event.key) - 1];
    if (numbered === undefined || !/^[1-9]$/.test(event.key) || card === undefined) return;
    event.preventDefault();
    event.stopPropagation();
    session()?.act({ type: "open", id: numbered, row: card.key });
  };
  useImperativeHandle(props.keys, () => onKeyDown);
  const front = elementOf(view.screen, dialog ?? "", "dialog");
  return (
    <DrawingProvider value={drawing}>
      {/* biome-ignore lint/a11y/noStaticElementInteractions: it only hears what the parts inside leave over. */}
      <div className="contents" onKeyDown={onKeyDown} {...focusOfUser}>
        <ScrolledParts tabId={tabId} name="/main" blocks={blocks}>
          <ScreenNotices />
          <Blocks blocks={blocks} />
        </ScrolledParts>
        {bar === undefined ? null : <ScreenFooter element={bar} />}
        {front === undefined ? null : <ScreenDialog key={front.id} element={front} />}
        {asked === null ? null : (
          <ConfirmPress
            press={asked}
            onClose={() => setAsked(null)}
            onConfirm={() => {
              setAsked(null);
              say(asked);
            }}
          />
        )}
      </div>
    </DrawingProvider>
  );
}
