import { act } from "react";

/**
 * A scope of `act` that began while no other was open. React keeps how many are open in the module, and nothing sets it back: when a
 * test that ran out of time is still in one and the next test opens its own, the later end leaves React with one open for
 * ever. From then on it only collects what should be drawn, so nothing is drawn in any later test of the worker. Each end of this
 * one takes React back to none and does what was collected.
 */
const outermost = act(async () => undefined);
const end = async () => void (await outermost);
const ended = end();

/** Leaves every scope of `act` that an abandoned test is still in. */
export async function leaveActScopes(): Promise<void> {
  await ended;
  await end();
}
