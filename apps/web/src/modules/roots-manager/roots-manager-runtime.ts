import { ROOT_CHOICES_DATA, type RootChoiceDto } from "@fdash-app/contracts";
import { rootCommands, withRootHidden, withRootName } from "@fdash-app/web-core";
import { createElement } from "react";
import { errorText } from "../../features/errors/error-text.ts";
import type { ModuleHost, ModuleInstance, SettingsModulePage } from "../web-module.ts";
import type { RootsManagerState } from "./roots-manager-state.ts";
import { RootsPage } from "./roots-page.tsx";

/**
 * Locations in the shell (ADR-0031): the settings page and "Hide". The records are a document of the
 * per-user data store; the app applies them to the list of roots itself (`useRoots`).
 */
export class RootsManagerRuntime implements ModuleInstance, RootsManagerState {
  readonly host: ModuleHost;
  readonly #records;
  readonly commands: ReturnType<typeof rootCommands>;

  constructor(host: ModuleHost) {
    this.host = host;
    this.#records = host.userData.document(ROOT_CHOICES_DATA);
    this.commands = rootCommands({
      hide: (rootId) =>
        this.#change((list) => withRootHidden(list, rootId, true), host.t("rootsManager.hiddenNotice")),
    });
  }

  readonly subscribe = (listener: () => void): (() => void) => this.#records.subscribe(listener);

  readonly setHidden = (rootId: string, hidden: boolean): void =>
    this.#change((list) => withRootHidden(list, rootId, hidden));

  readonly rename = (rootId: string, name: string | null, configured: string): void =>
    this.#change((list) => withRootName(list, rootId, name, configured));

  readonly settingsPage = (): SettingsModulePage => ({
    id: "roots",
    title: this.host.t("rootsManager.title"),
    hint: this.host.t("rootsManager.hint"),
    subtitle: this.host.t("rootsManager.subtitle"),
    icon: "roots",
    content: ({ roots }) => createElement(RootsPage, { runtime: this, roots }),
    items: (roots) => roots.map((root) => ({ id: root.path.rootId, label: root.label })),
  });

  #change(change: (list: readonly RootChoiceDto[]) => RootChoiceDto[], done?: string): void {
    void this.#records.change(change).then((error) => {
      if (error !== null) {
        this.host.notify(
          this.host.t("rootsManager.failed", { message: errorText(this.host.t, error) }),
          "error",
        );
      } else if (done !== undefined) this.host.notify(done);
    });
  }
}
