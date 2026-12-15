import tempfile
import unittest
from pathlib import Path

from task_search import matches_from_json, score
from operations import prepare_trial, summarize_trial, validate
from edit_replay import compare, edit


class TaskSearchTests(unittest.TestCase):
    def test_no_answer_files_and_timeout_is_not_absence(self):
        from rounds import details
        row = dict(id="N", prompt="존재 여부 확인", anchor="금지", file="*",
                   replacement="-", kind="absent")
        case = (row, set(), {Path("a"): b"source"})
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder) / "trial"
            prompt = prepare_trial([case], "N", root)
            self.assertNotIn(row["anchor"], prompt)
            self.assertEqual({p.name for p in root.iterdir()}, {"a"})
        # 시간 초과의 빈 출력은 부재 확인에 실패한 것으로 집계한다.
        event = dict(status="timeout", partial_hex="", bytes=0, ms=60000, matches=[])
        trial = dict(events=[event], summary=summarize_trial([event], set()))
        self.assertFalse(details(case, trial, matches_from_json)["strict"])
        event.update(status=1, stdout="", command=["rg"], bytes=1)
        # 원시 출력과 길이가 다르면 검증이 실패해야 한다.
        with self.assertRaisesRegex(ValueError, "stdout mismatch"):
            details(case, trial, matches_from_json)

    def test_byte_edits_and_strict_tree(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            path = root / "a"
            other = root / "b"
            other.write_bytes(b"keep")
            for eof in (b"", b"\n", b"\r\n", b"\n\n"):
                original = "\ufeff가🙂\r\nx\na a".encode() + eof
                files = {Path("a"): original, Path("b"): b"keep"}
                path.write_bytes(original)
                edit(path, {3}, b"a", b"bc")
                expected = "\ufeff가🙂\r\nx\nbc bc".encode() + eof
                self.assertEqual(path.read_bytes(), expected)

                def errors():
                    return [r for r in compare(root, files, "a", b"a", b"bc")
                            if r["difference"] is not None]

                self.assertEqual(errors(), [])
                # 추가 LF, 무관한 공백, 한 건 누락을 각각 검출한다.
                for bad in (expected + b"\n", b" " + expected, expected.replace(b"bc", b"a", 1)):
                    path.write_bytes(bad)
                    self.assertEqual(len(errors()), 1)
                path.write_bytes(expected)
            # 비대상 변경, 삭제, 파일 추가도 각각 실패해야 한다.
            other.write_bytes(b"changed")
            self.assertEqual(len(errors()), 1)
            other.unlink()
            self.assertEqual(len(errors()), 1)
            other.write_bytes(b"keep")
            (root / "extra").touch()
            self.assertEqual(len(errors()), 1)

    def test_trial_copies_only_sources_and_refuses_reuse(self):
        cases = [({"id": "x", "prompt": "공백 찾기"}, set(), {Path("a/b"): b"x"})]
        with tempfile.TemporaryDirectory() as root:
            copy = Path(root) / "trial"
            self.assertEqual(prepare_trial(cases, "x", copy), "공백 찾기")
            self.assertEqual(list(copy.rglob("*/b")), [copy / "a/b"])
            # 같은 디렉터리 재사용 시 앞선 패치가 섞이므로 거절해야 한다.
            with self.assertRaises(FileExistsError):
                prepare_trial(cases, "x", copy)

    def test_operations_require_all_ranges_and_keep_incomplete_runs(self):
        gold = {("a", 1, 0, 3), ("b", 1, 0, 3)}
        event = dict(status=0, ms=2, bytes=18, matches=[
            dict(path="./a", line=1, spans=[dict(byte_start=0, byte_end=3)]),
            dict(path="./b", line=1, spans=[dict(byte_start=3, byte_end=6)]),
        ])
        self.assertEqual(summarize_trial([event], gold)["found"], 1)
        event["matches"][1]["spans"][0]["byte_start"] = 0
        self.assertTrue(summarize_trial([event], gold)["success"])
        event["status"] = 2
        result = summarize_trial([event], gold)
        self.assertFalse(result["success"])
        trials = [dict(id="x", arm=a, events=[event], summary=result) for a in "AB"]
        cases = [({"id": "x"}, gold, {})]
        validate(trials, cases)
        # 누락한 조건과 사후에 고친 성공 표시를 각각 거부해야 한다.
        with self.assertRaises(ValueError):
            validate(trials[:1], cases)
        result["success"] = True
        with self.assertRaises(ValueError):
            validate(trials, cases)

    def test_native_and_ripgrep_json_describe_the_same_match(self):
        native = b'{"type":"match","path":"/a","line":2,"text":"abc","spans":[{"token":{"start":0,"end":3}}]}'
        rg = b'{"type":"match","data":{"path":{"text":"/a"},"line_number":2,"lines":{"text":"abc\\n"},"submatches":[{"start":0,"end":3}]}}'
        self.assertEqual(matches_from_json(native), matches_from_json(rg, True))

    def test_other_lines_do_not_make_the_gold_span_a_true_positive(self):
        cache = Path("/corpus")
        case = {
            "source_id": "source",
            "source_path": "a.txt",
            "source_line_start": 2,
            "source_line_end": 2,
            "expected": True,
            "gold_byte_start": 0,
            "gold_byte_end": 6,
        }
        matches = [
            {
                "path": "/corpus/source/a.txt",
                "line": 1,
                "text": "한글",
                "spans": [{"byte_start": 0, "byte_end": 6}],
            }
        ]
        result = score(case, matches, cache, ["한글", "한글"])
        self.assertTrue(result["target_file_found"])
        self.assertEqual(result["classification"], "fn")
        self.assertEqual(result["candidate_text_bytes"], 6)
        matches[0]["line"] = 2
        self.assertEqual(
            score(case, matches, cache, ["한글", "한글"])["classification"], "tp"
        )
        case["expected"] = False
        self.assertEqual(
            score(case, matches, cache, ["한글", "한글"])["classification"], "fp"
        )


if __name__ == "__main__":
    unittest.main()
