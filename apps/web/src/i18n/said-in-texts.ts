/**
 * The words for all that the text logic says, by its keys (`textViewer.said` of the strings). A file of its own because
 * the process suite holds them against the built module: CI runs that suite when this file changes, and not after every
 * other string (`TEXT_LOGIC_IN_APP` in tooling/ci).
 */
export const SAID_IN_TEXTS = {
  position: "{{percent}} %, {{size}}",
  line: "Line {{line}}",
  changed: "The file has changed.",
  readFailed: "The file could not be read: {{why}}",
  readTooShort: "The file could not be read: less of it came than it has.",
  changesTooFast: "The file changes faster than it can be read.",
  binary: "This looks like a binary file: shown as text, control characters as symbols.",
  notUtf8: "This file is not valid UTF-8: shown as {{encoding}}.",
  broken: "Some bytes are no valid text: shown as \u{fffd}.",
  startedAnew: "The file was started anew.",
  cannotRead: "The file cannot be read at the moment.",
  tooMuchToCopy: "This is too much to copy at once: up to {{most}} can be copied.",
  copyAgain: "Not all of the selected text was read yet: copy it again in a moment.",
  countingLines: "Counting lines…",
  countingLinesAt: "Counting lines, {{percent}} %",
  linesNotCounted: "Lines not counted",
} as const;
