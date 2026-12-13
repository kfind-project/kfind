import { Kfind, SearchPreparation } from "./generated/kfind.js";
import {
  componentResourceFileUrl,
  enrichedPredicatesFileUrl,
  fullPosFileUrl,
  predicateFramesFileUrl,
} from "./assets.js";
import { createSearchEngine } from "./search.js";
export { postgresSearch } from "./search.js";

async function fetchResource(url, signal) {
  const response = await fetch(url, { signal });
  if (!response.ok) {
    throw new Error(`kfind resource ${url.pathname}: HTTP ${response.status}`);
  }
  return response;
}

export async function createKfind() {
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
      const response = await fetchResource(urls[resource], signal);
      return new Uint8Array(await response.arrayBuffer());
    },
  );
}
