#!/usr/bin/env python3
"""Unit tests for features.py. Run: python3 -I tools/progress/test_features.py"""

import importlib.util
import json
import os
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPT = os.path.join(HERE, "features.py")
_spec = importlib.util.spec_from_file_location("features", SCRIPT)
features = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(features)

ADR = """# ADR 0024: test

### 23.2 Traceability table

Intro text.

| Id | Item | Sub-feature | Home | Also in | First cut | Full | Checks | Own |
|---|---|---|---|---|---|---|---|---|
| 0a | 0 | Builder feel | ADR 0024 §2.1 | ADR 0023 §2.1 | M3b | M9 (SB-19) | PL-1; PL-6 (iii) |  |
| 1a | 1 | Golden-hour sun | ADR 0023 §6 | — | M3 (direct sun) | M8 | AD-2 |  |
| 18a | 18 | Stone grinding | ADR 0024 Appendix A | — | M6 | M9 | G-SPEED; TODO(threshold): x | yes |

### 24. Next section

| Id | Item | Sub-feature | Home | Also in | First cut | Full | Checks | Own |
|---|---|---|---|---|---|---|---|---|
| 99 | 99 | Not part of 23.2 | ADR 0024 §1 | — | M1 | M1 | X |  |
"""


def run_cli(*args):
    return subprocess.run([sys.executable, "-I", SCRIPT, *args], capture_output=True, text=True)


class Records(unittest.TestCase):
    def test_three_rows(self):
        recs = features.records(ADR)
        self.assertEqual([r["id"] for r in recs], ["0a", "1a", "18a"])
        self.assertEqual(recs[1], {
            "id": "1a", "item": 1, "title": "Golden-hour sun", "adr": "ADR 0023",
            "section": "§6", "first_milestone": "M3 (direct sun)", "full_milestone": "M8",
            "checks": ["AD-2"], "state": "not_started"})
        for r in recs:
            self.assertEqual(list(r), features.FIELDS)

    def test_item_zero(self):
        r = features.records(ADR)[0]
        self.assertEqual(r["item"], 0)
        self.assertIsInstance(r["item"], int)
        self.assertEqual((r["adr"], r["section"]), ("ADR 0024", "§2.1"))
        self.assertEqual(r["checks"], ["PL-1", "PL-6 (iii)"])

    def test_appendix_split(self):
        r = features.records(ADR)[2]
        self.assertEqual((r["adr"], r["section"]), ("ADR 0024", "Appendix A"))
        self.assertEqual(r["checks"], ["G-SPEED", "TODO(threshold): x"])
        self.assertEqual(features.split_home("ADR 0024 §7"), ("ADR 0024", "§7"))

    def test_state_kept_by_id(self):
        recs = features.records(ADR, {"1a": "in_progress", "zz": "done"})
        self.assertEqual([r["state"] for r in recs], ["not_started", "in_progress", "not_started"])

    def test_bad_home_and_item(self):
        with self.assertRaises(features.TableError):
            features.records(ADR.replace("ADR 0023 §6 |", "ADR 0023 |"))
        with self.assertRaises(features.TableError):
            features.records(ADR.replace("| 1a | 1 |", "| 1a | one |"))


class Cli(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.adr = os.path.join(self.tmp.name, "adr.md")
        self.json = os.path.join(self.tmp.name, "features.json")
        with open(self.adr, "w", encoding="utf-8") as fh:
            fh.write(ADR)
        p = run_cli("--adr", self.adr, "--json", self.json)
        self.assertEqual(p.returncode, 0, p.stderr)

    def tearDown(self):
        self.tmp.cleanup()

    def edit(self, fn):
        with open(self.json, encoding="utf-8") as fh:
            doc = json.load(fh)
        fn(doc["features"])
        with open(self.json, "w", encoding="utf-8") as fh:
            json.dump(doc, fh, indent=2, ensure_ascii=False)

    def check(self):
        return run_cli("--check", "--adr", self.adr, "--json", self.json)

    def test_written_file(self):
        with open(self.json, encoding="utf-8") as fh:
            text = fh.read()
        doc = json.loads(text)
        self.assertEqual(list(doc), ["_comment", "features"])
        self.assertEqual(text, features.dump(features.document(features.records(ADR))))
        self.assertIn('\n  "features": [\n    {\n      "id": "0a",', text)

    def test_check_equal(self):
        p = self.check()
        self.assertEqual(p.returncode, 0, p.stderr)

    def test_check_ignores_state(self):
        self.edit(lambda recs: recs[0].update(state="done"))
        self.assertEqual(self.check().returncode, 0)
        # regeneration keeps the hand-set state
        self.assertEqual(run_cli("--adr", self.adr, "--json", self.json).returncode, 0)
        with open(self.json, encoding="utf-8") as fh:
            self.assertEqual(json.load(fh)["features"][0]["state"], "done")

    def test_check_changed_field(self):
        self.edit(lambda recs: recs[1].update(full_milestone="M9"))
        p = self.check()
        self.assertEqual(p.returncode, 1)
        self.assertIn("record 1a: field full_milestone differs", p.stderr)

    def test_check_missing_row(self):
        self.edit(lambda recs: recs.pop())
        p = self.check()
        self.assertEqual(p.returncode, 1)
        self.assertIn("record 18a: missing", p.stderr)

    def test_check_extra_row(self):
        self.edit(lambda recs: recs.append(dict(recs[0], id="zz")))
        p = self.check()
        self.assertEqual(p.returncode, 1)
        self.assertIn("record zz: in the JSON but not in the table", p.stderr)

    def test_check_reordered_rows(self):
        self.edit(lambda recs: recs.reverse())
        p = self.check()
        self.assertEqual(p.returncode, 1)
        self.assertIn("record 0a: field id differs", p.stderr)

    def test_table_change_detected(self):
        with open(self.adr, "w", encoding="utf-8") as fh:
            fh.write(ADR.replace("| AD-2 |", "| AD-2; AD-1 |"))
        p = self.check()
        self.assertEqual(p.returncode, 1)
        self.assertIn("record 1a: field checks differs", p.stderr)


if __name__ == "__main__":
    unittest.main()
