// playwright-cli run-code --filename 으로 별도 Chrome 세션에서 실행한다.
async function checkComponentPages(page) {
  const browser = page.context().browser();
  const url = "https://kfind.pages.dev/playground";
  const endpoint = (request) =>
    new URL(request.url()).pathname === "/api/component-resource";
  const check = (condition, message) => {
    if (!condition) throw new Error(message);
  };
  const run = async (test) => {
    const context = await browser.newContext({
      locale: "ko-KR",
      viewport: { width: 1440, height: 1024 },
    });
    try {
      const tab = await context.newPage();
      const requests = [];
      context.on("request", (request) => {
        if (endpoint(request)) requests.push(request.url());
      });
      const card = tab.getByRole("region", {
        name: "형태 구성 요소 판정 리소스",
      });
      const status = card.getByRole("status");
      const toggle = card.getByRole("switch");
      const state = async (expected) => {
        await card
          .locator('[role="status"][data-state="' + expected + '"]')
          .waitFor();
        return status.innerText();
      };
      const engine = async () => {
        const result = tab.locator(
          '.wasm-state:is([data-state="ready"],[data-state="error"])',
        );
        await result.waitFor({ timeout: 0 });
        check(
          (await result.getAttribute("data-state")) === "ready",
          await result.innerText(),
        );
      };
      const open = async () => {
        await tab.goto(url, { timeout: 0 });
        await engine();
      };
      const cache = () =>
        tab.evaluate(async () => {
          const records = [];
          for (const name of await caches.keys()) {
            const bucket = await caches.open(name);
            for (const key of await bucket.keys()) {
              if (new URL(key.url).pathname !== "/api/component-resource")
                continue;
              const response = await bucket.match(key);
              const bytes = await response.arrayBuffer();
              const hash = new Uint8Array(
                await crypto.subtle.digest("SHA-256", bytes),
              );
              records.push({
                url: key.url,
                length: bytes.byteLength,
                sha256: hash.toHex(),
              });
            }
          }
          return records;
        });
      return await test({
        context,
        tab,
        requests,
        open,
        engine,
        toggle,
        card,
        status,
        state,
        cache,
      });
    } finally {
      await context.close();
    }
  };

  const transfer = await run(
    async ({
      tab,
      requests,
      open,
      engine,
      toggle,
      card,
      status,
      state,
      cache,
    }) => {
      // 기본 v:걷다 검색 계획이 성분 자료를 자동 요청한다.
      const downloaded = tab.waitForResponse(endpoint, { timeout: 0 });
      await open();
      const response = await downloaded;
      const headers = await response.allHeaders();
      check(response.status() === 200, "HTTP " + response.status());
      await card
        .locator(
          '[role="status"]:is([data-state="ready"],[data-state="error"])',
        )
        .waitFor({ timeout: 0 });
      const stored = await status.innerText();
      const saved = await cache();
      const timing = await tab.evaluate((url) => {
        const entry = performance.getEntriesByName(url, "resource").at(-1);
        return (
          entry && {
            encoded: entry.encodedBodySize,
            decoded: entry.decodedBodySize,
            transfer: entry.transferSize,
            ms: entry.duration,
          }
        );
      }, response.url());
      const details = {
        stored,
        timing,
        saved,
        encoding: headers["content-encoding"],
        vary: headers.vary,
        etag: headers.etag,
        ray: headers["cf-ray"],
      };
      check(
        saved.length === 1 &&
          saved[0].url === response.url() &&
          saved[0].sha256 ===
            new URL(response.url()).searchParams.get("resource") &&
          saved[0].length === timing?.decoded,
        JSON.stringify(details),
      );
      check(
        details.encoding === "br" &&
          timing.encoded > 0 &&
          timing.encoded < timing.decoded,
        JSON.stringify(details),
      );
      const search = async (name) => {
        await tab.getByRole("button", { name, exact: true }).click();
        await tab.locator('.playground-output[aria-busy="false"]').waitFor();
        await tab.getByRole("tab", { name: "Raw JSON" }).click();
        const result = JSON.parse(
          await tab.locator(".raw-json-panel pre").innerText(),
        );
        check(
          Array.isArray(result) && result.length > 0,
          JSON.stringify(result),
        );
        return result;
      };
      const query = "형태 구성 요소 · smart";
      const first = await search(query);
      const spans = first.map(({ start, end }) => [start, end]);
      check(
        JSON.stringify(spans) === "[[2,5],[19,21],[35,37]]",
        JSON.stringify(first),
      );
      const different = await search("Literal 검색");
      const repeat = await search(query);
      check(
        JSON.stringify(first) === JSON.stringify(repeat) &&
          different.length === 2,
        "반복 결과가 다릅니다.",
      );
      await toggle.click();
      await state("needed");
      await toggle.click();
      const enabled = await state("ready");
      await tab.reload({ timeout: 0 });
      await engine();
      const restored = await state("ready");
      const again = await search(query);
      check(
        (await toggle.isChecked()) &&
          requests.length === 1 &&
          JSON.stringify(first) === JSON.stringify(again),
        "캐시 복원에 실패했습니다.",
      );

      // Worker 요청이 진행되는 동안 질의를 바꿔 이전 결과가 최신 결과를 덮는지 확인한다.
      const worker = Promise.withResolvers();
      const field = tab.getByRole("textbox", { name: "Query" });
      await tab
        .context()
        .route(
          "**/playground-advanced-search.worker-*.js",
          (route) => worker.resolve(route),
          { times: 1 },
        );
      await tab.getByRole("combobox", { name: "문맥 정밀도" }).click();
      await tab.getByRole("option", { name: /Syntax Precision/ }).click();
      const pending = await worker.promise;
      try {
        await field.fill("n:도구");
      } finally {
        await pending.continue();
      }
      const output = tab.locator(
        '.playground-output[aria-busy="false"] .raw-json-panel pre',
      );
      const replacement = JSON.parse(await output.innerText({ timeout: 0 }));
      check(
        replacement.length === 1 &&
          replacement[0].start === 22 &&
          replacement[0].end === 25,
        JSON.stringify(replacement),
      );
      // 닫는 괄호를 생략했을 때 잘못된 원문 범위를 알리고 다음 질의에서 복구해야 한다.
      await field.fill("(");
      const diagnostic = JSON.parse(await output.innerText()).error;
      check(diagnostic?.includes("bytes 0..1"), diagnostic);
      await field.fill("n:요리");
      check(
        JSON.stringify(JSON.parse(await output.innerText())) ===
          JSON.stringify(first),
        "질의 오류 후 결과가 다릅니다.",
      );
      check(requests.length === 1, "Worker가 성분 자료를 다시 내려받았습니다.");
      return {
        ...details,
        enabled,
        restored,
        requests: requests.length,
        first,
        literal: different.length,
        replacement,
        diagnostic,
      };
    },
  );
  const error = await run(
    async ({ context, tab, requests, open, toggle, state, cache }) => {
      // 이 컨텍스트에서만 서버 장애와 잘못된 리소스를 전달해 저장 전에 거절하는지 확인한다.
      await context.route("**/api/component-resource?*", (route) =>
        route.fulfill(
          requests.length === 1
            ? { status: 503 }
            : { status: 200, body: "invalid" },
        ),
      );
      await open();
      const unavailable = await state("error");
      check(
        unavailable.includes("503") && !(await toggle.isChecked()),
        unavailable,
      );
      await toggle.click();
      await tab
        .getByText(unavailable, { exact: true })
        .waitFor({ state: "hidden" });
      const invalid = await state("error");
      check(
        invalid.includes("truncated header or invalid magic") &&
          requests.length === 2 &&
          !(await toggle.isChecked()) &&
          !(await cache()).length,
        invalid,
      );
      return { unavailable, invalid };
    },
  );
  const cancellation = await run(async ({ tab, open, state, cache }) => {
    const started = tab.waitForRequest(endpoint, { timeout: 0 });
    const failed = tab.waitForEvent("requestfailed", {
      predicate: endpoint,
      timeout: 0,
    });
    await open();
    await started;
    await state("loading");
    await tab.goto("https://kfind.pages.dev/");
    const reason = (await failed).failure()?.errorText;
    check(
      reason === "net::ERR_ABORTED" && !(await cache()).length,
      "취소 상태 " + reason,
    );
    return reason;
  });
  return { chrome: browser.version(), transfer, error, cancellation };
}
