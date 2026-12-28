import { connect } from "node:net";
import type { TestedCore } from "./core.ts";

/** An answer as it came over the connection. */
export interface SocketAnswer {
  readonly status: number;
  /** Everything after the status line, up to the next answer. */
  readonly rest: string;
}

/**
 * Sends `parts` over one connection, each after the first when the next answer has begun, and
 * answers what came until the core ended the connection or `isOver`. For requests that no client writes.
 */
export function overSocket(
  core: TestedCore,
  parts: readonly string[],
  isOver: (answers: readonly SocketAnswer[]) => boolean = () => false,
): Promise<readonly SocketAnswer[]> {
  const { hostname, port } = new URL(core.origin);
  return new Promise((resolve, reject) => {
    const socket = connect(Number(port), hostname);
    const waiting = [...parts];
    let text = "";
    const sendNext = () => {
      const part = waiting.shift();
      if (part !== undefined) socket.write(part, "latin1");
    };
    socket.setEncoding("latin1");
    socket.on("connect", sendNext);
    socket.on("data", (piece: string) => {
      const before = answersIn(text).length;
      text += piece;
      const answers = answersIn(text);
      if (isOver(answers)) {
        socket.destroy();
        resolve(answers);
      } else if (answers.length > before) sendNext();
    });
    socket.on("end", () => {
      socket.destroy();
      resolve(answersIn(text));
    });
    socket.on("error", reject);
  });
}

function answersIn(text: string): readonly SocketAnswer[] {
  return text
    .split("HTTP/1.1 ")
    .slice(1)
    .map((answer) => ({ status: Number(answer.slice(0, 3)), rest: answer.slice(3) }));
}
