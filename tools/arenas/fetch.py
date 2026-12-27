"""Downloads the scanned materials and skies that the arenas are made of, from ambientCG (CC0).

    python fetch.py
"""
import re
import urllib.request
import zipfile
from concurrent.futures import ThreadPoolExecutor
from io import BytesIO
from pathlib import Path

from kit import HERE, TEX


def get(name):
    folder = TEX / name
    if folder.exists():
        return
    kind = "8K" if "HDRI" in name else "2K-JPG"
    request = urllib.request.Request(f"https://ambientcg.com/get?file={name}_{kind}.zip", headers={"User-Agent": "arena tools"})
    files = zipfile.ZipFile(BytesIO(urllib.request.urlopen(request, timeout=300).read()))
    part = folder.with_suffix(".part")
    part.mkdir(parents=True, exist_ok=True)
    for file in files.namelist():
        base = Path(file).name
        if base.endswith((".jpg", ".exr")) and "NormalDX" not in base:
            # Rock050_2K-JPG_Color.jpg is kept as Color.jpg.
            (part / (base if kind == "8K" else base.split("_")[-1])).write_bytes(files.read(file))
    part.rename(folder)
    print(name)


if __name__ == "__main__":
    text = "".join(file.read_text() for file in HERE.glob("*.py"))
    names = set(re.findall(r'"([A-Z][A-Za-z]+\d{3}[A-C]?)"', text))
    with ThreadPoolExecutor(4) as pool:
        list(pool.map(get, sorted(names)))
