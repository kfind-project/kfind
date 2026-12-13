const assert = require("node:assert/strict");

module.exports = function testReferences(engine) {
  const matcher = engine.compileSearch("v:걷다", {});
  const definition = "[권한]: /documentation\n\n";
  const body = "일반적인 문서 내용입니다.\n\n";
  const link = "[걸][권한]었다.\n\n";
  const block = ("a".repeat(1022) + "\n\n").repeat(32);
  try {
    for (const scope of ["auto", "text"]) {
      const options = { scope, details: true, extension: "md" };
      function check(chunks, workspace, replay) {
        const source = chunks.join("");
        const expected = matcher.search(source, options);
        const session = matcher.session(workspace, options);
        const matches = [];
        const collect = (hit) => matches.push(hit);
        let progress;
        let saved;
        try {
          for (const chunk of chunks) {
            if (saved) {
              saved.push(chunk);
            } else {
              session.push(chunk, false, collect);
              const prefix = session.takeReplayPrefix();
              if (prefix !== undefined) saved = [prefix];
            }
          }
          assert.equal(Boolean(saved), replay);
          if (saved) {
            for (const chunk of saved) session.scanReferences(chunk, false);
            session.scanReferences("", true);
            for (const chunk of saved) session.push(chunk, false, collect);
          }
          progress = session.push("", true, collect);
          assert.deepEqual({ matches, progress }, expected);
          assert.throws(() => session.scanReferences("", true), /closed/);
        } finally {
          session.free();
        }
      }
      for (const chunks of [
        [definition + body, link],
        [definition.slice(0, 2), definition.slice(2) + body, link.slice(0, 5), link.slice(5)],
        [link, body, definition],
        [definition + body, "[권한]: /duplicate\n\n", link],
        ["```\n" + definition + "```\n\n" + body, link],
      ]) check(chunks, 128 * 1024, false);
      const large = [definition + body, link, ...Array(513).fill(block)];
      for (const kib of [128, 1024, 4096, 16384, 65536, 262144]) {
        check(large, kib * 1024, true);
      }
    }
  } finally {
    matcher.free();
  }
};
