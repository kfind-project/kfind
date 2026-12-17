import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { once } from "node:events";
import { mkdtempSync, writeFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const [pkg, bin, data] = process.argv.slice(2);
const { createKfind } = await import(resolve(pkg, "node.js"));
const engine = await createKfind({ resourceProfile: "standard" });
const dir = mkdtempSync(join(tmpdir(), "kfind-compound-"));
const file = join(dir, "input.txt");
const run = (args, input) => {
  const p = spawnSync(bin, args, { input, encoding: "utf8" });
  assert.equal(p.status, 0, p.stderr);
  return p.stdout.trim();
};
const ranges = (output) =>
  output
    .trim()
    .split("\n")
    .flatMap((line) => {
      const { absolute_byte_offset: offset, spans } = JSON.parse(line);
      return spans.map(({ token }) => [
        offset + token.start,
        offset + token.end,
      ]);
    });
let seed = 1719;
async function streamed(args, input) {
  const p = spawn(bin, args);
  const exit = once(p, "close");
  let output = "",
    err = "";
  p.stdout.setEncoding("utf8").on("data", (c) => (output += c));
  p.stderr.on("data", (c) => (err += c));
  const bytes = Buffer.from(input);
  for (let i = 0; i < bytes.length;) {
    seed = (Math.imul(1664525, seed) + 1013904223) >>> 0;
    const end = i + 1 + (seed % 23);
    if (!p.stdin.write(bytes.subarray(i, end))) await once(p.stdin, "drain");
    i = end;
  }
  p.stdin.end();
  assert.deepEqual(await exit, [0, null], err);
  return ranges(output);
}
try {
  for (const [lemma, good, bad, span = good] of [
    // 격조사와 파생 접미사 내부에 겹친 후보만 제외하고 독립 동사의 전체 범위를 확인한다.
    ["서다", "앞에 서는", "GPU에서는", "서는"],
    ["서다", "옆에 서도", "제2조제3항에서도", "서도"],
    ["달다", "깃발을 다는", "VRAM보다는", "다는"],
    ["하다", "일을 하다", "수삽하다", "하다"],
    ["하다", "숙제를 하고", "굼튼튼하고", "하고"],
    ["하다", "일을 하다", "놀면하다", "하다"],
    ["두다", "놓아두어", "우르두어", "두어"],
    ["치다", "부딪치어", "발루치어", "치어"],
    ["걸다", "전화를 겁니다", "점을 묻는 겁니다", "겁니다"],
    ["걸다", "나는 겁니다", "비어 있는 겁니다", "겁니다"],
    ["걸다", "옷을 겁니까", "글을 읽는 겁니까", "겁니까"],
    ["사다", "무엇을 사는", "많은 사람", "사는"],
    ["살다", "집에 사는", "밝은 사람", "사는"],
    ["알다", "처음 안 사실입니다.", "안 됩니다.", "안"],
    ["알다", "이제 안 듯하다.", "안 바꿨습니까?", "안"],
    ["하다", "의결을 한 거니까요.", "공부했다", "한"],
    ["하다", "이미 한 걸까요?", "검증했습니다", "한"],
    ["사다", "책을 산 아이", "불가산 명사", "산"],
    ["살다", "서울에 산 아이", "불가산 명사", "산"],
    ["주다", "책을 읽어준 사람", "저수준 언어", "준"],
    ["줄다", "인구가 준 도시", "고수준 언어", "준"],
    ["나다", "타고난 재능", "나타난", "난"],
    ["지다", "불거진 문제", "사진", "진"],
    ["지다", "부서진 창문", "사진", "진"],
    ["째다", "상처를 째는 의사", "첫 번째는", "째는"],
    ["째다", "천을 째는 칼", "세 시간째는", "째는"],
    ["불다", "피리를 불러 왔다", "불러오는", "불러"],
    ["내다", "돈을 내려 했다", "내려받고", "내려"],
    ["물다", "먹이를 물러 갔다", "물러간다고", "물러"],
    // 춤을 자체도 명사형으로 일치하므로 목적어와 의도절을 분리해 검증한다.
    ["추다", "왈츠를 추려 했다", "추려서", "추려"],
    ["추다", "춤을", "추려서"],
    ["드리다", "말씀을 드렸잖아요", "질문드렸잖아요", "드렸잖아요"],
    ["드리다", "보여드리겠습니다", "말씀드리겠습니다", "드리겠습니다"],
    ["드리다", "보고를 드릴", "보고드릴", "드릴"],
    ["말씀드리다", "말씀드렸습니다", "말씀을 드렸습니다"],
    ["질문드리다", "질문드렸잖아요", "질문을 드렸잖아요"],
    ["드리다", "도와드렸다", "감사드립니다", "드렸다"],
    ["드리다", "보고를 드리고요", "말씀드리고요", "드리고요"],
    ["드리다", "자료를 드릴게요", "설명드릴게요", "드릴게요"],
    ["드리다", "선물을 드립니다", "축하드립니다", "드립니다"],
    ["보다", "보고 드렸다", "보고드리겠습니다", "보고"],
    ["보다", "보고 싶어", "보고된", "보고"],
    ["감다", "눈을 감지 마", "감지된", "감지"],
    ["감다", "눈을 감지 마", "감지입니다", "감지"],
    ["사다", "사고 싶어", "사고입니다", "사고"],
    ["가다", "먼저 가", "사용하기가", "가"],
    ["가다", "학교에 가", "믿어서가 아니라", "가"],
    ["늘다", "인구가 는 도시", "그렇지는 않아", "는"],
    ["나다", "새싹이 나요", "자르시나요", "나요"],
    ["나다", "열이 나요", "다녀오셨나요", "나요"],
    ["나다", "싹이 나", "않겠나", "나"],
    ["달다", "깃발을 다는 사람", "떠난다는", "다는"],
    ["달다", "이름표를 다는 사람", "걸린다는", "다는"],
    ["말다", "김밥을 만 사람", "합니다만", "만"],
    ["말다", "종이를 만 사람", "있는지만", "만"],
    ["말다", "종이를 만 사람", "보여야만", "만"],
    ["보다", "영화를 보다", "720p보다", "보다"],
    ["보다", "새를 보다", "임계값보다", "보다"],
    ["까다", "껍질을 까지", "2K까지", "까지"],
    ["까다", "껍질을 까지", "도시에까지", "까지"],
    ["차다", "공을 차도", "총장님조차도", "차도"],
    ["들다", "짐을 든 사람", "식으로든", "든"],
    ["보다", "보고 싶다", "심사보고한", "보고"],
    ["보다", "알아보고", "검사보고한", "보고"],
    ["주다", "용돈을 주기 위해", "주기적으로", "주기"],
    ["사다", "책을 사기 전에", "사기적으로", "사기"],
    ["걷다", "걷어붙이고", "돈을 걸다"],
    ["걷다", "걸어다녔다", "돈을 걸다"],
    ["내다", "내어보냈다", "내어보냈다힣"],
    ["내리다", "내려받았다", "내려받았다힣"],
    ["갈기다", "갈겨썼다", "갈겨쌌다"],
    ["쏘다", "쏴붙였다", "쏴붙였다힣"],
    ["사다", "사들였다", "사하라"],
    ["잣다", "자아올렸다", "잣아올렸다"],
    ["두르다", "둘러말하였다", "둘러말하았다"],
    ["걷다", "걷어붙여봤다", "돈을 걸다"],
    ["걷다", "돈을 걸었다", "돈을 걸다", "걸었다"],
    ["붙이다", "걷어붙여봤다", "사하라", "붙여봤다"],
    ["집다", "집어넣었다", "사하라"],
    ["갈다", "갈아입었다", "사하라"],
    ["기다", "기어올랐다", "사하라"],
    ["알다", "알아들었다", "사하라"],
    ["받아쓰다", "받아썼다", "받아쌌다"],
    ["듣다", "들었다", "들어맞았다"],
    ["사다", "샀다", "사하라"],
    ["굽다", "굽어살폈다", "굽어살피었다힣"],
    ["놓다", "놓아길렀다", "놓아기렀다"],
    // 후행 동사의 과거 선어말 어미만 남긴 입력과 완결된 합성 활용을 구별한다.
    ["건너다", "건너막았다", "건너막았"],
    ["건너다", "건너보냈다", "건너보냈"],
    ["나가다", "나가둥그러졌다", "나가둥그러졌"],
    ["나가다", "나가뻐드러졌다", "나가뻐드러졌"],
    // 나가곤은 별도 분석이 가능하므로 같은 선행 동사의 다른 미완성 활용과 대조한다.
    ["나가다", "나가곤드라졌다", "나가둥그러졌"],
    ["눕다", "누워먹었다", "누워먹었"],
    ["누르다", "눌러들었다", "눌러들었"],
    ["누르다", "눌러먹었다", "눌러먹었"],
    ["뜨다", "떠놀았다", "떠놀았"],
    ["모르다", "몰라뵈었다", "몰라뵈었"],
    ["자르다", "잘라맸다", "잘라맸"],
    ["추키다", "추켜잡았다", "추켜잡았"],
    ["꿰다", "꿰뚫었다", "꿰뚫었"],
    ["꿰다", "꿰맸다", "꿰맸"],
    ["꿰다", "꿰신었다", "꿰신었"],
    ["꿰다", "꿰입었다", "꿰입었"],
    ["꿰다", "꿰질렀다", "꿰질렀"],
    ["꿰다", "꿰찔렀다", "꿰찔렀"],
    // 꿰트리다의 뒷부분은 독립 동사 성분으로 이어지지 않는다.
    ["꿰다", "꿰서", "꿰트리다"],
    ["내리꿰다", "내리뀄다", "내리꿰힣"],
    ["덮쳐누르다", "덮쳐눌렀다", "덮쳐누렀다"],
    ["누르다", "덮쳐눌러봤다", "덮쳐누렀다", "눌러봤다"],
    ["파묻다", "파물었다", "파무렀다"],
    ["파묻다", "파묻었다", "파무렀다"],
    ["파다", "파묻었다", "파물었다"],
    ["짜깁다", "짜기웠다", "짜깁었다"],
    ["엎다", "엎어눌렀다", "엎어누렀다"],
    ["지르다", "질러갔다", "지르갔다"],
    ["닫다", "달아났다", "다라났다"],
    ["닫다", "닫았다", "다라났다"],
    ["날다", "날아돌았다", "날아돌았힣"],
    ["모다", "모아썼다", "모아쌌다"],
    ["사뜨다", "사떴다", "사땄다"],
    ["농트다", "농텄다", "농탔다"],
    ["내다", "내면", "내면화했습니다"],
    ["리다", "리냐", "뚫리냐"],
    ["리다", "리고", "썰리냐"],
    ["뚫리다", "뚫리냐", "뚫리냐힣"],
    ["썰리다", "썰리냐", "썰리냐힣"],
    ["사다", "사기", "사기횡령하다"],
    ["내면화하다", "내면화했습니다", "내면화했습니다힣"],
    ["사기횡령하다", "사기횡령했다", "사기횡령했다힣"],
    ["끌리다", "끌려다녔다", "끌려다녔다힣"],
    ["올리다", "올려세웠다", "올려세웠다힣"],
    ["치키다", "치켜세웠다", "치켜세웠다힣"],
    ["끄다", "꺼져가는", "꺼져가는힣"],
    ["무느다", "무너져가는", "무너져싶다"],
  ]) {
    const query = "v:" + lemma;
    const matcher = await engine.compile(query);
    try {
      const row = "😀 " + bad + " " + good + " " + good + " " + bad + "\n";
      const text =
        row.repeat(8) +
        row.normalize("NFD").repeat(8) +
        "힣".repeat(1000) +
        "\n";
      const expected = [];
      let offset = 0;
      for (const mode of ["NFC", "NFD"]) {
        for (let n = 0; n < 8; n++) {
          for (const prefix of [
            "😀 " + bad + " ",
            "😀 " + bad + " " + good + " ",
          ]) {
            const start =
              offset +
              prefix.normalize(mode).length +
              good.normalize(mode).indexOf(span.normalize(mode));
            expected.push([start, start + span.normalize(mode).length]);
          }
          offset += row.normalize(mode).length;
        }
      }
      assert.equal(expected.length, 32, query);
      for (const details of [true, false]) {
        const result = await matcher.search(text, { scope: "raw", details });
        assert.equal(result.progress.verification, "complete");
        assert.deepEqual(
          result.matches.map((m) => [m.start, m.end]),
          expected,
          query,
        );
      }
      const bytes = expected.map((pair) =>
        pair.map((i) => Buffer.byteLength(text.slice(0, i))),
      );
      const args = ["--data-dir", data, "--raw", "--threads", "1", query];
      writeFileSync(file, text);
      assert.deepEqual(ranges(run([...args, "--json", file])), bytes, query);
      assert.deepEqual(await streamed([...args, "--json"], text), bytes, query);
      assert.equal(Number(run([...args, "--count"], text)), 16, query);
      console.log(query, good, bytes.length);
    } finally {
      matcher.free();
    }
  }
} finally {
  engine.free();
  rmSync(dir, { recursive: true, force: true });
}
