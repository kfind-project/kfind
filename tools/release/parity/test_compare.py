import unittest

from compare import pair_ranges


class RangeTest(unittest.TestCase):
    def test_exact_first_and_touching(self):
        self.assertEqual(
            pair_ranges({(0, 4), (1, 2)}, {(1, 2), (4, 6)}),
            ([], [(0, 4)], [(4, 6)]),
        )

    def test_broad_candidate_must_remain_for_later_hit(self):
        self.assertEqual(
            pair_ranges({(1, 3), (4, 7)}, {(0, 6), (2, 4)}),
            ([((1, 3), (2, 4)), ((4, 7), (0, 6))], [], []),
        )

    def test_equal_ends_use_earlier_start(self):
        self.assertEqual(
            pair_ranges({(1, 4), (0, 4)}, {(2, 3)}),
            ([((0, 4), (2, 3))], [(1, 4)], []),
        )
