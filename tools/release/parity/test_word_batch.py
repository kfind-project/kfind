import contextlib
import io
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

import word_batch


class WordBatchTest(unittest.TestCase):
    def setUp(self):
        root = Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.root = root
        for name in ("probe", "krdict.kfpf", "lexicon.bin",
                     "predicates.enriched.tsv", "morphology-component-compact.kfc"):
            (root / name).write_bytes(b"fixture")
        self.rows = [dict(index=i, query=q, text=t, gold=[i]) for i, q, t in (
            (9, "먹다", "먹었다"), (3, "걷다", "걸었다"), (9, "먹다", "먹혔다"))]
        (root / "input").write_bytes(b"".join(map(word_batch.encode, self.rows)))
        self.calls = []

    def invoke(self, *opts):
        command = ["word_batch", *map(str, (self.root / "probe", self.root,
                   self.root / "input", self.root / "run")), "--queries", "1", *opts]
        with patch.object(sys, "argv", command), contextlib.redirect_stdout(io.StringIO()):
            word_batch.main()

    def execute(self, command, *, input, stdout, check):
        rows = list(map(json.loads, input.splitlines()))
        self.calls.append([row["index"] for row in rows])
        return word_batch.subprocess.CompletedProcess(command, 0, b"".join(
            word_batch.encode([row["index"], precise, row["text"]])
            for row in rows for precise in (False, True)))

    def test_resume_after_interruption_and_invalidate(self):
        def interrupt(*args, **kwargs):
            # 두 번째 묶음에서 강제 중단해 완료한 첫 묶음만 재사용하는지 확인한다.
            if self.calls:
                raise KeyboardInterrupt
            return self.execute(*args, **kwargs)

        with patch.object(word_batch.subprocess, "run", interrupt):
            with self.assertRaises(KeyboardInterrupt):
                self.invoke()
        with patch.object(word_batch.subprocess, "run", self.execute):
            self.invoke()
            self.assertEqual(self.calls, [[0, 2], [1]])
            result, = (self.root / "run").glob("*/result.jsonl")
            rows = list(map(json.loads, result.read_bytes().splitlines()))
            self.assertEqual([r[1] for r in rows], self.rows)
            self.assertEqual([r[2] for r in rows], [[[r["text"]], [r["text"]]] for r in self.rows])
            # 완료 파일을 잘라 해시 불일치 묶음만 다시 실행한다.
            (result.parent / "0.jsonl").write_bytes(b"")
            self.invoke()
            self.assertEqual(self.calls, [[0, 2], [1], [0, 2]])
            for file in ("probe", "predicates.enriched.tsv"):
                (self.root / file).write_bytes(b"changed")
                self.invoke()
            self.invoke("--derived")
            self.assertEqual(self.calls[3:], [[0, 2], [1]] * 3)
