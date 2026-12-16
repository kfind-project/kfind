from population import *
import os, hashlib
keys={r[f] for name in ["A","B"] for r in read(HERE/(name+".tsv")) for f in ("whole","first","head")}|{w for w,f,l,h in relations()}|set("리다 붙다 들다 뵈다 디디다 젖뜨리다 주어하다 하다 내걸리다 매달리다 내 걸다 치다 보이다 봬다 딛다 뵙다 내딛다 벋딛다 뻗딛다 헛딛다 몰라뵙다".split())
x=ROOT
import zipfile,xml.etree.ElementTree as ET
files={unicodedata.normalize("NFC",p.name):p for p in Path(os.getenv("KFIND_NIKL_DOWNLOADS") or Path.home()/"Downloads").iterdir()}
manifest=json.loads(Path("target/compound-audit/run1/sources.json").read_text())
for name in ("krdict","stdict","opendict"):
 spec=manifest[name]
 with files[spec["file"]].open("rb") as inp:assert hashlib.file_digest(inp,"sha256").hexdigest()==spec["sha256"]
items={}
with zipfile.ZipFile(files[json.loads((x.parent/"compound-audit/run1/sources.json").read_text())["stdict"]["file"]]) as archive:
 for name in archive.namelist():
  if not name.endswith(".xml"):continue
  with archive.open(name) as stream:
   for _,item in ET.iterparse(stream):
    if item.tag!="item":continue
    raw=item.findtext("word_info/word","")
    w=re.sub("[-^ 0-9]","",raw)
    if w in keys:
     for pos in item.findall("word_info/pos_info"):
      items.setdefault(w,[]).append([item.findtext("target_code"),raw,pos.findtext("pos"),[e.text for e in pos.findall(".//definition")],[e.text for e in pos.findall(".//pattern")],[e.text for e in item.findall(".//conjugation")],[e.text for e in pos.findall(".//grammar")],item.findtext("word_info/origin",""),[e.text for e in pos.findall(".//sense_code")]])
    item.clear()
(x/"expanded.json").write_text(json.dumps(items,ensure_ascii=False))
