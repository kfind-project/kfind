import assert from "node:assert/strict";
import {
  createKfind,
  matchOccurrences,
  visitOccurrences,
  compileAsync,
} from "../packages/kfind/node.js";
const engine = await createKfind();
try {
  for (const word of ["영화", "사과"]) {
    for (const form of ["NFC", "NFD"]) {
      const noun = word.normalize(form);
      const text = ("😀" + word + " 를 봤다. " + word + " 를 봤다.").normalize(
        form,
      );
      const result = await engine.search(text, "n:" + word, {
        scope: "raw",
        fuzzy: true,
        details: true,
      });
      const groups = matchOccurrences(result.matches);
      const opts = { scope: "raw", maxPendingMatches: 2 };
      const expected = groups.map((g) => ({
        primary: result.matches[g.primaryIndex],
        alternatives: g.alternativeIndices.map((i) => result.matches[i]),
      }));
      const matcher = await engine.compile("n:" + word, { fuzzy: true });
      const worker = await compileAsync("n:" + word, { fuzzy: true });
      try {
        const sync = [],
          received = [];
        assert.equal(
          visitOccurrences(
            matcher,
            text,
            (v) => {
              sync.push(v);
            },
            opts,
          ).enumeration,
          "complete",
        );
        assert.deepEqual(sync, expected);
        const report = await worker.visitOccurrencesAsync(
          text,
          async (v) => {
            received.push(v);
          },
          { ...opts, occurrenceLimit: 1 },
          { batchSize: 1 },
        );
        assert.equal(report.progress.enumeration, "limited");
        assert.equal(report.consumed, 1);
        assert.deepEqual(received, expected.slice(0, 1));
        assert.throws(
          () =>
            visitOccurrences(
              matcher,
              text,
              () => assert.fail("incomplete group"),
              { ...opts, maxPendingMatches: 1 },
            ),
          /maxPendingMatches exceeded/,
        );
      } finally {
        matcher.free();
        worker.free();
      }
      assert.deepEqual(groups, [
        { primaryIndex: 0, alternativeIndices: [1] },
        { primaryIndex: 2, alternativeIndices: [3] },
      ]);
      for (const { primaryIndex, alternativeIndices } of groups) {
        const primary = result.matches[primaryIndex];
        const alternative = result.matches[alternativeIndices[0]];
        assert.equal(text.slice(primary.start, primary.end), noun);
        assert.equal(
          text.slice(alternative.start, alternative.end),
          noun + " " + "를".normalize(form),
        );
        assert.deepEqual(alternative.recoveries[0].sourceEdits, [
          { start: primary.end, end: primary.end + 1 },
        ]);
      }
      const [first, second] = result.matches;
      assert.deepEqual(matchOccurrences([second, first]), [
        { primaryIndex: 1, alternativeIndices: [0] },
      ]);
      for (const change of [
        { queryAtomIndices: [1] },
        { atoms: [{ ...second.atoms[0], origins: undefined }] },
        {
          atoms: [
            { ...second.atoms[0], coreFragments: [{ start: 2, end: 3 }] },
          ],
        },
      ]) {
        assert.equal(
          matchOccurrences([first, { ...second, ...change }]).length,
          2,
        );
      }
    }
  }
} finally {
  engine.free();
}
