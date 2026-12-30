import unittest

from path_review import audit, paths, units


class PathReviewTest(unittest.TestCase):
    def setUp(self):
        atom = [["forced", []], ["forced", []]]
        ref = dict(location="l", mode=["test", "True", "basic", 0], rejected=False,
                   hits=[[[0, 3, 0, 3], [[0, 3], "말", [], False, [[atom]]]]])
        self.owners = {key: (group, "l") for group, key in paths([ref])}
        xml = (
            "<item><sense_info><sense_code>1</sense_code>"
            "<definition>뜻</definition><example>말</example><example>말</example>"
            "</sense_info></item>"
        )
        self.entries = [dict(id=["stdict", "edition", "1"], word="말", xml=xml)]
        self.evidence = {key: kind for kind, key in units(self.entries)}
        self.notes = [
            dict(id=key, status="support", reason="표제어와 발화 용례가 일치함")
            for key in self.evidence
        ] + [
            dict(id=key, group=group, location=loc, checks=[True] * 4, status="accept",
                 evidence=list(self.evidence), reason="명사 말이 발화 전체를 소비함")
            for key, (group, loc) in self.owners.items()
        ]

    def test_source_order_and_missing(self):
        self.assertEqual(len(self.owners), 2)
        self.assertEqual(len(self.evidence), 4)
        self.assertFalse(audit(self.owners, self.evidence, self.notes)["pending"])
        for i, note in enumerate(self.notes):
            remaining = self.notes[:i] + self.notes[i + 1:]
            report = audit(self.owners, self.evidence, remaining)
            self.assertEqual(report["next"], note["id"])

    def test_reject_unlinked_and_conflicting_records(self):
        for change in [
            dict(location="다른 위치"), dict(evidence=["없는 뜻"]),
            dict(status="reject"), dict(checks=[True] * 3), dict(reason=""),
        ]:
            with self.assertRaises(ValueError):
                audit(self.owners, self.evidence, [dict(self.notes[-1], **change)])
        with self.assertRaisesRegex(ValueError, "중복"):
            audit(self.owners, self.evidence, self.notes * 2)

    def test_edition_changes_invalidate_old_reviews(self):
        self.entries[0]["id"][1] = "revision"
        changed = {key: kind for kind, key in units(self.entries)}
        with self.assertRaisesRegex(ValueError, "미연결"):
            audit(self.owners, changed, self.notes)

    def test_diagnostics_and_no_hit(self):
        blank = dict(location="l", mode=["test", "False", "basic", 0],
                     hits=[], rejected=False, answer="empty")
        refusal = dict(blank, rejected=True, answer="diagnostic")
        self.assertEqual(len(set(paths([blank, refusal]))), 2)

    def test_dictionary_schemas(self):
        xml = [
            '<LexicalEntry><Sense val="1"><SenseExample/></Sense></LexicalEntry>',
            '<item><senseInfo><sense_no>01</sense_no><example>예</example></senseInfo></item>',
        ]
        for source in xml:
            self.assertEqual(
                [kind for kind, _ in units([dict(id="1", word="말", xml=source)])],
                ["entry", "sense", "example"],
            )
