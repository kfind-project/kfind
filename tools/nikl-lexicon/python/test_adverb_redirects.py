from pathlib import Path
import sys
import unittest
from xml.etree import ElementTree as ET

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from adverb_redirects import redirects  # noqa: E402


def entry(source, word, sid, target=None):
    root = ET.Element("item")
    ET.SubElement(root, "word").text = word
    if source == "stdict":
        group = ET.SubElement(root, "pos_info")
        ET.SubElement(group, "pos").text = "부사"
        sense = ET.SubElement(group, "sense_info")
        ET.SubElement(sense, "sense_code").text = sid
        marker = "→"
    else:
        ET.SubElement(root, "target_code").text = sid
        sense = ET.SubElement(root, "senseInfo")
        ET.SubElement(sense, "pos").text = "부사"
        marker = "⇒규범 표기는"
    ET.SubElement(sense, "definition").text = marker if target else "독립 뜻"
    if target:
        ET.SubElement(sense, "definition_original").text = f"<sense_no>{target}</sense_no>"
    return root


class RedirectTest(unittest.TestCase):
    def setUp(self):
        self.data = {s: [entry(s, "원형", "1", "2"), entry(s, "교정형", "2")]
                     for s in ("stdict", "opendict")}
        self.data["krdict"] = []

    def extract(self):
        return list(redirects({"원형"}, self.data.__getitem__))

    def test_same_sense_and_target(self):
        self.assertEqual(self.extract(), [("원형", "1>2")])

    def test_independent_readings(self):
        for source in ("stdict", "opendict"):
            self.data[source].append(entry(source, "원형", "3"))
            self.assertEqual(self.extract(), [])
            self.data[source].pop()
        self.data["krdict"].append(ET.fromstring(
            '<LexicalEntry><feat att="partOfSpeech" val="부사"/>'
            '<Lemma><feat att="writtenForm" val="원형"/></Lemma></LexicalEntry>'))
        self.assertEqual(self.extract(), [])

    def test_missing_or_conflicting_target(self):
        self.data["opendict"].pop()
        self.assertEqual(self.extract(), [])
        self.data["opendict"].append(entry("opendict", "다른형", "2"))
        self.assertEqual(self.extract(), [])
        self.data["opendict"] = [entry("opendict", "원형", "1", "3"),
                                entry("opendict", "교정형", "3")]
        self.assertEqual(self.extract(), [])
