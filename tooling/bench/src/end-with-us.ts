/** What ends this process from outside: Ctrl+C, a terminal that closes, a runner that gives up. */
const ENDING = ["SIGINT", "SIGTERM", "SIGHUP"] as const;

/**
 * Ends the process group `pid` when a signal or an error ends this process first. A core has a group of its own on POSIX,
 * so a Ctrl+C in the terminal does not reach it. Answers how to let go of a group that was stopped.
 */
export function endGroupWithUs(pid: number): () => void {
  const endGroup = () => {
    try {
      process.kill(-pid, "SIGKILL");
    } catch {
      // The group is already empty.
    }
  };
  const onSignal = (signal: NodeJS.Signals) => {
    letGo();
    endGroup();
    // What the signal does without this handler, unless somebody else here handles it too.
    if (process.listenerCount(signal) === 0) process.kill(process.pid, signal);
  };
  const letGo = () => {
    process.off("exit", endGroup);
    for (const signal of ENDING) process.off(signal, onSignal);
  };
  process.on("exit", endGroup);
  for (const signal of ENDING) process.on(signal, onSignal);
  return letGo;
}
