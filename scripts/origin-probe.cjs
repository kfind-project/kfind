const { Kfind } = require("../packages/kfind/node/kfind.js");
const engine = new Kfind();
const [query, text, mode] = process.argv.slice(2);
const matcher = engine.compileSearch(query, mode ? { [mode]: true } : {});
try {
  console.log(JSON.stringify([matcher.search(text, {}), matcher.search(text, { details: true })]));
} finally {
  matcher.free();
  engine.free();
}
