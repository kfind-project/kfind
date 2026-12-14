import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";
import { streamSource } from "../packages/kfind/bin/literal.js";

const root = fileURLToPath(new URL("../", import.meta.url));
const npm = join(root, "packages/kfind/bin/kfind.js");
const dir = mkdtempSync(join(tmpdir(), "kfind-binary-"));
const binaries = join(dir, "binary");
const query = "걸었다";
const text = Buffer.from("// 길을 걸었다.\r\n");
const utf16 = Buffer.from(text.toString(), "utf16le");
const legacy = Buffer.from("2f2f20b1e6c0bb20b0c9befab4d92e0d0a", "hex");
const headers = {
  jpeg: "ffd8ffe0",
  gif: "474946383961",
  webp: "524946462000000057454250",
  ico: "000001000100",
  bmp: "424d3600000000000000",
  tiff: "49492a00",
  bigTiff: "4d4d002b",
  pdf: "255044462d312e370a",
  zip: "504b0304",
  xz: "fd377a585a00",
  bz2: "425a6839314159265359",
  "7z": "377abcaf271c",
  rar: "526172211a070100",
  elf: "7f454c46020101",
  macho: "cffaedfe0c000001",
  fat: "cafebabe00000002",
  zstd: "28b52ffd",
  archive: "213c617263683e0a",
  wasm: "0061736d01000000",
  sqlite: "53514c69746520666f726d6174203300",
  woff: "774f464600010000",
  woff2: "774f46324f54544f",
  ttf: "000100000009",
  otf: "4f54544f0009",
  mp3: "4944330400",
  frame: "fffb90",
  flac: "664c614300000022",
  ogg: "4f6767530002",
  mp4: "0000001866747970",
  controls: "0102030405060708",
  nul: "61620063",
};
const pe = Buffer.alloc(68);
pe.write("MZ");
pe.writeUInt32LE(64, 60);
pe.write("PE", 64);
const png = readFileSync(join(root, "site/public/icon-256.png"));
const samples = new Map(
  Object.entries(headers).map(([name, hex]) => [
    name + ".txt",
    Buffer.concat([Buffer.from(hex, "hex"), text]),
  ]),
);
samples.set("program", pe);
samples.set("image.txt", png);
samples.set("compressed", gzipSync(text));
samples.set("empty.wasm", Buffer.from(headers.wasm, "hex"));

function run(native, args, status, input) {
  const command = native
    ? [native, "--embedded", "--data-dir", join(root, "packages/kfind/assets")]
    : [process.execPath, npm];
  const result = spawnSync(command[0], [...command.slice(1), ...args], {
    input,
    encoding: "utf8",
  });
  assert.ifError(result.error);
  assert.equal(
    result.status,
    status,
    JSON.stringify({
      native,
      args,
      stdout: result.stdout,
      stderr: result.stderr,
    }),
  );
  return result;
}

function check(native) {
  const literal = ["--literal", query];
  const skipped = run(native, [...literal, binaries], 1);
  assert.equal(skipped.stderr + skipped.stdout, "");
  for (const path of [join(binaries, "image.txt"), "-"]) {
    const result = run(native, [...literal, path], 1, png);
    assert.equal(result.stdout, "");
    assert.match(result.stderr, /binary|바이너리/i);
  }
  for (const input of [
    png.subarray(0, 4),
    Buffer.from([0xff]),
    Buffer.from("EFBBBF61FF", "hex"),
  ]) {
    assert.ok(
      run(native, ["--encoding", "utf-8", ...literal, "-"], 2, input).stderr,
    );
  }
  for (const [encoding, input] of [
    ["utf-16le", utf16],
    ["utf-16be", Buffer.from(utf16).swap16()],
    ["cp949", legacy],
    ["euc-kr", legacy],
  ]) {
    assert.ok(
      run(
        native,
        ["--encoding", encoding, ...literal, "-"],
        0,
        input,
      ).stdout.includes(query),
    );
  }
  const paths = [];
  for (const mode of [
    "--literal",
    "",
    "--exact",
    "--broad",
    "--fuzzy",
    "--fuzzy-recall",
    "--precise",
    "--raw",
    "--text",
    "--comments",
  ]) {
    const args = [
      "--json",
      ...(mode ? [mode] : []),
      mode === "--literal" ? query : "v:걷다",
      dir,
    ];
    const result = run(native, args, 0);
    assert.equal(result.stderr, "");
    const hits = result.stdout
      .trim()
      .split("\n")
      .map((line) => JSON.parse(line));
    assert.ok(
      hits.every((hit) => hit.line === 1 && !hit.path.includes(binaries)),
    );
    const files = hits.map((hit) => hit.path).sort();
    if (mode === "--literal")
      assert.deepEqual(
        files,
        [...sources.keys()].map((name) => join(dir, name)).sort(),
      );
    assert.ok(files.includes(join(dir, "input.js")), mode);
    paths.push(files);
  }
  assert.equal(run(native, ["--literal", "없음", dir], 1).stderr, "");
  if (native) {
    for (const sort of [[], ["--sort", "path"]]) {
      const counts = run(native, [...sort, "--count", ...literal, dir], 0);
      assert.equal(counts.stderr, "");
      assert.ok(!counts.stdout.includes(binaries));
      assert.equal(
        run(native, [...sort, "--quiet", ...literal, binaries], 1).stderr,
        "",
      );
    }
  }
  return paths;
}

const sources = new Map([
  ["input.js", text],
  ["plain", text],
  ["notes.md", text],
  ["real.png", text],
  ["image.svg", "<svg><text>걸었다</text></svg>"],
  ["data.xml", "<a>걸었다</a>"],
  ["data.json", JSON.stringify({ value: query })],
  ["legacy", legacy],
  ["legacy-magic", Buffer.concat([Buffer.from("cafebabe", "hex"), legacy])],
  ["le", Buffer.concat([Buffer.from([255, 254]), utf16])],
  ["be", Buffer.concat([Buffer.from([254, 255]), Buffer.from(utf16).swap16()])],
  ["bom", Buffer.concat([Buffer.from([239, 187, 191]), text])],
  ["ascii-prefix", "GIF PDF PK MZ BM ID3 BZh wOFF OTTO OggS fLaC RIFF 걸었다"],
]);
try {
  for (const nul of [511, 512]) {
    const data = Buffer.alloc(513, 65);
    data[1] = 10;
    data.fill(1, 2, 6);
    data[nul] = 0;
    for (let width = 1; width <= data.length; width++) {
      const chunks = [];
      for (let i = 0; i < data.length; i += width)
        chunks.push(data.subarray(i, i + width));
      let early;
      await streamSource(
        chunks,
        "utf-8",
        () => {},
        (value) => {
          early = value;
        },
        "file",
      );
      assert.equal(early, nul === 511, String(width));
    }
  }
  mkdirSync(binaries);
  for (const [name, data] of samples) {
    writeFileSync(join(binaries, name), data);
    let early;
    async function* split() {
      for (let i = 0; i < data.length; i++) yield data.subarray(i, i + 1);
    }
    await streamSource(
      split(),
      "auto",
      () => assert.fail(name),
      (value) => {
        early = value;
      },
    );
    assert.equal(early, true, name);
  }
  writeFileSync(join(dir, "empty"), "");
  writeFileSync(join(dir, "ascii"), "ASCII only\n");
  for (const [name, data] of sources) writeFileSync(join(dir, name), data);
  const npmHits = check();
  if (process.argv[2]) assert.deepEqual(check(process.argv[2]), npmHits);
  console.log(
    "바이너리 %d개, 일치 텍스트 %d개, 검색 모드·범위 %d개",
    samples.size,
    sources.size,
    npmHits.length,
  );
} finally {
  rmSync(dir, { recursive: true, force: true });
}
