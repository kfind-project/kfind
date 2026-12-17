import assert from "node:assert/strict";
import * as k from "@kfind/kfind";

const engine = await k.createKfind();
for (const worker of [false, true]) {
  const key = (r) => r.id;
  const error = new Error("stop");
  const row = { id: 1, body: "aaaa" };
  const controller = new AbortController();
  for (const [emit, expected] of [
    [() => controller.abort(error), error],
    [
      () => {
        throw error;
      },
      error,
    ],
    [
      async () => {
        throw error;
      },
      /synchronous callback/,
    ],
    [
      async () => {
        await new Promise((resolve) => setImmediate(resolve));
        throw error;
      },
      /synchronous callback/,
    ],
    [async () => true, /synchronous callback/],
  ]) {
    const m = worker
      ? await k.compileAsync("a", { mode: "literal" })
      : await engine.compile("a", { mode: "literal" });
    try {
      const adapter = worker
        ? await k.postgresSearchAsync(m, ["body"])
        : k.postgresSearch(m, ["body"]);
      const visit = adapter.withPolicy({});
      let calls = 0,
        closed = 0;
      function* cursor() {
        try {
          yield row;
        } finally {
          closed++;
        }
      }
      await assert.rejects(
        visit(
          cursor(),
          2,
          key,
          () => {
            calls++;
            return emit();
          },
          controller.signal.aborted ? undefined : controller.signal,
        ),
        expected,
      );
      assert.equal(calls, 1);
      assert.equal(closed, 1);
      assert.equal(
        (await visit([], 2, key, () => true)).lastVerified,
        undefined,
      );
      if (worker) {
        await assert.rejects(
          visit([row], 2, key, () => true),
          /freed/,
        );
      } else {
        assert.equal((await visit([row], 2, key, () => true)).documents, 1);
      }
    } finally {
      m.free();
    }
  }
}
engine.free();
