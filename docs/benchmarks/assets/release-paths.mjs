import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { snapshot } from "./wasm-memory-probe.mjs";

const [root, entry] = process.argv.slice(2).map(x => resolve(x));
const line = "길을 걸었다.\n";
if (root.endsWith("/node.js")) {
  const start = performance.now();
  const { createKfind } = await import(pathToFileURL(root));
  const engine = await createKfind();
  const ready = performance.now();
  const matcher = await engine.compile("v:걷다");
  const compiled = performance.now();
  const result = matcher.search(line.repeat(1000), { scope: "raw", details: true });
  assert.equal(result.matches.length, 1000);
  console.log(JSON.stringify({ init: ready-start, compile: compiled-ready, search: performance.now()-compiled, linear: snapshot().linear }));
  matcher.free();
  engine.free();
  process.exitCode = 0;
} else {
  const dir = mkdtempSync(resolve(tmpdir(), "kfind-release-"));
  const rows = Array.from({length:2000}, (_,i) => JSON.stringify(i%10 ? line : "쿠버네티스를 사용한다.")).join("\n");
  const dense = line.repeat(5000);
  function run(binary,args,input) {
    const start = performance.now();
    const p = spawnSync("/usr/bin/time", ["-l", binary, ...args], {input,encoding:"utf8",maxBuffer:64*1024**2,cwd:dir});
    assert.ifError(p.error);
    assert.equal(p.status,0,p.stderr);
    const ms = performance.now()-start;
    const rss = Number(p.stderr.match(/(\d+)\s+maximum resident set size/)[1]);
    return {ms,rss,out:p.stdout};
  }
  try {
    for(let i=0;i<1000;i++) writeFileSync(resolve(dir,i+".txt"),line);
    writeFileSync(resolve(dir,"code.rs"), ("// "+line).repeat(5000));
    writeFileSync(resolve(dir,"source.md"), "**길**을 걸었다.\n\n".repeat(5000));
    for(let round=0;round<=5;round++) {
      for(const build of round%2 ? ["new","old"] : ["old","new"]) {
        const d=resolve(root,build,"release");
        const log=(mode,metrics)=>console.log(JSON.stringify({build,round,mode,...metrics}));
        for(const [mode,args,path] of [
          ["plain",["--raw"]],["json",["--raw","--json"]],["details",["--raw","--json","--explain","match"]],
          ["count",["--raw","--count"]],["precise",["--raw","--precise","--count"]],["fuzzy",["--raw","--fuzzy","--count"]],
          ["auto",["--count"],"source.md"],["text",["--text","--count"],"source.md"],["comments",["--comments","--count"],"code.rs"],
          ["walk",["--glob","*.txt","--count"],"."],["sort",["--glob","*.txt","--count","--sort","path"],"."],
        ]) {
          const {out,...stats}=run(resolve(d,"kfind"),["--data-dir",resolve(root,build,"data"),"--threads","1",...args,"v:걷다",path??"-"],path?undefined:dense);
          log(mode,{...stats,bytes:Buffer.byteLength(out),sha256:createHash("sha256").update(mode==="walk"?out.split("\n").sort().join("\n"):out).digest("hex")});
        }
        for(const method of build==="old"?["collect"]:["collect","visit"]) {
          const {out,...stats}=run(resolve(d,"collection"),[method]);
          assert.equal(out.trim(),"100000");
          log(method,stats);
        }
        const js=build==="old"?resolve(root,"npm/node_modules/@kfind/kfind/node.js"):entry;
        const {out,...stats}=run(process.execPath,[process.argv[1],js]);
        log("node",{...stats,...JSON.parse(out)});
        const db=resolve(dir,build+round+".db");
        const result=run(resolve(d,"examples/scale"),["build",db],rows);
        log("build",JSON.parse(result.out));
      }
    }
    for(const build of ["old","new"]) {
      const exe=resolve(root,build,"release/examples/scale");
      process.env.KFIND_SCALE_QUERY="lit:쿠버네티스";
      const result=run(exe,["read",resolve(dir,"old5.db"),"6","32"]);
      for(const line of result.out.trim().split("\n")) {
        const row=JSON.parse(line);
        if(["scan","adapter"].includes(row.mode)){
          assert.equal(row.matches,200);
          console.log(JSON.stringify({build,...row}));
        }
      }
    }
  } finally {
    rmSync(dir,{recursive:true,force:true});
  }
}
