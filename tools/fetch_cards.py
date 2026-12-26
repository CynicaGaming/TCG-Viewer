"""Downloads every Magic card with its image and artwork from Scryfall,
and builds cards.db, the SQLite file the app reads.

    python fetch_cards.py <cards folder>

Safe to stop and run again: images already on disk are skipped. Needs about 9 GB.
"""
import gzip, json, os, re, sqlite3, sys, tempfile, time, urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

# One row in cards per card, one row in faces per playable half or side.
# Power and the like are text because values such as "*" and "1+*" exist.
SCHEMA = """
CREATE TABLE cards (
    id TEXT PRIMARY KEY,            -- Scryfall id of this printing
    oracle_id TEXT NOT NULL,        -- same for every printing of the card
    name TEXT NOT NULL COLLATE NOCASE,
    layout TEXT NOT NULL,           -- normal, transform, split, token...
    mana_value REAL NOT NULL,
    color_identity TEXT NOT NULL,   -- letters from WUBRG, empty if colorless
    keywords TEXT NOT NULL,         -- JSON list
    commander_legal INTEGER NOT NULL,
    set_code TEXT NOT NULL,
    expansion TEXT NOT NULL,
    collector_number TEXT NOT NULL,
    rarity TEXT NOT NULL,
    released TEXT NOT NULL,         -- date of this printing
    produced_mana TEXT NOT NULL,    -- letters from WUBRGC
    attraction_lights TEXT NOT NULL,-- lit numbers, such as 236
    hand_modifier TEXT,             -- Vanguard cards only
    life_modifier TEXT
) WITHOUT ROWID;
CREATE TABLE faces (
    card_id TEXT NOT NULL REFERENCES cards(id),
    face INTEGER NOT NULL,          -- 0 is the front or first half
    name TEXT NOT NULL COLLATE NOCASE,
    mana_cost TEXT NOT NULL,
    type TEXT NOT NULL,
    description TEXT NOT NULL,      -- rules text
    flavor_text TEXT,
    artist TEXT,
    colors TEXT NOT NULL,
    color_indicator TEXT NOT NULL,  -- the colored dot on cards without a mana cost
    power TEXT,
    toughness TEXT,
    loyalty TEXT,
    defense TEXT,
    image TEXT NOT NULL,            -- path inside the cards folder
    PRIMARY KEY (card_id, face)
) WITHOUT ROWID;
CREATE TABLE tokens (               -- what a card can create
    card_id TEXT NOT NULL REFERENCES cards(id),
    token_id TEXT NOT NULL REFERENCES cards(id),
    PRIMARY KEY (card_id, token_id)
) WITHOUT ROWID;
CREATE INDEX cards_name ON cards(name);
CREATE INDEX faces_name ON faces(name);
"""
HEADERS = {"User-Agent": "TCGViewer/0.1", "Accept": "*/*"}


def get(url):
    for attempt in range(4):
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers=HEADERS), timeout=30) as r:
                return r.read()
        except OSError:
            if attempt == 3:
                raise
            time.sleep(2**attempt)


def save(path, data):
    """Writes under a temporary name first, so a stopped run never leaves half a file."""
    path.parent.mkdir(parents=True, exist_ok=True)
    part = path.with_name(path.name + ".part")
    part.write_bytes(data)
    os.replace(part, path)


def images(card):
    """(file, url) for each side: images/7/<id>.jpg and art/7/<id>.jpg, plus <id>-back.jpg for a second side."""
    if card["layout"] == "art_series":  # collectible art prints, not playable cards
        return
    assert re.fullmatch(r"[0-9a-f-]{36}", card["id"]), card["id"]
    sides = [card] if "image_uris" in card else [f for f in card.get("card_faces", []) if "image_uris" in f]
    for side, suffix in zip(sides, ("", "-back")):
        for folder, size in ("images", "large"), ("art", "art_crop"):
            url = side["image_uris"][size]
            assert url.startswith("https://cards.scryfall.io/"), url
            yield f"{folder}/{card['id'][0]}/{card['id']}{suffix}.jpg", url


def symbols(cards):
    """(file, url) for the official mana symbols, symbols/WU.svg, and set symbols, sets/set-con.svg."""
    for symbol in json.loads(get("https://api.scryfall.com/symbology"))["data"]:
        url = symbol["svg_uri"]
        name = re.fullmatch(r"https://svgs\.scryfall\.io/card-symbols/([A-Z0-9]+\.svg)", url)
        assert name, url
        yield f"symbols/{name[1]}", url
    used = {card["set"] for card in cards}
    for expansion in json.loads(get("https://api.scryfall.com/sets"))["data"]:
        code, url = expansion["code"], expansion["icon_svg_uri"]
        assert re.fullmatch(r"[a-z0-9]+", code) and url.startswith("https://svgs.scryfall.io/"), (code, url)
        if code in used:
            # The prefix is there because Windows doesn't allow a file named con.svg (Conflux).
            yield f"sets/set-{code}.svg", url


def fetch(root, name, url):
    try:
        data = get(url)
        jpeg = data.startswith(b"\xff\xd8") and data.rstrip(b"\0").endswith(b"\xff\xd9")
        if not (b"</svg>" in data if name.endswith(".svg") else jpeg):
            raise OSError("not a complete picture")
        save(root / name, data)
    except OSError as error:
        return f"{name}: {error}"


def in_order(colors):
    """Scryfall lists colors by the alphabet, but cards print them in this order."""
    return "".join(c for c in "WUBRGC" if c in colors)


def face_colors(card, face):
    """Halves such as split cards and Adventures don't list their own colors, so read the cost."""
    if "colors" in face:
        return in_order(face["colors"])
    return in_order(face.get("mana_cost", "").replace("C", "") or card.get("colors", []))


COLORS = {"white": "W", "blue": "U", "black": "B", "red": "R", "green": "G"}


def token_links(cards):
    """Pairs of card and token ids. Scryfall often links a printing of the token that isn't in this
    data, so find the token of the same name that best fits the card's text."""
    tokens = {}
    for c in cards:
        if c["layout"] in ("token", "double_faced_token", "emblem"):
            for face in c.get("card_faces") or [c]:
                tokens.setdefault((face["name"], face.get("type_line", "")), []).append((c["id"], face, c["layout"] != "double_faced_token"))
    links = set()
    for c in cards:
        text = "\n".join(f.get("oracle_text", "") for f in c.get("card_faces") or [c])
        words = set(text.lower().replace(",", " ").split())

        def fit(option):
            token_id, face, single = option
            colors = {letter for word, letter in COLORS.items() if word in words}
            abilities = [a.split("(")[0].strip().lower() for a in face.get("oracle_text", "").splitlines()]
            return (
                single and token_id == part["id"],
                f"{face.get('power')}/{face.get('toughness')}" in words,
                set(face.get("colors", [])) == colors,
                sum(1 if a in text.lower() else -1 for a in abilities if a),
                single,
            )

        for part in c.get("all_parts", []):
            if part["id"] == c["id"] or part["component"] != "token" and not part["type_line"].startswith("Emblem"):
                continue
            options = tokens.get((part["name"], part["type_line"]), [])
            if options:
                links.add((c["id"], max(options, key=fit)[0]))
    return links


def build_db(root, cards):
    """Built in a temporary folder, then moved into place whole."""
    with tempfile.TemporaryDirectory() as temp:
        file = Path(temp) / "cards.db"
        db = sqlite3.connect(file)
        db.executescript(SCHEMA)
        for c in cards:
            files = [name for name, _ in images(c) if name.startswith("images/")]
            if not files:
                continue
            faces = c.get("card_faces") or [c]
            db.execute(
                f"INSERT INTO cards VALUES ({','.join('?' * 17)})",
                (c["id"], c.get("oracle_id") or faces[0]["oracle_id"], c["name"], c["layout"], c.get("cmc", 0),
                 in_order(c["color_identity"]), json.dumps(c["keywords"]),
                 c["legalities"]["commander"] == "legal", c["set"], c["set_name"],
                 c["collector_number"], c["rarity"], c["released_at"], in_order(c.get("produced_mana", [])),
                 "".join(map(str, c.get("attraction_lights", []))), c.get("hand_modifier"), c.get("life_modifier")),
            )
            for i, f in enumerate(faces):
                db.execute(
                    f"INSERT INTO faces VALUES ({','.join('?' * 15)})",
                    (c["id"], i, f["name"], f.get("mana_cost", ""), f.get("type_line") or c.get("type_line", ""),
                     f.get("oracle_text", ""), f.get("flavor_text"), f.get("artist") or c.get("artist"),
                     face_colors(c, f), in_order(f.get("color_indicator", [])), f.get("power"), f.get("toughness"),
                     f.get("loyalty"), f.get("defense"), files[min(i, len(files) - 1)]),
                )
        stored = {row[0] for row in db.execute("SELECT id FROM cards")}
        links = [pair for pair in sorted(token_links(cards)) if stored.issuperset(pair)]
        db.executemany("INSERT INTO tokens VALUES (?, ?)", links)
        db.commit()
        db.close()
        save(root / "cards.db", file.read_bytes())


def main():
    root = Path(sys.argv[1])
    cards_file = root / "cards.jsonl.gz"
    if not cards_file.exists() or time.time() - cards_file.stat().st_mtime > 7 * 86400:
        listing = json.loads(get("https://api.scryfall.com/bulk-data"))["data"]
        url = next(b["jsonl_download_uri"] for b in listing if b["type"] == "oracle_cards")
        save(cards_file, get(url))
    with gzip.open(cards_file, "rt", encoding="utf-8") as lines:
        cards = [json.loads(line) for line in lines]
    build_db(root, cards)
    wanted = [image for card in cards for image in images(card)] + list(symbols(cards))
    have = {p.relative_to(root).as_posix() for p in root.rglob("*.*")}
    missing = [(name, url) for name, url in wanted if name not in have]
    print(f"{len(wanted)} pictures, {len(missing)} to download", flush=True)
    failed = []
    with ThreadPoolExecutor(16) as pool:
        for done, error in enumerate(pool.map(lambda job: fetch(root, *job), missing), 1):
            if error:
                failed.append(error)
            if done % 1000 == 0:
                print(f"{done} of {len(missing)}", flush=True)
    print("\n".join(failed[:20]) or "Done: every picture is on disk")
    sys.exit(bool(failed))


if __name__ == "__main__":
    main()
