import {
  type KeyboardEvent,
  type Ref,
  useCallback,
  useEffect,
  useId,
  useImperativeHandle,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { cn } from "./cn.ts";
import { FOCUS_RING_INSET } from "./focus-ring.ts";
import { TextEditControl, type TextEditInput, type TextEditSelection } from "./text-edit-control.ts";
import { textEditKey } from "./text-edit-keys.ts";
import { TextEditMark } from "./text-edit-mark.tsx";
import { EDIT_ROWS, editWrap } from "./text-edit-place.ts";

/** The text area is found by the app's key listener: other keys count in it than in a field. */
export const TEXT_EDIT_SELECTOR = "[data-text-edit]";

/** What is done with a text that is edited. */
export interface TextEditHandle {
  /** Shows another text with this selection, as after an undo. Only from within `whenComposed`. */
  show(text: string, selection: TextEditSelection): void;
  /**
   * Runs `act` once no letters are being composed, at once when there are none: an input method that finds another text under its
   * letters mixes them. Whoever changes the text by itself does all of it in there.
   */
  whenComposed(act: () => void): void;
  /** Selects a part of the text and scrolls there if it is out of sight. */
  reveal(selection: TextEditSelection): void;
  selection(): TextEditSelection;
  focus(): void;
}

export interface TextEditAreaProps {
  readonly label: string;
  /** Read out after the label: how the text is left with the keyboard, as Tab writes a tab. */
  readonly description: string;
  /** The text at first. Later ones go through the handle, so that nothing sets the text while the user types. */
  readonly initialText: string;
  readonly wrap: boolean;
  readonly readOnly?: boolean;
  /** What is selected is what a search found: it is marked and stays in sight, wherever the focus is. */
  readonly found?: TextEditSelection | undefined;
  /** The whole text after each input, and once more when the focus leaves, in case a keyboard said nothing. */
  readonly onInput: (input: TextEditInput) => void;
  readonly onSelect?: (selection: TextEditSelection) => void;
  /** The user wants to undo or to redo, by the keys, the menu of the browser or shaking a phone. The browser does neither itself. */
  readonly onUndo: () => void;
  readonly onRedo: () => void;
  readonly onKeyDown?: (event: KeyboardEvent<HTMLTextAreaElement>) => void;
  readonly ref?: Ref<TextEditHandle | null>;
}

/**
 * A text to edit that fills its place, in the text area of the browser: keyboards of phones, composed letters, dictation, handles and
 * screen readers are its work. It holds the text; who uses it compares what it was before and after each input, and keeps undo.
 */
export function TextEditArea(props: TextEditAreaProps) {
  const { label, description, initialText, wrap, readOnly = false, found, onSelect, onKeyDown, ref } = props;
  const descriptionId = useId();
  const latest = useRef(props);
  latest.current = props;
  const first = useRef(initialText);
  const [control, setControl] = useState<TextEditControl | null>(null);
  const place = useCallback(
    (area: HTMLTextAreaElement | null) =>
      setControl(area === null ? null : new TextEditControl(area, first.current)),
    [],
  );
  useLayoutEffect(
    () =>
      control?.start({
        input: (input) => latest.current.onInput(input),
        undo: () => latest.current.onUndo(),
        redo: () => latest.current.onRedo(),
      }),
    [control],
  );
  useImperativeHandle<TextEditHandle | null, TextEditHandle | null>(
    ref,
    () =>
      control && {
        show: (text, selection) => control.show(text, selection),
        whenComposed: (act) => control.whenComposed(act),
        reveal: (selection) => control.reveal(selection),
        selection: () => control.selection,
        focus: () => control.focus(),
      },
    [control],
  );
  const isMarked = found !== undefined;
  useLayoutEffect(() => {
    if (control !== null) control.isMarked = isMarked;
  }, [control, isMarked]);
  // The rows are others then, and the place of the cursor with them.
  // biome-ignore lint/correctness/useExhaustiveDependencies: it runs when `wrap` changes.
  useEffect(() => control?.stayInView(), [control, wrap]);
  const pressed = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    onKeyDown?.(event);
    if (event.defaultPrevented || readOnly) return;
    const key = textEditKey(event);
    if (key === undefined) return;
    event.preventDefault();
    if (key === "tab") control?.type("\t");
    // The browser tells of an undo only when it could do one itself.
    else if (key === "undo") props.onUndo();
    else props.onRedo();
  };
  return (
    <div className="relative size-full">
      <textarea
        ref={place}
        data-text-edit=""
        aria-label={label}
        aria-describedby={descriptionId}
        wrap={wrap ? "soft" : "off"}
        readOnly={readOnly}
        // A text that the browser put back after a reload would count as typed.
        autoComplete="off"
        autoCapitalize="off"
        spellCheck={false}
        translate="no"
        onSelect={() => control !== null && onSelect?.(control.selection)}
        onKeyDown={pressed}
        className={cn(
          "block size-full min-h-0 min-w-0 resize-none border-0 bg-list-bg text-fg",
          "overflow-y-auto overscroll-contain rounded-none",
          wrap ? "overflow-x-hidden" : "overflow-x-auto",
          EDIT_ROWS,
          editWrap(wrap),
          FOCUS_RING_INSET,
        )}
      />
      {control !== null && found !== undefined && (
        <TextEditMark area={control.area} part={found} wrap={wrap} />
      )}
      <span id={descriptionId} className="hidden">
        {description}
      </span>
    </div>
  );
}
