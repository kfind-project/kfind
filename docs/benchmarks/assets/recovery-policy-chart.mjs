import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const [input] = process.argv.slice(2);
assert(input, "usage: node recovery-policy-chart.mjs OBSERVATIONS.jsonl");
const rows = readFileSync(input, "utf8").trimEnd().split("\n").map(line => JSON.parse(line));
const ksl = rows.find(row => row.corpus === "ksl-202");
const dubeolsik = rows.find(row => row.corpus === "dubeolsik");
assert(ksl && dubeolsik);
const labels = ["A", "B", "C"];
const latency = policy => policy.samples.map(sample => sample.latencyMs.p95).sort((a, b) => a - b)[2];
const costs = Object.fromEntries(labels.map(label => [label, latency(dubeolsik.policies[label])]));
const scale = Math.ceil(Math.max(...Object.values(costs)) * 10) / 10;
const panels = [
  { x: 32, title: "KSL 계약 범위 재현율", unit: "%", limit: 100,
    values: labels.map(label => ksl.policies[label].contract.recall * 100), digits: 1 },
  { x: 321, title: "KSL 지정 범위 정밀도", unit: "%", limit: 100,
    values: labels.map(label => {
      const { exact, returned } = ksl.policies[label].contract;
      return exact / returned * 100;
    }), digits: 1 },
  { x: 610, title: "두벌식 사례 지연 p95", unit: " ms", limit: scale,
    values: labels.map(label => costs[label]), digits: 3 },
];
const colors = ["#215a89", "#7162a5", "#40735b"];
const barWidth = 154;
const graphics = panels.map(({ x, title, unit, limit, values, digits }) => `
  <g transform="translate(${x} 0)">
    <text x="0" y="81" class="heading">${title}</text>
    ${values.map((value, index) => {
      const y = 117 + index * 37;
      return `<text x="1" y="${y + 15}" class="label">${labels[index]}</text>
    <rect x="24" y="${y}" width="${barWidth}" height="18" rx="2" fill="#e6eaf0"/>
    <rect x="24" y="${y}" width="${(barWidth * value / limit).toFixed(1)}" height="18" rx="2" fill="${colors[index]}"/>
    <text x="187" y="${y + 15}" class="label">${value.toFixed(digits)}${unit}</text>`;
    }).join("\n    ")}
  </g>`).join("\n");

console.log(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 900 288" role="img" aria-labelledby="title desc">
  <title id="title">복구 정책별 품질과 처리 비용</title>
  <desc id="desc">KSL 202건의 계약 범위 재현율과 지정 범위 정밀도, 두벌식 2,610건의 p95를 비교합니다.</desc>
  <style>
    text { font-family: system-ui, sans-serif; fill: #1c2635; font-variant-numeric: tabular-nums; }
    .title { font-size: 22px; font-weight: 700; }
    .heading { font-size: 16px; font-weight: 650; }
    .label, .note { font-size: 13px; }
  </style>
  <rect width="900" height="288" fill="#fafbfd"/>
  <text x="32" y="39" class="title">복구 정책별 품질과 처리 비용</text>${graphics}
  <text x="32" y="253" class="note">A 공개 Fuzzy　 B 국소 문법 근거 사용　 C 사전 원문 경쟁 해제</text>
</svg>`);
