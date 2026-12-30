"""Refresh the native stock list from the pinned local AnyCam tree."""
import json
import sys
from pathlib import Path

root = Path(__file__).resolve().parents[1]
assets = (Path(sys.argv[1]) if len(sys.argv)>1 else root/"out/optics/upstream")/"assets"
path = root/"native/data/film.json"
catalog = json.loads(path.read_text(encoding="utf8"))
engines = catalog["engines"]
films = json.loads((assets/"film/catalog.json").read_text(encoding="utf8"))["films"]
for key, ids in (("fotufilm", [stock["id"] for stock in films]),
                 ("fuji_x100vi", [p.stem[7:] for p in (assets/"fuji").glob("x100vi_*.bin")])):
    expected = {stock["id"] for stock in engines[key]["looks"]}
    if len(ids) != len(expected) or set(ids) != expected:
        raise ValueError(f"Check {key} stock changes before changing saved recipe IDs: {set(ids)^expected}")
stocks = {stock["id"]:stock for stock in films}
for entry in engines["fotufilm"]["looks"]:
    entry.update(stocks[entry["id"]])
engines["nikonz8"] = json.loads((root/"optics/z8.json").read_text(encoding="utf8"))
path.write_text(json.dumps(catalog, ensure_ascii=False, indent=2), encoding="utf8")
