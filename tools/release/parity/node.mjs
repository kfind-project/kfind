import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

const k = await import(pathToFileURL(process.argv[2]));
const engine = await k.createKfind({ resourceProfile: "standard" });
try {
  const cases = JSON.parse(
    readFileSync(new URL("cases.json", import.meta.url)),
  );
  for (const {
    query,
    text,
    extension,
    comments,
    fuzzy,
    derived,
    program_error: programError,
    precise,
    limit,
  } of cases) {
    let matcher;
    try {
      matcher = await engine.compile(query, { fuzzy, precise, derived });
    } catch (error) {
      if (programError && error.name === "SearchCompileError" &&
          error.message === `failed to compile query: ${programError}`) {
        console.log(JSON.stringify(programError));
        continue;
      }
      if (query || error.name !== "SearchCompileError") throw error;
      console.log(JSON.stringify("query"));
      continue;
    }
    try {
      const { matches, progress: p } = matcher.search(text, {
        details: true,
        extension,
        limit,
        scope: comments ? "comments" : "auto",
      });
      const byte = (i) => Buffer.byteLength(text.slice(0, i));
      const span = ({ start, end }) => [byte(start), byte(end)];
      const origins = (hit) =>
        hit.atoms.map((atom) =>
          atom.origins.map((o) => [o.source, o.rulePath]),
        );
      console.log(
        JSON.stringify([
          p.enumeration,
          p.verification,
          p.precisionProfile ?? null,
          p.presentationLimited,
          matches.map((m) => [
            span(m),
            text.slice(m.start, m.end),
            (m.fragments ?? []).map(span),
            !!m.recovered,
            [m, ...(m.alternatives ?? [])].map(origins),
          ]),
        ]),
      );
    } finally {
      matcher.free();
    }
  }
} finally {
  engine.free();
}
