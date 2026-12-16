#!/usr/bin/env python3
"""Unit tests for progress.py's STATUS parsing. Run: python3 -I tools/progress/test_progress.py"""

import importlib.util
import os
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPT = os.path.join(HERE, "progress.py")
_spec = importlib.util.spec_from_file_location("progress", SCRIPT)
progress = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(progress)

STATUS = """# Status

| Crate | Status | Notes |
|---|---|---|
| vx-a | done | Reviewed (impl 1, review 2). |
| vx-b | partial | Reviewed (impl 3, review 4, merged in 5). NOT IMPLEMENTED: x. |
| vx-c | partial | Stage A (impl 6, review 7): y. |
| vx-d | partial | Merged without notes on checks. |
| vx-e | skeleton | Empty. |
| not-a-crate | done | Ignored. |
"""


class ParseStatusRows(unittest.TestCase):
    def test_rows(self):
        rows = progress.parse_status_rows(STATUS)
        self.assertEqual(sorted(rows), ["vx-a", "vx-b", "vx-c", "vx-d", "vx-e"])
        self.assertEqual(rows["vx-a"], {"status": "done", "reviewed": True})
        self.assertEqual(rows["vx-b"], {"status": "partial", "reviewed": True})
        self.assertEqual(rows["vx-c"], {"status": "partial", "reviewed": True})
        self.assertEqual(rows["vx-d"], {"status": "partial", "reviewed": False})
        self.assertEqual(rows["vx-e"], {"status": "skeleton", "reviewed": False})

    def test_done_is_reviewed_by_definition(self):
        rows = progress.parse_status_rows("| vx-f | done | Notes without the word. |")
        self.assertTrue(rows["vx-f"]["reviewed"])

    def test_word_must_start_with_review(self):
        rows = progress.parse_status_rows("| vx-g | partial | Preview only. |")
        self.assertFalse(rows["vx-g"]["reviewed"])


class ReviewedCrates(unittest.TestCase):
    def test_counts(self):
        crates = [
            {"crate": "a", "state": "merged"},
            {"crate": "b", "state": "partial", "reviewed": True},
            {"crate": "c", "state": "partial", "reviewed": False},
            {"crate": "d", "state": "partial"},
            {"crate": "e", "state": "reviewed"},
            {"crate": "f", "state": "review_running"},
            {"crate": "g", "state": "on_main"},
        ]
        self.assertEqual([c["crate"] for c in progress.reviewed_crates(crates)], ["a", "b", "e"])


if __name__ == "__main__":
    unittest.main()
