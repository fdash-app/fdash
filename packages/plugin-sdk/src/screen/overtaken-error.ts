/**
 * What a handler was at is of no matter any more, as the user went on to another file or another place: nobody is told of it. The
 * author's code has it with the code `cancelled`, as anything that was given up, or with the one that its question has for that.
 */
export class OvertakenError extends Error {
  readonly code: string;

  constructor(message: string, code = "cancelled") {
    super(message);
    this.code = code;
  }
}
