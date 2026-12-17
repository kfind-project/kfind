from pathlib import Path
import json,sys,subprocess,unicodedata
import kfind.api as api
data=Path(sys.argv[1])
count=0
for profile in ("minimal","standard","full"):
    with api.Engine(resource_profile=profile,data_dir=data) as engine:
        for mode,query,source in [
            ("","v:걷다","😀 걸으셨다"),
            ("","v:걷다","걷어붙였다"),
            ("","v:걷어붙이다","걷어붙였다"),
            ("","v:걷다","걸어갔다"),
            ("","v:읽다","읽어봤다"),
            ("","v:걷다","길을 걸었다"),
            ("","v:걷다","돈을 걸었다"),
            ("","v:걷다","돈을 걸다"),
            ("","v:걷다 v:걷다","😀 걷고 걸었다"),
            ("",'"abc" v:걷다',"abc 걸었다"),
            ("","(v:걷다|v:걸다)","😀 걸었다"),
            ("precise","v:걷다","😀 걷고 있었다"),
            ("precise","v:걷다","😀 걷지 않았다"),
            ("precise","v:걷다","😀 걷고 뛰지 않았다"),
            ("fuzzy","v:걷다","😀 걸엇다"),
        ]:
            with engine.compile(query,**({mode:True} if mode else {})) as matcher:
                for form in ("NFC","NFD"):
                    text=unicodedata.normalize(form,source)
                    original=matcher.search(text,details=True)
                    status=engine.resource_status()
                    result=matcher.search(text,morphology=True)
                    assert engine.resource_status()==status
                    raw=api._read(matcher._invoke(api._search,*api._encode(text),*api._json(morphology=True)))
                    assert len(original.matches)==len(raw["matches"])==len(result.matches)
                    assert result.progress==original.progress and result.diagnostics==original.diagnostics
                    for hit,c in zip(result.matches,raw["matches"]):
                        assert hit.details==c["details"]
                        assert text[hit.start:hit.end]==text.encode()[c["start_byte"]:c["end_byte"]].decode()
                        for analysis in [hit.details["primary"],*hit.details["alternatives"]]:
                            for atom in analysis["atoms"]:
                                for o in atom["origins"]:
                                    view=o["morphology"]
                                    for point in [*view["coordinates"]["prefinals"],view["coordinates"]["ending"]]:
                                        if point and point["range"]:
                                            r=point["range"]
                                            assert text.encode()[r["start"]:r["end"]].decode()
                                    for link in view["auxiliaries"]:
                                        assert "뛰지" not in source
                                        a=link["auxiliary"]
                                        assert unicodedata.normalize("NFC",text.encode()[a["start"]:a["end"]].decode())==source.split()[-1]
                    count+=1
print(count)
