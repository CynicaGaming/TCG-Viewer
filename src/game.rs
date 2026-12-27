//! Game state: players, zones and the turn. Rule numbers refer to the
//! Magic Comprehensive Rules effective November 6, 2026.

use std::sync::Arc;

use crate::{
    cards::{CardInfo, Face, Kind},
    decks::{Deck, Section},
    lobby::{Rules, STARTERS},
};

/// Rule 400.1. Library, hand and graveyard belong to a player; the rest are shared,
/// but the board shows exile and command as one pile per owner.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Zone {
    Library,
    Hand,
    Battlefield,
    Graveyard,
    Exile,
    Command,
    Stack,
    /// Where tokens go when they leave the battlefield (111.7). Never shown.
    Gone,
}

impl Zone {
    pub fn place(self) -> &'static str {
        match self {
            Zone::Library => "into library",
            Zone::Hand => "into hand",
            Zone::Battlefield => "onto the battlefield",
            Zone::Graveyard => "into the graveyard",
            Zone::Exile => "into exile",
            Zone::Command => "into the command zone",
            Zone::Stack => "onto the stack",
            Zone::Gone => "away",
        }
    }
}

#[derive(Clone)]
pub struct Card {
    pub id: usize,
    pub info: Arc<CardInfo>,
    /// Which face is up, for double-faced cards.
    pub side: usize,
    pub commander: bool,
    /// How often it was cast from the command zone.
    pub casts: i32,
    pub owner: usize,
    pub controller: usize,
    pub zone: Zone,
    pub tapped: bool,
    pub face_down: bool,
    /// Power and toughness, or loyalty or defense in the first, where a player set them.
    pub numbers: [Option<i32>; 2],
    /// How many counters of each of the `COLORS`. What they mean is up to the players.
    pub counters: [i32; COLORS.len()],
    /// Anything the players want to remember about it.
    pub note: String,
    pub token: bool,
    /// The card it is attached to, for Auras and Equipment.
    pub attached: Option<usize>,
    /// Only used for lands and tokens.
    pub pile: Pile,
}

/// Which other cards a land or token is shown in one stack with.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pile {
    /// The ones like it, if the player has that switched on.
    Alike,
    /// The ones with the same number, which a player put together.
    Made(usize),
    /// None, because a player took it out.
    Alone,
}

/// What an arrow points at.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Target {
    Card(usize),
    Player(usize),
}

/// The colors counters come in.
pub const COLORS: [&str; 8] = [
    "Red", "Orange", "Yellow", "Green", "Blue", "Purple", "White", "Black",
];

impl Card {
    fn new(id: usize, info: &Arc<CardInfo>, owner: usize) -> Self {
        Self {
            id,
            info: Arc::clone(info),
            side: 0,
            commander: false,
            casts: 0,
            owner,
            controller: owner,
            zone: Zone::Library,
            tapped: false,
            face_down: false,
            numbers: [None; 2],
            counters: [0; COLORS.len()],
            note: String::new(),
            token: false,
            attached: None,
            pile: Pile::Alike,
        }
    }

    pub fn face(&self) -> &Face {
        &self.info.faces[self.side]
    }

    pub fn kind(&self) -> Kind {
        self.face().kind()
    }

    pub fn is_spell(&self) -> bool {
        matches!(self.kind(), Kind::Instant | Kind::Sorcery)
    }

    /// Whether it can be in a stack with others on the battlefield.
    pub fn stacks(&self) -> bool {
        self.kind() == Kind::Land || self.token
    }

    /// Whether it goes in the row nearest its player.
    pub fn behind(&self) -> bool {
        matches!(self.kind(), Kind::Land | Kind::Artifact | Kind::Enchantment)
    }

    /// What its numbers are called.
    pub fn number_names(&self) -> &'static [&'static str] {
        match self.kind() {
            Kind::Planeswalker => &["Loyalty"],
            Kind::Battle => &["Defense"],
            _ => &["Power", "Toughness"],
        }
    }

    fn printed(&self, i: usize) -> &str {
        if self.face_down {
            return "";
        }
        self.face().stats.split('/').nth(i).unwrap_or("")
    }

    /// Counts a "*" as 0.
    pub fn number(&self, i: usize) -> i32 {
        self.numbers[i].unwrap_or_else(|| self.printed(i).parse().unwrap_or(0))
    }

    pub fn set_number(&mut self, i: usize, to: i32) {
        self.numbers[i] = (self.printed(i).parse() != Ok(to)).then_some(to);
    }

    /// Its numbers, once a player has changed what is printed.
    pub fn stats(&self) -> Option<String> {
        self.numbers.iter().any(Option::is_some).then(|| {
            let shown = |i: usize| match self.numbers[i] {
                None if !self.printed(i).is_empty() => self.printed(i).into(),
                _ => self.number(i).to_string(),
            };
            let all: Vec<String> = (0..self.number_names().len()).map(shown).collect();
            all.join("/")
        })
    }

    pub fn attaches(&self) -> bool {
        ["Aura", "Equipment", "Fortification"]
            .iter()
            .any(|kind| self.face().type_line.contains(kind))
    }

    /// Whether the card has another side to turn to, as opposed to two halves on one side.
    pub fn two_sided(&self) -> bool {
        self.info
            .faces
            .iter()
            .any(|f| f.image != self.info.faces[0].image)
    }
}

#[derive(Clone, PartialEq)]
pub struct Player {
    pub name: String,
    pub life: i32,
    pub poison: i32,
    pub energy: i32,
    pub experience: i32,
    /// Combat damage taken from each player's commander.
    // shortcut: one total per opponent, split it per commander when partner decks are supported
    pub commander_damage: Vec<i32>,
    pub drew_from_empty: bool,
}

/// Rule 500.1 and the step rules 501-514, in turn order.
pub const STEPS: [(&str, &str); 12] = [
    ("Beginning", "Untap"),
    ("Beginning", "Upkeep"),
    ("Beginning", "Draw"),
    ("Main 1", "Main 1"),
    ("Combat", "Begin"),
    ("Combat", "Attack"),
    ("Combat", "Block"),
    ("Combat", "Damage"),
    ("Combat", "End Of Combat"),
    ("Main 2", "Main 2"),
    ("Ending", "End Step"),
    ("Ending", "Cleanup"),
];
const DRAW: usize = 2;

/// One line of the game log.
#[derive(Clone)]
pub struct Event {
    pub turn: u32,
    pub step: usize,
    pub player: usize,
    /// "{}" stands for the card's name.
    pub text: String,
    /// Not set when the other players can't see which card it is.
    pub card: Option<Arc<CardInfo>>,
}

#[derive(Clone, Default)]
pub struct Game {
    /// Order matters: within a zone, the last card is on top.
    pub cards: Vec<Card>,
    pub players: Vec<Player>,
    pub active: usize,
    pub step: usize,
    pub turn: u32,
    pub commander: bool,
    pub rules: Rules,
    pub log: Vec<Event>,
    /// Attacks, blocks and targets, drawn from a card to what it points at.
    pub arrows: Vec<(usize, Target)>,
}

impl Game {
    /// One deck per player. If any deck has a commander, it is a Commander game.
    pub fn new(decks: &[&Deck]) -> Self {
        let player_count = decks.len();
        let commander = decks.iter().any(|d| d.has_commander());
        let mut cards = Vec::new();
        for (owner, deck) in decks.iter().enumerate() {
            for entry in deck
                .entries
                .iter()
                .filter(|e| e.section != Section::Sideboard)
            {
                for _ in 0..entry.count {
                    let is_commander = entry.section == Section::Commander;
                    let mut card = Card::new(cards.len(), &entry.card, owner);
                    if is_commander {
                        (card.commander, card.zone) = (true, Zone::Command); // 903.6
                    }
                    cards.push(card);
                }
            }
        }
        let player = |i| Player {
            name: format!("Player {}", i + 1),
            life: if commander { 40 } else { 20 }, // 103.4, 103.4c
            poison: 0,
            energy: 0,
            experience: 0,
            commander_damage: vec![0; player_count],
            drew_from_empty: false,
        };
        let mut game = Self {
            cards,
            players: (0..player_count).map(player).collect(),
            active: fastrand::usize(..player_count),
            step: 0,
            turn: 1,
            commander,
            rules: Rules::default(),
            log: Vec::new(),
            arrows: Vec::new(),
        };
        for p in 0..player_count {
            game.shuffle(p);
            (0..7).for_each(|_| game.draw(p));
        }
        game.log.clear();
        game
    }

    /// Starts the game by the host's rules. Only for a new game.
    pub fn apply(&mut self, rules: Rules) {
        for player in &mut self.players {
            player.life = rules.starting_life();
        }
        if STARTERS[rules.starter] == "Host" {
            self.active = 0;
        }
        self.rules = rules;
    }

    /// The cards a player sees as theirs in a zone, bottom first. The stack is shared.
    pub fn zone(&self, zone: Zone, player: usize) -> Vec<Card> {
        let belongs = |c: &&Card| match zone {
            Zone::Stack | Zone::Gone => true,
            Zone::Battlefield => c.controller == player,
            _ => c.owner == player,
        };
        self.cards
            .iter()
            .filter(|c| c.zone == zone)
            .filter(belongs)
            .cloned()
            .collect()
    }

    pub fn card_mut(&mut self, id: usize) -> &mut Card {
        self.cards
            .iter_mut()
            .find(|c| c.id == id)
            .expect("card ids never leave the game")
    }

    fn record(&mut self, player: usize, text: &str, card: Option<Arc<CardInfo>>) {
        let text = if card.is_some() {
            text.into()
        } else {
            text.replace("{}", "a card")
        };
        self.log.push(Event {
            turn: self.turn,
            step: self.step,
            player,
            text,
            card,
        });
    }

    /// Puts a card on top of a zone. `player` is who controls it on the battlefield or stack.
    pub fn move_card(&mut self, id: usize, to: Zone, player: usize) {
        let before = self.card_mut(id).clone();
        self.relocate(id, to, player);
        if self.card_mut(id).zone == before.zone {
            return;
        }
        let land = before.kind() == Kind::Land;
        let text = match (before.zone, to) {
            (Zone::Hand, Zone::Battlefield) if land => "plays {}".to_string(),
            (_, Zone::Stack) => "casts {}".into(),
            _ => format!("puts {{}} {}", to.place()),
        };
        // Names stay secret between hand and library, and for face-down cards.
        let hidden = |zone| matches!(zone, Zone::Hand | Zone::Library);
        let secret = before.face_down || hidden(before.zone) && hidden(to);
        self.record(player, &text, (!secret).then_some(before.info));
    }

    fn relocate(&mut self, id: usize, to: Zone, player: usize) {
        let i = self
            .cards
            .iter()
            .position(|c| c.id == id)
            .expect("card ids never leave the game");
        let card = &self.cards[i];
        let from = card.zone;
        // shortcut: 400.4a blocks these even face down, lift it when manifest is supported
        let blocked = match to {
            Zone::Battlefield => card.is_spell(),
            Zone::Stack => card.kind() == Kind::Land, // 305.9
            _ => false,
        };
        if blocked {
            return;
        }
        let to = if card.token && to != Zone::Battlefield {
            Zone::Gone
        } else {
            to
        };
        let mut card = self.cards.remove(i);
        if from != to {
            // 400.7: a card that changes zones is a new object
            card.tapped = false;
            card.face_down = false;
            card.numbers = [None; 2];
            card.counters = [0; COLORS.len()];
            card.note.clear();
            card.pile = Pile::Alike;
            if (from, to) != (Zone::Stack, Zone::Battlefield) {
                card.attached = None; // an Aura resolves onto what it was cast on (608.3b)
            }
            for other in self.cards.iter_mut().filter(|c| c.attached == Some(id)) {
                other.attached = None; // it stays, and the players decide what happens to it
            }
            self.arrows
                .retain(|(source, target)| *source != id && *target != Target::Card(id));
            // A card keeps the side it was played as, and shows its front everywhere else (712.8a).
            if !matches!(to, Zone::Stack | Zone::Battlefield) {
                card.side = 0;
            }
        }
        if card.commander && from == Zone::Command && to == Zone::Stack {
            card.casts += 1; // 903.8
        }
        card.controller = match to {
            Zone::Battlefield | Zone::Stack => player,
            _ => card.owner, // 400.3
        };
        card.zone = to;
        self.cards.push(card);
    }

    pub fn create_token(&mut self, info: &Arc<CardInfo>, player: usize) {
        let id = self.cards.len(); // cards are never removed, so this is free
        self.cards.push(Card {
            token: true,
            zone: Zone::Gone,
            ..Card::new(id, info, player)
        });
        self.relocate(id, Zone::Battlefield, player);
        self.record(player, "creates {}", Some(Arc::clone(info)));
    }

    /// A token that is a copy, showing the same side.
    pub fn copy(&mut self, id: usize, player: usize) {
        let card = self.card_mut(id).clone();
        self.create_token(&card.info, player);
        self.cards.last_mut().expect("just created").side = card.side;
    }

    /// Attaches one permanent to another, wherever it was before. Refuses circles.
    pub fn attach(&mut self, id: usize, to: usize) {
        let mut next = Some(to);
        while let Some(host) = next {
            if host == id {
                return;
            }
            next = self.card_mut(host).attached;
        }
        let host = Arc::clone(&self.card_mut(to).info);
        let card = self.card_mut(id);
        card.attached = Some(to);
        let (player, info) = (card.controller, Arc::clone(&card.info));
        self.record(
            player,
            &format!("attaches {{}} to {}", host.name),
            Some(info),
        );
    }

    /// Adds an arrow, or removes it if it is already there.
    pub fn point(&mut self, id: usize, target: Target) {
        let before = self.arrows.len();
        self.arrows.retain(|arrow| *arrow != (id, target));
        if self.arrows.len() < before {
            return;
        }
        self.arrows.push((id, target));
        let name = match target {
            Target::Player(player) => self.players[player].name.clone(),
            Target::Card(card) if self.card_mut(card).face_down => "a face-down card".into(),
            Target::Card(card) => self.card_mut(card).info.name.clone(),
        };
        let card = self.card_mut(id);
        let (player, info) = (
            card.controller,
            (!card.face_down).then(|| Arc::clone(&card.info)),
        );
        self.record(player, &format!("points {{}} at {name}"), info);
    }

    /// A player's cards on the battlefield as they are shown: each stack of lands or tokens
    /// together, its front card last, with tapped ones in a stack of their own.
    pub fn piles(&self, cards: Vec<Card>, alike: bool) -> Vec<Vec<Card>> {
        let key = |card: &Card| {
            let plain = !card.face_down && card.note.is_empty();
            let host = self.cards.iter().any(|c| c.attached == Some(card.id));
            match card.pile {
                _ if !card.stacks() || host => None,
                Pile::Alike if alike && plain => {
                    // By id, because tokens of one name can have different numbers.
                    let own = (card.numbers, card.counters);
                    Some((0, card.info.id.clone(), card.side, card.token, own))
                }
                Pile::Made(number) => {
                    let any = ([None; 2], [0; COLORS.len()]);
                    Some((number, String::new(), 0, card.behind(), any))
                }
                _ => None,
            }
        };
        let mut groups: Vec<(_, Vec<Card>)> = Vec::new();
        for card in cards {
            let key = key(&card);
            match groups
                .iter_mut()
                .find(|(own, _)| key.is_some() && *own == key)
            {
                Some((_, group)) => group.push(card),
                None => groups.push((key, vec![card])),
            }
        }
        let parts = groups.into_iter().flat_map(|(_, group)| {
            let (tapped, untapped): (Vec<_>, Vec<_>) = group.into_iter().partition(|c| c.tapped);
            [untapped, tapped]
        });
        parts.filter(|part| !part.is_empty()).collect()
    }

    /// Puts lands or tokens in one stack.
    pub fn stack_cards(&mut self, ids: &[usize], alike: bool) {
        let first = self.card_mut(ids[0]).clone();
        let same = ids
            .iter()
            .all(|&id| self.card_mut(id).info.id == first.info.id);
        // Ones that are alike go on collecting others, unless that is switched off.
        let pile = if alike && same {
            Pile::Alike
        } else {
            let numbers = self.cards.iter().filter_map(|c| match c.pile {
                Pile::Made(number) => Some(number),
                _ => None,
            });
            Pile::Made(numbers.max().unwrap_or(0) + 1)
        };
        for &id in ids {
            self.card_mut(id).pile = pile;
        }
    }

    pub fn play_face_down(&mut self, id: usize, player: usize) {
        self.relocate(id, Zone::Battlefield, player);
        self.card_mut(id).face_down = true;
        self.record(player, "plays a face-down card", None);
    }

    /// Whether nothing on the table differs, apart from notes, which are typed letter by letter.
    pub fn same(&self, other: &Self) -> bool {
        let card = |c: &Card| {
            (
                c.id,
                c.zone,
                c.controller,
                c.side,
                c.tapped,
                c.face_down,
                c.attached,
                c.pile,
            )
        };
        (self.step, self.turn, self.active) == (other.step, other.turn, other.active)
            && self.players == other.players
            && self.arrows == other.arrows
            && self.cards.len() == other.cards.len()
            && self.cards.iter().zip(&other.cards).all(|(a, b)| {
                card(a) == card(b) && (a.numbers, a.counters) == (b.numbers, b.counters)
            })
    }

    /// The cards on top of a library, the top one first.
    pub fn top(&self, player: usize, count: usize) -> Vec<usize> {
        self.zone(Zone::Library, player)
            .iter()
            .rev()
            .take(count)
            .map(|c| c.id)
            .collect()
    }

    pub fn untap_all(&mut self, player: usize) {
        for card in self
            .cards
            .iter_mut()
            .filter(|c| c.zone == Zone::Battlefield && c.controller == player)
        {
            card.tapped = false;
        }
    }

    /// Shuffles the hand away and draws seven new cards. Players put the extra ones on the bottom
    /// themselves, because the first mulligan is free in Commander (103.5c).
    pub fn mulligan(&mut self, player: usize) {
        for card in self.zone(Zone::Hand, player) {
            self.relocate(card.id, Zone::Library, player);
        }
        self.shuffle(player);
        for id in self.top(player, 7) {
            self.relocate(id, Zone::Hand, player);
        }
        self.record(player, "takes a mulligan", None);
    }

    pub fn note(&mut self, player: usize, text: &str) {
        self.record(player, text, None);
    }

    pub fn move_to_bottom(&mut self, id: usize) {
        let owner = self.card_mut(id).owner;
        self.move_card(id, Zone::Library, owner);
        let card = self.cards.pop().expect("move_card just pushed it");
        self.cards.insert(0, card);
    }

    /// Plays a card. Instants and sorceries wait on the stack for everyone to see, and anything
    /// else goes right to the battlefield.
    pub fn play(&mut self, id: usize) {
        let card = self.card_mut(id);
        let (owner, land) = (card.owner, card.kind() == Kind::Land);
        let to = if card.is_spell() {
            Zone::Stack
        } else {
            Zone::Battlefield
        };
        if card.zone == Zone::Command && to == Zone::Battlefield {
            card.casts += 1; // 903.8
        }
        let info = Arc::clone(&card.info);
        self.relocate(id, to, owner);
        self.record(
            owner,
            if land { "plays {}" } else { "casts {}" },
            Some(info),
        );
    }

    /// Puts a card from the stack where it goes when it is done.
    pub fn finish(&mut self, id: usize) {
        let card = self.card_mut(id).clone();
        let to = if card.is_spell() {
            Zone::Graveyard
        } else {
            Zone::Battlefield
        };
        self.relocate(id, to, card.controller);
        self.record(card.controller, "resolves {}", Some(card.info));
    }

    pub fn draw(&mut self, player: usize) {
        match self.zone(Zone::Library, player).last() {
            Some(card) => {
                self.relocate(card.id, Zone::Hand, player);
                self.record(player, "draws a card", None);
            }
            None => self.players[player].drew_from_empty = true, // 704.5b
        }
    }

    pub fn shuffle(&mut self, player: usize) {
        let (mut library, rest): (Vec<Card>, Vec<Card>) = std::mem::take(&mut self.cards)
            .into_iter()
            .partition(|c| c.zone == Zone::Library && c.owner == player);
        fastrand::shuffle(&mut library);
        self.cards = rest;
        self.cards.append(&mut library);
    }

    /// Goes to a step, through every one on the way.
    pub fn advance_to(&mut self, step: usize) {
        loop {
            self.next_step();
            if self.step == step {
                return;
            }
        }
    }

    /// Goes to the next step, untapping and drawing when a turn begins.
    pub fn next_step(&mut self) {
        let phase = STEPS[self.step].0;
        self.step = (self.step + 1) % STEPS.len();
        if STEPS[self.step].0 != phase {
            self.arrows.clear();
        }
        if self.step == 0 {
            self.turn += 1;
            let n = self.players.len();
            self.active = (1..=n)
                .map(|k| (self.active + k) % n)
                .find(|&p| self.loss(p).is_none())
                .unwrap_or(self.active);
            if self.rules.untap {
                self.untap_all(self.active); // 502.3
            }
        }
        // 103.8a: in a two-player game the starting player skips their first draw
        if self.rules.draw && self.step == DRAW && (self.turn > 1 || self.players.len() > 2) {
            self.draw(self.active);
        }
    }

    /// Why a player has lost, if they have (704.5a-c, 704.6c).
    pub fn loss(&self, player: usize) -> Option<&'static str> {
        let p = &self.players[player];
        if p.life <= 0 {
            Some("out of life")
        } else if p.poison >= 10 {
            Some("poisoned")
        } else if p.commander_damage.iter().any(|&d| d >= 21) {
            Some("commander damage")
        } else if p.drew_from_empty {
            Some("drew from an empty library")
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{Library, sample};

    fn new_game(players: usize, commander: bool) -> Game {
        let library = Library::new(vec![
            sample("Forest", "Basic Land — Forest", "G"),
            sample("Bear", "Creature — Bear", "G"),
            sample("Shock", "Instant", "R"),
            sample("Bear King", "Legendary Creature — Bear", "G"),
            sample("Path // Bridge", "Creature // Land", "G"),
        ]);
        let list = if commander {
            "Commander\n1 Bear King\nDeck\n39 Forest\n30 Bear\n30 Shock"
        } else {
            "24 Forest\n18 Bear\n17 Shock\n1 Path // Bridge\nSideboard\n5 Bear"
        };
        let deck = Deck::parse("Test", list, &library);
        Game::new(&vec![&deck; players])
    }

    fn find(game: &Game, kind: Kind, owner: usize) -> usize {
        game.cards
            .iter()
            .find(|c| c.kind() == kind && c.owner == owner)
            .unwrap()
            .id
    }

    #[test]
    fn setup_follows_the_format() {
        let game = new_game(4, true);
        assert_eq!(game.zone(Zone::Library, 3).len(), 92);
        assert_eq!(game.zone(Zone::Hand, 3).len(), 7);
        assert_eq!(game.zone(Zone::Command, 3).len(), 1);
        assert_eq!(game.players[0].life, 40);
        assert_eq!(new_game(2, false).zone(Zone::Library, 1).len(), 53);
    }

    #[test]
    fn changing_zones_resets_the_card_and_returns_it_to_its_owner() {
        let mut game = new_game(2, false);
        let id = find(&game, Kind::Creature, 0);
        game.move_card(id, Zone::Battlefield, 1);
        game.card_mut(id).tapped = true;
        game.card_mut(id).counters[0] = 2;
        game.card_mut(id).set_number(0, 9);
        assert_eq!(game.card_mut(id).controller, 1);
        game.move_card(id, Zone::Graveyard, 1);
        let card = game.card_mut(id);
        assert_eq!(
            (card.controller, card.tapped, card.counters[0], card.stats()),
            (0, false, 0, None)
        );
    }

    #[test]
    fn only_spells_wait_on_the_stack_and_nothing_waits_for_them() {
        let mut game = new_game(2, false);
        let (creature, instant) = (
            find(&game, Kind::Creature, 0),
            find(&game, Kind::Instant, 1),
        );
        game.play(creature);
        game.play(instant);
        assert_eq!(game.card_mut(creature).zone, Zone::Battlefield);
        assert_eq!(game.card_mut(instant).zone, Zone::Stack);
        game.next_step();
        assert_eq!(game.step, 1);
        game.finish(instant);
        assert_eq!(game.card_mut(instant).zone, Zone::Graveyard);
        game.move_card(instant, Zone::Battlefield, 1);
        assert_eq!(game.card_mut(instant).zone, Zone::Graveyard);
        // A player can still put anything there for others to answer.
        game.move_card(creature, Zone::Stack, 0);
        game.finish(creature);
        assert_eq!(game.card_mut(creature).zone, Zone::Battlefield);
    }

    #[test]
    fn players_set_the_numbers_on_a_card() {
        let mut game = new_game(2, false);
        let id = find(&game, Kind::Creature, 0);
        let mut info = CardInfo::clone(&game.card_mut(id).info);
        info.faces[0].stats = "2/*".into();
        let card = game.card_mut(id);
        card.info = Arc::new(info);
        assert_eq!((card.stats(), card.number(0), card.number(1)), (None, 2, 0));
        card.set_number(0, 5);
        assert_eq!(card.stats().unwrap(), "5/*");
        card.set_number(1, -1);
        assert_eq!(card.stats().unwrap(), "5/-1");
        card.set_number(0, 2); // what is printed counts as unchanged
        assert_eq!(card.stats().unwrap(), "2/-1");
    }

    #[test]
    fn planeswalkers_have_loyalty_instead() {
        let mut walker = sample("Jace", "Legendary Planeswalker — Jace", "U");
        walker.faces[0].stats = "3".into();
        let mut card = Card::new(0, &Arc::new(walker), 0);
        assert_eq!((card.number_names(), card.number(0)), (&["Loyalty"][..], 3));
        card.set_number(0, 0);
        assert_eq!(card.stats().unwrap(), "0");
    }

    #[test]
    fn tokens_vanish_and_attachments_come_loose() {
        let mut game = new_game(2, false);
        let bear = find(&game, Kind::Creature, 0);
        game.move_card(bear, Zone::Battlefield, 0);
        game.copy(bear, 1);
        let token = game.cards.last().unwrap().id;
        assert_eq!(game.zone(Zone::Battlefield, 1).len(), 1);
        game.attach(bear, token);
        game.attach(token, bear); // a circle
        assert_eq!(
            (game.card_mut(bear).attached, game.card_mut(token).attached),
            (Some(token), None)
        );
        game.point(bear, Target::Card(token));
        game.point(bear, Target::Player(1));
        game.move_card(token, Zone::Hand, 1);
        assert_eq!(
            (game.card_mut(token).zone, game.card_mut(bear).attached),
            (Zone::Gone, None)
        );
        assert_eq!(game.arrows, [(bear, Target::Player(1))]);
        game.point(bear, Target::Player(1));
        assert!(game.arrows.is_empty());
    }

    #[test]
    fn an_aura_resolves_onto_its_target() {
        let mut game = new_game(2, false);
        let (host, aura) = (
            find(&game, Kind::Creature, 1),
            find(&game, Kind::Creature, 0),
        );
        game.move_card(host, Zone::Battlefield, 1);
        game.move_card(aura, Zone::Stack, 0);
        game.attach(aura, host);
        game.finish(aura);
        assert_eq!(game.card_mut(aura).attached, Some(host));
        let before = game.clone();
        game.card_mut(aura).counters[3] = 1;
        assert!(!before.same(&game) && before.same(&before.clone()));
    }

    #[test]
    fn mulligans_keep_every_card() {
        let mut game = new_game(2, true);
        game.mulligan(0);
        assert_eq!(
            (
                game.zone(Zone::Hand, 0).len(),
                game.zone(Zone::Library, 0).len()
            ),
            (7, 92)
        );
        assert_eq!(game.log.len(), 1);
        let top = game.top(0, 2);
        game.draw(0);
        assert_eq!(game.card_mut(top[0]).zone, Zone::Hand);
    }

    #[test]
    fn the_log_names_public_cards_and_hides_the_rest() {
        let mut game = new_game(2, true);
        assert!(game.log.is_empty());
        let king = game.zone(Zone::Command, 0)[0].id;
        game.play(king);
        game.draw(0);
        let secret = game.zone(Zone::Hand, 0)[0].id;
        game.move_to_bottom(secret);
        let lines: Vec<(&str, bool)> = game
            .log
            .iter()
            .map(|e| (e.text.as_str(), e.card.is_some()))
            .collect();
        assert_eq!(
            lines,
            [
                ("casts {}", true),
                ("draws a card", false),
                ("puts a card into library", false)
            ]
        );
        // A card that stays where it is isn't news.
        game.move_card(king, Zone::Battlefield, 0);
        assert_eq!(game.log.len(), 3);
    }

    #[test]
    fn advancing_goes_through_every_step() {
        let mut game = new_game(3, false);
        let (first, hand) = (game.active, 7);
        game.advance_to(3);
        assert_eq!(
            (game.step, game.zone(Zone::Hand, first).len()),
            (3, hand + 1)
        );
        game.advance_to(0);
        assert_eq!((game.step, game.turn, game.active), (0, 2, (first + 1) % 3));
    }

    #[test]
    fn turns_untap_draw_and_skip_players_who_lost() {
        let mut game = new_game(3, false);
        game.active = 0;
        game.players[1].life = 0;
        let land = find(&game, Kind::Land, 2);
        game.move_card(land, Zone::Battlefield, 2);
        game.card_mut(land).tapped = true;
        let hand = game.zone(Zone::Hand, 2).len();
        (0..STEPS.len()).for_each(|_| game.next_step());
        assert_eq!((game.active, game.turn, game.step), (2, 2, 0));
        assert!(!game.card_mut(land).tapped);
        game.next_step();
        game.next_step();
        assert_eq!(game.zone(Zone::Hand, 2).len(), hand + 1);
    }

    #[test]
    fn first_player_skips_the_first_draw_only_with_two_players() {
        for (players, expected) in [(2, 7), (3, 8)] {
            let mut game = new_game(players, false);
            game.next_step();
            game.next_step();
            assert_eq!(game.zone(Zone::Hand, game.active).len(), expected);
        }
    }

    #[test]
    fn bottom_and_empty_library() {
        let mut game = new_game(2, true);
        let id = game.zone(Zone::Hand, 0)[0].id;
        game.move_to_bottom(id);
        assert_eq!(game.zone(Zone::Library, 0)[0].id, id);
        (0..93).for_each(|_| game.draw(0));
        assert_eq!(game.loss(0), None);
        game.draw(0);
        assert!(game.loss(0).is_some());
    }

    #[test]
    fn double_faced_cards_turn_back_when_they_leave() {
        let mut game = new_game(2, false);
        let id = game
            .cards
            .iter()
            .find(|c| c.info.faces.len() == 2)
            .unwrap()
            .id;
        game.move_card(id, Zone::Battlefield, 0);
        game.card_mut(id).side = 1;
        game.move_card(id, Zone::Graveyard, 0);
        assert_eq!(game.card_mut(id).side, 0);
    }

    #[test]
    fn lands_stack_with_their_like_or_as_the_player_says() {
        let mut game = new_game(2, true);
        let lands: Vec<usize> = game
            .cards
            .iter()
            .filter(|c| c.owner == 0 && c.kind() == Kind::Land)
            .map(|c| c.id)
            .take(4)
            .collect();
        for &id in &lands {
            game.relocate(id, Zone::Battlefield, 0);
        }
        let sizes = |game: &Game, alike| -> Vec<usize> {
            let piles = game.piles(game.zone(Zone::Battlefield, 0), alike);
            piles.iter().map(Vec::len).collect()
        };
        assert_eq!(sizes(&game, true), [4]);
        assert_eq!(sizes(&game, false), [1, 1, 1, 1]);
        game.card_mut(lands[0]).tapped = true;
        assert_eq!(sizes(&game, true), [3, 1]);
        game.card_mut(lands[0]).tapped = false;
        game.card_mut(lands[1]).pile = Pile::Alone;
        assert_eq!(sizes(&game, true), [3, 1]);
        game.stack_cards(&lands[1..3], true);
        assert_eq!(sizes(&game, true), [4]);
        game.stack_cards(&lands[1..3], false);
        assert_eq!(sizes(&game, false), [1, 2, 1]);
        game.card_mut(lands[3]).counters[0] = 1;
        assert_eq!(sizes(&game, true), [1, 2, 1]);
        game.relocate(lands[1], Zone::Hand, 0);
        assert_eq!(game.card_mut(lands[1]).pile, Pile::Alike);
    }

    #[test]
    fn only_tokens_that_are_the_same_stack() {
        let mut game = new_game(2, true);
        let token = |id: &str, stats: &str| {
            let mut info = sample("Soldier", "Token Creature — Soldier", "W");
            info.id = id.into();
            info.faces[0].stats = stats.into();
            Arc::new(info)
        };
        let (small, big) = (token("a", "1/1"), token("b", "2/2"));
        for info in [&small, &small, &big, &small] {
            game.create_token(info, 0);
        }
        let sizes = |game: &Game| -> Vec<usize> {
            let piles = game.piles(game.zone(Zone::Battlefield, 0), true);
            piles.iter().map(Vec::len).collect()
        };
        assert_eq!(sizes(&game), [3, 1]);
        let last = game.cards.len() - 1;
        game.card_mut(last).counters[1] = 1;
        assert_eq!(sizes(&game), [2, 1, 1]);
        // Ones that were changed alike stay together.
        game.card_mut(last - 2).counters[1] = 1;
        assert_eq!(sizes(&game), [1, 2, 1]);
        game.card_mut(last).set_number(0, 4);
        assert_eq!(sizes(&game), [1, 1, 1, 1]);
        for id in [last, last - 2] {
            game.card_mut(id).set_number(0, 1);
            game.card_mut(id).counters[1] = 0;
        }
        assert_eq!(sizes(&game), [3, 1]);
        // The same card, but not a token, stays apart.
        game.card_mut(last - 2).token = false;
        assert_eq!(sizes(&game), [2, 1, 1]);
    }

    #[test]
    fn a_commander_remembers_its_casts() {
        let mut game = new_game(2, true);
        let king = game.zone(Zone::Command, 0)[0].id;
        for casts in 1..=2 {
            game.play(king);
            assert_eq!(game.card_mut(king).casts, casts);
            game.move_card(king, Zone::Command, 0);
        }
        game.move_card(king, Zone::Hand, 0);
        game.play(king); // casting it from anywhere else doesn't add to the tax
        assert_eq!(game.card_mut(king).casts, 2);
    }
}
