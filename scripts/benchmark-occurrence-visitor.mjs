import {
  createKfind,
  compileAsync,
  visitOccurrences,
  matchOccurrences,
} from "../packages/kfind/node.js";
const mode = process.argv[2],
  e = await createKfind(),
  text = "영화 를 봤다.\n".repeat(10000),
  options = { fuzzy: true },
  source = { scope: "raw", maxPendingMatches: 2 };
const m =
  mode === "async"
    ? await compileAsync("n:영화", options)
    : await e.compile("n:영화", options);
let n = 0,
  bytes = 0;
function emit({ primary, alternatives }) {
  if (primary.recovered || !alternatives[0].recoveries.length) throw Error();
  n++;
  bytes += Buffer.byteLength(JSON.stringify([primary, ...alternatives]));
}
const start = performance.now();
if (mode === "array") {
  const { matches } = m.search(text, { scope: "raw", details: true });
  for (const g of matchOccurrences(matches))
    emit({
      primary: matches[g.primaryIndex],
      alternatives: g.alternativeIndices.map((i) => matches[i]),
    });
} else if (mode === "sync") visitOccurrences(m, text, emit, source);
else await m.visitOccurrencesAsync(text, emit, source);
console.log(
  mode,
  (performance.now() - start).toFixed(2),
  process.resourceUsage().maxRSS,
  n,
  bytes,
);
m.free();
e.free();
