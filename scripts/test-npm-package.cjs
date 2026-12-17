const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");

const [modulePath, declarationPath, componentPath, enrichedPath] =
  process.argv.slice(2);
if (!modulePath || !declarationPath || !componentPath || !enrichedPath) {
  throw new Error(
    "usage: test-npm-package.cjs MODULE_PATH DECLARATION_PATH COMPONENT_PATH ENRICHED_PATH",
  );
}

const { Kfind, structuredRegions } = require(path.resolve(modulePath));
const engine = new Kfind();
assert.equal(engine.fullPosLoaded, false);
assert.equal(engine.enrichedPredicatesLoaded, false);
assert.equal(engine.componentResourceLoaded, false);

const matcher = engine.compile("걷다");
const text = "😀 길을 걸어 갔다.";
const matches = matcher.findAll(text);

assert.equal(matches.length, 1);
assert.equal(matches[0].atoms[0].origins[0].finePos, "verb");
assert.equal(text.slice(matches[0].start, matches[0].end), "걸어");
assert.deepEqual(matches[0].atoms[0].origins[0].rulePath, [
  "lexical.d-to-l",
  "ending.aoeo",
]);
assert.deepEqual(matcher.findAllLimit(text, 1), matches);
assert.throws(
  () => matcher.findAllLimit(text, 0),
  /match count exceeds limit 0/,
);
assert.throws(() => matcher.findAllLimit(text, -1), /maxMatches must be/);
assert.deepEqual(matcher.findAt(text, 0), matches[0]);
assert.deepEqual(matcher.findAt(text, 3), matches[0]);
assert.throws(() => matcher.findAt(text, 1), /surrogate pair/);
assert.equal(matcher.findAt(text, text.length), null);
assert.deepEqual(matcher.findAllWithDiagnostics(text), {
  matches,
  structuralVerificationIncomplete: false,
});

const formattedMatcher = engine.compile("v:검증하다");
const formatted = "😀 검증**했다**";
const [formattedMatch] = formattedMatcher.findAllStructured(
  formatted,
  "markdown",
).matches;
assert.deepEqual(formattedMatch.atoms[0].tokenFragments, [
  { start: 3, end: 5 },
  { start: 7, end: 9 },
]);
assert.deepEqual(
  formattedMatch.fragments,
  formattedMatch.atoms[0].tokenFragments,
);
assert.deepEqual(structuredRegions(formatted, "markdown"), [
  {
    text: "😀 검증했다",
    mappings: [
      {
        logical: { start: 0, end: 5 },
        source: { start: 0, end: 5 },
        verbatim: true,
      },
      {
        logical: { start: 5, end: 7 },
        source: { start: 7, end: 9 },
        verbatim: true,
      },
    ],
  },
]);
assert.throws(
  () => formattedMatcher.findAllStructured(formatted, "markdown", 0),
  /match count exceeds limit 0/,
);
formattedMatcher.free();

const literal = engine.compile("걸어", { literal: true });
assert.equal(literal.findAll("다시 걸어 보자.").length, 1);

const disjunction = engine.compile("lit:alpha|lit:beta");
assert.deepEqual(
  disjunction.findAll("beta then alpha").map(({ start, end }) => [start, end]),
  [
    [0, 4],
    [10, 15],
  ],
);
const grouped = engine.compile("(lit:alpha | lit:beta) lit:gamma", {
  maxGap: 1,
});
const groupedMatches = grouped.findAll("beta gamma");
const candidatePlan = grouped.candidatePlan();
assert.equal(candidatePlan.version, 1);
assert.ok(candidatePlan.root < candidatePlan.nodes.length);
function accepts(plan, body) {
  const values = [];
  for (const node of plan.nodes) {
    switch (node.kind) {
      case "all":
        values.push(true);
        break;
      case "none":
        values.push(false);
        break;
      case "contains":
        values.push(body.includes(node.text));
        break;
      case "and":
      case "or": {
        assert.ok(node.children.every((child) => child < values.length));
        const terms = node.children.map((child) => values[child]);
        values.push(
          node.kind === "and" ? terms.every(Boolean) : terms.some(Boolean),
        );
        break;
      }
      default:
        assert.fail(`unknown candidate node ${node.kind}`);
    }
  }
  return values[plan.root];
}
assert.equal(accepts(candidatePlan, "beta gamma"), true);
assert.equal(accepts(candidatePlan, "alpha gamma"), true);
assert.equal(accepts(candidatePlan, "gamma beta"), true);
assert.deepEqual(grouped.findAll("gamma beta"), []);
assert.equal(accepts(candidatePlan, "beta delta"), false);
const canonical = engine.compile("lit:가", {
  boundary: "any",
  normalization: "canonical",
});
for (const body of ["😀 가", "😀 가"]) {
  assert.ok(accepts(canonical.candidatePlan(), body));
  const [hit] = canonical.findAll(body);
  assert.equal(hit.start, 3);
  assert.equal(body.slice(hit.start, hit.end), body.slice(3));
}
canonical.free();
assert.equal(groupedMatches.length, 1);
assert.deepEqual(groupedMatches[0].queryAtomIndices, [1, 2]);
assert.deepEqual(grouped.findAllLimit("beta gamma", 1), groupedMatches);
assert.deepEqual(grouped.findAt("beta gamma", 0), groupedMatches[0]);
assert.deepEqual(
  grouped.findAllWithDiagnostics("beta gamma").matches,
  groupedMatches,
);
assert.throws(
  () => engine.compile("(lit:alpha | )"),
  /invalid `\|` operand or parenthesis/,
);

assert.throws(() => engine.compile("", {}), /failed to compile query/);
assert.throws(
  () => engine.compile("걷다", { expand: "inflection", literal: true }),
  /literal conflicts with --expand/,
);
assert.throws(() => engine.compile("걷다", { unknown: true }), /unknown field/);
assert.throws(
  () => engine.compile("권한"),
  /component resource is required for this smart query/,
);

function broadSpans(query) {
  const prepared = engine.compile(query, { boundary: "any" });
  try {
    const text = "봐줬다. 봐 줬다. 없는 과일은 없다.";
    return {
      plan: prepared.candidatePlan(),
      spans: prepared.findAll(text).map(({ start, end }) => [start, end]),
    };
  } finally {
    prepared.free();
  }
}
const simple = broadSpans("없다");
const auxiliary = broadSpans("보다");
assert.deepEqual(simple.spans, [
  [11, 13],
  [18, 20],
]);
assert.deepEqual(auxiliary.spans, [
  [0, 1],
  [5, 6],
]);
assert.equal(engine.componentResourceLoaded, false);
const componentResource = fs.readFileSync(componentPath);
// Reject a damaged schema and body even when no profile digest is requested.
const retry = new Kfind();
for (const [index, diagnostic] of [
  [8, /schema/],
  [componentResource.length - 1, /digest mismatch/],
]) {
  const damaged = Buffer.from(componentResource);
  damaged[index] ^= 1;
  assert.throws(
    () => retry.installSearchResource("component", damaged),
    diagnostic,
  );
  assert.equal(retry.componentResourceLoaded, false);
}
retry.installSearchResource("component", componentResource);
assert.equal(retry.componentResourceLoaded, true);
retry.free();
const enrichedPredicates = fs.readFileSync(enrichedPath, "utf8");
engine.loadComponentResource(componentResource);
assert.equal(engine.componentResourceLoaded, true);
assert.deepEqual(broadSpans("없다"), simple);
assert.deepEqual(broadSpans("보다"), {
  plan: auxiliary.plan,
  spans: [
    [0, 3],
    [5, 6],
  ],
});

const fused = engine.compile("이다", { boundary: "any" });
assert.deepEqual(fused.candidatePlan().nodes, [{ kind: "all" }]);
const fusedBody = "😀 의사야.";
assert.ok(
  fused
    .findAll(fusedBody)
    .some((hit) => fusedBody.slice(hit.start, hit.end) === "의사야"),
);
fused.free();

assert.throws(() => new Kfind(new Uint8Array([0])), /failed to initialize/);
assert.throws(
  () => Kfind.withFullPos(new Uint8Array([0])),
  /failed to initialize/,
);
assert.throws(
  () => engine.loadComponentResource(new Uint8Array([0])),
  /failed to initialize/,
);
// Change a byte near the end of the payload so that its digest must include later batches.
const corruptedComponent = Buffer.from(componentResource);
const sectionLengthsOffset = 92;
const sectionDataOffset = 212;
const indexLength = Number(
  corruptedComponent.readBigUInt64LE(sectionLengthsOffset),
);
const payloadLength = Number(
  corruptedComponent.readBigUInt64LE(sectionLengthsOffset + 8),
);
corruptedComponent[sectionDataOffset + indexLength + payloadLength - 1] ^= 1;
assert.throws(
  () => engine.loadComponentResource(corruptedComponent),
  /section digest mismatch/,
);
assert.equal(engine.componentResourceLoaded, true);

assert.throws(
  () => Kfind.withResources({ unknown: true }),
  /invalid kfind resources: unknown field/,
);
assert.throws(
  () => Kfind.withResources({ component: "not bytes" }),
  /component.*Uint8Array/,
);
assert.throws(
  () => Kfind.withResources({ enrichedPredicates: new Uint8Array() }),
  /enrichedPredicates.*string/,
);
assert.throws(
  () => Kfind.withResources({ fullPos: new Uint8Array([0]) }),
  /failed to initialize/,
);
assert.throws(
  () =>
    Kfind.withResources({ enrichedPredicates: "lemma\tpos\ninvalid\tVV\n" }),
  /failed to initialize/,
);

const enriched = Kfind.withResources({ enrichedPredicates });
assert.equal(enriched.fullPosLoaded, false);
assert.equal(enriched.enrichedPredicatesLoaded, true);
assert.equal(enriched.componentResourceLoaded, false);
const enrichedMatch = enriched.compile("가깝다", { boundary: "any" });
assert.equal(enrichedMatch.findAll("더 가까워졌다").length, 1);
enrichedMatch.free();
enriched.free();

const bundled = Kfind.withResources({
  enrichedPredicates,
  component: componentResource,
});
assert.equal(bundled.enrichedPredicatesLoaded, true);
assert.equal(bundled.componentResourceLoaded, true);
for (const precise of [false, true]) {
  for (const fuzzy of [{ fuzzy: true }, { fuzzyRecall: true }]) {
    for (const [query, source, expected] of [
      ["n:일보", "일본에 일본의 일본에서 일보를", ["일보를"]],
      ["영화와", "영화과 학생", []],
      ["n:회화와", "회화과 학생", []],
      ["n:사과와", "사과과 나란히", ["사과과"]],
      ["n:신발", "신팔을 만났다", fuzzy.fuzzyRecall ? ["신팔을"] : []],
      ["n:영화", "영화 를 봤다", ["영화", "영화 를"]],
      ["n:액션 n:애니메이션", "액션 애니메이션 보다도 못한", ["액션 애니메이션 보다도"]],
      ["n:일본", "일본에", ["일본에"]],
      ["n:학교", "문학 교사와 학 교", ["학 교"]],
      ["v:가다", "숙소가 되네요", []],
      ["n:사용", "다양한 수학적 속성", []],
      ["n:최고", "최고의 명작이 되고", ["최고의"]],
      ["n:아버지", "아파지하고", ["아파지하고"]],
    ]) {
      const matcher = bundled.compileSearch(query, {
        ...fuzzy, precise, derived: query === "n:사용",
      });
      try {
        for (const form of ["NFC", "NFD"]) {
          const text = source.normalize(form);
          const result = matcher.search(text, { scope: "raw", details: true });
          assert.deepEqual(
            result.matches.map(m => [m.start, m.end]),
            expected.map(word => {
              const s = word.normalize(form);
              const start = text.lastIndexOf(s);
              return [start, start + s.length];
            }),
            query + " " + form,
          );
        }
      } finally {
        matcher.free();
      }
    }
  }
  for (const noun of ["라벨", "학생"]) {
    const extended = bundled.compileSearch("n:" + noun, { fuzzy: true, precise });
    try {
      for (const form of ["NFC", "NFD"]) {
        const token = (noun + "이다다").normalize(form);
        const result = extended.search("😀 " + token + ".", { scope: "raw", details: true });
        assert.deepEqual(result.matches.map(m => [m.start, m.end]), [[3, 3 + noun.normalize(form).length]]);
        const [edit] = result.matches[0].recoveries;
        assert.equal(edit.observed, token);
        assert.equal(edit.corrected, noun + "이다");
        assert.deepEqual(edit.sourceEdits.map(e => [e.start, e.end]),
          [[3 + (noun + "이").normalize(form).length, 3 + token.length]]);
      }
      for (const ending of ["이다", "인", "이고"]) {
        const result = extended.search(noun + ending, { scope: "raw", details: true });
        assert.deepEqual(result.matches.map(m => [m.start, m.end, !!m.recovered]), [[0, noun.length, false]]);
      }
    } finally {
      extended.free();
    }
  }
  for (const [query, word] of [
    ["n:가을", "가울에는"],
    ["n:피로", "피료를"],
    ["v:만들다", "만둘습니다"],
    ["v:흔들다", "흔둘습니다"],
    ["adj:덥다", "덥었습니다"],
    ["adj:쉽다", "쉽었습니다"],
    ["v:돕다", "돕았습니다"],
    ["v:살다", "살습니다"],
    ["n:신발", "신팔을"],
    ["n:파티", "파타를"],
    ["adv:그래서", "그레서"],
  ]) {
    const extended = bundled.compileSearch(query, { fuzzyRecall: true, precise });
    try {
      for (const form of ["NFC", "NFD"]) {
        const token = word.normalize(form);
        const source = "😀 " + token + ".";
        const result = extended.search(source, { scope: "raw", details: true });
        assert.deepEqual(
          result.matches.map(({ start, end, recovered }) => [start, end, recovered]),
          [[3, 3 + token.length, true]],
          query + " " + form,
        );
      }
    } finally {
      extended.free();
    }
  }
}
bundled.free();

const componentMatch = engine.compile("권한");
assert.equal(componentMatch.findAll("사용자권한").length, 1);
componentMatch.free();
const sourceComponent = engine.compile("학교");
assert.equal(sourceComponent.findAll("대학교").length, 1);
sourceComponent.free();

const preloaded = new Kfind(componentResource);
assert.equal(preloaded.componentResourceLoaded, true);
preloaded.free();

const declarations = fs.readFileSync(declarationPath, "utf8");
assert.match(declarations, /interface CompileOptions/);
assert.match(declarations, /interface ResourceBundle/);
assert.match(
  declarations,
  /constructor\(component_resource\?: Uint8Array \| null\)/,
);
assert.match(
  declarations,
  /withFullPos\(full_pos: Uint8Array, component_resource\?: Uint8Array \| null\)/,
);
assert.match(declarations, /withResources\(resources: ResourceBundle\): Kfind/);
assert.match(
  declarations,
  /loadComponentResource\(component_resource: Uint8Array\): void/,
);
assert.match(declarations, /readonly componentResourceLoaded: boolean/);
assert.match(declarations, /readonly enrichedPredicatesLoaded: boolean/);
assert.match(
  declarations,
  /compile\(query: string, options\?: CompileOptions\): Matcher/,
);
assert.match(declarations, /findAll\(text: string\): readonly Match\[\]/);
assert.match(declarations, /candidatePlan\(\): CandidatePlan/);
assert.match(
  declarations,
  /findAllLimit\(text: string, max_matches: number\): readonly Match\[\]/,
);
assert.match(
  declarations,
  /findAt\(text: string, offset: number\): Match \| null/,
);
assert.match(
  declarations,
  /findAllWithDiagnostics\(text: string\): SearchResult/,
);

const sessionText = [
  "😀 길을 걸었다.\r\n",
  "길을 걸어 갔다.\n".normalize("NFD"),
  "걸을락\n말락 했다.\n\n",
  "검증**했다**.\n\n// 길을 걸었다.\n",
  "길을 걸엇다. 다시 걸었다.",
].join("");
for (const [query, policy] of [
  ["v:걷다", {}],
  ["v:걷다", { mode: "exact" }],
  ["v:걷다", { mode: "broad" }],
  ["걸었다", { mode: "literal" }],
  ["n:검증", { derived: true }],
  ["(n:길|n:산) v:걷다", {}],
  ["v:걷다", { fuzzy: true }],
  ["v:걷다", { precise: true }],
  ["v:걷다", { fuzzy: true, precise: true }],
]) {
  const prepared = engine.compileSearch(query, policy);
  for (const scope of ["raw", "auto", "text", "comments"]) {
    const options = { scope, details: true };
    const expected = prepared.search(sessionText, options);
    for (let split = 0; split <= sessionText.length; split++) {
      if (sessionText.codePointAt(split - 1) > 0xffff) continue;
      const session = prepared.session(4096, options);
      const matches = [];
      function collect(match, surface, line, column) {
        const prefix = sessionText.slice(0, match.start);
        assert.equal(surface, sessionText.slice(match.start, match.end));
        assert.equal(line, prefix.split("\n").length);
        assert.equal(column, prefix.length - prefix.lastIndexOf("\n"));
        matches.push(match);
      }
      try {
        session.push(sessionText.slice(0, split), false, collect);
        const progress = session.push(sessionText.slice(split), true, collect);
        assert.deepEqual({ matches, progress }, expected);
      } catch (error) {
        console.error({ query, policy, scope, split });
        throw error;
      } finally {
        session.free();
      }
    }
  }
  prepared.free();
}

// Discarding earlier lines must not turn the last line of an Auto document
// into a standalone input. Raw and presentation phrases can overlap.
for (const fuzzy of [false, true]) {
  const phrase = engine.compileSearch("(길|산) 걷다", { fuzzy });
  const options = { scope: "auto", details: true };
  const tail = "산을 걸엇다. 길을 걸었다.";
  for (const prefix of ["", "앞 문장.\n\n", "// 주석.\r\n\r\n"]) {
    const session = phrase.session(4096, options);
    const hits = [];
    const collect = (m) => hits.push(m);
    try {
      session.push(prefix, false, collect);
      const progress = session.push(tail, true, collect);
      assert.deepEqual(
        { matches: hits, progress },
        phrase.search(prefix + tail, options),
      );
      const spans = hits.map((m) => [
        m.start - prefix.length,
        m.end - prefix.length,
      ]);
      const expected = [[0, 14]];
      if (prefix) {
        if (fuzzy) expected.unshift([0, 6]);
        expected.push([8, 14]);
      }
      assert.deepEqual(spans, expected);
    } finally {
      session.free();
    }
  }
  phrase.free();
}

// Identical analysis indices on different routes still denote different lemmas.
const mixed = engine.compileSearch("(v:걷다|v:먹다)", {
  fuzzy: true,
  precise: true,
});
const outputOptions = { scope: "auto", details: true };
const mixedSession = mixed.session(4096, outputOptions);
try {
  const text = "걸었다. 걸었다. 먹었다. 먹었다. 걸엇다. **걸었다**.";
  const matches = [];
  const progress = mixedSession.pushOutput(
    text,
    true,
    (hit) => {
      matches.push(hit);
    },
    true,
  );
  assert.deepEqual({ matches, progress }, mixed.search(text, outputOptions));
  assert.ok(
    matches.some((hit) =>
      hit.atoms[0].origins.some((origin) => origin.lemma === "먹다"),
    ),
  );
} finally {
  mixedSession.free();
  mixed.free();
}

// An exception closes only the session that delivered the failing callback.
const concurrent = engine.compileSearch("v:걷다", {});
const rawSession = () => concurrent.session(4096, { scope: "raw" });
const interrupted = rawSession();
const continuing = rawSession();
try {
  const failure = new Error("consumer stopped");
  const hits = [];
  continuing.push("😀 걸", false, (hit) => hits.push(hit));
  assert.throws(
    () =>
      interrupted.push("걸었다.", true, () => {
        throw failure;
      }),
    (error) => error === failure,
  );
  assert.throws(() => interrupted.push("", true, () => {}), /closed/);
  continuing.push("었다.", true, (hit) => hits.push(hit));
  assert.deepEqual(
    hits.map(({ start, end }) => [start, end]),
    [[3, 6]],
  );
  assert.throws(() => continuing.push("", true, () => {}), /closed/);
} finally {
  continuing.free();
  interrupted.free();
  concurrent.free();
}

require("./test-session-references.cjs")(engine);

// A late reference resolves a split predicate. The definition inside the
// fenced block must stay invisible, including when the fence spans chunks.
const replayMatcher = engine.compileSearch("걷다", {});
const replayOptions = { scope: "text", details: true };
const replaySession = replayMatcher.session(24 * 1024 * 1024, replayOptions);
try {
  const first = "[걸][id]었다. [걸][hidden]었다.\n\n";
  const plain = ("a".repeat(1022) + "\n\n").repeat(64);
  const prefix = first + plain.repeat(256);
  const suffix = "```\n[hidden]: /ignore\n```\n\n[id]: /ok\n\n😀 걸었다.";
  const hits = [];
  function collect(match, surface, line, column) {
    hits.push([match.start, match.end, surface, line, column]);
  }
  replaySession.push(prefix, false, collect);
  assert.deepEqual(hits, []);
  assert.equal(replaySession.takeReplayPrefix(), prefix);
  assert.throws(
    () => replaySession.push("", false, collect),
    /finish reference scan/,
  );
  for (const scan of [true, false]) {
    const feed = (text, eof) =>
      scan
        ? replaySession.scanReferences(text, eof)
        : replaySession.push(text, eof, collect);
    feed(first, false);
    for (let i = 0; i < 256; i++) feed(plain, false);
    feed(suffix.slice(0, 4), false);
    const progress = feed(suffix.slice(4), true);
    if (!scan) assert.equal(progress.verification, "complete");
  }
  const last = prefix.length + suffix.indexOf("걸었다");
  assert.deepEqual(hits, [
    [1, 9, "걸][id]었다", 1, 2],
    [last, last + 3, "걸었다", 2 + 256 * 64 * 2 + 6 + 1, 4],
  ]);
} finally {
  replaySession.free();
  replayMatcher.free();
}

literal.free();
matcher.free();
engine.free();
