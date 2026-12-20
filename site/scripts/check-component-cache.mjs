import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { brotliCompressSync, constants } from 'node:zlib';
import { createServer } from 'vite';

// Playwright 설치 경로와 실제 배포용 KFC를 인자로 받는다.
const { chromium } = await import(process.argv[2]);
const bytes = readFileSync(process.argv[3]);
const legacy = readFileSync(process.argv[4]);
const revision = readFileSync(
  '../data/generated/morphology-component-compact.sha256',
  'utf8',
).trim();
const compressed = brotliCompressSync(bytes, {
  params: { [constants.BROTLI_PARAM_QUALITY]: 6 },
});
let requests = 0;
const server = await createServer({
  configFile: false,
  appType: 'custom',
  server: { host: '127.0.0.1' },
});
server.middlewares.use((req, res, next) => {
  if (req.url === '/probe') {
    res.setHeader('Content-Type', 'text/html');
    res.end(
      `<!doctype html><script>const __KFIND_SITE_VERSION__='test',__KFIND_SITE_BASE_PATH__='/',__KFIND_COMPONENT_RESOURCE_REVISION__='${revision}'</script>`,
    );
  } else if (req.url === `/api/component-resource?resource=${revision}`) {
    requests += 1;
    res.writeHead(200, {
      'Content-Encoding': 'br',
      Vary: 'Accept-Encoding',
      'Cache-Control': 'no-store',
    });
    res.end(compressed);
  } else if (req.url === '/legacy') {
    res.end(legacy);
  } else {
    next();
  }
});
function run(page, scenario) {
  return page.evaluate(async (action) => {
    const api = await import('/src/kfind-wasm.ts');
    const engine = await api.createKfindEngine();
    try {
      if (action === 'stale') {
        const cache = await caches.open('kfind-component-resource-v1');
        const [request] = await cache.keys();
        // 형식 검사를 통과하는 본문이라도 다른 배포 해시로 설치하면 안 된다.
        await cache.put(
          '/api/component-resource?resource=previous',
          await fetch('/legacy'),
        );
        await cache.delete(request);
      }
      const start = performance.now();
      const restored = await api.restoreComponentResource(engine);
      if (!restored) {
        await api.loadComponentResource(engine);
      }
      return [
        Boolean(restored),
        engine.componentResourceLoaded,
        performance.now() - start,
      ];
    } finally {
      engine.free();
    }
  }, scenario);
}
try {
  await server.listen();
  const browser = await chromium.launch();
  try {
    const visit = async (context, initial, i, j) => {
      const page = await context.newPage();
      await page.goto(`${server.resolvedUrls.local[0]}probe`);
      const result = await run(page);
      process.stdout.write(
        `${JSON.stringify([
          i,
          j,
          ...result,
          requests - initial,
          compressed.length,
        ])}\n`,
      );
      assert.deepEqual(result.slice(0, 2), [j !== 0, true]);
      assert.equal(requests - initial, 1);
      if (j === 4) {
        const stale = await run(page, 'stale');
        assert.deepEqual(stale.slice(0, 2), [false, true]);
        assert.equal(requests - initial, 2);
        assert.equal(
          await page.evaluate(async () =>
            Boolean(
              await caches.match('/api/component-resource?resource=previous'),
            ),
          ),
          true,
        );
      }
      await page.close();
      if (j < 4) {
        await visit(context, initial, i, j + 1);
      }
    };
    const sample = async (i) => {
      const context = await browser.newContext();
      await visit(context, requests, i, 0);
      await context.close();
      if (i < 5) {
        await sample(i + 1);
      }
    };
    await sample(0);
  } finally {
    await browser.close();
  }
} finally {
  await server.close();
}
