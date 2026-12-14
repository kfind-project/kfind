// 질의, 의도한 원문, 정확한 token 목록. 같은 어절의 이름 용례와 오타를 구분한다.
import { spawnSync } from "node:child_process";
import assert from "node:assert/strict";

const cases = [
  ["n:신발", "신팔을 만났다."],
  ["n:신발", "신팔을 면접했다."],
  ["n:파티", "파타를 초청했다."],
  ["n:가을", "가울에는 유적이 많다."],
  ["n:피로", "피료를 담당자로 지정했다."],
  ["n:일보", "일본에 방문했다."],
  ["n:일보", "일본에서 일했다."],
  ["n:영화", "영화과 학생"],
  ["n:영화와", "영화과 학생"],
  ["adj:적합하다", "적당한 크기를 고르세요."],
  ["adj:적합하다", "적당하게 정했다."],
  ["v:만들다", "만둘입니다."],
  ["v:바뀌다", "사진이 찍혔다."],
  ["n:학교", "문학 교사와 대화했다."],
  ["n:비빔밥", "빔밥"],
  ["n:자전거", "자거전거을"],
  ["n:신발", "신팔을 신었다.", "신팔을"],
  ["n:파티", "생일 파타를 열었다.", "파타를"],
  ["n:가을", "가울에는 낙엽이 진다.", "가울에는"],
  ["n:피로", "잠으로 피료를 풀었다.", "피료를"],
  ["adv:그래서", "그레서 고쳤어요.", "그레서"],
  ["n:영화", "영화 를 봤다.", "영화", "영화 를"],
  ["n:학교", "학교 에서도 배웠다.", "학교", "학교 에서도"],
  ["n:라벨", "이것은 라벨이다다.", "라벨"],
  ["n:학생", "나는 학생이다다.", "학생"],
  ["n:비빔밥", "빔밥도 먹었다.", "빔밥도"],
  ["n:자전거", "자거전거를 탔다.", "자거전거를"],
  ["v:돕다", "친구를 돕았습니다.", "돕았습니다"],
  ["adj:춥다", "어제는 춥었습니다.", "춥었습니다"],
  ["v:만들다", "문서를 만둘습니다.", "만둘습니다"],
  ["v:흔들다", "손을 흔들습니다.", "흔들습니다"],
  ["v:바뀌다", "설정이 바꼈다.", "바꼈다"],
  ["v:사귀다", "친구를 사겼어요.", "사겼어요"],
  ["n:신발", "신발을 샀다.", "신발을"],
  ["v:만들다", "문서를 만듭니다.", "만듭니다"],
];

const [binary, resources] = process.argv.slice(2);
for (const precise of [false, true]) {
  for (const option of ["--fuzzy", "--fuzzy-recall"]) {
    const errors = [];
    const totals = [0, 0, 0, 0];
    for (const [query, text, ...tokens] of cases) {
      const args = ["--data-dir", resources, "--json", "--raw", option];
      if (precise) args.push("--precise");
      const { stdout, stderr, status } = spawnSync(
        binary,
        [...args, query, "-"],
        {
          input: text,
          encoding: "utf8",
        },
      );
      assert.ok(status === 0 || status === 1, stderr);
      const spans = stdout ? JSON.parse(stdout).spans : [];
      const expected = tokens.map((token) => {
        const start = Buffer.byteLength(text.slice(0, text.indexOf(token)));
        return [start, start + Buffer.byteLength(token)];
      });
      const actual = spans.map(({ token }) => [token.start, token.end]);
      const found = actual.filter(([s, e]) =>
        expected.some(([a, b]) => s === a && e === b),
      ).length;
      totals[0] += found;
      totals[1] += actual.length - found;
      totals[2] += Number(!actual.length && !expected.length);
      totals[3] += expected.length - found;
      if (JSON.stringify(actual) !== JSON.stringify(expected))
        errors.push([query, text, actual]);
    }
    console.log(JSON.stringify({ option, precise, totals, errors }));
  }
}
