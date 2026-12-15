export function occurrenceOptions(options) {
  const { maxPendingMatches, occurrenceLimit, ...source } = options;
  for (const n of [
    maxPendingMatches,
    ...(occurrenceLimit === undefined ? [] : [occurrenceLimit]),
  ])
    if (!Number.isSafeInteger(n) || n < 1)
      throw new RangeError("invalid occurrence bound");
  if (source.limit !== undefined || source.details === false)
    throw new TypeError("occurrences require unlimited detailed matches");
  return { ...source, details: true, limit: occurrenceLimit };
}

export function visitOccurrences(matcher, text, emit, options) {
  const { limit: occurrenceLimit, ...source } = occurrenceOptions(options);
  const { maxPendingMatches } = options;
  if (typeof emit !== "function") throw new TypeError("invalid visitor");
  const pending = [];
  let count = 0,
    enumeration;
  function flush() {
    for (const { primaryIndex, alternativeIndices } of matchOccurrences(
      pending,
    )) {
      const next = emit({
        primary: pending[primaryIndex],
        alternatives: alternativeIndices.map((i) => pending[i]),
      });
      if (typeof next?.then === "function")
        throw new TypeError("visitOccurrences requires a synchronous callback");
      if (next === false) enumeration = "stopped";
      else if (++count === occurrenceLimit) enumeration = "limited";
      if (enumeration) return false;
    }
    pending.length = 0;
    return true;
  }
  const progress = matcher.visitMatches(
    text,
    (hit) => {
      if (pending.length && hit.start !== pending[0].start && !flush())
        return false;
      if (pending.length === maxPendingMatches)
        throw new RangeError("maxPendingMatches exceeded");
      pending.push(hit);
      return true;
    },
    { ...source, details: true },
  );
  if (progress.enumeration === "complete") flush();
  return enumeration ? { ...progress, enumeration } : progress;
}

function sameSpan(a, b) {
  return a.start === b.start && a.end === b.end;
}

function sameOccurrence(a, b) {
  if (!a.atoms.length || a.atoms.length !== b.atoms.length) return false;
  return a.atoms.every((x, i) => {
    const y = b.atoms[i];
    const left = x.coreFragments ?? [],
      right = y.coreFragments ?? [];
    return (
      (a.queryAtomIndices?.[i] ?? i) === (b.queryAtomIndices?.[i] ?? i) &&
      sameSpan(x.core, y.core) &&
      left.length === right.length &&
      left.every((span, j) => sameSpan(span, right[j])) &&
      x.origins?.length &&
      x.origins.length === y.origins?.length &&
      x.origins.every(
        (o, j) =>
          o.analysisIndex === y.origins[j].analysisIndex &&
          o.pos === y.origins[j].pos &&
          o.lemma === y.origins[j].lemma,
      )
    );
  });
}

export function matchOccurrences(matches) {
  const groups = [];
  let from = 0;
  for (let i = 0; i < matches.length; i++) {
    const hit = matches[i];
    if (i && hit.start !== matches[i - 1].start) from = groups.length;
    let j = from;
    while (
      j < groups.length &&
      !sameOccurrence(matches[groups[j].primaryIndex], hit)
    )
      j++;
    if (j === groups.length)
      groups.push({ primaryIndex: i, alternativeIndices: [] });
    else groups[j].alternativeIndices.push(i);
  }
  for (const group of groups) {
    const first = group.primaryIndex;
    for (const i of group.alternativeIndices) {
      const x = matches[i],
        y = matches[group.primaryIndex];
      if (
        Boolean(x.recovered) !== Boolean(y.recovered)
          ? !x.recovered
          : x.end > y.end
      )
        group.primaryIndex = i;
    }
    if (first !== group.primaryIndex) {
      group.alternativeIndices.splice(
        group.alternativeIndices.indexOf(group.primaryIndex),
        1,
      );
      group.alternativeIndices.unshift(first);
    }
  }
  return groups;
}
