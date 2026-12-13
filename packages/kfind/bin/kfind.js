#!/usr/bin/env node

import { once } from "node:events";
import { createReadStream } from "node:fs";
import { lstat, readFile, readdir } from "node:fs/promises";
import { extname, isAbsolute, join, relative, resolve, sep } from "node:path";
import process from "node:process";
import { isMainThread, parentPort, workerData } from "node:worker_threads";

import { inputEncoding } from "./encoding-name.js";
import { runOutputWorker, workerOutput } from "./worker-output.js";

const packageRoot = new URL("../", import.meta.url);
const packageMetadataUrl = new URL("package.json", packageRoot);
const excludedDirectoryNames = new Set([".git", "node_modules", "target"]);

let stdoutError;
if (isMainThread) {
  process.stdout.on("error", (error) => {
    stdoutError = error;
  });
}

class UsageError extends Error {}

function usage() {
  return `kfind - 한국어 표제어와 활용형 검색

사용법:
  kfind [옵션] <질의> [경로 ...]

질의:
  공백은 순서 구, |는 대안 검색입니다.
  shell에서 |를 사용할 때는 전체 질의를 따옴표로 묶습니다:
  kfind '걷다|사용자' src
  kfind 'n:사용자 v:검증하다' src

옵션:
  --exact                   독립 어절의 활용형과 조사 결합 검색
  --broad                   어절 내부까지 형태 검색
  --derived                 관련 파생 표제어의 활용형 포함
  --fuzzy                   비표준 표기와 키 입력 오류 복구
  --precise                 원문의 통사 근거로 후보 검증
  --max-gap <정수>
  --text                    Markdown 표현을 걷어낸 문서 본문 검색
  --comments                코드 주석 검색
  --raw                     원문 전체 검색
  --literal                 질의에 입력한 문자 그대로 원문에서 검색
  --encoding <인코딩>       auto, utf-8, utf-16le, utf-16be, cp949 (별칭: euc-kr, windows-949)
  --json                    match마다 JSON object 한 줄 출력
  -h, --help                도움말 출력
  -V, --version             버전 출력

경로가 없으면 TTY에서는 현재 디렉터리를, pipe에서는 표준 입력을 검색합니다.
`;
}

function optionValue(arguments_, index, name, inlineValue) {
  if (inlineValue !== undefined) {
    return [inlineValue, index];
  }
  const value = arguments_[index + 1];
  if (value === undefined) {
    throw new UsageError(`${name} 옵션에 값이 필요합니다.`);
  }
  return [value, index + 1];
}

function parseArguments(arguments_) {
  const positional = [];
  let json = false;
  let scope;
  let encoding = "auto";
  let optionsEnabled = true;
  const searchOptions = { mode: "smart" };

  for (let index = 0; index < arguments_.length; index += 1) {
    const argument = arguments_[index];
    if (optionsEnabled && argument === "--") {
      optionsEnabled = false;
      continue;
    }
    if (!optionsEnabled || !argument.startsWith("-") || argument === "-") {
      positional.push(argument);
      continue;
    }
    if (argument === "-h" || argument === "--help") {
      return { kind: "help" };
    }
    if (argument === "-V" || argument === "--version") {
      return { kind: "version" };
    }
    if (["--exact", "--broad", "--literal"].includes(argument)) {
      if (searchOptions.mode !== "smart") {
        throw new UsageError("검색 모드는 하나만 지정할 수 있습니다.");
      }
      searchOptions.mode = argument.slice(2);
      continue;
    }
    if (argument === "--derived") {
      searchOptions.derived = true;
      continue;
    }
    if (argument === "--fuzzy") {
      searchOptions.fuzzy = true;
      continue;
    }
    if (argument === "--precise") {
      searchOptions.precise = true;
      continue;
    }
    if (["--comments", "--text", "--raw"].includes(argument)) {
      if (scope) {
        throw new UsageError("입력 검색 범위는 하나만 지정할 수 있습니다.");
      }
      scope = argument.slice(2);
      continue;
    }
    if (argument === "--json") {
      json = true;
      continue;
    }

    const equals = argument.indexOf("=");
    const name = equals === -1 ? argument : argument.slice(0, equals);
    const inlineValue = equals === -1 ? undefined : argument.slice(equals + 1);
    if (name === "--encoding") {
      const [value, valueIndex] = optionValue(
        arguments_,
        index,
        name,
        inlineValue,
      );
      try {
        encoding = inputEncoding(value);
      } catch (error) {
        throw new UsageError(error.message);
      }
      index = valueIndex;
      continue;
    }
    if (name === "--max-gap") {
      const [value, valueIndex] = optionValue(
        arguments_,
        index,
        name,
        inlineValue,
      );
      if (!/^\d+$/.test(value) || !Number.isSafeInteger(Number(value))) {
        throw new UsageError("--max-gap에는 0 이상의 정수가 필요합니다.");
      }
      searchOptions.maxGap = Number(value);
      index = valueIndex;
      continue;
    }
    throw new UsageError(`알 수 없는 옵션입니다: ${argument}`);
  }

  const [query, ...paths] = positional;
  if (query === undefined || query.length === 0) {
    throw new UsageError("검색 질의가 필요합니다.");
  }
  return { kind: "search", searchOptions, scope, encoding, json, paths, query };
}

function isExcludedDirectory(root, directory) {
  const name = directory.slice(directory.lastIndexOf(sep) + 1);
  if (excludedDirectoryNames.has(name)) {
    return true;
  }
  return relative(root, directory).split(sep).join("/") === "site/build";
}

async function collectDirectory(root, directory, files, reportError) {
  let entries;
  try {
    entries = await readdir(directory, { withFileTypes: true });
  } catch (error) {
    reportError(displayPath(directory), error);
    return;
  }
  entries.sort((left, right) => left.name.localeCompare(right.name, "en"));

  for (const entry of entries) {
    const path = join(directory, entry.name);
    if (entry.isSymbolicLink()) {
      continue;
    }
    if (entry.isDirectory()) {
      if (!isExcludedDirectory(root, path)) {
        await collectDirectory(root, path, files, reportError);
      }
      continue;
    }
    if (entry.isFile()) {
      files.add(path);
    }
  }
}

async function collectSources(paths, reportError, stdinIsTTY) {
  const requested = paths.length > 0 ? paths : stdinIsTTY ? ["."] : ["-"];
  const files = new Set();
  let stdinRequested = false;

  for (const requestedPath of requested) {
    if (requestedPath === "-") {
      if (stdinRequested) {
        throw new UsageError("표준 입력은 한 번만 지정할 수 있습니다.");
      }
      stdinRequested = true;
      continue;
    }

    const absolutePath = resolve(requestedPath);
    let metadata;
    try {
      metadata = await lstat(absolutePath);
    } catch (error) {
      reportError(displayPath(absolutePath), error);
      continue;
    }
    if (metadata.isSymbolicLink()) {
      continue;
    }
    if (metadata.isDirectory()) {
      await collectDirectory(absolutePath, absolutePath, files, reportError);
    } else if (metadata.isFile()) {
      files.add(absolutePath);
    }
  }

  return { files: [...files].sort(), stdinRequested };
}

function displayPath(absolutePath) {
  const localPath = relative(process.cwd(), absolutePath);
  if (localPath === "") {
    return ".";
  }
  if (localPath.startsWith(`..${sep}`) || isAbsolute(localPath)) {
    return absolutePath.split(sep).join("/");
  }
  return localPath.split(sep).join("/");
}

function shiftLiteralMatch(match, offset) {
  const shift = ({ start, end }) => ({
    start: start + offset,
    end: end + offset,
  });
  return {
    ...match,
    ...shift(match),
    atoms: match.atoms.map((atom) => ({
      ...atom,
      core: shift(atom.core),
      token: shift(atom.token),
    })),
  };
}

function matchOutput(path, text, json, inputEncoding, position) {
  // The matcher enumerates nondecreasing source offsets, including overlaps.
  const offset = position?.offset ?? 0;
  let line = position?.line ?? 1;
  let lineStart = position?.lineStart ?? 0;
  let nextBreak = text.indexOf("\n");
  function advance(to) {
    while (nextBreak !== -1 && nextBreak < to) {
      line += 1;
      lineStart = offset + nextBreak + 1;
      nextBreak = text.indexOf("\n", nextBreak + 1);
    }
  }
  function format(match) {
    advance(match.start);
    const column = offset + match.start - lineStart + 1;
    const surface = text.slice(match.start, match.end);
    const record = json
      ? JSON.stringify({
          path,
          line,
          column,
          surface,
          inputEncoding,
          offsetUnit: "utf16-code-units",
          ...(offset === 0 ? match : shiftLiteralMatch(match, offset)),
        })
      : `${path}:${line}:${column}:${surface.replaceAll("\r", "\\r").replaceAll("\n", "\\n")}`;
    return `${record}\n`;
  }
  function finish() {
    if (position) {
      advance(position.consumed);
      position.offset += position.consumed;
      position.line = line;
      position.lineStart = lineStart;
    }
  }
  return { format, finish };
}

async function writeMatches(path, text, matches, json, encoding, position) {
  if (!position && matches.length === 0) return 0;
  const output = matchOutput(path, text, json, encoding, position);
  let count = 0;
  for (const match of matches) {
    if (stdoutError) throw stdoutError;
    if (!process.stdout.write(output.format(match))) {
      await once(process.stdout, "drain");
    }
    count += 1;
  }
  output.finish();
  return count;
}

async function compileMatcher(query, options) {
  const { createKfind } = await import("../node.js");
  const engine = await createKfind();
  try {
    const matcher = await engine.compile(query, options);
    return { engine, matcher };
  } catch (error) {
    engine.free();
    throw error;
  }
}

async function runSearch(command, outputWorker) {
  const { engine, matcher } = await compileMatcher(
    command.query,
    command.searchOptions,
  );
  let matchCount = 0;
  let incomplete = false;
  const diagnose =
    outputWorker?.diagnose ?? ((message) => process.stderr.write(message));
  function reportInputError(path, error) {
    incomplete = true;
    diagnose(`kfind: ${path}: ${error.message}\n`);
  }
  function reportBinary(path, emitted) {
    if (emitted) incomplete = true;
    diagnose(`kfind: binary file skipped: ${path}\n`);
  }
  function sourceOptions(file) {
    return {
      scope: command.scope ?? "auto",
      extension: extname(file).slice(1),
      details: command.json,
    };
  }
  function reportProgress(progress, file) {
    if (progress.presentationLimited) {
      incomplete = true;
      diagnose(`kfind: ${file || "<stdin>"}: presentation-limit\n`);
    }
    const verification = progress.verification;
    if (verification !== "complete") {
      incomplete = true;
      diagnose(`kfind: ${file || "<stdin>"}: ${verification}\n`);
    }
  }
  function findMatches(text, file) {
    const result = matcher.search(text, sourceOptions(file));
    reportProgress(result.progress, file);
    return result.matches;
  }

  async function searchSource(path, file = "") {
    const write = (text, matches, encoding, position) =>
      writeMatches(path, text, matches, command.json, encoding, position);
    if (
      command.searchOptions.mode === "literal" &&
      command.scope !== "comments"
    ) {
      try {
        const { searchLiteral } = await import("./literal.js");
        matchCount += await searchLiteral(
          file ? createReadStream(file) : process.stdin,
          command,
          (text) => findMatches(text, file),
          write,
          (emitted) => reportBinary(path, emitted),
        );
      } catch (error) {
        if (error === stdoutError || error?.code === "EPIPE") throw error;
        reportInputError(path, error);
      }
      return;
    }
    const { streamSession } = await import("./literal.js");
    const session = matcher.session(256 * 1024 * 1024, sourceOptions(file));
    const before = matchCount;
    try {
      function visit(text, inputEncoding, eof = false) {
        const progress = session.pushOutput(
          text,
          eof,
          (match, surface, line, column) => {
            const record = command.json
              ? JSON.stringify({
                  path,
                  line,
                  column,
                  surface,
                  inputEncoding,
                  offsetUnit: "utf16-code-units",
                  ...match,
                })
              : `${path}:${line}:${column}:${surface.replaceAll("\r", "\\r").replaceAll("\n", "\\n")}`;
            outputWorker.emit(`${record}\n`);
            matchCount += 1;
          },
          command.json,
        );
        outputWorker.flush();
        if (eof) reportProgress(progress, file);
      }
      await streamSession(
        file ? createReadStream(file) : process.stdin,
        command.encoding,
        session,
        visit,
        () => reportBinary(path, matchCount > before),
      );
    } catch (error) {
      if (error === stdoutError || error?.code === "EPIPE") throw error;
      reportInputError(path, error);
    } finally {
      session.free();
    }
  }

  try {
    const { files, stdinRequested } = await collectSources(
      command.paths,
      reportInputError,
      outputWorker?.stdinIsTTY ?? process.stdin.isTTY,
    );
    if (stdinRequested) {
      outputWorker?.startStdin();
      await searchSource("<stdin>");
    }
    for (const file of files) {
      await searchSource(displayPath(file), file);
    }
  } finally {
    matcher.free();
    engine.free();
  }

  return incomplete ? 2 : matchCount === 0 ? 1 : 0;
}

async function main() {
  try {
    const command = parseArguments(process.argv.slice(2));
    if (command.kind === "help") {
      process.stdout.write(usage());
      return 0;
    }
    if (command.kind === "version") {
      const metadata = JSON.parse(await readFile(packageMetadataUrl, "utf8"));
      process.stdout.write(`${metadata.version}\n`);
      return 0;
    }
    if (
      command.searchOptions.mode === "literal" &&
      command.scope !== "comments"
    )
      return await runSearch(command);
    const result = await runOutputWorker(
      new URL(import.meta.url),
      command,
      () => stdoutError,
    );
    if (result.kind === "usage-error") throw new UsageError(result.message);
    return result.code;
  } catch (error) {
    if (error?.code === "EPIPE") return 0;
    if (error instanceof UsageError) {
      process.stderr.write(`kfind: ${error.message}\n\n${usage()}`);
    } else {
      const message = error instanceof Error ? error.message : String(error);
      process.stderr.write(`kfind: ${message}\n`);
    }
    return 2;
  }
}

if (isMainThread) {
  process.exitCode = await main();
} else {
  const output = workerOutput(parentPort, workerData);
  try {
    const code = await runSearch(workerData.command, output);
    parentPort.postMessage({ kind: "result", code });
  } catch (error) {
    if (!(error instanceof UsageError)) throw error;
    parentPort.postMessage({ kind: "usage-error", message: error.message });
  }
}
