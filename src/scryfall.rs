//! Keeps the cards current: builds `cards/cards.db` from Scryfall's data, and downloads each
//! picture the first time it is shown.

use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{self, BufRead, BufReader},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::Duration,
};

use eframe::egui::Context;
use flate2::read::GzDecoder;
use rusqlite::{Connection, params};
use serde::Deserialize;

use crate::{
    cards::{CardInfo, Library},
    update::curl,
};

const WEEK: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// There were 39,000 in December 2026. Far fewer means Scryfall sent something else.
const FEWEST_CARDS: usize = 30_000;

/// One row in cards per card, one row in faces per playable half or side.
/// Power and the like are text because values such as "*" and "1+*" exist.
const SCHEMA: &str = "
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
";

/// What Scryfall says about a card, or about one side of it.
#[derive(Deserialize, Clone, Default)]
#[serde(default)]
struct Side {
    name: String,
    oracle_id: Option<String>,
    mana_cost: String,
    type_line: String,
    oracle_text: String,
    flavor_text: Option<String>,
    artist: Option<String>,
    colors: Option<Vec<String>>,
    color_indicator: Vec<String>,
    power: Option<String>,
    toughness: Option<String>,
    loyalty: Option<String>,
    defense: Option<String>,
    image_uris: Option<serde::de::IgnoredAny>,
}

#[derive(Deserialize)]
struct Card {
    id: String,
    layout: String,
    #[serde(flatten)]
    side: Side,
    #[serde(default)]
    card_faces: Vec<Side>,
    #[serde(default)]
    cmc: f64,
    color_identity: Vec<String>,
    keywords: Vec<String>,
    legalities: HashMap<String, String>,
    set: String,
    set_name: String,
    collector_number: String,
    rarity: String,
    released_at: String,
    #[serde(default)]
    produced_mana: Vec<String>,
    #[serde(default)]
    attraction_lights: Vec<u8>,
    hand_modifier: Option<String>,
    life_modifier: Option<String>,
    #[serde(default)]
    all_parts: Vec<Part>,
}

#[derive(Deserialize)]
struct Part {
    id: String,
    component: String,
    name: String,
    type_line: String,
}

impl Card {
    fn faces(&self) -> &[Side] {
        if self.card_faces.is_empty() {
            std::slice::from_ref(&self.side)
        } else {
            &self.card_faces
        }
    }

    /// images/7/<id>.jpg, plus <id>-back.jpg for a second side.
    fn images(&self) -> Vec<String> {
        if self.layout == "art_series" {
            return Vec::new(); // collectible art prints, not playable cards
        }
        let sides = if self.side.image_uris.is_some() {
            1
        } else {
            let pictured = |face: &&Side| face.image_uris.is_some();
            self.card_faces.iter().filter(pictured).count()
        };
        ["", "-back"][..sides.min(2)]
            .iter()
            .map(|side| format!("images/{}/{}{side}.jpg", &self.id[..1], self.id))
            .collect()
    }

    /// Halves such as split cards and Adventures don't list their own colors, so read the cost.
    fn colors(&self, face: &Side) -> String {
        if let Some(colors) = &face.colors {
            return in_order(&colors.concat());
        }
        let cost = face.mana_cost.replace('C', "");
        if cost.is_empty() {
            in_order(&self.side.colors.as_deref().unwrap_or_default().concat())
        } else {
            in_order(&cost)
        }
    }
}

/// Scryfall lists colors by the alphabet, but cards print them in this order.
fn in_order(colors: &str) -> String {
    "WUBRGC".chars().filter(|c| colors.contains(*c)).collect()
}

/// Its id, and whether it is the only thing on that token.
type Token<'a> = (&'a str, &'a Side, bool);

/// Pairs of card and token ids. Scryfall often links a printing of the token that isn't in this
/// data, so find the token of the same name that best fits the card's text.
fn token_links(cards: &[Card]) -> HashSet<(&str, &str)> {
    const COLORS: [(&str, &str); 5] = [
        ("white", "W"),
        ("blue", "U"),
        ("black", "B"),
        ("red", "R"),
        ("green", "G"),
    ];
    let mut tokens: HashMap<(&str, &str), Vec<Token>> = HashMap::new();
    for card in cards {
        if ["token", "double_faced_token", "emblem"].contains(&card.layout.as_str()) {
            let single = card.layout != "double_faced_token";
            for face in card.faces() {
                tokens
                    .entry((&face.name, &face.type_line))
                    .or_default()
                    .push((&card.id, face, single));
            }
        }
    }
    let mut links = HashSet::new();
    for card in cards.iter().filter(|card| !card.all_parts.is_empty()) {
        let text: Vec<_> = card
            .faces()
            .iter()
            .map(|f| f.oracle_text.as_str())
            .collect();
        let text = text.join("\n").to_lowercase();
        let plain = text.replace(',', " ");
        let words: HashSet<&str> = plain.split_whitespace().collect();
        let colors: HashSet<&str> = COLORS
            .iter()
            .filter(|(word, _)| words.contains(word))
            .map(|(_, letter)| *letter)
            .collect();
        for part in &card.all_parts {
            let token = part.component == "token" || part.type_line.starts_with("Emblem");
            if part.id == card.id || !token {
                continue;
            }
            let fit = |(id, face, single): &&Token| {
                let size = face.power.as_ref().zip(face.toughness.as_ref());
                let own: HashSet<&str> = face.colors.iter().flatten().map(|c| &**c).collect();
                let abilities: i32 = face
                    .oracle_text
                    .lines()
                    .map(|line| line.split('(').next().unwrap_or("").trim().to_lowercase())
                    .filter(|ability| !ability.is_empty())
                    .map(|ability| if text.contains(&ability) { 1 } else { -1 })
                    .sum();
                (
                    *single && *id == part.id,
                    size.is_some_and(|(p, t)| words.contains(format!("{p}/{t}").as_str())),
                    own == colors,
                    abilities,
                    *single,
                )
            };
            // Backwards, because the last of equals wins and the first should.
            let best = tokens
                .get(&(part.name.as_str(), part.type_line.as_str()))
                .and_then(|options| options.iter().rev().max_by_key(fit));
            if let Some((id, ..)) = best {
                links.insert((card.id.as_str(), *id));
            }
        }
    }
    links
}

fn read(data: &[u8]) -> io::Result<Vec<Card>> {
    BufReader::new(GzDecoder::new(data))
        .lines()
        .map(|line| Ok(serde_json::from_str(&line?)?))
        .collect()
}

fn build(file: &Path, cards: &[Card]) -> rusqlite::Result<()> {
    let mut db = Connection::open(file)?;
    let all = db.transaction()?;
    all.execute_batch(SCHEMA)?;
    let mut stored = HashSet::new();
    {
        let mut add_card =
            all.prepare("INSERT INTO cards VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)")?;
        let mut add_face =
            all.prepare("INSERT INTO faces VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)")?;
        for c in cards {
            let images = c.images();
            let Some(last) = images.len().checked_sub(1) else {
                continue;
            };
            let faces = c.faces();
            let lights: String = c.attraction_lights.iter().map(u8::to_string).collect();
            add_card.execute(params![
                c.id,
                c.side.oracle_id.as_ref().or(faces[0].oracle_id.as_ref()),
                c.side.name,
                c.layout,
                c.cmc,
                in_order(&c.color_identity.concat()),
                serde_json::json!(c.keywords).to_string(),
                c.legalities.get("commander").is_some_and(|l| l == "legal"),
                c.set,
                c.set_name,
                c.collector_number,
                c.rarity,
                c.released_at,
                in_order(&c.produced_mana.concat()),
                lights,
                c.hand_modifier,
                c.life_modifier,
            ])?;
            for (i, f) in faces.iter().enumerate() {
                let kind = [&f.type_line, &c.side.type_line];
                add_face.execute(params![
                    c.id,
                    i as i64,
                    f.name,
                    f.mana_cost,
                    kind.into_iter()
                        .find(|kind| !kind.is_empty())
                        .unwrap_or(&f.type_line),
                    f.oracle_text,
                    f.flavor_text,
                    f.artist
                        .as_ref()
                        .filter(|a| !a.is_empty())
                        .or(c.side.artist.as_ref()),
                    c.colors(f),
                    in_order(&f.color_indicator.concat()),
                    f.power,
                    f.toughness,
                    f.loyalty,
                    f.defense,
                    images[i.min(last)],
                ])?;
            }
            stored.insert(c.id.as_str());
        }
        let mut add_token = all.prepare("INSERT INTO tokens VALUES (?, ?)")?;
        for (card, token) in token_links(cards) {
            if stored.contains(card) && stored.contains(token) {
                add_token.execute([card, token])?;
            }
        }
    }
    all.commit()
}

/// A name of its own for each download, until it is complete.
fn part(path: &Path) -> PathBuf {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    path.with_extension(format!("part{}", COUNT.fetch_add(1, Ordering::Relaxed)))
}

/// Writes under another name first, so stopping halfway never leaves half a file.
fn save(path: &Path, data: &[u8]) -> io::Result<()> {
    fs::create_dir_all(path.parent().unwrap_or(Path::new("")))?;
    let part = part(path);
    let done = fs::write(&part, data).and_then(|()| fs::rename(&part, path));
    if done.is_err() {
        _ = fs::remove_file(&part);
    }
    done
}

/// Scryfall's address for a picture, from the path the app keeps it under.
fn picture_url(path: &str) -> Option<String> {
    let (folder, name) = path.strip_suffix(".jpg")?.split_once('/')?;
    let size = match folder {
        "images" => "large",
        "art" => "art_crop",
        _ => return None,
    };
    let name = name.split_once('/')?.1;
    let (id, side) = match name.strip_suffix("-back") {
        Some(id) => (id, "back"),
        None => (name, "front"),
    };
    let known = id.len() == 36 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    known.then(|| {
        let (a, b) = (&id[..1], &id[1..2]);
        format!("https://cards.scryfall.io/{size}/{side}/{a}/{b}/{id}.jpg")
    })
}

/// Downloads a card's picture unless it is already there.
pub fn picture(folder: &Path, path: &str) -> io::Result<()> {
    if !folder.join(path).exists() && fetch(folder, &[path]) == 0 {
        return Err(io::Error::other("not a complete picture"));
    }
    Ok(())
}

/// Downloads pictures over one connection, and returns how many arrived whole.
fn fetch(folder: &Path, paths: &[&str]) -> usize {
    let jobs: Vec<_> = paths
        .iter()
        .filter_map(|path| Some((folder.join(path), picture_url(path)?)))
        .map(|(file, url)| (part(&file), file, url))
        .collect();
    let mut args = vec!["--create-dirs".to_string()];
    for (part, _, url) in &jobs {
        args.extend([
            "--output".into(),
            part.to_string_lossy().into(),
            url.clone(),
        ]);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    _ = curl(&args); // it fails if any one did, so look at each file instead
    let arrived = |(part, file, _): &&(PathBuf, PathBuf, String)| {
        let whole = fs::read(part).is_ok_and(|data| is_whole(&data));
        // Two threads may fetch the same one, and either copy will do.
        let kept = whole && (fs::rename(part, file).is_ok() || file.exists());
        _ = fs::remove_file(part);
        kept
    };
    jobs.iter().filter(arrived).count()
}

fn is_whole(jpeg: &[u8]) -> bool {
    let end = jpeg
        .iter()
        .rposition(|&byte| byte != 0)
        .map_or(0, |i| i + 1);
    jpeg.starts_with(b"\xff\xd8") && jpeg[..end].ends_with(b"\xff\xd9")
}

/// Every picture that isn't there yet, the artwork before the scans of printed cards, and how many
/// there are in all.
fn missing(folder: &Path, library: &[Arc<CardInfo>]) -> (Vec<String>, usize) {
    let mut have = HashSet::new();
    for kind in ["art", "images"] {
        for letter in fs::read_dir(folder.join(kind))
            .into_iter()
            .flatten()
            .flatten()
        {
            for file in fs::read_dir(letter.path()).into_iter().flatten().flatten() {
                let name = file.file_name().to_string_lossy().into_owned();
                if name.ends_with(".jpg") {
                    have.insert(format!(
                        "{kind}/{}/{name}",
                        letter.file_name().to_string_lossy()
                    ));
                } else if file
                    .metadata()
                    .and_then(|file| file.modified())
                    .is_ok_and(|time| {
                        time.elapsed()
                            .is_ok_and(|age| age > Duration::from_secs(600))
                    })
                {
                    _ = fs::remove_file(file.path()); // half a picture, from when the app was closed
                }
            }
        }
    }
    let scans = || {
        library
            .iter()
            .flat_map(|card| &card.faces)
            .map(|face| face.image.clone())
    };
    let art = scans().map(|path| path.replacen("images/", "art/", 1));
    // Both halves of a split card share one.
    let mut seen = HashSet::new();
    let all: Vec<String> = art
        .chain(scans())
        .filter(|path| seen.insert(path.clone()))
        .collect();
    let total = all.len();
    (
        all.into_iter()
            .filter(|path| !have.contains(path))
            .collect(),
        total,
    )
}

/// The mana and expansion symbols that aren't there yet.
fn symbols(folder: &Path, cards: &[Card]) -> io::Result<()> {
    #[derive(Deserialize)]
    struct List<T> {
        data: Vec<T>,
    }
    #[derive(Deserialize)]
    struct Mana {
        svg_uri: String,
    }
    #[derive(Deserialize)]
    struct Set {
        code: String,
        icon_svg_uri: String,
    }
    let mana: List<Mana> = serde_json::from_slice(&curl(&["https://api.scryfall.com/symbology"])?)?;
    let sets: List<Set> = serde_json::from_slice(&curl(&["https://api.scryfall.com/sets"])?)?;
    let used: HashSet<&str> = cards.iter().map(|card| card.set.as_str()).collect();
    let mana = mana.data.into_iter().filter_map(|symbol| {
        let name = symbol.svg_uri.rsplit('/').next()?.strip_suffix(".svg")?;
        Some(("symbols", name.to_string(), symbol.svg_uri))
    });
    let sets = sets
        .data
        .into_iter()
        .filter(|set| used.contains(set.code.as_str()));
    // The prefix is there because Windows doesn't allow a file named con.svg (Conflux).
    let sets = sets.map(|set| ("sets", format!("set-{}", set.code), set.icon_svg_uri));
    let missing: Vec<(PathBuf, String)> = mana
        .chain(sets)
        .filter(|(_, name, url)| {
            name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
                && url.starts_with("https://svgs.scryfall.io/")
        })
        .map(|(kind, name, url)| (folder.join(kind).join(format!("{name}.svg")), url))
        .filter(|(file, _)| !file.exists())
        .collect();
    thread::scope(|scope| {
        for some in missing.chunks(missing.len().div_ceil(8).max(1)) {
            scope.spawn(move || {
                for (file, url) in some {
                    // One that fails is still missing next time, and cards do without it.
                    if let Ok(svg) = curl(&[url])
                        && String::from_utf8_lossy(&svg).contains("</svg>")
                    {
                        _ = save(file, &svg);
                    }
                }
            });
        }
    });
    Ok(())
}

fn update(folder: &Path) -> Result<Library, Box<dyn std::error::Error>> {
    let listing = curl(&["https://api.scryfall.com/bulk-data/oracle-cards"])?;
    let listing: serde_json::Value = serde_json::from_slice(&listing)?;
    let url = listing["jsonl_download_uri"]
        .as_str()
        .filter(|url| url.starts_with("https://data.scryfall.io/"))
        .ok_or("no card data")?;
    let cards = read(&curl(&[url])?)?;
    if cards.len() < FEWEST_CARDS {
        return Err("too few cards".into());
    }
    symbols(folder, &cards)?;
    let new = folder.join("cards.new");
    _ = fs::remove_file(&new); // left by a run that was stopped
    build(&new, &cards)?;
    let library = Library::load(&new)?;
    fs::rename(&new, folder.join("cards.db"))?;
    Ok(library)
}

pub enum State {
    Ready,
    Updating,
    Updated(Library),
    Failed,
}

/// How the download of every picture is going.
#[derive(Clone, Copy, Default)]
pub struct Progress {
    pub running: bool,
    pub done: usize,
    pub failed: usize,
    pub total: usize,
}

pub struct Cards {
    pub state: Arc<Mutex<State>>,
    pub pictures: Arc<Mutex<Progress>>,
    folder: PathBuf,
    ctx: Context,
}

impl Cards {
    pub fn new(ctx: &Context, folder: PathBuf) -> Self {
        Self {
            state: Arc::new(Mutex::new(State::Ready)),
            pictures: Arc::default(),
            folder,
            ctx: ctx.clone(),
        }
    }

    /// Whether they are missing or were last updated more than a week ago.
    pub fn old(&self) -> bool {
        let written = fs::metadata(self.folder.join("cards.db")).and_then(|file| file.modified());
        written.map_or(true, |time| time.elapsed().is_ok_and(|age| age > WEEK))
    }

    pub fn update(&self) {
        *self.state.lock().unwrap() = State::Updating;
        let (state, folder, ctx) = (
            Arc::clone(&self.state),
            self.folder.clone(),
            self.ctx.clone(),
        );
        thread::spawn(move || {
            let new = fs::create_dir_all(&folder)
                .map_err(Into::into)
                .and_then(|()| update(&folder));
            *state.lock().unwrap() = new.map_or(State::Failed, State::Updated);
            ctx.request_repaint();
        });
    }

    /// Downloads every picture that isn't there yet, in the background.
    /// shortcut: cards that arrive while this runs get theirs at the next start, or when shown
    pub fn get_pictures(&self, library: &Library) {
        const AT_ONCE: usize = 20;
        let progress = Arc::clone(&self.pictures);
        if std::mem::replace(&mut progress.lock().unwrap().running, true) {
            return;
        }
        let (folder, cards) = (self.folder.clone(), library.cards.clone());
        thread::spawn(move || {
            let (paths, total) = missing(&folder, &cards);
            *progress.lock().unwrap() = Progress {
                running: true,
                done: total - paths.len(),
                total,
                ..Default::default()
            };
            let paths: Vec<&str> = paths.iter().map(String::as_str).collect();
            let next = Mutex::new(paths.chunks(AT_ONCE));
            thread::scope(|scope| {
                for _ in 0..8 {
                    scope.spawn(|| {
                        loop {
                            let Some(some) = next.lock().unwrap().next() else {
                                return;
                            };
                            let arrived = fetch(&folder, some);
                            {
                                let mut progress = progress.lock().unwrap();
                                progress.done += arrived;
                                progress.failed += some.len() - arrived;
                            }
                            if arrived == 0 {
                                thread::sleep(Duration::from_secs(10)); // offline, or the disk is full
                            }
                        }
                    });
                }
            });
            progress.lock().unwrap().running = false;
        });
    }

    /// The new cards, once, when an update has finished.
    pub fn take(&self) -> Option<Library> {
        let mut state = self.state.lock().unwrap();
        if !matches!(*state, State::Updated(_)) {
            return None;
        }
        match std::mem::replace(&mut *state, State::Ready) {
            State::Updated(library) => Some(library),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "07ab720d-40fc-4315-bc8d-c7073cea588b";

    #[test]
    fn pictures_have_an_address() {
        let url = |path: String| picture_url(&path);
        assert_eq!(
            url(format!("images/0/{ID}.jpg")).unwrap(),
            format!("https://cards.scryfall.io/large/front/0/7/{ID}.jpg")
        );
        assert_eq!(
            url(format!("art/0/{ID}-back.jpg")).unwrap(),
            format!("https://cards.scryfall.io/art_crop/back/0/7/{ID}.jpg")
        );
        assert_eq!(url("images/0/../../settings.jpg".into()), None);
    }

    #[test]
    fn only_missing_pictures_are_downloaded() {
        let folder = std::env::temp_dir().join(format!("tcg-viewer-{}", fastrand::u64(..)));
        fs::create_dir_all(folder.join("art/a")).unwrap();
        fs::write(folder.join("art/a/1.jpg"), "").unwrap();
        let mut split = crate::cards::sample("Fire // Ice", "Instant", "UR");
        for half in &mut split.faces {
            half.image = "images/a/1.jpg".into();
        }
        let mut other = crate::cards::sample("Bear", "Creature", "G");
        other.faces[0].image = "images/b/2.jpg".into();
        let (found, total) = missing(&folder, &[Arc::new(split), Arc::new(other)]);
        fs::remove_dir_all(folder).unwrap();
        assert_eq!(found, ["art/b/2.jpg", "images/a/1.jpg", "images/b/2.jpg"]);
        assert_eq!(total, 4);
        assert!(is_whole(b"\xff\xd8 picture \xff\xd9\0\0"));
        assert!(!is_whole(b"\xff\xd8 pict"));
    }

    #[test]
    fn a_card_links_to_the_token_its_text_describes() {
        let card = |id: &str, name: &str, layout: &str, rest: &str| -> Card {
            serde_json::from_str(&format!(
                r#"{{"id":"{id}","name":"{name}","layout":"{layout}","color_identity":[],"keywords":[],
                "legalities":{{"commander":"legal"}},"set":"abc","set_name":"Set","collector_number":"1",
                "rarity":"common","released_at":"2026-01-01","image_uris":{{}},"oracle_id":"{id}",{rest}}}"#
            ))
            .unwrap()
        };
        let soldier = r#""type_line":"Token Creature","colors":["W"]"#;
        let cards = [
            card(
                "a1",
                "Soldier",
                "token",
                &format!(r#"{soldier},"power":"2","toughness":"2""#),
            ),
            card(
                "b1",
                "Soldier",
                "token",
                &format!(r#"{soldier},"power":"1","toughness":"1""#),
            ),
            card(
                "c1",
                "Raise",
                "normal",
                r#""type_line":"Instant","colors":["W"],"oracle_text":"Create a 1/1 white Soldier.",
                "all_parts":[{"id":"zz","component":"token","name":"Soldier","type_line":"Token Creature"}]"#,
            ),
        ];
        let file = std::env::temp_dir().join(format!("tcg-viewer-{}.db", fastrand::u64(..)));
        build(&file, &cards).unwrap();
        let library = Library::load(&file).unwrap();
        fs::remove_file(file).unwrap();
        assert_eq!(library.find("Raise").unwrap().tokens, ["b1"]);
        assert_eq!(
            library.find("Raise").unwrap().faces[0].image,
            "images/c/c1.jpg"
        );
    }

    /// Run by hand with a copy of Scryfall's data: SCRYFALL=cards.jsonl.gz OUT=new.db
    #[test]
    #[ignore]
    fn build_from_file() {
        let cards = read(&fs::read(std::env::var("SCRYFALL").unwrap()).unwrap()).unwrap();
        build(Path::new(&std::env::var("OUT").unwrap()), &cards).unwrap();
    }
}
