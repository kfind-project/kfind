import type {
  AdvancedSearchRequest,
  AdvancedSearchResponse,
} from './playground-advanced-search';

import wasmUrl from './generated-wasm/advanced/kfind_bg.wasm?url';
import init, { Kfind } from './generated-wasm/advanced/kfind.js';
import frameUrl from './generated-wasm/advanced/krdict.kfpf?url';
import {
  loadComponentResource,
  loadSearchLexicons,
  restoreComponentResource,
} from './kfind-wasm';
import { SearchLoadingStep } from './playground-advanced-search';
import { PrecisionPolicy } from './playground-search-options';

declare const __KFIND_PREDICATE_FRAMES_SHA256__: string;

let wasmPromise: ReturnType<typeof init> | undefined;
let enginePromise: Promise<Kfind> | undefined;
let framesPromise: Promise<void> | undefined;

function reply(response: AdvancedSearchResponse): void {
  self.postMessage(response);
}

async function loadFrames(): Promise<Uint8Array> {
  const response = await fetch(frameUrl);
  if (!response.ok) {
    throw new Error(`Predicate Frames HTTP ${response.status}`);
  }
  const bytes = await response.arrayBuffer();
  const digest = await crypto.subtle.digest('SHA-256', bytes);
  const checksum = Array.from(new Uint8Array(digest), (byte) =>
    byte.toString(16).padStart(2, '0'),
  ).join('');
  if (checksum !== __KFIND_PREDICATE_FRAMES_SHA256__) {
    throw new Error('Predicate Frames checksum mismatch');
  }
  return new Uint8Array(bytes);
}

async function createEngine(id: number): Promise<Kfind> {
  if (wasmPromise === undefined) {
    reply({ id, loading: SearchLoadingStep.Engine });
    wasmPromise = init({ module_or_path: wasmUrl }).catch((error: unknown) => {
      wasmPromise = undefined;
      throw error;
    });
  }
  const [, lexicons] = await Promise.all([wasmPromise, loadSearchLexicons()]);
  const engine = Kfind.withResources(lexicons);
  try {
    reply({ id, loading: SearchLoadingStep.Component });
    if ((await restoreComponentResource(engine)) === null) {
      await loadComponentResource(engine);
    }
    return engine;
  } catch (error) {
    engine.free();
    throw error;
  }
}

async function prepareFrames(engine: Kfind, id: number): Promise<void> {
  if (framesPromise === undefined) {
    reply({ id, loading: SearchLoadingStep.Frame });
    framesPromise = loadFrames()
      .then((frames) => {
        engine.installSearchResource('predicateFrames', frames);
      })
      .catch((error: unknown) => {
        framesPromise = undefined;
        throw error;
      });
  }
  return framesPromise;
}

async function search(request: AdvancedSearchRequest): Promise<void> {
  const { id, query, text, options, source, precision } = request;
  const useFrames = precision === PrecisionPolicy.Frame;
  enginePromise ??= createEngine(id).catch((error: unknown) => {
    enginePromise = undefined;
    throw error;
  });
  const engine = await enginePromise;
  if (useFrames) {
    await prepareFrames(engine, id);
  }

  const startedAt = performance.now();
  const matcher = useFrames
    ? engine.compileSearch(query, options)
    : engine.compileSyntaxSearch(query, options);
  try {
    reply({
      id,
      result: matcher.search(text, source),
      elapsedMilliseconds: performance.now() - startedAt,
    });
  } finally {
    matcher.free();
  }
}

self.addEventListener(
  'message',
  (event: MessageEvent<AdvancedSearchRequest>) => {
    void search(event.data).catch((error: unknown) => {
      reply({
        id: event.data.id,
        error: error instanceof Error ? error.message : String(error),
      });
    });
  },
);
