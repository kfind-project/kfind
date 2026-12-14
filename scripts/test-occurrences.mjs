import assert from "node:assert/strict";
import { createKfind, matchOccurrences } from "../packages/kfind/node.js";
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
