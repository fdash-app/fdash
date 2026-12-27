import type { RestartStateDto } from "@fdash-app/contracts";

/** What this page knows of a restart of the core, from its events and its answers. */
export interface KnownRestart {
  readonly state: RestartStateDto;
  /** The restart that the user was told of has happened: the page has to be loaded again. */
  readonly isOver: boolean;
  /** The start before this one, whose late answers say nothing any more. */
  readonly before?: string;
}

/**
 * Whether the user was told that a restart is coming: plugin changes wait for one, it is scheduled, or it began. The Settings item
 * shows its dot then (brief 11.11).
 */
export function restartAttention(state: RestartStateDto | undefined): boolean {
  return state !== undefined && (state.pendingChanges || state.status !== "idle");
}

/**
 * What the page knows once it hears `heard`. A core that restarts never goes back (`RestartState` of the core), so another state
 * of the same start is an older answer that came late. Another start ends the restart that the user was told of, also when nobody
 * heard it begin; after one that nobody was told of, such as a crash, the page goes on. A late answer of the start before is no other start.
 */
export function withRestart(known: KnownRestart | undefined, heard: RestartStateDto): KnownRestart {
  if (known === undefined) return { state: heard, isOver: false };
  if (heard.startId === known.before) return known;
  if (known.state.startId !== heard.startId)
    return {
      state: heard,
      isOver: known.isOver || restartAttention(known.state),
      before: known.state.startId,
    };
  return known.state.status === "restarting" ? known : { ...known, state: heard };
}

/** Where a restart is, for the restart overlay (brief 11.11): the page is loaded again by itself once it is `restarted`. */
export function restartPhase(known: KnownRestart | undefined): "none" | "restarting" | "restarted" {
  if (known?.isOver === true) return "restarted";
  return known?.state.status === "restarting" ? "restarting" : "none";
}
