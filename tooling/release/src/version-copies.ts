import type { Versions } from "./release-plan.ts";

/** Files that tell people which version to take. `release:raise` writes it there, and `main` shows them as of the last release. */
export const COPIES = ["README.md", "deploy/compose.yml", "deploy/verify.sh"];

/** What stands before the version of the core, whole or without its patch, and before that of the desktop app. */
const CORE =
  /(?<=damson\/fdash:|ghcr\.io\/fdash-app\/fdash:|\*\*fdash |the tag `v|FDASH_VERSION=|-t fdash:)\d+\.\d+(\.\d+)?(?![\w.-]*\d)/g;
const CORE_TAGS = /`\d+\.\d+\.\d+`, `\d+\.\d+`(?=, `latest`)/g;
const DESKTOP = /(?<=fdash desktop |`desktop-v)\d+\.\d+\.\d+/g;

/** The text of such a file with these versions, whatever it named before. */
export function withVersions(text: string, { server, desktop }: Versions): string {
  const minor = server.split(".").slice(0, 2).join(".");
  return text
    .replace(CORE, (_, patch: string | undefined) => (patch === undefined ? minor : server))
    .replace(CORE_TAGS, `\`${server}\`, \`${minor}\``)
    .replace(DESKTOP, desktop);
}
