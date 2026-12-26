//! Decks, saved as ordinary text decklists in the `decks` folder.

use std::{collections::HashMap, fs, io, path::Path, sync::Arc};

use crate::cards::{CardInfo, Library};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    Commander,
    Main,
    Sideboard,
}

const SECTIONS: [(Section, &str); 3] = [
    (Section::Commander, "[Commander]"),
    (Section::Main, "[Main]"),
    (Section::Sideboard, "[Sideboard]"),
];

pub struct Entry {
    pub count: u32,
    pub card: Arc<CardInfo>,
    pub section: Section,
    /// The printing an imported list asked for, as "FIN|[248]". Each card is only shown in one
    /// printing, but the list keeps its own.
    pub printing: Option<String>,
}

/// Reads the printing from the end of a line: "|FIN|[248]" or " (FIN) 248 *F*".
fn printing(rest: &str) -> Option<String> {
    if let Some(printing) = rest.strip_prefix('|') {
        return Some(printing.trim().into()).filter(|p: &String| !p.is_empty());
    }
    let (set, number) = rest.trim_start().strip_prefix('(')?.split_once(')')?;
    let set = set.trim().to_uppercase();
    match number.split_whitespace().next() {
        Some(number) if !number.starts_with('*') => Some(format!("{set}|[{number}]")),
        _ => Some(set),
    }
}

#[derive(Default)]
pub struct Deck {
    pub name: String,
    pub entries: Vec<Entry>,
    /// Lines that match no card. Kept so saving never drops them.
    pub unknown: Vec<(Section, String)>,
}

impl Deck {
    /// Reads a decklist with lines such as "4 Lightning Bolt", "1 Curiosity|ISD|[49]" or
    /// "1x Sol Ring (C21) 263 *F*", under headings such as "[Commander]" or "Commander:".
    pub fn parse(name: &str, text: &str, library: &Library) -> Self {
        let mut deck = Self {
            name: name.into(),
            ..Default::default()
        };
        let mut section = Section::Main;
        let mut about = false; // Arena exports start with "About" and the deck's name
        let mut skip = false;
        for line in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
            if line.is_empty() || line.starts_with("//") || line.starts_with('#') {
                continue;
            }
            if std::mem::take(&mut about) && line.starts_with("Name ") {
                continue;
            }
            let heading = line.trim_matches(['[', ']', ':']).to_lowercase();
            if line.starts_with('[') {
                skip = heading == "metadata"; // Forge files start with the deck's name and such
            }
            if skip {
                continue;
            }
            match heading.as_str() {
                "about" => about = true,
                "commander" | "commanders" => section = Section::Commander,
                "deck" | "main" | "mainboard" => section = Section::Main,
                "sideboard" | "companion" | "maybeboard" => section = Section::Sideboard,
                _ => {
                    let (section, entry) = match line.strip_prefix("SB:") {
                        Some(rest) => (Section::Sideboard, rest.trim()),
                        None => (section, line),
                    };
                    let digits =
                        entry.len() - entry.trim_start_matches(|c: char| c.is_ascii_digit()).len();
                    let (count, card) = entry.split_at(digits);
                    let card = if digits > 0 {
                        card.strip_prefix(['x', 'X']).unwrap_or(card)
                    } else {
                        card
                    };
                    let short = ["|", " (", " [", " *", " #", " <"]
                        .iter()
                        .filter_map(|m| card.find(m))
                        .min();
                    let copies = count.parse().unwrap_or(1);
                    let found = library
                        .find(entry) // a few names start with a number
                        .map(|c| (1, c, None))
                        .or_else(|| Some((copies, library.find(card)?, None)))
                        .or_else(|| {
                            let (name, rest) = card.split_at(short?);
                            Some((copies, library.find(name)?, printing(rest)))
                        });
                    match found {
                        Some((count, card, printing)) => {
                            deck.add(card, section, count.min(250));
                            let same =
                                |e: &&mut Entry| e.section == section && Arc::ptr_eq(&e.card, card);
                            // shortcut: one printing per card, the first, until printings can be shown
                            if let Some(entry) = deck.entries.iter_mut().find(same) {
                                entry.printing = entry.printing.take().or(printing);
                            }
                        }
                        None => deck.unknown.push((section, entry.into())),
                    }
                }
            }
        }
        deck
    }

    pub fn commander(&self) -> Option<&str> {
        let entry = self
            .entries
            .iter()
            .find(|e| e.section == Section::Commander);
        entry.map(|e| e.card.name.as_str())
    }

    pub fn to_text(&self) -> String {
        let mut text = String::new();
        for (section, title) in SECTIONS {
            let cards = self.entries.iter().filter(|e| e.section == section);
            let unknown = self.unknown.iter().filter(|(s, _)| *s == section);
            let lines: Vec<String> = cards
                .map(|e| {
                    let own = || {
                        format!(
                            "{}|[{}]",
                            e.card.set_code.to_uppercase(),
                            e.card.collector_number
                        )
                    };
                    let printing = e.printing.clone().unwrap_or_else(own);
                    format!("{} {}|{printing}\n", e.count, e.card.name)
                })
                .chain(unknown.map(|(_, line)| format!("{line}\n")))
                .collect();
            if !lines.is_empty() {
                text += &format!("{title}\n{}\n", lines.concat());
            }
        }
        text
    }

    /// Counts and names under plain headings, which other deck builders read.
    pub fn to_plain_text(&self) -> String {
        let line = |line: &str| match line {
            "[Commander]" => "Commander\n".into(),
            "[Main]" => "Deck\n".into(),
            "[Sideboard]" => "Sideboard\n".into(),
            _ => format!("{}\n", line.split('|').next().unwrap_or(line)),
        };
        self.to_text().lines().map(line).collect()
    }

    pub fn add(&mut self, card: &Arc<CardInfo>, section: Section, count: u32) {
        let same = |e: &&mut Entry| e.section == section && Arc::ptr_eq(&e.card, card);
        match self.entries.iter_mut().find(same) {
            Some(entry) => entry.count += count,
            None if count > 0 => self.entries.push(Entry {
                count,
                card: Arc::clone(card),
                section,
                printing: None,
            }),
            None => {}
        }
    }

    pub fn count(&self, card: &Arc<CardInfo>) -> u32 {
        self.entries
            .iter()
            .filter(|e| Arc::ptr_eq(&e.card, card))
            .map(|e| e.count)
            .sum()
    }

    /// Cards in the deck itself, commander included.
    pub fn size(&self) -> u32 {
        self.entries
            .iter()
            .filter(|e| e.section != Section::Sideboard)
            .map(|e| e.count)
            .sum()
    }

    pub fn has_commander(&self) -> bool {
        self.entries.iter().any(|e| e.section == Section::Commander)
    }

    /// What breaks the deck building rules (100.2a, 903.3, 903.5).
    pub fn problems(&self) -> Vec<String> {
        let commanders: Vec<_> = self
            .entries
            .iter()
            .filter(|e| e.section == Section::Commander)
            .collect();
        let commander = !commanders.is_empty();
        let mut problems = Vec::new();
        for entry in &commanders {
            let face = &entry.card.faces[0];
            let allowed = ["Creature", "Vehicle", "Spacecraft", "Background"]
                .iter()
                .any(|t| face.type_line.contains(t));
            if !(face.type_line.contains("Legendary") && allowed
                || face.text.contains("can be your commander"))
            {
                problems.push(format!("{} can't be a commander", entry.card.name));
            }
        }
        if commanders.iter().map(|e| e.count).sum::<u32>() > 2 {
            problems.push("More than two commanders".into());
        }
        if commander && self.size() != 100 {
            problems.push(format!("{} of 100 cards", self.size()));
        } else if !commander && self.size() < 60 {
            problems.push(format!("{} of 60 cards", self.size()));
        }
        let mut copies: HashMap<&str, u32> = HashMap::new();
        for entry in &self.entries {
            let card = &entry.card;
            let total = copies.entry(&card.name).or_default();
            let before = *total;
            *total += entry.count;
            let limit = if commander { 1 } else { 4 };
            // shortcut: "up to seven" cards count as unlimited, read the number if it ever matters
            let unlimited = card.is_basic() || card.faces[0].text.contains("A deck can have");
            if !unlimited && *total > limit && before <= limit {
                problems.push(format!("Too many copies of {}", card.name));
            }
            if commander && before == 0 {
                let identity =
                    |c: char| commanders.iter().any(|e| e.card.color_identity.contains(c));
                if !card.color_identity.chars().all(identity) {
                    problems.push(format!("{} is outside the commander's colors", card.name));
                }
                if !card.commander_legal {
                    problems.push(format!("{} isn't legal in Commander", card.name));
                }
            }
        }
        problems
    }
}

/// A deck name that is safe as a file name on Windows too.
pub fn clean_name(name: &str) -> String {
    let safe = |c: char| {
        if c.is_alphanumeric() || " -_'!,()".contains(c) {
            c
        } else {
            '_'
        }
    };
    name.trim().chars().map(safe).take(80).collect()
}

/// Loads every deck. The first run creates the folder with four starter decks.
pub fn load_all(folder: &Path, library: &Library) -> io::Result<Vec<Deck>> {
    if !folder.exists() {
        fs::create_dir_all(folder)?;
        for (name, text) in [
            (
                "Commander Blue",
                include_str!("../data/decks/Commander Blue.txt"),
            ),
            (
                "Commander Green",
                include_str!("../data/decks/Commander Green.txt"),
            ),
            (
                "Commander Red",
                include_str!("../data/decks/Commander Red.txt"),
            ),
            (
                "Commander White",
                include_str!("../data/decks/Commander White.txt"),
            ),
        ] {
            fs::write(folder.join(format!("{name}.txt")), text)?;
        }
    }
    let mut decks = Vec::new();
    for file in fs::read_dir(folder)? {
        let path = file?.path();
        if path.extension().is_some_and(|e| e == "txt") {
            let name = path.file_stem().unwrap_or_default().to_string_lossy();
            decks.push(Deck::parse(&name, &fs::read_to_string(&path)?, library));
        }
    }
    decks.sort_by_key(|d| d.name.to_lowercase());
    Ok(decks)
}

/// Writes a temporary file first, so a crash can't leave half a deck.
pub fn save(folder: &Path, deck: &Deck) -> io::Result<()> {
    let part = folder.join(format!("{}.part", deck.name));
    fs::write(&part, deck.to_text())?;
    fs::rename(part, folder.join(format!("{}.txt", deck.name)))
}

pub fn delete(folder: &Path, name: &str) -> io::Result<()> {
    fs::remove_file(folder.join(format!("{name}.txt")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::sample;

    fn library() -> Library {
        Library::new(vec![
            sample("Forest", "Basic Land — Forest", "G"),
            sample("Bear Cub", "Creature — Bear", "G"),
            sample("Fire // Ice", "Instant", "UR"),
            sample("Bear King", "Legendary Creature — Bear", "G"),
            sample("1996 World Champion", "Legendary Creature", ""),
        ])
    }

    #[test]
    fn reads_common_formats_and_keeps_what_it_does_not_know() {
        let library = library();
        let text = "\u{feff}About\nName My Deck\n\nCommander\n1 Bear King (ABC) 12 *F*\n\nDeck\n\
                    30x Forest\n2 bear cub\n2 Bear Cub\nFire // Ice\n1996 World Champion\n3 Bare Cub\n\
                    SB: 1 Forest\nSideboard:\n1 Bear Cub";
        let deck = Deck::parse("Test", text, &library);
        assert_eq!(deck.size(), 1 + 30 + 4 + 1 + 1);
        assert_eq!(deck.count(library.find("Forest").unwrap()), 31);
        assert_eq!(deck.unknown, [(Section::Main, "3 Bare Cub".to_string())]);
        let again = Deck::parse("Test", &deck.to_text(), &library);
        assert_eq!(again.to_text(), deck.to_text());
        assert!(again.to_text().contains("3 Bare Cub") && again.has_commander());
    }

    #[test]
    fn reads_and_writes_headings_and_printings() {
        let library = library();
        let list = "[Commander]\n1 Bear King|FIN|[248]\n\n[Main]\n30 Forest|FIN|[298]\n1 Fire // Ice|MH3|[241]\n\n";
        let deck = Deck::parse("Test", list, &library);
        assert_eq!(deck.commander(), Some("Bear King"));
        assert_eq!((deck.size(), deck.unknown.len()), (32, 0));
        assert_eq!(deck.to_text(), list);
        // The same printing written another way, and a file from Forge
        let other = "[metadata]\nName=Bears\n[Commander]\n1 Bear King (fin) 248 *F*\n[Main]\n1 Bear Cub|PFDN|[123p]";
        let text = Deck::parse("Test", other, &library).to_text();
        assert_eq!(
            text,
            "[Commander]\n1 Bear King|FIN|[248]\n\n[Main]\n1 Bear Cub|PFDN|[123p]\n\n"
        );
    }

    #[test]
    fn finds_rule_problems() {
        let library = library();
        let deck = |text| Deck::parse("Test", text, &library).problems();
        assert!(deck("56 Forest\n4 Bear Cub").is_empty());
        assert_eq!(
            deck("55 Forest\n5 Bear Cub"),
            ["Too many copies of Bear Cub"]
        );
        assert!(deck("Commander\n1 Bear King\nDeck\n99 Forest").is_empty());
        let bad = deck("Commander\n1 Bear Cub\nDeck\n97 Forest\n1 Fire // Ice\n1 Bear Cub");
        assert_eq!(bad.len(), 3, "{bad:?}");
    }

    #[test]
    fn plain_text_reads_back_the_same() {
        let library = library();
        let text = "[Commander]\n1 Bear King|ABC|[12]\n\n[Main]\n1 Fire // Ice|ABC|[3]\n30 Forest\n\n[Sideboard]\n2 Bear Cub";
        let deck = Deck::parse("Test", text, &library);
        let plain = deck.to_plain_text();
        assert_eq!(
            plain,
            "Commander\n1 Bear King\n\nDeck\n1 Fire // Ice\n30 Forest\n\nSideboard\n2 Bear Cub\n\n"
        );
        let again = Deck::parse("Test", &plain, &library);
        assert_eq!(again.to_plain_text(), plain);
        assert!(again.unknown.is_empty());
    }

    #[test]
    fn saves_and_loads() {
        let folder = std::env::temp_dir().join(format!("tcg-viewer-{}", fastrand::u64(..)));
        let library = library();
        assert_eq!(load_all(&folder, &library).unwrap().len(), 4);
        save(
            &folder,
            &Deck::parse(&clean_name("../a:b"), "4 Forest", &library),
        )
        .unwrap();
        let decks = load_all(&folder, &library).unwrap();
        assert_eq!((decks[0].name.as_str(), decks[0].size()), ("___a_b", 4));
        delete(&folder, "___a_b").unwrap();
        assert_eq!(load_all(&folder, &library).unwrap().len(), 4);
        fs::remove_dir_all(folder).unwrap();
    }
}
