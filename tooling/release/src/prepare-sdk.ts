import { parseVersion, type Version } from "./release-tag.ts";
import {
  readPackageVersion,
  readPluginApiVersion,
  readRepositoryFile,
  writeRepositoryFile,
} from "./repository.ts";
import { releaseSdkChangelog, SDKS, type SdkName, withSdkVersion } from "./sdk-release.ts";

function parsed(text: string): Version {
  const version = parseVersion(text);
  if (version === undefined) throw new Error(`${text} is not a semantic version`);
  return version;
}

/** The version an SDK has now. */
export async function readSdkVersion(name: SdkName): Promise<string> {
  if (name === "plugin-sdk") return readPackageVersion("packages/plugin-sdk/package.json");
  const manifest = await readRepositoryFile("packages/fdash-plugin-sdk/Cargo.toml");
  const version = /^version = "([^"]+)"$/m.exec(manifest)?.[1];
  if (version === undefined) throw new Error("packages/fdash-plugin-sdk/Cargo.toml has no version");
  return version;
}

/** Turns "Unreleased" of an SDK's changelog into `wanted` and sets that version everywhere. It publishes nothing. */
export async function prepareSdk(name: SdkName, wanted: string, date: string): Promise<readonly string[]> {
  const { changelog, places } = SDKS[name];
  const now = await readSdkVersion(name);
  const changed = releaseSdkChangelog(changelog, await readRepositoryFile(changelog), parsed(wanted), {
    version: parsed(now),
    apiVersion: await readPluginApiVersion(),
    date,
  });
  const texts: [file: string, text: string][] = [[changelog, changed]];
  for (const place of places)
    texts.push([place.file, withSdkVersion(place, await readRepositoryFile(place.file), now, wanted)]);
  // Only when all of them can be changed.
  for (const [file, text] of texts) await writeRepositoryFile(file, text);
  return texts.map(([file]) => file);
}
