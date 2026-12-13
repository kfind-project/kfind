const assert = require("node:assert/strict");
const { spawn, spawnSync } = require("node:child_process");
const { once } = require("node:events");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");

const packageVersion = require("../packages/kfind/package.json").version;

const [cliPath] = process.argv.slice(2);
if (!cliPath) {
  throw new Error("usage: test-npm-cli.cjs CLI_PATH");
}

const fixtureDirectory = fs.mkdtempSync(path.join(os.tmpdir(), "kfind-npm-"));
const nestedDirectory = path.join(fixtureDirectory, "nested");
fs.mkdirSync(nestedDirectory);
fs.writeFileSync(
  path.join(fixtureDirectory, "input.txt"),
  "😀 길을 걸어 갔다.\n권한을 확인했다.\n",
);
fs.writeFileSync(path.join(nestedDirectory, "other.txt"), "걷지 않았다.\n");

function execute(arguments_, options = {}) {
  return spawnSync(process.execPath, [path.resolve(cliPath), ...arguments_], {
    encoding: "utf8",
    ...options,
  });
}

try {
  // Auto must replay an ASCII prefix before the first multibyte character.
  const prefix = "x\n".repeat(100_000);
  const spooled = execute(["--raw", "v:걷다"], { input: prefix + "걸었다." });
  assert.equal(spooled.status, 0, spooled.stderr);
  assert.equal(spooled.stdout, "<stdin>:100001:1:걸었다\n");
  // A missing temp directory must not be mistaken for an empty search.
  const absent = path.join(fixtureDirectory, "unavailable");
  const failedSpool = execute(["--raw", "v:걷다"], {
    input: prefix + "걸었다.",
    env: { ...process.env, TMPDIR: absent, TMP: absent, TEMP: absent },
  });
  assert.equal(failedSpool.status, 2, failedSpool.stderr);
  assert.match(failedSpool.stderr, /ENOENT/);
  assert.equal(failedSpool.stdout, "");

  const text = execute(["v:걷다", fixtureDirectory]);
  assert.equal(text.status, 0, text.stderr);
  assert.match(text.stdout, /input\.txt:1:7:걸어/);
  assert.match(text.stdout, /nested\/other\.txt:1:1:걷지/);

  const sibling = path.join(fixtureDirectory, "nested.txt");
  fs.writeFileSync(sibling, "걸었다.");
  try {
    const ordered = execute([
      "v:걷다",
      nestedDirectory,
      sibling,
      fixtureDirectory,
      fixtureDirectory,
    ]);
    assert.equal(ordered.status, 0, ordered.stderr);
    const paths = [
      sibling,
      path.join(fixtureDirectory, "input.txt"),
      path.join(nestedDirectory, "other.txt"),
    ].sort();
    assert.deepEqual(
      ordered.stdout
        .trimEnd()
        .split(/\r?\n/)
        .map((line) => line.replace(/:\d+:\d+:.*$/, "")),
      paths.map((file) => file.split(path.sep).join("/")),
    );
  } finally {
    fs.unlinkSync(sibling);
  }

  const missingSource = execute(
    [
      "--literal",
      "걸어",
      path.join(fixtureDirectory, "missing.txt"),
      path.join(fixtureDirectory, "input.txt"),
      "-",
    ],
    { input: "다시 걸어\n" },
  );
  assert.equal(missingSource.status, 2, missingSource.stderr);
  assert.match(missingSource.stderr, /missing\.txt/);
  assert.match(
    missingSource.stdout,
    /^<stdin>:1:4:걸어\r?\n.*input\.txt:1:7:걸어\r?\n$/,
  );

  const json = execute([
    "--json",
    "v:걷다",
    path.join(fixtureDirectory, "input.txt"),
  ]);
  assert.equal(json.status, 0, json.stderr);
  const match = JSON.parse(json.stdout.trim());
  assert.equal(match.surface, "걸어");
  assert.equal(match.line, 1);
  assert.equal(match.column, 7);
  assert.deepEqual(match.atoms[0].origins[0].rulePath, [
    "lexical.d-to-l",
    "ending.aoeo",
  ]);

  const positions = execute(["--literal", "--json", "걸어"], {
    input: "🙂걸어 걸어\r\n\r\n걸어\n🙂걸어",
  });
  assert.equal(positions.status, 0, positions.stderr);
  assert.deepEqual(
    positions.stdout
      .trim()
      .split("\n")
      .map((record) => {
        const { line, column } = JSON.parse(record);
        return [line, column];
      }),
    [
      [1, 3],
      [1, 6],
      [3, 1],
      [4, 3],
    ],
  );

  const component = execute([
    "--json",
    "권한",
    path.join(fixtureDirectory, "input.txt"),
  ]);
  assert.equal(component.status, 0, component.stderr);
  assert.equal(JSON.parse(component.stdout.trim()).surface, "권한을");

  const broad = execute(["--broad", "--json", "pro:저"], {
    input: "전 약간 비린 느낌이었어요.\n",
  });
  assert.equal(broad.status, 0, broad.stderr);
  assert.equal(JSON.parse(broad.stdout.trim()).surface, "전");

  const disjunction = execute([
    "lit:걸어|lit:권한을",
    path.join(fixtureDirectory, "input.txt"),
  ]);
  assert.equal(disjunction.status, 0, disjunction.stderr);
  assert.match(
    disjunction.stdout,
    /input\.txt:1:7:걸어\n.*input\.txt:2:1:권한을\n$/s,
  );

  const stdin = execute(["--literal", "걸어"], {
    input: "다시 걸어 보자.\n",
  });
  assert.equal(stdin.status, 0, stdin.stderr);
  assert.equal(stdin.stdout, "<stdin>:1:4:걸어\n");
  const duplicateStdin = execute(["v:걷다", "-", "-"], { input: "걸었다.\n" });
  assert.equal(duplicateStdin.status, 2);
  assert.equal(duplicateStdin.stdout, "");
  assert.match(
    duplicateStdin.stderr,
    /표준 입력은 한 번만 지정할 수 있습니다\./u,
  );
  assert.match(duplicateStdin.stderr, /사용법:/u);

  const malformed = path.join(fixtureDirectory, "a-invalid.txt");
  fs.writeFileSync(malformed, Buffer.from([0xff]));
  const validAfterError = execute([
    "--encoding",
    "utf-8",
    "v:걷다",
    malformed,
    path.join(fixtureDirectory, "input.txt"),
  ]);
  fs.unlinkSync(malformed);
  assert.equal(validAfterError.status, 2);
  assert.match(validAfterError.stderr, /a-invalid\.txt/u);
  assert.match(validAfterError.stdout, /input\.txt:1:7:걸어/u);

  // A late decode error preserves settled matches and does not suppress later files.
  const malformedStdin = execute(
    [
      "--raw",
      "--encoding",
      "utf-8",
      "v:걷다",
      "-",
      path.join(fixtureDirectory, "input.txt"),
    ],
    {
      input: Buffer.concat([
        Buffer.from("걸었다.\n" + "a".repeat(128 * 1024)),
        Buffer.from([0xff]),
      ]),
    },
  );
  assert.equal(malformedStdin.status, 2);
  assert.match(
    malformedStdin.stderr,
    /<stdin>: 올바르지 않은 utf-8 입력입니다\./u,
  );
  assert.match(malformedStdin.stdout, /<stdin>:1:1:걸었다/u);
  assert.match(malformedStdin.stdout, /input\.txt:1:7:걸어/u);

  const slowStdout = `
    const stdout = process.stdout;
    const write = stdout.write;
    let blocked = false;
    stdout.write = function (...args) {
      if (blocked) throw new Error("stdout write before drain");
      write.apply(this, args);
      blocked = true;
      setImmediate(() => {
        blocked = false;
        this.emit("drain");
      });
      return false;
    };
  `;
  const backpressure = spawnSync(
    process.execPath,
    [
      "--import",
      `data:text/javascript,${encodeURIComponent(slowStdout)}`,
      path.resolve(cliPath),
      "--literal",
      "걸어",
    ],
    { encoding: "utf8", input: "걸어 걸어\n걸어" },
  );
  assert.equal(backpressure.status, 0, backpressure.stderr);
  assert.equal(
    backpressure.stdout,
    "<stdin>:1:1:걸어\n<stdin>:1:4:걸어\n<stdin>:2:1:걸어\n",
  );
  const workerBackpressure = spawnSync(
    process.execPath,
    [
      "--import",
      `data:text/javascript,${encodeURIComponent(slowStdout)}`,
      path.resolve(cliPath),
      "--exact",
      "--raw",
      "v:걷다",
    ],
    { encoding: "utf8", input: "걸어 걸어\n걸어", timeout: 10_000 },
  );
  assert.equal(workerBackpressure.status, 0, workerBackpressure.stderr);
  assert.equal(workerBackpressure.stdout, backpressure.stdout);

  const legacyInput = Buffer.from("b4d9bdc320b0c9beee20bab8c0da2e0d0a", "hex");
  for (const encoding of ["auto", "cp949", "euc-kr", "windows-949"]) {
    const encoded = execute(
      ["--encoding", encoding, "--literal", "--json", "걸어"],
      {
        input: legacyInput,
      },
    );
    assert.equal(encoded.status, 0, encoded.stderr);
    const hit = JSON.parse(encoded.stdout.trim());
    assert.equal(hit.surface, "걸어");
    assert.equal(hit.inputEncoding, "cp949");
    assert.equal(hit.offsetUnit, "utf16-code-units");
    assert.equal(hit.start, 3);
  }
  const invalidEncoding = execute(
    ["--encoding", "utf-8", "--literal", "걸어"],
    {
      input: legacyInput,
    },
  );
  assert.equal(invalidEncoding.status, 2);
  assert.equal(invalidEncoding.stdout, "");

  const overlap = "a".repeat(65535) + "aaa";
  const overlapping = execute(
    ["--encoding", "utf-8", "--json", "--literal", "aa"],
    {
      input: overlap,
      maxBuffer: 24 * 1024 * 1024,
    },
  );
  assert.equal(overlapping.status, 0, overlapping.stderr);
  const overlapHits = overlapping.stdout.trimEnd().split("\n");
  assert.equal(overlapHits.length, overlap.length / 2);
  assert.equal(JSON.parse(overlapHits.at(-1)).start, overlap.length - 2);

  for (const [encoding, fillerBytes, encode, query] of [
    ["utf-8", 65535, (line) => Buffer.from(line), "🙂\r\n걸어"],
    ["utf-16le", 32767, (line) => Buffer.from(line, "utf16le"), "🙂\r\n걸어"],
    [
      "utf-16be",
      32767,
      (line) => Buffer.from(line, "utf16le").swap16(),
      "🙂\r\n걸어",
    ],
    [
      "cp949",
      65535,
      () => Buffer.from("b0c9beee0d0ab0c9beee", "hex"),
      "걸어\r\n걸어",
    ],
  ]) {
    const filler = "a".repeat(fillerBytes);
    const encoded = encoding.startsWith("utf-16")
      ? encode(filler + query)
      : Buffer.concat([Buffer.from(filler), encode(query)]);
    const file = path.join(fixtureDirectory, "boundary.txt");
    fs.writeFileSync(file, encoded);
    const flags = ["--encoding", encoding, "--json", "--literal", query];
    for (const result of [
      execute(flags, { input: encoded }),
      execute([...flags, file]),
    ]) {
      assert.equal(result.status, 0, result.stderr);
      const hit = JSON.parse(result.stdout);
      assert.deepEqual(
        [hit.start, hit.end, hit.line, hit.column, hit.surface],
        [
          filler.length,
          filler.length + query.length,
          1,
          filler.length + 1,
          query,
        ],
      );
      assert.deepEqual(hit.atoms[0].core, { start: hit.start, end: hit.end });
      assert.deepEqual(hit.atoms[0].token, { start: hit.start, end: hit.end });
    }
  }

  const asciiPrefix = Buffer.from("hit\n" + " ".repeat(2 * 65536));
  for (const [tail, encoding] of [
    [Buffer.alloc(0), "utf-8"],
    [legacyInput, "cp949"],
  ]) {
    const result = execute(["--json", "--literal", "hit"], {
      input: Buffer.concat([asciiPrefix, tail]),
    });
    assert.equal(result.status, 0, result.stderr);
    const hit = JSON.parse(result.stdout);
    assert.equal(hit.inputEncoding, encoding);
    assert.equal(hit.start, 0);
  }

  const literal = 'n:("걷다" |  \\길)';
  const literalCharacters = execute(
    ["--literal", "--text", "--json", literal],
    {
      input: `${literal.replace("  ", " ")}\n**${literal}**\n`,
    },
  );
  assert.equal(literalCharacters.status, 0, literalCharacters.stderr);
  const literalHit = JSON.parse(literalCharacters.stdout.trim());
  assert.equal(literalHit.line, 2);
  assert.equal(literalHit.surface, literal);

  const comments = execute(["--comments", "--json", "v:검증하다"], {
    input: "검증했다.\n// 🙂 검증**했다**.\n",
  });
  assert.equal(comments.status, 0, comments.stderr);
  const commentHit = JSON.parse(comments.stdout.trim());
  assert.equal(commentHit.line, 2);
  assert.equal(commentHit.surface, "검증**했다");
  const raw = execute(["--raw", "--json", "v:검증하다"], {
    input: "검증했다.\n// 🙂 검증**했다**.\n",
  });
  assert.equal(raw.status, 0, raw.stderr);
  assert.equal(JSON.parse(raw.stdout.trim()).line, 1);
  const oversizedMarkdown = path.join(fixtureDirectory, "oversized.md");
  fs.writeFileSync(
    oversizedMarkdown,
    "검증했다.\n검증**했다**. " + "word ".repeat(900_000),
  );
  const presentationLimited = execute([
    "--json",
    "v:검증하다",
    oversizedMarkdown,
  ]);
  assert.equal(presentationLimited.status, 2, presentationLimited.stderr);
  assert.match(
    presentationLimited.stderr,
    /oversized\.md: presentation-limit\r?\n$/,
  );
  assert.deepEqual(
    presentationLimited.stdout
      .trim()
      .split("\n")
      .map((line) => JSON.parse(line).surface),
    ["검증했다", "검증**했다"],
  );
  const physicalComment = execute(["--comments", "--literal", "**했다**"], {
    input: "**했다**\n// **했다**\n",
  });
  assert.equal(physicalComment.status, 0, physicalComment.stderr);
  assert.equal(physicalComment.stdout, "<stdin>:2:4:**했다**\n");

  const recovered = execute(
    ["--fuzzy", "--precise", "--comments", "--json", "adj:아니다"],
    {
      input: "// 🙂 답이 아니**다면** 고친다.\n",
    },
  );
  assert.equal(recovered.status, 0, recovered.stderr);
  const recoveredMatch = JSON.parse(recovered.stdout.trim());
  assert.equal(recoveredMatch.recovered, true);
  assert.equal(recoveredMatch.precision[0].queryAtomIndex, 0);
  assert.equal(recoveredMatch.precision[0].verification, "complete");
  const limitedVerification = execute(
    ["--fuzzy", "--precise", "--comments", "--json", "n:답 adj:아니다"],
    {
      input: `/// 🙂 답이 아니**다면** ${"x".repeat(70)}.`,
    },
  );
  assert.equal(limitedVerification.status, 2, limitedVerification.stderr);
  assert.match(limitedVerification.stderr, /: verification-limit\r?\n$/);
  assert.equal(
    JSON.parse(limitedVerification.stdout).precision[1].verification,
    "verification-limit",
  );
  const compound = execute(
    [
      "--fuzzy",
      "--precise",
      "--comments",
      "--json",
      "adj:아니다 (v:걷다 | v:고치다)",
    ],
    { input: "// 🙂 답이 아니**다면** 고친다.\n" },
  );
  assert.equal(compound.status, 0, compound.stderr);
  const compoundHit = JSON.parse(compound.stdout.trim());
  assert.equal(compoundHit.recovered, true);
  assert.equal(compoundHit.atoms.length, 2);

  const rejected = execute(["--broad", "--fuzzy", "v:걷다"], {
    input: "길을 걸었다.",
  });
  assert.equal(rejected.status, 2);
  assert.equal(rejected.stdout, "");
  assert.match(rejected.stderr, /requires Smart or Exact/);

  const nfd = "걸었다".normalize("NFD");
  const variants = { input: `걸었다.\n${nfd}.\n` };
  const canonical = execute(["--json", "v:걷다"], variants);
  assert.equal(canonical.status, 0, canonical.stderr);
  assert.deepEqual(
    canonical.stdout
      .trim()
      .split("\n")
      .map((line) => JSON.parse(line).surface),
    ["걸었다", nfd],
  );

  const noMatch = execute([
    "--literal",
    "없음",
    path.join(fixtureDirectory, "input.txt"),
  ]);
  assert.equal(noMatch.status, 1, noMatch.stderr);
  assert.equal(noMatch.stdout, "");

  for (const removed of [
    "--unknown",
    "--pos",
    "--expand",
    "--boundary",
    "--normalization",
    "--input-format",
  ]) {
    const invalid = execute([removed, "걷다"]);
    assert.equal(invalid.status, 2);
    assert.equal(invalid.stdout, "");
    assert.match(invalid.stderr, /알 수 없는 옵션/);
  }

  const morphology = {
    input: "중국요리와 요리를 골랐다. 길을 걸었다. 입력을 검증했다.\n",
  };
  for (const [flags, query, expected] of [
    [["--exact"], "n:요리", ["요리를"]],
    [["--broad"], "n:요리", ["요리와", "요리를"]],
    [["--exact"], "v:걷다", ["걸었다"]],
    [["--derived"], "n:검증", ["검증했다"]],
  ]) {
    const result = execute([...flags, "--json", query], morphology);
    assert.equal(result.status, 0, result.stderr);
    assert.deepEqual(
      result.stdout
        .trim()
        .split("\n")
        .map((line) => JSON.parse(line).surface),
      expected,
    );
  }
  const conflictingModes = execute(["--exact", "--broad", "걷다"]);
  assert.equal(conflictingModes.status, 2);
  assert.match(conflictingModes.stderr, /검색 모드는 하나만/);

  const help = execute(["--help"]);
  assert.equal(help.status, 0, help.stderr);
  assert.match(help.stdout, /kfind \[옵션\]/);
  assert.match(help.stdout, /kfind '걷다\|사용자' src/);
  assert.match(help.stdout, /n:사용자 v:검증하다/);
  assert.doesNotMatch(help.stdout, /--pos/);

  const version = execute(["--version"]);
  assert.equal(version.status, 0, version.stderr);
  assert.equal(version.stdout, `${packageVersion}\n`);
} finally {
  fs.rmSync(fixtureDirectory, { force: true, recursive: true });
}

async function testOutputBeforeEof() {
  const child = spawn(
    process.execPath,
    [path.resolve(cliPath), "--encoding", "utf-8", "--literal", "걸어"],
    {
      stdio: ["pipe", "pipe", "pipe"],
    },
  );
  const diagnostics = [];
  child.stderr.on("data", (chunk) => diagnostics.push(chunk));
  const close = once(child, "close");
  const timeout = setTimeout(() => child.kill(), 10_000);
  try {
    child.stdin.write("걸어\n");
    // A producer can wait for a match while its input stream remains open.
    const output = await Promise.race([once(child.stdout, "data"), close]);
    assert.equal(output[0].toString(), "<stdin>:1:1:걸어\n");
    child.stdin.end(Buffer.from([0xff]));
    assert.deepEqual(await close, [2, null]);
    assert.match(
      Buffer.concat(diagnostics).toString(),
      /올바르지 않은 utf-8 입력/u,
    );
  } finally {
    clearTimeout(timeout);
    child.kill();
  }
}

async function testPartialMorphology(suffix, diagnostic) {
  const child = spawn(process.execPath, [
    path.resolve(cliPath),
    "--raw",
    "--json",
    "--encoding",
    "utf-8",
    "v:걷다",
  ]);
  const close = once(child, "close");
  const diagnostics = [];
  child.stderr.on("data", (chunk) => diagnostics.push(chunk));
  try {
    child.stdin.write("😀 걸었다.\r\n다음 문장입니다.\n");
    const [data] = await Promise.race([once(child.stdout, "data"), close]);
    const match = JSON.parse(data.toString());
    assert.deepEqual(
      [
        match.path,
        match.line,
        match.column,
        match.start,
        match.surface,
        match.inputEncoding,
      ],
      ["<stdin>", 1, 4, 3, "걸었다", "utf-8"],
    );
    child.stdin.end(suffix);
    assert.deepEqual(await close, [2, null]);
    assert.match(Buffer.concat(diagnostics).toString(), diagnostic);
  } finally {
    child.kill();
  }
}

async function testConsumerCancellation() {
  const child = spawn(
    process.execPath,
    [path.resolve(cliPath), "--encoding", "utf-8", "--literal", "걸어"],
    {
      stdio: ["pipe", "pipe", "inherit"],
    },
  );
  const close = once(child, "close");
  const timeout = setTimeout(() => child.kill(), 10_000);
  try {
    child.stdin.write("걸어\n");
    const output = await Promise.race([once(child.stdout, "data"), close]);
    assert.equal(output[0].toString(), "<stdin>:1:1:걸어\n");
    child.stdout.destroy();
    child.stdin.write("걸어\n".repeat(1000));
    // The CLI exits after losing its consumer even with stdin still open.
    assert.deepEqual(await close, [0, null]);
  } finally {
    clearTimeout(timeout);
    child.kill();
  }
}

async function testMorphologyConsumerCancellation() {
  const child = spawn(
    process.execPath,
    [path.resolve(cliPath), "--exact", "--raw", "--json", "v:걷다"],
    { stdio: ["pipe", "pipe", "pipe"] },
  );
  const close = once(child, "close");
  const diagnostics = [];
  child.stderr.on("data", (chunk) => diagnostics.push(chunk));
  child.stdout.setEncoding("utf8");
  const timeout = setTimeout(() => child.kill(), 10_000);
  try {
    child.stdin.end("걸었다.\n".repeat(10_000));
    let output = "";
    for await (const chunk of child.stdout) {
      output += chunk;
      if (output.includes("\n")) break;
    }
    assert.equal(JSON.parse(output.split("\n")[0]).surface, "걸었다");
    assert.deepEqual(await close, [0, null]);
    assert.equal(Buffer.concat(diagnostics).length, 0);
  } finally {
    clearTimeout(timeout);
    child.kill();
  }
}

testOutputBeforeEof()
  .then(() =>
    testPartialMorphology(Buffer.from([0xff]), /올바르지 않은 utf-8 입력/u),
  )
  .then(() => testPartialMorphology("\0", /binary file skipped/u))
  .then(testConsumerCancellation)
  .then(testMorphologyConsumerCancellation)
  .catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
