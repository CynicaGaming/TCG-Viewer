# TCG Viewer

A table for playing trading card games with 2-4 players, with a deck builder, written
in Rust. Magic: The Gathering is the first game, and the only one so far.
You carry out the cards yourselves: the app keeps every zone in order and gives you the tools, but
never checks whether something is allowed.

## Installing

1. Download the zip from the [latest release](../../releases/latest) and unpack it.
2. Start `tcg-viewer.exe`. It gets the cards by itself the first time.

The app looks for a new version when it opens. A green dot on the main menu means there is one:
click **Download Update**, then **Restart To Update**.

## Building it

    cargo run --release
    cargo test

## Using the board

| Do this | To |
|---|---|
| Double-click a card in hand, or drag it to the battlefield | play it; move instants and sorceries to the graveyard yourself when you are done |
| Double-click your commander, in the circle at the bottom | cast it; the tax shows on it, and it is dark while it is away |
| Drop your commander on its circle | put it back in the command zone |
| Click a permanent | tap or untap it |
| Drag any card | move it to another zone, or to another player's side |
| Shift-click, or drag a box around cards | select several, then tap, drag or right-click them together |
| Right-click a card | set its power and toughness, add counters in eight colors or a note, copy it, create its tokens, attach it, turn it face down, send it somewhere |
| Drag with the right button from a card | point an arrow at a card or player; arrows clear when the phase changes |
| Drop an Aura or Equipment on a permanent | attach it |
| Drop a land or token on another | stack them; matching ones do it by themselves unless you turn that off in **Settings** |
| Drop a stacked card on empty table | take it out of the stack |
| Click your library | draw |
| Right-click empty table | options for your hand, library, graveyard, exile, sideboard and battlefield, and dice |
| Right-click a library | draw, look at, mill or exile any number, search, shuffle |
| Click a graveyard or exile pile | see every card in it; right-click to shuffle it in |
| **Token** | create any token, with the ones your deck makes first |
| Click a player's name or life | change life, poison, energy, experience and commander damage, or sit in their place |
| The gold button, the icon of a later step, or **End Turn** | move the turn on; untapping and drawing are automatic |
| The menu at the top left | build decks, go to the main menu, change settings, hide the game log |

Keys, which can be changed in **Settings** except the last two: **Space** goes to the next step, **D** draws, **U** untaps all, **T** opens tokens, **Esc** cancels, **Ctrl+Z** takes back the last 200 actions one at a time.

The app opens on the main menu. A game left for the menu or the deck builder is kept until you close
the app or start another.

## Reading cards

Hold **Alt** over any card, or a name in the game log, for a large view that stays open while you
hold it. A card in your hand comes up when you point at it, and the deck builder also shows the card
you point at on the left. On a card you point at or zoom in on, keywords are in color; point at one to
see what it means.

The app draws cards itself, in its own design, so their text stays readable. A folded corner means
the card has another side, whose name is next to it. On small cards, "…" means there is more text.
**Settings** switches between these Custom cards and the printed Legacy ones. Dungeons always show those, because they are maps.

## Settings

Open them from the main menu, the table or the deck builder. They cover the cards, the table, the
game, the keys and the display, and are kept in `settings.ini` next to the app. Deleting that file
brings back the usual settings.

## Building decks

| Do this | To |
|---|---|
| Click a card | add it to the deck |
| Right-click a card | make it the commander or add it to the sideboard |

Decks save by themselves as text files in the `decks` folder, in the same format that **Import** reads
and **Export** copies. The set and number are optional:

    [Commander]
    1 Vivi Ornitier|FIN|[248]

    [Main]
    1 Arcane Signet|CMM|[653]
    8 Island

Lists copied from most deck sites work too. A deck with a commander starts a Commander game with 40 life.

## Card data

The app makes the `cards` folder itself. The first start downloads about 25 MB of card data from
Scryfall, after which you can play. Every picture, about 9 GB, then follows in the background, and
continues where it left off if you close the app. A card you look at gets its picture first. The data
is renewed when it is more than a week old, or when you click **Update Cards** on the main menu.

- `cards/cards.db`: SQLite, with a `cards` table, a `faces` table (one row per half or side) and a `tokens`
  table (which cards create which tokens)
- `cards/images/`: one 672 x 936 image per side; `faces.image` holds the path
- `cards/art/`: the artwork alone, which the app draws its own cards around
- `cards/symbols/` and `cards/sets/`: the official mana and expansion symbols

## Releasing

1. Change `version` in `Cargo.toml` and push. GitHub tests and builds it.
2. On GitHub, open **Actions**, choose **Windows** and click **Run workflow**. That publishes it.

The app only looks for releases of this repository, and needs it to be public.

## Making the arenas

Each arena is two 3D scenes, built and rendered with Blender by the Python files in `tools/arenas/`, then
gone over with brushstrokes. One file holds each land; `kit.py` holds what they share.

    pip install bpy numpy scipy opencv-python-headless Pillow OpenEXR pyoidn
    cd tools/arenas
    gcc -O3 -march=native -ffast-math -fopenmp -shared -fPIC fast.c -o fast.so -lm
    python fetch.py
    python make.py mountain 0.5 16     # a quick look; leave the numbers out for the full size

The scans of rock, bark, leaves and skies are from [ambientCG](https://ambientcg.com), under CC0.

## Files

- `src/game.rs`: players, zones and turns, with no drawing code
- `src/main.rs`: the window and everything both screens share
- `src/home.rs`: the main menu; the app's name is `NAME` in `src/main.rs`
- `src/update.rs`: finds, downloads and installs new versions
- `src/settings.rs`: the settings, their file and their page
- `src/lobby.rs`: hosting, joining, local games for testing and the rules a host sets; nothing is sent over a network yet
- `src/table.rs`: the table
- `src/scenery.rs`, `src/scenery/`: put the layers of an arena together, light and move them; also the cards' shadows
- `src/icons.rs`: the icons for the steps of a turn
- `src/tools.rs`: the menus, tokens, arrows, dice and undo
- `src/builder.rs`: the deck builder screen
- `src/typeset.rs`: sets a card's wording in type and decides where everything goes
- `src/drawn.rs`: paints the result, with the mana and expansion symbols
- `src/cards.rs`: loads `cards.db` and finds cards by name
- `src/decks.rs`: reads, checks and saves decklists
- `src/scryfall.rs`: downloads the card data and pictures, and builds `cards.db`
- `src/images.rs`: loads card images in the background
- `src/keywords.rs`: loads the keyword list; `keywords::find("Flying")` returns one entry
- `data/board.jpg`: the stone table, drawn by `tools/make_board.py`
- `data/arenas/`: the pictures of the five arenas, in layers, rendered by `tools/arenas/`
- `data/keywords.tsv`: 331 keywords with descriptions; also opens in Excel
- `data/fonts/`: Alegreya, the cards' font, adapted by `tools/make_fonts.py`, under the SIL Open Font License
- `.github/workflows/release.yml`: builds and publishes a release
- `docs/RULES.md`: how the game works, with rule numbers
