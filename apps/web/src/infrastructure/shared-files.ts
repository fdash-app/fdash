import type { SharedFilesSource, UploadFile } from "@fdash-app/web-core";
import {
  parseShareEntry,
  SHARE_CACHE,
  SHARE_NAME_HEADER,
  shareIdOf,
  withoutShare,
} from "./service-worker/sw-routing.ts";

/**
 * `SharedFilesSource` over the Cache Storage the service worker fills when another app shares files
 * with fdash (`share_target`). Without Cache Storage (an insecure context, a blocked storage) there
 * is never a share, and every failure reads as "no files", so the app always starts.
 */
export class CacheStorageSharedFiles implements SharedFilesSource {
  pendingShare(): string | null {
    return shareIdOf(window.location.href);
  }

  async take(id: string): Promise<readonly UploadFile[]> {
    try {
      const cache = await openShareCache();
      if (cache === null) return [];
      const entries = (await cache.keys())
        .map((request) => ({ request, entry: parseShareEntry(request.url) }))
        .filter(({ entry }) => entry?.id === id)
        .sort((a, b) => (a.entry?.index ?? 0) - (b.entry?.index ?? 0));
      const files: File[] = [];
      for (const { request } of entries) {
        const response = await cache.match(request);
        if (response === undefined) continue;
        const blob = await response.blob();
        const name = decodeURIComponent(response.headers.get(SHARE_NAME_HEADER) ?? "shared-file");
        files.push(new File([blob], name, { type: blob.type }));
      }
      return files;
    } catch {
      return [];
    }
  }

  async discard(id: string): Promise<void> {
    // First of all: without its address a page that is loaded again in this instant does not ask for what is left of it.
    leaveShare(id);
    // A dialog that is closing still has its own entry, and goes back to the one with the share.
    window.addEventListener("popstate", () => leaveShare(id));
    try {
      const cache = await openShareCache();
      if (cache === null) return;
      const requests = (await cache.keys()).filter((request) => parseShareEntry(request.url)?.id === id);
      await Promise.all(requests.map((request) => cache.delete(request)));
    } catch {
      // Nothing to clean up that the service worker would not drop after a day anyway.
    }
  }
}

/** Takes share `id` out of the address of the page. */
function leaveShare(id: string): void {
  if (shareIdOf(window.location.href) === id)
    window.history.replaceState(window.history.state, "", withoutShare(window.location.href));
}

async function openShareCache(): Promise<Cache | null> {
  if (typeof caches === "undefined") return null;
  return caches.open(SHARE_CACHE);
}
