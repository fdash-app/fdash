/**
 * What a handler was at is of no matter any more, as the user went on to another file: nobody is told of it. The author's code
 * has it with the code `cancelled`, as anything that was given up.
 */
export class OvertakenError extends Error {
  readonly code = "cancelled";
}
