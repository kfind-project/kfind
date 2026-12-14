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
