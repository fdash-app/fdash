import { useEffect, useState } from "react";
import { schedule } from "./schedule.ts";

/** Whether something has been so for `ms` without a break, so that nothing flashes for what is over in a moment. */
export function useHasLasted(isSo: boolean, ms: number): boolean {
  const [hasLasted, setHasLasted] = useState(false);
  useEffect(() => {
    if (!isSo) return undefined;
    const cancel = schedule(ms, () => setHasLasted(true));
    return () => {
      cancel();
      setHasLasted(false);
    };
  }, [isSo, ms]);
  return hasLasted && isSo;
}
