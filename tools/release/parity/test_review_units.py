import unittest

from review_units import units


class UnitTests(unittest.TestCase):
    def test_profiles_share_evidence_but_different_alternatives_do_not(self):
        source = dict(index=1, id="a", text="사람이", query="n:사람",
                      spans=[[0, 6]], sha256="fixture")
        hit = dict(start=0, end=9, atoms=[])
        smart = dict(progress=dict(verification="complete"), matches=[hit])
        precise = dict(progress=dict(verification="complete", precisionProfile="syntax"),
                       matches=[hit])
        results = {False: smart, True: precise}
        shared, = units(source, results)
        self.assertEqual(len(shared["modes"]), 2)
        precise["matches"] = [dict(hit, precision=[{"role": "nominal"}])]
        self.assertEqual(len(units(source, results)), 2)
        precise["matches"] = [hit]
        precise["progress"]["verification"] = "verification-limit"
        self.assertEqual(len(units(source, results)), 2)

    def test_broken_byte_boundary_is_rejected(self):
        source = dict(index=2, text="가", spans=[])
        broken = dict(start=0, end=2, atoms=[])
        with self.assertRaises(UnicodeDecodeError):
            units(source, {False: dict(progress={}, matches=[broken])})
