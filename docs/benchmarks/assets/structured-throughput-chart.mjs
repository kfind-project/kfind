import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const [source] = process.argv.slice(2);
assert(source, "usage: node structured-throughput-chart.mjs OBSERVATIONS.jsonl");
const rows = readFileSync(source, "utf8").trimEnd().split("\n").map(JSON.parse);
const inputs = [
  ["100 MiB", rows.find(row => row.input.endsWith("/natural-100mib.txt"))],
  ["1 GiB", rows.find(row => row.input.endsWith("/natural-1gib.txt"))],
];
const median = values => values.toSorted((a, b) => a - b)[Math.floor(values.length / 2)];
const svg = [
  '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 720 320" role="img" aria-labelledby="title desc">',
  '<title id="title">Wikimedia 구조 검색 처리 시간</title>',
  '<desc id="desc">단일 스레드 5회 교대 실행의 중앙값. 색으로 기준과 후보를 구분하고 각 막대에 초 단위 값을 표시한다.</desc>',
  '<rect width="720" height="320" fill="#f8fafc"/>',
  '<g font-family="system-ui, sans-serif" fill="#172b4d">',
  '<text x="28" y="34" font-size="21" font-weight="700">Wikimedia 구조 검색 처리 시간</text>',
  '<rect x="28" y="53" width="13" height="13" rx="2" fill="#8496af"/><text x="48" y="64" font-size="13">기준</text>',
  '<rect x="105" y="53" width="13" height="13" rx="2" fill="#096b68"/><text x="125" y="64" font-size="13">후보</text>',
];
for (const [column, [label, input]] of inputs.entries()) {
  assert(input);
  const data = input.cases.map(row => ({ mode: row.mode, seconds: median(row.samples.map(sample => sample.ms)) / 1000 }));
  const ceiling = Math.max(...data.map(row => row.seconds));
  const x = 28 + column * 353;
  svg.push(`<text x="${x}" y="98" font-size="17" font-weight="700">${label}</text>`);
  for (const [index, mode] of ["raw", "auto", "text"].entries()) {
    const y = 121 + index * 63;
    svg.push(`<text x="${x}" y="${y + 17}" font-size="13">${mode.toUpperCase()}</text>`);
    const pair = data.filter(row => row.mode === mode);
    assert.equal(pair.length, 2);
    for (const [build, row] of pair.entries()) {
      const width = Math.round(row.seconds / ceiling * 200);
      const top = y + build * 18;
      svg.push(`<rect x="${x + 57}" y="${top}" width="${width}" height="12" rx="2" fill="${build ? "#096b68" : "#8496af"}"/>`);
      svg.push(`<text x="${x + 64 + width}" y="${top + 11}" font-size="12">${row.seconds.toFixed(2)} s</text>`);
    }
  }
}
svg.push("</g>", "</svg>");
console.log(svg.join("\n"));
