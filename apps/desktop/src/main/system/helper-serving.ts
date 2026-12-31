import {
  type ClipboardLinkAppMessage,
  type ClipboardLinkHelperMessage,
  LINK_ABORT,
  LINK_DATA,
  LINK_END,
  LINK_WINDOW_BYTES,
  MAX_LINK_DATA_BYTES,
} from "@fdash-app/contracts";
import type { OfferedFiles } from "./offered-files.ts";

/** A message of the helper that is no answer to a question. */
export type HelperRequest = Extract<
  ClipboardLinkHelperMessage,
  { type: "clipboard.list" | "clipboard.open" | "clipboard.stop" | "clipboard.released" }
>;

type ListAnswer = Extract<ClipboardLinkAppMessage, { type: "clipboard.listed" | "clipboard.refused" }>;

export interface LinkWriter {
  message(message: ListAnswer): void;
  /** A frame of the stream `stream`: its bytes, its end or its failure. */
  frame(kind: number, stream: number, payload?: Uint8Array): void;
}

interface Sending {
  /** Bytes that may be sent now. */
  credit: number;
  granted: (() => void) | undefined;
  readonly stop: AbortController;
}

/**
 * Answers what the helper asks while another program pastes what was offered (ADR-0063): the lists, and the bytes
 * of files as streams, never more of one unread in the helper than the credit of the frames allows.
 */
export function helperServing(write: LinkWriter) {
  const offers = new Map<number, OfferedFiles>();
  const sending = new Map<number, Sending>();

  const list = async (offer: number, request: number): Promise<void> => {
    const items = await offers.get(offer)?.list();
    write.message(
      items === undefined
        ? { type: "clipboard.refused", request }
        : { type: "clipboard.listed", request, items: [...items] },
    );
  };

  /** Sends `bytes` as the credit allows; `false` once nobody wants them. */
  const send = async (request: number, state: Sending, bytes: Uint8Array): Promise<boolean> => {
    for (let from = 0; from < bytes.length; ) {
      while (state.credit === 0 && !state.stop.signal.aborted) {
        await new Promise<void>((resolve) => {
          state.granted = resolve;
        });
      }
      if (state.stop.signal.aborted) return false;
      const part = bytes.subarray(from, from + Math.min(state.credit, MAX_LINK_DATA_BYTES));
      state.credit -= part.length;
      from += part.length;
      write.frame(LINK_DATA, request, part);
    }
    return true;
  };

  const open = async (asked: Extract<HelperRequest, { type: "clipboard.open" }>): Promise<void> => {
    const { offer, request, item, from } = asked;
    const state: Sending = { credit: LINK_WINDOW_BYTES, granted: undefined, stop: new AbortController() };
    sending.set(request, state);
    let kind = LINK_ABORT;
    let reader: ReadableStreamDefaultReader<Uint8Array> | undefined;
    try {
      const content = await offers.get(offer)?.open(item, from, state.stop.signal);
      reader = content?.getReader();
      while (reader !== undefined && !state.stop.signal.aborted) {
        const { done, value } = await reader.read();
        if (done) {
          // Only a body that was read to its end is a whole file.
          kind = LINK_END;
          break;
        }
        if (!(await send(request, state, value))) break;
      }
    } catch {
      // The core failed the answer, or went away.
    }
    if (kind !== LINK_END) await reader?.cancel().catch(() => undefined);
    // A stream that was stopped needs no last frame.
    if (sending.delete(request) && !state.stop.signal.aborted) write.frame(kind, request);
  };

  const stop = (request: number): void => {
    const state = sending.get(request);
    state?.stop.abort();
    state?.granted?.();
  };

  return {
    add(offer: number, files: OfferedFiles): void {
      offers.set(offer, files);
    },
    ask(asked: HelperRequest): void {
      if (asked.type === "clipboard.list") void list(asked.offer, asked.request).catch(() => undefined);
      else if (asked.type === "clipboard.open") void open(asked);
      else if (asked.type === "clipboard.stop") stop(asked.request);
      else offers.delete(asked.offer);
    },
    credit(request: number, bytes: number): void {
      const state = sending.get(request);
      if (state === undefined) return;
      state.credit += bytes;
      state.granted?.();
    },
    /** The helper is gone: nothing is read any more. */
    end(): void {
      for (const request of sending.keys()) stop(request);
      offers.clear();
    },
  };
}
