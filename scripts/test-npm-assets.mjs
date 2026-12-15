import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { createReadStream } from "node:fs";
import { cp, mkdir, mkdtemp, readFile, rm, stat } from "node:fs/promises";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

import * as kfind from "@kfind/kfind";

const { createKfind } = kfind;
assert.deepEqual(Object.keys(kfind), [
  "compileAsync",
  "createAsyncKfind",
  "createKfind",
  "matchOccurrences",
  "mongoSearch",
  "mongoSearchAsync",
  "mysqlSearch",
  "mysqlSearchAsync",
  "postgresSearch",
  "postgresSearchAsync",
  "visitOccurrences",
]);
assert.deepEqual(kfind.matchOccurrences([]), []);
const pool = await kfind.createAsyncKfind({
  workers: 1,
  maxPendingRequests: 1,
  maxPendingBytes: 64,
});
try {
  for (const query of ["API", "SDK"]) {
    const matcher = await pool.compile(query, { mode: "literal" });
    try {
      const result = await matcher.visitMatchesAsync(query, () => {});
      assert.equal(result.consumed, 1);
    } finally {
      matcher.free();
    }
  }
} finally {
  await pool.free();
}
const worker = await kfind.compileAsync("API", { mode: "literal" });
try {
  const result = await worker.visitMatchesAsync("API API", async () => {}, { scope: "raw" });
  assert.equal(result.consumed, 2);
  const search = await kfind.postgresSearchAsync(worker, ["body"]);
  const budget = search.withPolicy({allowFullScan:false, maxCandidateBytes:7});
  const checked = await budget([{body:"🙂"},{body:"API"},{body:"가"}], 2, row => row.body, () => true);
  assert.equal(checked.reason,"candidate-bytes");
  assert.equal(checked.bytes,7);
  assert.equal(checked.candidates,2);
  assert.equal(checked.lastVerified,"API");
  const page = await search.visitMatchesAsync([{body:"API API"}], 2, async () => {});
  assert.equal(page.consumed, 2);
  assert.equal(page.reason, "exhausted");
} finally {
  worker.free();
}

import {
  componentResourceFileUrl,
  enrichedPredicatesFileUrl,
  fullPosFileUrl,
  predicateFramesFileUrl,
} from "@kfind/kfind/assets";

const componentResourcePath = "/morphology-component-compact.kfc";
const enrichedSourcePath = process.argv[2];
const componentChecksumPath = process.argv[3];
const fullPosChecksumPath = process.argv[4];
assert(
  enrichedSourcePath && componentChecksumPath && fullPosChecksumPath,
  "usage: test-npm-assets.mjs ENRICHED_SOURCE COMPONENT_CHECKSUM FULL_POS_CHECKSUM",
);

assert.equal(componentResourceFileUrl.protocol, "file:");
assert.equal(enrichedPredicatesFileUrl.protocol, "file:");
assert.equal(fullPosFileUrl.protocol, "file:");

const isolated = await mkdtemp(join(tmpdir(), "kfind-lazy-assets-"));
try {
  const installed = new URL("../", componentResourceFileUrl);
  for (const name of ["package.json", "node.js", "search.js", "assets.js", "node", "bin"]) {
    await cp(new URL(name, installed), join(isolated, name), { recursive: true });
  }
  await mkdir(join(isolated, "generated"));
  await cp(new URL("generated/kfind_bg.wasm", installed), join(isolated, "generated", "kfind_bg.wasm"));
  const assets = join(isolated, "assets");
  await mkdir(assets);
  const { createKfind: createIsolatedEngine } = await import(pathToFileURL(join(isolated, "node.js")));
  const minimal=await createIsolatedEngine({resourceProfile:"minimal"});
  try {
    assert.equal((await minimal.search("API","API",{mode:"literal"})).matches.length,1);
    assert.deepEqual(minimal.resourceStatus(),{profile:"minimal",installed:[]});
  }finally{minimal.free();}
  const lazy = await createIsolatedEngine();
  try {
    const literal = await lazy.search("🙂 **사용자**", "**사용자**", { mode: "literal" });
    assert.equal(literal.matches.length, 1);
    const matcher = await lazy.compile("a_b", { mode: "literal" });
    try {
      const mysql = kfind.mysqlSearch(matcher, ["title", "body"], 1, { scope: "raw" });
      assert.deepEqual(mysql.parameters, ["%a!_b%", "%a!_b%"]);
      const mongo = kfind.mongoSearch(matcher, ["sections.body"], { scope: "raw" });
      assert.deepEqual(mongo.filter, { "sections.body": { $regex: "a_b" } });
      const locations = [];
      await mongo.visitMatches([{ sections: [{ body: "a_" }, { body: "b" }, { body: "a_b" }] }], 1,
        (_, path) => { locations.push(path); });
      assert.deepEqual(locations, ["sections.2.body"]);
      const search = kfind.postgresSearch(matcher, ["body"], 1);
      assert.match(search.sql, /LIKE \$2 /);
      assert.deepEqual(search.parameters, ["%a!_b%"]);
      const rows = [{ body: "axb" }, { body: "a_b a_b" }, { body: "a_b" }];
      const full = kfind.postgresSearch(matcher, ["body"], 65535);
      assert.throws(() => full.withPolicy({ allowFullScan: false }), /parameter budget/);
      assert.equal(search.candidates.effective, "restricted");
      const limited = search.withPolicy({ maxCandidateDocuments: 2, maxCandidateBytes: 10 });
      const result = await limited(rows, 2, row => row.body, () => true);
      assert.equal(result.reason, "candidate-documents");
      assert.equal(result.lastVerified, "a_b a_b");
      assert.equal(result.candidates, 2);
      assert.equal(result.documents, 1);
      assert.equal(result.bytes, 10);
      assert.equal((await limited(rows.slice(2), 1, row => row.body, () => true)).reason, "candidate-documents");
      const spans = [];
      const page = await search.page(rows, 1, (_, hits) => {
        spans.push(...hits[0].result.matches.map(({ start, end }) => [start, end]));
      });
      assert.deepEqual(spans, [
        [0, 3],
        [4, 7],
      ]);
      assert.equal(page.exhausted, false);
    } finally {
      matcher.free();
    }
    await assert.rejects(lazy.compile("v:걷다", { mode: "exact" }), { code: "ENOENT" });
    await cp(fullPosFileUrl, join(assets, "full-pos.bin"));
    await cp(enrichedPredicatesFileUrl, join(assets, "predicates.enriched.tsv"));
    assert.equal((await lazy.search("길을 걸었다.", "v:걷다", { mode: "exact" })).matches.length, 1);
    await assert.rejects(lazy.compile("adv:매우"), { code: "ENOENT" });
    assert.equal((await lazy.search("config=npm", "lit:npm", { mode: "broad" })).matches.length, 1);
    const broad = { mode: "broad" };
    const optionalQuery = "pro:우리";
    const optionalSource = "울 아이가 먼저 나왔어요. 울 것 같다. 울타리를 고쳤다.";
    await assert.rejects(lazy.compile(optionalQuery, broad), { code: "ENOENT" });
    await assert.rejects(lazy.compile("안내소", { fuzzy: true }), { code: "ENOENT" });
    await assert.rejects(
      lazy.compile("v:걷다", { mode: "broad", fuzzy: true }),
      { name: "UnsupportedSearchOptions" },
    );
    const component = join(assets, "morphology-component-compact.kfc");
    await cp(componentResourceFileUrl, component);
    const cold = await lazy.search(optionalSource, optionalQuery, broad);
    assert.deepEqual(cold.matches.map(({ start, end }) => optionalSource.slice(start, end)), ["울"]);
    const afterAnotherQuery = await createIsolatedEngine();
    try {
      assert.equal((await afterAnotherQuery.search("매우 빠르다.", "adv:매우")).matches.length, 1);
      const prepared = await afterAnotherQuery.compile(optionalQuery, broad);
      try {
        assert.deepEqual(prepared.search(optionalSource), cold);
        assert.deepEqual(prepared.search(optionalSource), cold);
      } finally {
        prepared.free();
      }
      assert.deepEqual(await afterAnotherQuery.search(optionalSource, optionalQuery, broad), cold);
    } finally {
      afterAnotherQuery.free();
    }
    const precise = { precise: true };
    await assert.rejects(lazy.compile("v:검증하다", precise), { code: "ENOENT" });
    const frames = join(assets, "krdict.kfpf");
    await cp(predicateFramesFileUrl, frames);
    const checked = await lazy.search("검증했다.", "v:검증하다", precise);
    assert.equal(checked.matches.length, 1);
    assert.equal(checked.progress.precisionProfile, "syntax-and-frames");
    const preciseMatcher = await lazy.compile("v:검증하다", precise);
    try {
      const raw = preciseMatcher.candidatePlan({ scope: "raw" });
      assert.ok(raw.nodes.some(({ kind }) => kind === "contains"));
      assert.deepEqual(preciseMatcher.candidatePlan().nodes, [{ kind: "all" }]);
    } finally {
      preciseMatcher.free();
    }
    await rm(component);
    await rm(frames);
    assert.deepEqual(await lazy.search("검증했다.", "v:검증하다", precise), checked);
  } finally {
    lazy.free();
  }
} finally {
  await rm(isolated, { recursive: true, force: true });
}

const engine = await createKfind();
try {
  const phrase = "평가가 마감되었다.";
  const relationQuery = "n:평가 v:마감되다";
  const links = [[0, 1, "subject"]];
  const confirmed = await engine.search(phrase, relationQuery, {
    scope: "raw", relations: { links },
  });
  assert.deepEqual(confirmed.matches.map(hit => [
    hit.start, hit.end, hit.relationConfirmed, hit.relationUncertainty,
  ]), [[0, 9, true, undefined]]);
  assert.equal(confirmed.progress.verification, "complete");
  // One step deliberately exhausts verification before a relation can be confirmed.
  const limited = await engine.search(phrase, relationQuery, {
    scope: "raw", relations: { links, steps: 1 },
  });
  assert.deepEqual(limited.matches, []);
  assert.equal(limited.progress.verification, "verification-limit");
  assert.equal(limited.progress.enumeration, "stopped");

  const source = "🙂 사용자의 입력을 검증했다.";
  const query = "n:사용자 v:검증하다";
  const matcher = await engine.compile(query);
  try {
    const rawPlan = matcher.candidatePlan({ scope: "raw" });
    assert.equal(rawPlan.version, 1);
    assert.equal(rawPlan.nodes[rawPlan.root].kind, "and");
    assert.deepEqual(matcher.candidatePlan().nodes, [{ kind: "all" }]);

    const result = await engine.search(source, query, { limit: 1 });
    assert.deepEqual(result, matcher.search(source, { limit: 1 }));
    assert.equal(source.slice(result.matches[0].start, result.matches[0].end), "사용자의 입력을 검증했다");
    assert.deepEqual(result.progress, {
      enumeration: "limited", verification: "complete", presentationLimited: false,
    });

    const comment = "// 🙂 **사용자**의 입력을\n// 검증**했다**.";
    const comments = matcher.search(comment, { scope: "comments", extension: "ts" });
    assert.equal(comments.matches.length, 1);
    assert.equal(comments.matches[0].atoms[1].tokenFragments.length, 2);
  } finally {
    matcher.free();
  }
  await assert.rejects(engine.compile("검증", { mode: "literal", derived: true }), /literal search/);
  await assert.rejects(engine.compile("검증", { scope: "comments" }), /scope/);
  await assert.rejects(engine.search(source, query, { unknown: true }), /unknown/);
  assert.deepEqual(
    await engine.search(source, query, {
      mode: undefined, derived: undefined, fuzzy: undefined, precise: undefined,
      scope: undefined, extension: undefined, maxGap: undefined, limit: undefined,
    }),
    await engine.search(source, query),
  );
  const nfd = "걸었다".normalize("NFD");
  assert.equal((await engine.search(nfd, "v:걷다", { mode: "exact" })).matches[0].end, nfd.length);
  const recoverySource = "/// 답이 아니라면 고친다.\n\n/// 🙂 답이 아니**다면** 고친다.\n";
  const recovered = await engine.search(recoverySource, "adj:아니다", { fuzzy: true, precise: true, scope: "comments", extension: "rs" });
  assert.deepEqual(recovered.progress, {
    enumeration: "complete", verification: "complete", presentationLimited: false,
    precisionProfile: "syntax-and-frames",
  });
  assert.equal(recovered.matches.length, 2);
  assert.equal(recovered.matches[0].recovered, undefined);
  assert.equal(recovered.matches[1].recovered, true);
  assert.equal(recovered.matches[1].fragments.map(({ start, end }) => recoverySource.slice(start, end)).join(""), "아니다면");
  const recoveredDetails = (await engine.search(recoverySource, "adj:아니다 (v:고치다 | v:걷다)", {
    fuzzy: true, precise: true, scope: "comments", extension: "rs", details: true,
  })).matches[1];
  assert.equal(recovered.matches[1].recoveries, undefined);
  assert.equal(recovered.matches[1].atoms[0].origins, undefined);
  assert.equal(recoveredDetails.recoveries.length, 1);
  const [detail] = recoveredDetails.recoveries;
  assert.equal(detail.queryAtomIndex, 0);
  assert.equal(detail.observed, "아니다면");
  assert.equal(detail.corrected, "아니라면");
  assert.equal(detail.sourceEdits.map(({ start, end }) => recoverySource.slice(start, end)).join(""), "다");
  assert.equal(recoveredDetails.atoms[0].origins[0].pos, "adjective");
  const recoveryMatcher = await engine.compile("adj:아니다", { fuzzy: true, precise: true });
  try {
    const options = { scope: "comments", extension: "rs" };
    assert.deepEqual(recoveryMatcher.search(recoverySource, options), recovered);
    const limited = recoveryMatcher.search(recoverySource, { ...options, limit: 1 });
    assert.deepEqual(limited.matches, recovered.matches.slice(0, 1));
    assert.equal(limited.progress.enumeration, "limited");
    assert.deepEqual(recoveryMatcher.searchFirst(recoverySource, options), limited);
    const visited = [];
    const progress = recoveryMatcher.visitMatches(recoverySource, (match) => {
      visited.push(match);
    }, options);
    assert.deepEqual(visited, recovered.matches);
    assert.deepEqual(progress, recovered.progress);
    assert.deepEqual(recoveryMatcher.visitMatches(recoverySource, () => false, options), {
      enumeration: "stopped", verification: "complete", presentationLimited: false,
      precisionProfile: "syntax-and-frames",
    });
    const stopWithError = new Error("visitor stopped");
    let calls = 0;
    assert.throws(() => recoveryMatcher.visitMatches(recoverySource, () => {
      calls += 1;
      throw stopWithError;
    }, options), (error) => error === stopWithError);
    assert.equal(calls, 1);
    assert.equal(typeof recoveryMatcher.findAll, "undefined");
    assert.equal(typeof recoveryMatcher.findAllStructured, "undefined");
  } finally {
    recoveryMatcher.free();
  }
} finally {
  engine.free();
}
assert.equal(
  createHash("sha256").update(await readFile(fullPosFileUrl)).digest("hex"),
  (await readFile(fullPosChecksumPath, "utf8")).trim(),
);

const componentResourceStat = await stat(componentResourceFileUrl);
const componentChecksum = (await readFile(componentChecksumPath, "utf8")).trim();

assert.deepEqual(
  await readFile(enrichedPredicatesFileUrl),
  await readFile(enrichedSourcePath),
);

const server = createServer((request, response) => {
  if (request.url !== componentResourcePath) {
    response.writeHead(404).end();
    return;
  }

  response.writeHead(200, {
    "Content-Length": componentResourceStat.size,
    "Content-Type": "application/octet-stream",
    "X-Content-Type-Options": "nosniff",
  });

  const stream = createReadStream(componentResourceFileUrl);
  stream.on("error", (error) => {
    response.destroy(error);
  });
  stream.pipe(response);
});

await new Promise((resolve, reject) => {
  server.once("error", reject);
  server.listen(0, "127.0.0.1", resolve);
});

try {
  const address = server.address();
  assert(address !== null && typeof address !== "string");

  const response = await fetch(
    `http://127.0.0.1:${address.port}${componentResourcePath}`,
  );
  assert.equal(response.status, 200);
  assert.equal(
    response.headers.get("content-type"),
    "application/octet-stream",
  );
  assert.equal(
    Number(response.headers.get("content-length")),
    componentResourceStat.size,
  );

  let streamedBytes = 0;
  const streamedHash = createHash("sha256");
  assert(response.body !== null);
  for await (const chunk of response.body) {
    streamedBytes += chunk.byteLength;
    streamedHash.update(chunk);
  }
  assert.equal(streamedBytes, componentResourceStat.size);
  assert.equal(streamedHash.digest("hex"), componentChecksum);
} finally {
  await new Promise((resolve, reject) => {
    server.close((error) => {
      if (error === undefined) {
        resolve();
      } else {
        reject(error);
      }
    });
  });
}

console.log(
  `npm asset resolver streamed ${componentResourceStat.size} component bytes`,
);
