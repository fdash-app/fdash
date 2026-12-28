import type { PluginDto, StagedPluginDto } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import type { CoreClientError } from "../ports/index.ts";
import { InstallAnswers, placeOf } from "./install-answers.ts";

const staged = (token = "one"): StagedPluginDto => ({
  token,
  plugin: { id: "movies", name: "Movies", version: "2.0.0", permissions: { fs: "none", network: [] } },
  expiresAt: 0,
});
const listed = (version: string, pending?: PluginDto["pending"]): PluginDto[] => [
  {
    ...{ id: "movies", name: "Movies", version, source: "installed", status: "enabled" },
    ...{ permissions: { fs: "none", network: [] }, commands: [] },
    ...(pending && { pending }),
  },
];
const WAITING = listed("2.0.0", { kind: "install", version: "2.0.0" });
const LOST: CoreClientError = { kind: "network", message: "" };

it("knows where the version of a package is", () => {
  const place = (plugins: PluginDto[]) => placeOf(plugins, staged());
  expect(place([])).toBe("nowhere");
  expect(place(listed("1.0.0"))).toBe("nowhere");
  expect(place(listed("2.0.0"))).toBe("installed");
  expect(place(WAITING)).toBe("waiting");
  expect(place(listed("1.0.0", { kind: "upgrade", version: "2.0.0" }))).toBe("waiting");
  expect(place(listed("1.0.0", { kind: "upgrade", version: "1.5.0" }))).toBe("nowhere");
  expect(place(listed("2.0.0", { kind: "remove" }))).toBe("installed");
});

describe("two packages of one version", () => {
  /** What is found of the second one, whose answer is lost, when `plugins` was the list as it was asked about. */
  const second = (plugins: PluginDto[], isFirstAnswered: boolean) => {
    const answers = new InstallAnswers();
    answers.asked(staged("one"), []);
    answers.sent(staged("one"));
    if (isFirstAnswered) answers.answered(staged("one"));
    answers.asked(staged("two"), plugins);
    answers.sent(staged("two"));
    return answers.found(staged("two"), LOST, WAITING);
  };

  it("are told apart once the list says that the first one does not wait any more", () => {
    expect(second([], true)).toEqual({ place: "waiting", isOwn: true });
    expect(second(WAITING, true)).toEqual({ place: "waiting", isOwn: false });
  });

  it("are not while the first one is on its way, whatever the list says", () => {
    expect(second([], false)).toEqual({ place: "waiting", isOwn: false });
  });
});

it("knows a package that is sent again as the same", () => {
  const answers = new InstallAnswers();
  answers.asked(staged(), []);
  for (const _ of [1, 2]) {
    answers.sent(staged());
    answers.answered(staged());
  }
  expect(answers.found(staged(), LOST, WAITING)).toEqual({ place: "waiting", isOwn: true });
});
