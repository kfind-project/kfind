import {
  componentResourceFileUrl,
  enrichedPredicatesFileUrl,
  fullPosFileUrl,
  predicateFramesFileUrl,
} from "../assets.js";
import { createSearchEngine } from "../search.js";

async function fetchResource(url, signal, cache) {
  const response = await fetch(url, { signal, cache });
  if (!response.ok) {
    throw new Error(`kfind resource ${url.pathname}: HTTP ${response.status}`);
  }
  return new Uint8Array(await response.arrayBuffer());
}

export async function browserEngine(
  { Kfind, SearchPreparation },
  profile,
  read,
) {
  const urls = {
    fullPos: fullPosFileUrl,
    enrichedPredicates: enrichedPredicatesFileUrl,
    component: componentResourceFileUrl,
    predicateFrames: predicateFramesFileUrl,
  };
  return createSearchEngine(
    new Kfind(),
    SearchPreparation,
    async (resource, signal) => {
      const url = urls[resource];
      if (read) return read(url, { signal });
      try {
        return await fetchResource(url, signal, "default");
      } catch (error) {
        // Concurrent Worker requests can fail while Chrome writes a large cache entry.
        if (signal?.aborted || !(error instanceof TypeError)) throw error;
        return fetchResource(url, signal, "no-store");
      }
    },
    profile,
  );
}
