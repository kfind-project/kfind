import json
from pathlib import Path
import jsonschema, kfind
from kfind import api

base = Path(__file__).resolve().parents[3] / "crates/kfind-capi"
for name in ("search", "error", "resources"):
    schema = json.loads((base / "schema" / f"{name}.json").read_text())
    expected = json.loads((base / "fixtures" / f"{name}.json").read_text())
    jsonschema.validate(expected, schema)
with kfind.Engine() as engine:
    try:
        engine.compile("x", mode="unknown")
    except kfind.ArgumentError as e:
        assert {"code": e.code, "message": str(e)} == json.loads(
            (base / "fixtures/error.json").read_text()
        )
    else:
        raise AssertionError("unknown mode")
    with engine.compile("v:걷다") as m:
        actual = api._read(
            m._invoke(
                api._search, *api._encode("길을 걸었다."), *api._json(details=True)
            )
        )
        jsonschema.validate(
            actual, json.loads((base / "schema/search.json").read_text())
        )
