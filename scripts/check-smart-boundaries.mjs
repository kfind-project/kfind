import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";

const [cli, data] = process.argv.slice(2);
// 단일 질의의 국소 활용과 명시한 관계는 따로 확인한다.
for (const [query, input, smart, precise = smart] of [
  ["adj:쓰다", "쓴 약", [[0, 3]]],
  ["adj:차다", "물이 차다", [[7, 13]]],
  ["adj:시다", "자두가 시다", [[10, 16]]],
  ["adj:시다", "지금 몇 시죠?", [[11, 17]]],
  ["adj:쓰다", "동화를 쓰지요.", [[10, 19]], []],
  ["adj:차다", "공을 차죠.", [[7, 13]], []],
  ["adj:쓰다", "보고서를 쓴 사람은 약이 쓰지요.", [[13, 16], [34, 43]]],
  ["adj:이다", "아니요, 우리 차례다.", [[0, 9], [24, 27]]],
  ["adj:이다", "아니요.", []],
  ["v:들다", "드신 드셨던", [[0, 6], [7, 16]]],
  ["니다", "읽습니다 읽었습니다 읽습니다만", []],
  ["니다", "갑니다 아닙니다", []],
  ["니다", "니다 니다는 “니다”", [[0, 6], [7, 16], [20, 26]]],
  ["니다", "학생입니다", [[9, 15]]],
  ["v:니다", "읽습니다", []],
  ["n:니다", "읽습니다", []],
  ["n:니다", "많습니다 높습니다", []],
  ["니다", "있습니다 먹었습니다 먹었습니다만", []],
  ["니다", "있습니다마는 했습니다마는", []],
  ["니다", "좋습니다", [[6, 12]]],
  ["니다", "니다만", [[0, 9]]],
  ["n:구름", "별빛구름", [[6, 12]]],
  ["v:었다", "었다", [[0, 6]]],
  ["v:있다", "있었다", [[0, 9]]],
  ["adj:없다", "없었다", [[0, 9]]],
  ["n:니까", "읽습니까", []],
  ["n:니까", "니까 니까는", [[0, 6], [7, 16]]],
  ["n:는데", "읽는데", []],
  ["n:는데", "는데", [[0, 6]]],
  ["v:읽다", "읽습니다 읽었습니다", [[0, 12], [13, 28]]],
  ["간다", "학교에 간다 칼을 간다 간다 역 간다는", [[10, 16], [24, 30], [31, 37], [42, 51]]],
  ["v:간다", "간다는", [[0, 6]]],
  ["v:가다", "학교에 간다", [[10, 16]]],
  ["v:갈다", "칼을 간다", [[7, 13]]],
]) {
  for (const [mode, expected] of [[[], smart], [["--precise"], precise]]) {
    const result = spawnSync(cli, ["--raw", "--json", "--data-dir", data, ...mode, query],
      { input, encoding: "utf8" });
    assert.equal(result.status, expected.length ? 0 : 1, query + " " + input + " " + result.stderr);
    const rows = result.stdout.trim().split("\n").filter(Boolean).map(JSON.parse);
    assert.deepEqual(rows.flatMap(r => r.spans.map(s => [s.token.start, s.token.end])), expected, input);
  }
}
for (const [noun, predicate, input, end] of [
  ["동화", "쓰다", "동화를 쓰지요.", 19], ["공", "차다", "공을 차죠.", 13],
]) {
  for (const pos of ["adj", "v"]) {
    const result = spawnSync(cli, ["--raw", "--json", "--data-dir", data,
      "--relation", "0:1:object", "n:" + noun + " " + pos + ":" + predicate], { input, encoding: "utf8" });
    assert.equal(result.status, pos === "v" ? 0 : 1, result.stderr);
    const rows = result.stdout.trim().split("\n").filter(Boolean).map(JSON.parse);
    assert.deepEqual(rows.map(r => [r.relationConfirmed, r.span]),
      pos === "v" ? [[true, { start: 0, end }]] : [], input);
  }
}
// 지정사의 축약과 앞 체언을 서로 다른 범위로 검증한다.
for (const host of ["선두주자", "종교", "친구", "학생"]) {
  for (const form of ["NFC", "NFD", "mixed"]) {
    const left = host.normalize(form === "NFD" ? "NFD" : "NFC");
    const endings = ["여야", "여야만", "이어야", "이어야만", "여야지"]
      .map(s => s.normalize(form === "NFC" ? "NFC" : "NFD"));
    const input = endings.map(s => left + s).join("\n");
    for (const mode of [[], ["--precise"]]) {
      for (const query of ["adj:이다", "n:" + host]) {
        const result = spawnSync(cli, ["--raw", "--json", "--data-dir", data, ...mode, query], {
          input, encoding: "utf8",
        });
        assert.equal(result.status, 0, result.stderr);
        const rows = result.stdout.trim().split("\n").filter(Boolean).map(JSON.parse);
        const start = Buffer.byteLength(left);
        const expected = endings.flatMap((suffix, i) => {
          // 받침 뒤 축약은 배제하되 명사 여야와 결합한 기존 명사 범위는 보존한다.
          if (host === "학생" && suffix.normalize().startsWith("여") &&
              (query === "adj:이다" || suffix.normalize() === "여야만")) return [];
          return [[i + 1, query === "adj:이다" ?
            {start, end: start + Buffer.byteLength(suffix)} : {start: 0, end: start}]];
        });
        assert.deepEqual(rows.flatMap(r => r.spans.map(s => [r.line, s.token])), expected, input + query);
      }
    }
  }
}
// 동사 활용의 전체 범위와 받침 뒤의 잘못된 지정사 축약을 구별한다.
for (const mode of [[], ["--precise"]]) {
  for (const [query, input, expected] of [
    ["adj:이다", "기울여야\n받아들여야", []],
    ["adj:이다", "등급은 하여야 한다.", ["여야"]],
    ["v:하다", "판단을 하여야", ["하여야"]],
    ["v:제공하다", "비용을 제공하여야만", ["제공하여야만"]],
    ["v:기울이다", "기울여야", ["기울여야"]],
    ["v:받아들이다", "받아들여야", ["받아들여야"]],
  ]) {
    const result = spawnSync(cli, ["--raw", "--json", "--data-dir", data, ...mode, query], {
      input, encoding: "utf8",
    });
    assert.equal(result.status, expected.length ? 0 : 1, result.stderr);
    const rows = result.stdout.trim().split("\n").filter(Boolean).map(JSON.parse);
    assert.deepEqual(rows.flatMap(r => r.spans.map(s => s.surface)), expected, input + query);
  }
}
// 접미사 -경과 후속 조사·지정사의 완결 여부를 단위의 원문 좌표와 함께 확인한다.
for (const [number, unit, ending] of [
  ["5", "세기", "경"], ["7", "세기", "경이고"], ["3", "세기", "경이다"],
  ["11", "세기", "경부터"], ["9", "시", "경이었다"], ["4", "월", "경입니다"],
]) {
  for (const form of ["NFC", "NFD", "mixed"]) {
    const word = unit.normalize(form === "NFC" ? "NFC" : "NFD");
    const tail = ending.normalize(form === "NFD" ? "NFD" : "NFC");
    const lines = ["", " "].map(gap => number + gap + word + tail);
    if (form === "mixed") lines.push(number + word + ending.replace("경", "경"));
    for (const mode of [[], ["--precise"]]) {
      for (const query of [unit, "n:" + unit]) {
        const result = spawnSync(cli, ["--raw", "--json", "--data-dir", data, ...mode, query],
          { input: lines.join("\n"), encoding: "utf8" });
        assert.equal(result.status, 0, lines + result.stderr);
        const rows = result.stdout.trim().split("\n").map(JSON.parse);
        assert.deepEqual(rows.map(r => r.spans.map(s => s.token)), lines.map((_, i) => [
          { start: number.length + i % 2, end: number.length + i % 2 + Buffer.byteLength(word) },
        ]), lines + query);
      }
    }
  }
}
for (const [host, tail, lemma, matched] of [
  ["먹어", "보았다", "보다", true], ["읽어", "주었다", "주다", true],
  ["기뻐", "했다", "하다", true], ["어려워", "했다", "하다", true],
  ["좋아", "했다", "하다", true], ["싫어", "했다", "하다", true],
  ["무서워", "했다", "하다", true], ["조용해", "졌다", "지다", false],
  ["읽어", "드렸다", "드리다", true], ["말씀을 ", "드렸다", "드리다", true],
  ["숙제를 ", "했다", "하다", true], ["책을 ", "봤다", "보다", true],
]) {
  for (const form of ["NFC", "NFD", "mixed"]) {
    const left = host.normalize(form === "NFD" ? "NFD" : "NFC");
    const input = left + tail.normalize(form === "NFC" ? "NFC" : "NFD");
    const result = spawnSync(cli, ["--raw", "--json", "--precise", "--data-dir", data, lemma], {
      input, encoding: "utf8",
    });
    assert.equal(result.status, matched ? 0 : 1, input + result.stderr);
    if (!matched) continue;
    const { spans } = JSON.parse(result.stdout);
    assert.deepEqual(spans.map(s => s.token), [
      { start: Buffer.byteLength(left), end: Buffer.byteLength(input) },
    ], input);
    assert(spans[0].origins.every(o => !o.fine_pos.startsWith("auxiliary-")), input);
    assert.equal(spans[0].precision.alternatives.some(a =>
      a.role === "auxiliary" && a.predicate === lemma && a.predicate_pos === "VX" && a.supports_query_origin
    ), false, input);
  }
}
// 융합된 어미를 원래 질의의 활용과 같은 범위에서 대조한다.
for (const [lemma, prefix, word] of [
  ["기뻐하다", "", "기뻐했다"], ["어려워하다", "", "어려워했다"],
  ["좋아하다", "", "좋아했다"], ["싫어하다", "", "싫어했다"],
  ["드리다", "말씀을 ", "드렸다"],
  ["지다", "해가 ", "졌다"],
  ["던지다", "공을 ", "던졌다"],
  ["마시다", "물을 ", "마셨다"],
  ["보이다", "산이 ", "보인다"],
  ["움직이다", "기차가 ", "움직인다"],
]) {
  for (const form of ["NFC", "NFD", "mixed"]) {
    const left = prefix.normalize(form === "NFD" ? "NFD" : "NFC");
    const input = left + word.normalize(form === "NFC" ? "NFC" : "NFD");
    for (const query of [lemma, "v:" + lemma]) {
      const result = spawnSync(cli, ["--raw", "--json", "--precise", "--data-dir", data, query], {
        input, encoding: "utf8",
      });
      assert.equal(result.status, 0, input + query + result.stderr);
      const { spans } = JSON.parse(result.stdout);
      assert.deepEqual(spans.map(s => s.token), [
        { start: Buffer.byteLength(left), end: Buffer.byteLength(input) },
      ], input);
      const supported = spans[0].precision.alternatives.filter(a =>
        a.predicate === lemma && a.supports_query_origin
      );
      assert(supported.some(a => a.role === "final" && a.predicate_pos === "VV"), input + query);
      assert(!supported.some(a => a.predicate_pos === "VX"), input + query);
    }
  }
}
// 조사와 표면이 같은 파생 접사·연결 어미의 완결 경로를 확인한다.
for (const [noun, wrongParticle] of [
  ["시작", "를"], ["겨냥", "를"], ["맹신", "를"], ["제공", "를"],
  ["의미", "을"], ["생각", "를"], ["협동", "를"], ["사용", "를"],
]) {
  for (const form of ["NFC", "NFD", "mixed"]) {
    const base = noun.normalize(form === "NFD" ? "NFD" : "NFC");
    const tail = "하며".normalize(form === "NFC" ? "NFC" : "NFD");
    for (const mode of [[], ["--precise"]]) {
      for (const query of [noun, "n:" + noun, "v:" + noun + "하다"]) {
        const input = base + tail;
        const result = spawnSync(cli, ["--raw", "--json", "--data-dir", data, ...mode, query], {
          input, encoding: "utf8",
        });
        assert.equal(result.status, 0, input + query + result.stderr);
        const end = Buffer.byteLength(query.startsWith("v:") ? input : base);
        assert.deepEqual(JSON.parse(result.stdout).spans.map(s => s.token), [{ start: 0, end }], input);
      }
      // 잘못된 목적격 이형태에는 파생 경로도 없다.
      const invalid = spawnSync(cli, ["--raw", "--json", "--data-dir", data, ...mode, "n:" + noun], {
        input: base + wrongParticle, encoding: "utf8",
      });
      assert.equal(invalid.status, 1, invalid.stdout + invalid.stderr);
      assert.equal(invalid.stdout, "");
    }
  }
}
// 같은 열거에서 명사와 지정사 질의는 겹치지 않는 원문 범위를 가리킨다.
for (const [noun, next] of [["연장", "확대다"], ["자화상", "기록이다"], ["학생", "선수다"]]) {
  for (const form of ["NFC", "NFD", "mixed"]) {
    const host = noun.normalize(form === "NFD" ? "NFD" : "NFC");
    const ending = "이요".normalize(form === "NFC" ? "NFC" : "NFD");
    const n = Buffer.byteLength(host);
    const stop = n + Buffer.byteLength(ending);
    for (const mode of [[], ["--precise"]]) {
      for (const query of [noun, "n:" + noun, "adj:이다"]) {
        for (const gap of [" ", ", "]) {
          const input = host + ending + gap + next;
          const result = spawnSync(cli, ["--raw", "--json", "--data-dir", data, ...mode, query], {
            input, encoding: "utf8",
          });
          assert.equal(result.status, 0, input + query + result.stderr);
          const spans = JSON.parse(result.stdout).spans.filter(s => s.token.start < stop);
          const copula = query === "adj:이다";
          assert.deepEqual(spans.map(s => s.token), [copula ? { start: n, end: stop } : { start: 0, end: n }], input);
          assert.equal(spans[0].origins.some(o => o.rules.includes("particle.subject")), false);
          if (copula) assert(spans[0].origins.some(o => o.rules.includes("ending.copula-enumerative-yo")));
        }
      }
      // 줄바꿈이나 어절 안쪽의 요는 열거 연결형의 오른쪽 경계가 아니다.
      const control = spawnSync(cli, ["--raw", "--json", "--data-dir", data, ...mode, "adj:이다"], {
        input: host + ending + "\n" + host + ending + "금표", encoding: "utf8",
      });
      assert.equal(control.status, 1, control.stdout + control.stderr);
      assert.equal(control.stdout, "");
      const subject = spawnSync(cli, ["--raw", "--json", "--data-dir", data, ...mode, "n:" + noun], {
        input: host + "이 필요하다.", encoding: "utf8",
      });
      assert.equal(subject.status, 0, subject.stderr);
      const spans = JSON.parse(subject.stdout).spans;
      assert.deepEqual(spans.map(s => s.token), [{ start: 0, end: n + 3 }]);
      assert(spans[0].origins.some(o => o.rules.includes("particle.subject")));
    }
  }
}
// 뒤 어절의 일부만 의존 명사와 겹치면 앞 명사 전체도 보존한다.
for (const [left, noun, right] of [
  ["아니면, ", "파일", "시스템"],
  ["아니라 ", "과일", "자료"],
  ["아니면 ", "할인", "내용"],
]) {
  for (const form of ["NFC", "NFD", "mixed"]) {
    const prefix = left.normalize(form === "NFC" ? "NFC" : "NFD");
    const word = noun.normalize(form === "NFD" ? "NFD" : "NFC");
    const text = prefix + word + " " + right.normalize(form === "NFC" ? "NFC" : "NFD");
    for (const query of [noun, "n:" + noun, "(n:" + noun + " | n:도서관) n:" + right]) {
      for (const mode of [[], ["--precise"]]) {
        const result = spawnSync(cli, ["--raw", "--json", "--data-dir", data, ...mode, query], {
          input: text, encoding: "utf8",
        });
        assert.equal(result.status, 0, text + query + result.stderr);
        const { spans } = JSON.parse(result.stdout);
        const end = Buffer.byteLength(prefix + word);
        const expected = [{ start: Buffer.byteLength(prefix), end }];
        if (query.startsWith("(")) expected.push({ start: end + 1, end: Buffer.byteLength(text) });
        assert.deepEqual(spans.map(s => s.token), expected, text + query);
      }
    }
  }
}
for (const [query, prefix, surface] of [
  ["adj:아니다", "답이 ", "아니었던가요"],
  ["adj:좋다", "날씨가 ", "좋았던가요"],
  ["v:먹다", "밥을 ", "먹던가요"],
  ["v:읽다", "책을 ", "읽으시던가요"],
  ["adj:이다", "그때도 학생", "이던가요"],
]) {
  for (const form of ["NFC", "NFD", "mixed"]) {
    const token = form === "mixed" ? surface.slice(0, -1).normalize("NFD") + "요" : surface.normalize(form);
    const text = prefix + token;
    for (const mode of [[], ["--precise"]]) {
      const result = spawnSync(cli, ["--raw", "--json", "--data-dir", data, ...mode, query], {
        input: text + "? " + text + "금표", encoding: "utf8",
      });
      assert.equal(result.status, 0, text + result.stderr);
      const { spans } = JSON.parse(result.stdout);
      assert.deepEqual(spans.map(s => s.token), [
        { start: Buffer.byteLength(prefix), end: Buffer.byteLength(text) },
      ], text);
      assert(spans[0].origins.some(o => o.rules.slice(-2).join("/") ===
        "ending.retrospective-question-deon/ending.polite-yo"), text);
    }
  }
}
// 같은 표면의 본동사 활용과 두 모드의 전체 범위를 확인한다.
for (const [lemma, host, verb] of [
  ["하다", "숙제를", "했다"],
  ["하다", "일을", "하고"],
  ["주다", "선물을", "주었다"],
  ["드리다", "말씀을", "드렸다"],
  ["보다", "책을", "봤다"],
  ["하다", "읽기를", "했다"],
  ["하다", "읽어야", "한다"],
  ["하다", "가고자", "한다"],
  ["하다", "가려고", "했다"],
  ["하다", "웃게", "했다"],
  ["하다", "먹어야만", "했다"],
  ["되다", "읽어야", "된다"],
  ["하다", "읽기는", "했다"],
  ["주다", "읽어", "주었다"],
  ["보다", "읽어", "봤다"],
  ["보다", "설명해", "봤다"],
  ["보다", "공부해", "봤다"],
  ["보다", "설명해", "보았다"],
  ["보다", "설명을", "봤다"],
  ["주다", "설명해", "줬다"],
  ["주다", "조사해", "줬다"],
  ["보다", "건강해", "봤다"],
  ["보다", "설명해 그걸", "봤다"],
  ["보다", "설명해.", "봤다"],
  ["드리다", "보여", "드렸다"],
]) {
  for (const form of ["NFC", "NFD", "mixed"]) {
    const prefix = host.normalize(form === "NFC" ? "NFC" : "NFD") + " ";
    const input = prefix + verb.normalize(form === "NFD" ? "NFD" : "NFC");
    for (const mode of [[], ["--precise"]]) {
      const main = spawnSync(cli, ["--raw", "--json", "--data-dir", data, ...mode, "v:" + lemma], {
        input, encoding: "utf8",
      });
      assert.equal(main.status, 0, input + main.stderr);
      const forced = JSON.parse(main.stdout).spans;
      assert.deepEqual(forced.map(s => s.token), [
        { start: Buffer.byteLength(prefix), end: Buffer.byteLength(input) },
      ], input);
      assert.deepEqual([...new Set(forced.flatMap(s => s.origins.map(o => o.fine_pos)))], ["verb"], input);
      const result = spawnSync(cli, ["--raw", "--json", "--data-dir", data, ...mode, lemma], {
        input, encoding: "utf8",
      });
      assert.equal(result.status, 0, input + result.stderr);
      const { spans } = JSON.parse(result.stdout);
      assert.deepEqual(spans.map(s => s.token), [
        { start: Buffer.byteLength(prefix), end: Buffer.byteLength(input) },
      ], input);
      const roles = new Set(spans[0].origins.map(o => o.fine_pos));
      assert(roles.has("verb"), input);
      assert.equal(roles.has("auxiliary-verb"), false, input);
      if (mode.length) {
        assert.equal(spans[0].precision.alternatives.some(a =>
          a.predicate === lemma && a.predicate_pos === "VX" && a.supports_query_origin
        ), false, input);
      }
    }
  }
}
// '건'의 선행 관형형 검증은 이웃의 정규화 길이에 따라 완료 여부를 결정한다.
for (const length of [28, 29, 64, 65]) {
  for (const form of ["NFC", "NFD"]) {
    const input = "각".repeat(length).normalize(form) + " 건 좋다.";
    const result = spawnSync(cli, ["--raw", "--json", "--data-dir", data, "n:것"], {
      input, encoding: "utf8",
    });
    assert.equal(result.stdout, "");
    assert.equal(result.status, length > 64 ? 2 : 1, form + length);
    if (length > 64) assert.match(result.stderr, /: partial\s*$/);
  }
}
// 완성형과 자모 분해형의 어절 전체가 같은 정규화 예산에 들어간다.
for (const form of ["NFC", "NFD"]) {
  for (const length of [39, 64, 65]) {
    const text = ("각".repeat(length - 5) + "복지가족부").normalize(form);
    const result = spawnSync(
      cli,
      ["--raw", "--json", "--data-dir", data, "v:가다"],
      {
        input: text,
        encoding: "utf8",
      },
    );
    assert.equal(result.stdout, "");
    assert.equal(result.status, length > 64 ? 2 : 1, form + length);
    if (length > 64) assert.match(result.stderr, /: partial\s*$/);
  }
}
for (const [query, text, expected] of [
  ["v:하다", "공부를 했다", [[10, 16]]],
  ["v:하다", "공부했다", []],
  ["v:하다", "행복했다", []],
  [
    "n:숙제 v:하다",
    "숙제를 했다",
    [
      [0, 9],
      [10, 16],
    ],
  ],
  ["v:걷다", "돈을 걸었다", [[7, 16]]],
  ["v:걷다", "길을 걸었다", [[7, 16]]],
  ["v:걷다", "돈을 걸다", []],
  ["v:나다", "나는 학생이다", [[0, 6]]],
  ["v:날다", "나는 학생이다", [[0, 6]]],
  ["v:나다", "나는 새다", [[0, 6]]],
  ["v:날다", "나는 듯하다", [[0, 6]]],
  ["v:대다", "대가리 하나", [[0, 9]]],
  ["v:가다", "대가리 하나", [[3, 9]]],
  [
    "v:살다",
    "고단한 삶을 살았다",
    [
      [10, 16],
      [17, 26],
    ],
  ],
  ["v:세다", "주세요", []],
  ["n:세", "내세우는", []],
  ["n:기", "자기를", []],
  ["v:나다", "나는 듯하다", [[0, 6]]],
  ["v:날다", "나는 새다", [[0, 6]]],
  ["v:하다", "한 거잖아요", [[0, 3]]],
  ["v:되다", "의사가 됐다", [[10, 16]]],
  ["v:되다", "승인됐다", []],
  ["v:보다", "영화를 봤을 때 웃었다.", [[10, 16]]],
  ["v:오다", "집에 왔을 때 비가 내렸다.", [[7, 13]]],
  ["v:보다", "사과를 먹어 봤는데 맛있었다.", [[17, 26]]],
  ["v:보다", "책을 읽어 봤는데 재미있었다.", [[14, 23]]],
  ["adj:낫다", "병이 낫게 하려면 쉬어야 한다.", [[7, 13]]],
  ["v:하다", "나는 할 수 있다.", [[7, 10]]],
  ["adj:있다", "나는 할 수 있다.", [[15, 21]]],
  ["v:먹다", "저도 먹을 수 있어요.", [[7, 13]]],
  ["adj:있다", "저도 먹을 수 있어요.", [[18, 27]]],
  ["n:분야", "어느 분야에서든 배울 수 있다.", [[7, 22]]],
  ["n:학교", "학교에서든지 집에서든지 공부한다.", [[0, 18]]],
  ["n:집", "학교에서든지 집에서든지 공부한다.", [[19, 34]]],
  ["v:들다", "짐을 든 사람이 학교에서든 집에서든 쉬었다.", [[7, 10]]],
  ["n:역사", "역사까지를 다뤘다.", [[0, 15]]],
  ["n:선택", "선택까지를 기록했다.", [[0, 15]]],
  ["n:중반", "중반까지가 중요하다.", [[0, 15]]],
  ["n:고통", "고통만큼이나 큰 고통을 겪었다.", [[0, 18], [23, 32]]],
  ["n:열정", "열정만큼이나 노력이 중요하다.", [[0, 18]]],
  ["n:원작", "원작만큼의 감동을 받았다.", [[0, 15]]],
  ["v:관하다", "그 일에 관해선 아는 게 없다.", [[11, 20]]],
  ["v:받다", "받아선 안 된다.", [[0, 9]]],
  ["v:따라가다", "따라가자니 힘들다.", [[0, 15]]],
  ["따라가다", "따라가자니 힘들다.", [[0, 15]]],
  ["v:읽다", "읽자니 읽자니까", [[0, 9], [10, 22]]],
  ["v:먹다", "먹자니".normalize("NFD"), [[0, 21]]],
  ["v:먹다", "먹" + "자니".normalize("NFD"), [[0, 15]]],
  ["adj:작다", "작자니", []],
  ["n:노동자", "노동자니까", [[0, 9]]],
  ["pro:나", "나와선 안 된다.", []],
  ["pro:나", "나와선 안 된다.".normalize("NFD"), []],
  ["pro:나", "나와" + "선".normalize("NFD") + " 안 된다.", []],
  ["n:나", "나와선 안 된다.", []],
  ["n:돌아", "돌아와선 안 된다.", []],
  ["v:나오다", "나와선 안 된다.", [[0, 9]]],
  ["v:돌아오다", "돌아와선 안 된다.", [[0, 12]]],
  ["pro:나", "나와 선을 그었다.", [[0, 6]]],
  ["pro:나", "나와는 다르다.", [[0, 9]]],
  ["v:걷다", "걸어선 안 된다.", [[0, 9]]],
  ["v:먹다", "먹선으로 그렸다. 먹어선 안 된다.", [[24, 33]]],
  ["v:서다", "앞에 나선 사람을 봤다.", [[10, 13]]],
  ["v:나서다", "앞에 나선 사람을 봤다.", [[7, 13]]],
  ["n:나선", "나선 구조를 봤다.", [[0, 6]]],
]) {
  const result = spawnSync(
    cli,
    ["--raw", "--json", "--data-dir", data, query],
    { input: text, encoding: "utf8" },
  );
  assert.equal(result.status, expected.length ? 0 : 1, text + result.stderr);
  const spans = result.stdout
    .trim()
    .split("\n")
    .filter(Boolean)
    .flatMap((line) =>
      JSON.parse(line).spans.map(({ token }) => [token.start, token.end]),
    );
  assert.deepEqual(spans, expected, query + " " + text);
}

// 지/VA는 질다의 ㄹ 탈락형이다. 피동 구성과 독립 동사, 형용사의 범위를 나누어 검사한다.
for (const form of ["NFC", "NFD", "mixed"]) {
  for (const [query, prefix, word, suffix, expected] of [
    ["지다", "눈으로 ", "만들어진", " 인형이다.", false],
    ["v:지다", "눈으로 ", "만들어진", " 인형이다.", false],
    ["adj:지다", "눈으로 ", "만들어진", " 인형이다.", false],
    ["만들다", "눈으로 ", "만들어진", " 인형이다.", true],
    ["만들어지다", "눈으로 ", "만들어진", " 인형이다.", true],
    // 지- + -어지다로도 생성되는 전체 어절은 유지한다.
    ["지다", "새로 ", "지어진", " 집이다.", true],
    ["지다", "이미 ", "주어진", " 조건이다.", false],
    ["지다", "경기에서 ", "진", " 선수다.", true],
    ["v:지다", "경기에서 ", "진", " 선수다.", true],
    ["adj:질다", "오늘은 ", "진", " 밥을 먹었다.", true],
    ["질다", "오늘은 ", "진", " 밥을 먹었다.", true],
  ]) {
    const left = prefix.normalize(form === "NFD" ? "NFD" : "NFC");
    const token = form === "mixed" ? word[0].normalize("NFD") + word.slice(1) : word.normalize(form);
    const input = left + token + suffix.normalize(form === "NFC" ? "NFC" : "NFD");
    for (const mode of [[], ["--precise"]]) {
      const p = spawnSync(cli, ["--raw", "--json", "--data-dir", data, ...mode, query], {
        input, encoding: "utf8",
      });
      assert.equal(p.status, expected ? 0 : 1, input + query + p.stderr);
      if (expected) {
        assert.deepEqual(JSON.parse(p.stdout).spans.map(s => s.token), [
          { start: Buffer.byteLength(left), end: Buffer.byteLength(left + token) },
        ], input + query);
      }
    }
  }
}
// 후행 보조 용언은 앞말의 범위와 문법 관계를 검증할 때 사용한다.
for (const [query, text, surface] of [
  ["먹다", "먹어보았다", "먹어보았다"],
  ["하다", "하고 있다", "하고"],
  ["읽다", "읽지 않았다", "읽지"],
  ["먹다", "먹고 싶다", "먹고"],
  ["싶다", "먹고 싶다. 먹고 싶었다.", "싶다"],
  ["(adj:싶다|v:읽다)", "먹고 싶었다. 읽었다.", "읽었다"],
  ["말다", "하지 마라. 그림을 말았다.", "말았다"],
  ["lit:마라", "하지 마라. 그림을 말았다.", "마라"],
]) {
  const p = spawnSync(cli, ["--raw", "--json", "--data-dir", data, query], {
    input: text, encoding: "utf8",
  });
  assert.equal(p.status, 0, p.stderr + text);
  const start = Buffer.byteLength(text.slice(0, text.indexOf(surface)));
  assert.deepEqual(JSON.parse(p.stdout).spans.map(s => s.token), [
    { start, end: start + Buffer.byteLength(surface) },
  ], text);
}

const fuzzy = spawnSync(
  cli,
  ["--raw", "--json", "--data-dir", data, "--fuzzy", "v:걷다"],
  { input: "돈을 걸다\n돈을 걸었다", encoding: "utf8" },
);
assert.equal(fuzzy.status, 0, fuzzy.stderr);
const [edited, original] = fuzzy.stdout.trim().split("\n").map(JSON.parse);
assert.deepEqual(
  edited.spans.map((s) => s.token),
  [{ start: 7, end: 13 }],
);
const [edit] = edited.spans[0].recoveries;
assert.equal(edit.corrected, "걷다");
assert.equal(edit.rule, "hangul-typo.replace-jamo");
assert.deepEqual(edit.absolute_source_edits, [{ start: 7, end: 10 }]);
assert.deepEqual(
  original.spans.map((s) => s.token),
  [{ start: 7, end: 16 }],
);
assert.equal(original.spans[0].recoveries?.length ?? 0, 0);

for (const mode of ["--fuzzy", "--fuzzy-recall"]) {
  for (const precise of [[], ["--precise"]]) {
    for (const form of ["NFC", "NFD"]) {
      for (const [query, raw, corrected] of [
        ["v:보다", "봣을", "봤을"],
        ["v:오다", "왓을", "왔을"],
      ]) {
        const prefix = "🙂 ";
        const start = Buffer.byteLength(prefix);
        const result = spawnSync(
          cli,
          ["--raw", "--json", "--data-dir", data, mode, ...precise, query],
          { input: prefix + (raw + "때").normalize(form), encoding: "utf8" },
        );
        assert.equal(result.status, 0, raw + result.stderr);
        const { spans } = JSON.parse(result.stdout);
        assert.deepEqual(
          spans.map((s) => s.token),
          [{ start, end: start + Buffer.byteLength(raw.normalize(form)) }],
        );
        const [repair] = spans[0].recoveries;
        assert.equal(repair.corrected, corrected);
        assert.deepEqual(repair.absolute_source_edits, [
          { start, end: start + Buffer.byteLength(raw[0].normalize(form)) },
        ]);
      }
      const blocked = spawnSync(
        cli,
        ["--raw", "--json", "--data-dir", data, mode, ...precise, "v:보다"],
        {
          input: "X봣는데 봣을X 봣을사람 먹어봣는데 읽어봣는데".normalize(form),
          encoding: "utf8",
        },
      );
      assert.equal(blocked.status, 1, blocked.stdout + blocked.stderr);
      assert.equal(blocked.stdout, "");
      for (const modifier of ["할", "먹을"]) {
        const prefix = (modifier + " ").normalize(form);
        const start = Buffer.byteLength(prefix);
        const end = start + Buffer.byteLength("수".normalize(form));
        const result = spawnSync(
          cli,
          ["--raw", "--json", "--data-dir", data, mode, ...precise, "n:수"],
          {
            input: prefix + "수있다 먹고 수있다".normalize(form),
            encoding: "utf8",
          },
        );
        assert.equal(result.status, 0, result.stderr);
        const { spans } = JSON.parse(result.stdout);
        assert.deepEqual(spans.map((span) => span.token), [{ start, end }]);
        assert.deepEqual(spans[0].recoveries[0].absolute_source_edits, [
          { start: end, end },
        ]);
      }
      for (const [noun, raw] of [
        ["음악", "음아겡"],
        ["수학", "수하겡"],
      ]) {
        const observed = raw.normalize(form);
        const result = spawnSync(
          cli,
          ["--raw", "--json", "--data-dir", data, mode, ...precise, "n:" + noun],
          {
            input: observed + " " + observed + "도",
            encoding: "utf8",
          },
        );
        assert.equal(result.status, 0, result.stderr);
        const { spans } = JSON.parse(result.stdout);
        assert.equal(spans.length, 1);
        const end = Buffer.byteLength(observed);
        assert.deepEqual(spans[0].token, { start: 0, end });
        assert.deepEqual(spans[0].core, {
          start: 0,
          end: Buffer.byteLength(raw.slice(0, 2).normalize(form)),
        });
        const [edit] = spans[0].recoveries;
        assert.equal(edit.rule, "dubeolsik.transpose-keys");
        assert.equal(edit.corrected, noun + "에");
        assert.deepEqual(edit.absolute_source_edits, [
          { start: Buffer.byteLength(raw[0].normalize(form)), end },
        ]);
      }
    }
  }
}
