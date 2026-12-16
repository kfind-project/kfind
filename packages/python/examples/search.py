import json
import kfind

text = "길을 걸었다."
try:
    with kfind.Engine(resource_profile="standard") as engine:
        with engine.compile("v:걷다") as matcher:
            result = matcher.search(text)
            hit = result.matches[0]
            assert text[hit.start : hit.end] == hit.text == "걸었다"
            assert text.encode()[hit.start_byte : hit.end_byte].decode() == hit.text
            assert not matcher.search("비가 왔다.").matches
            print(json.dumps(result.to_dict(), ensure_ascii=False))
            if result.progress["enumeration"] != "complete":
                print("열거 중단")
            if (
                result.diagnostics["verification"] != "complete"
                or result.diagnostics["presentation_limited"]
            ):
                print("검증 또는 투영 불완전")
        print(engine.resource_status())
    assert kfind.search("v:걷다", text).matches
except kfind.KfindError as exc:
    print(exc.code, exc)
    raise
