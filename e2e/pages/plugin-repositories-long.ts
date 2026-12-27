import type { Page } from "@playwright/test";

const WORD = "Donaudampfschifffahrtselektrizitaetenhauptbetriebswerk";
const LINK = `https://plugins.example.org/${"a-folder-with-a-long-name/".repeat(6)}index.json`;
const HOSTS = Array.from({ length: 12 }, (_, at) => `service-${at}.${"long-name.".repeat(5)}example.org`);
const VERSION = "12.10.3-preview.20261226.build-0123456789abcdef";
const TEXT = `Sorts recordings by place and time, reads what stands in them and in ${LINK}, and writes a list. `;

/** The made-up plugins, whose texts are all longer than a phone is wide. */
export const LONG = {
  /** Offered, with versions of every kind. */
  offered: `${WORD} for recordings of rivers and railways`,
  /** Installed, with an update, and withdrawn. */
  installed: `Collected journeys with ${WORD}`,
  /** Installed and could not start. */
  broken: `Unfinished ${WORD}${WORD}`,
  /** Of the offered plugin. */
  description: TEXT.repeat(3).trim(),
  update: "13.0.0-preview.20261227.build-fedcba9876543210",
  version: VERSION,
} as const;

const package_ = { fs: "read", network: HOSTS } as const;
const versions = [
  {
    version: LONG.update,
    prerelease: false,
    published: "2026-12-26T10:00:00Z",
    notes: LINK,
    size: 123_456_789,
  },
  { version: "11.0.0-preview.20261224.build-0011223344556677", prerelease: true, notes: LINK, size: 2048 },
  { version: VERSION, prerelease: false, withdrawn: `It lost the names of ${WORD}, see ${LINK}` },
  {
    ...{ version: "10.0.0", prerelease: false, size: 2048 },
    misfit: {
      kind: "capabilities",
      missing: HOSTS.map((_, at) => `frame.a-capability-with-a-long-name-${at}`),
    },
  },
];
const repository = {
  // A repository that was never read has its link for a name.
  ...{ id: "main", name: LINK, url: LINK, standard: true, readAt: 1_798_300_000_000 },
  problem: "refusedAddress",
  plugins: [
    { id: "long-offered", name: LONG.offered, description: LONG.description, offered: LONG.update, versions },
    {
      ...{ id: "long-installed", name: LONG.installed, description: TEXT, versions },
      ...{ offered: LONG.update, update: LONG.update },
    },
    { id: "long-unfit", name: `Never fits ${WORD}`, description: LINK, versions },
  ],
  skipped: [`${WORD}${WORD}`, LINK],
};
const installed = [
  {
    ...{ id: "long-installed", name: LONG.installed, description: TEXT, version: VERSION },
    ...{ source: "installed", status: "enabled", permissions: package_, repository: "main", commands: [] },
  },
  {
    ...{ id: "long-broken", name: LONG.broken, description: TEXT, version: VERSION },
    ...{ source: "installed", status: "failed", reason: `No entry point in ${LINK}` },
    ...{ permissions: package_, commands: [] },
  },
];
const staged = {
  token: "staged-token-0001",
  plugin: {
    ...{ id: "long-installed", name: LONG.installed, description: TEXT, version: LONG.update },
    permissions: { fs: "read", network: [...HOSTS, `new.${HOSTS[0]}`] },
  },
  ...{ upgradeFrom: VERSION, downgrade: true, otherSource: true, expiresAt: 1_900_000_000_000 },
};

/**
 * A core whose plugins and whose plugin repository have texts longer than a phone is wide: names and versions without
 * a place to break, long links, many permissions, every reason not to install. The page gets these answers instead of
 * the core's, so nothing is installed.
 */
export class LongPlugins {
  readonly #page: Page;

  constructor(page: Page) {
    this.#page = page;
  }

  /** Call before the app opens. */
  async answer(): Promise<void> {
    await this.#answerWith("/plugins", { plugins: installed, restartRequired: false });
    await this.#answerWith("/plugin-repositories", { repositories: [repository] });
    await this.#answerWith("/plugin-repositories/main/refresh", repository);
    await this.#answerWith("/plugin-repositories/main/packages", staged);
  }

  /** From now on a download fails with a long answer. */
  async failDownloads(): Promise<void> {
    const error = { code: "INTERNAL", message: LINK, details: { problem: "wrongSize" } };
    await this.#answerWith("/plugin-repositories/main/packages", { error }, 500);
  }

  async #answerWith(path: string, body: unknown, status = 200): Promise<void> {
    await this.#page.route(
      (url) => url.pathname === `/api/v1${path}`,
      (route) => route.fulfill({ status, contentType: "application/json", body: JSON.stringify(body) }),
    );
  }
}
