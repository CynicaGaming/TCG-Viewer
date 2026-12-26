//! The real cards: reads `cards/cards.db`, which `src/scryfall.rs` builds.

use std::{collections::HashMap, path::Path, sync::Arc};

use rusqlite::{Connection, OpenFlags};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Creature,
    Planeswalker,
    Battle,
    Instant,
    Sorcery,
    Artifact,
    Enchantment,
    Land,
}

/// One side or half of a card. Most cards have exactly one.
#[derive(Clone, Default)]
pub struct Face {
    pub name: String,
    pub mana_cost: String,
    pub type_line: String,
    pub text: String,
    pub flavor: String,
    pub artist: String,
    pub colors: String,
    /// The colored dot by the type of a card that has no mana cost.
    pub color_indicator: String,
    /// Power/toughness, loyalty or defense. For a Vanguard, its changes to hand size and life.
    pub stats: String,
    /// Path inside the cards folder. Both halves of a split card share one.
    pub image: String,
}

impl Face {
    /// What the card counts as on the board. An artifact creature is a creature,
    /// and a land with any other type is still played as a land (305.9).
    pub fn kind(&self) -> Kind {
        [
            ("Land", Kind::Land),
            ("Creature", Kind::Creature),
            ("Planeswalker", Kind::Planeswalker),
            ("Battle", Kind::Battle),
            ("Artifact", Kind::Artifact),
            ("Instant", Kind::Instant),
            ("Sorcery", Kind::Sorcery),
        ]
        .into_iter()
        .find(|(word, _)| self.type_line.contains(word))
        .map_or(Kind::Enchantment, |(_, kind)| kind)
    }
}

#[derive(Clone, Default)]
pub struct CardInfo {
    /// Scryfall's id for this printing.
    pub id: String,
    /// Ids of the tokens it can create.
    pub tokens: Vec<String>,
    pub name: String,
    pub layout: String,
    pub mana_value: f64,
    pub color_identity: String,
    pub commander_legal: bool,
    pub expansion: String,
    pub set_code: String,
    pub collector_number: String,
    pub rarity: String,
    /// The year this printing came out.
    pub year: String,
    /// Letters from WUBRGC.
    pub produced_mana: String,
    /// An Attraction's lit numbers, such as "236".
    pub attraction_lights: String,
    /// Never empty.
    pub faces: Vec<Face>,
    /// Name, types, text and expansion in lower case, for searching.
    pub search: String,
}

impl CardInfo {
    /// False for tokens, emblems, planes and other things that don't go in a deck.
    pub fn playable(&self) -> bool {
        const EXTRAS: [&str; 7] = [
            "token",
            "double_faced_token",
            "emblem",
            "planar",
            "scheme",
            "vanguard",
            "front_card",
        ];
        let kind = &self.faces[0].type_line;
        !EXTRAS.contains(&self.layout.as_str())
            && !kind.starts_with("Token")
            && !kind.starts_with("Card")
            && !kind.starts_with("Dungeon")
    }

    pub fn is_basic(&self) -> bool {
        self.faces[0].type_line.starts_with("Basic")
    }
}

#[derive(Default)]
pub struct Library {
    pub cards: Vec<Arc<CardInfo>>,
    by_name: HashMap<String, Arc<CardInfo>>,
}

/// Lower case without accents, so "Lim-Dul" finds "Lim-Dûl".
pub fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à'..='å' => 'a',
            'è'..='ë' => 'e',
            'ì'..='ï' => 'i',
            'ò'..='ö' => 'o',
            'ù'..='ü' => 'u',
            'ñ' => 'n',
            '’' => '\'',
            _ => c,
        })
        .collect()
}

impl Library {
    pub fn load(file: &Path) -> rusqlite::Result<Self> {
        let db = Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let mut cards: Vec<CardInfo> = Vec::new();
        let mut last_id = String::new();
        let mut tokens: HashMap<String, Vec<String>> = HashMap::new();
        let mut links = db.prepare("SELECT card_id, token_id FROM tokens")?;
        let mut links = links.query([])?;
        while let Some(row) = links.next()? {
            tokens.entry(row.get(0)?).or_default().push(row.get(1)?);
        }
        let mut rows = db.prepare(
            "SELECT c.id, c.name, c.layout, c.mana_value, c.color_identity, c.commander_legal,
                    c.expansion, c.collector_number, c.rarity,
                    f.name, f.mana_cost, f.type, f.description, f.flavor_text, f.artist, f.colors,
                    coalesce(f.power || '/' || f.toughness, f.loyalty, f.defense,
                             'Hand ' || c.hand_modifier || ', Life ' || c.life_modifier, ''),
                    f.image, c.set_code, substr(c.released, 1, 4), c.produced_mana, c.attraction_lights, f.color_indicator
             FROM cards c JOIN faces f ON f.card_id = c.id
             ORDER BY c.id, f.face",
        )?;
        let mut rows = rows.query([])?;
        while let Some(row) = rows.next()? {
            let text = |i| {
                row.get::<_, Option<String>>(i)
                    .map(Option::unwrap_or_default)
            };
            let id = text(0)?;
            if id != last_id {
                last_id.clone_from(&id);
                cards.push(CardInfo {
                    tokens: tokens.remove(&id).unwrap_or_default(),
                    id,
                    name: text(1)?,
                    layout: text(2)?,
                    mana_value: row.get(3)?,
                    color_identity: text(4)?,
                    commander_legal: row.get(5)?,
                    expansion: text(6)?,
                    set_code: text(18)?,
                    collector_number: text(7)?,
                    rarity: text(8)?,
                    year: text(19)?,
                    produced_mana: text(20)?,
                    attraction_lights: text(21)?,
                    ..Default::default()
                });
            }
            let face = Face {
                name: text(9)?,
                mana_cost: text(10)?,
                type_line: text(11)?,
                text: text(12)?,
                flavor: text(13)?,
                artist: text(14)?,
                colors: text(15)?,
                stats: text(16)?,
                color_indicator: text(22)?,
                image: text(17)?,
            };
            cards
                .last_mut()
                .expect("a card was just pushed")
                .faces
                .push(face);
        }
        Ok(Self::new(cards))
    }

    /// The tokens and emblems a card can create.
    pub fn tokens_of(&self, card: &CardInfo) -> Vec<Arc<CardInfo>> {
        card.tokens
            .iter()
            .filter_map(|id| self.cards.iter().find(|c| c.id == *id))
            .cloned()
            .collect()
    }

    pub fn new(mut cards: Vec<CardInfo>) -> Self {
        for card in &mut cards {
            let mut search = format!("{}\n{}", card.name, card.expansion);
            for face in &card.faces {
                search += &format!("\n{}\n{}", face.type_line, face.text);
            }
            card.search = fold(&search);
        }
        cards.sort_by_cached_key(|c| fold(&c.name));
        let cards: Vec<_> = cards.into_iter().map(Arc::new).collect();

        // Full names win over front halves, and tournament cards over joke cards.
        let mut playable: Vec<_> = cards.iter().filter(|c| c.playable()).collect();
        playable.sort_by_key(|c| !c.commander_legal);
        let mut by_name = HashMap::new();
        for card in &playable {
            by_name
                .entry(fold(&card.name))
                .or_insert_with(|| Arc::clone(card));
        }
        for card in &playable {
            by_name
                .entry(fold(&card.faces[0].name))
                .or_insert_with(|| Arc::clone(card));
        }
        Self { cards, by_name }
    }

    pub fn find(&self, name: &str) -> Option<&Arc<CardInfo>> {
        self.by_name.get(&fold(name.trim()))
    }
}

#[cfg(test)]
pub fn sample(name: &str, type_line: &str, color_identity: &str) -> CardInfo {
    let face = |name: &str| Face {
        name: name.into(),
        type_line: type_line.into(),
        ..Default::default()
    };
    CardInfo {
        name: name.into(),
        color_identity: color_identity.into(),
        commander_legal: true,
        faces: name.split(" // ").map(face).collect(),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_names_the_way_people_write_them() {
        let mut token = sample("Wolf", "Token Creature", "G");
        token.layout = "token".into();
        let library = Library::new(vec![
            token,
            sample("Lim-Dûl's Vault", "Instant", "UB"),
            sample("Delver of Secrets // Insectile Aberration", "Creature", "U"),
        ]);
        assert!(library.find("lim-dul’s vault").is_some());
        assert!(library.find("Delver of Secrets").is_some());
        assert!(library.find("Wolf").is_none());
    }

    #[test]
    fn kinds() {
        let kind = |t: &str| sample("x", t, "").faces[0].kind();
        assert_eq!(kind("Artifact Creature — Golem"), Kind::Creature);
        assert_eq!(kind("Land Creature — Forest Dryad"), Kind::Land);
        assert_eq!(kind("Enchantment — Aura"), Kind::Enchantment);
        assert_eq!(kind("Kindred Instant — Elf"), Kind::Instant);
    }
}
