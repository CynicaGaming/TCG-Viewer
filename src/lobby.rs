//! Hosting and joining games: the rules a host sets, and the pages before a game starts.
//! Nothing is sent to anyone yet, so a lobby only has its host in it.

use std::sync::Arc;

use eframe::egui::{self, Align2, FontId, Grid, Key, Rect, RichText, Ui, UiBuilder, pos2, vec2};

use crate::{
    ACCENT, App, CARD_RATIO, DIM, LOST, View,
    decks::{Deck, Section},
    game::Game,
    home::choice,
    settings::{comfortable, pick, switch},
};

pub const FORMATS: &[&str] = &[
    "Commander",
    "Standard",
    "Pioneer",
    "Modern",
    "Legacy",
    "Vintage",
    "Pauper",
    "Freeform",
];
pub const PLAYERS: &[&str] = &["2", "3", "4"];
pub const LIVES: &[&str] = &["20", "25", "30", "40"];
pub const TIMERS: &[&str] = &["Off", "1 Min", "2 Min", "3 Min", "5 Min"];
pub const LIMITS: &[&str] = &["Off", "10", "15", "20", "30"];
pub const STARTERS: &[&str] = &["Random", "Host"];

/// What the host decides for everyone. The choices are positions in the lists above.
#[derive(Clone, PartialEq, Debug)]
pub struct Rules {
    pub lobby: String,
    pub format: usize,
    pub players: usize,
    pub life: usize,
    /// How long a turn may take.
    /// shortcut: only shown, until the players' clocks can be compared online
    pub timer: usize,
    /// After how many turns the game ends.
    /// shortcut: only shown, until a game can end
    pub limit: usize,
    pub starter: usize,
    pub untap: bool,
    pub draw: bool,
    pub undo: bool,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            lobby: String::new(),
            format: 0,
            players: 2,
            life: 3,
            timer: 0,
            limit: 0,
            starter: 0,
            untap: true,
            draw: true,
            undo: true,
        }
    }
}

impl Rules {
    /// Changes the format, and with it the usual number of players and starting life.
    fn set_format(&mut self, format: usize) {
        self.format = format;
        (self.players, self.life) = if format == 0 { (2, 3) } else { (0, 0) };
    }

    pub fn starting_life(&self) -> i32 {
        LIVES[self.life].parse().expect("lives are numbers")
    }

    /// What doesn't fit the format. Only a note, because the table never forbids anything.
    fn remarks(&self, deck: &Deck) -> Vec<String> {
        let mut remarks = match (FORMATS[self.format], deck.has_commander()) {
            ("Freeform", _) => return Vec::new(),
            ("Commander", false) => vec!["This deck has no commander".into()],
            ("Commander", true) | (_, false) => Vec::new(),
            (_, true) => vec!["This is a Commander deck".into()],
        };
        remarks.extend(deck.problems());
        remarks
    }
}

fn names(decks: &[Deck]) -> Vec<&str> {
    decks.iter().map(|deck| deck.name.as_str()).collect()
}

fn drop_down(ui: &mut Ui, id: &str, chosen: &mut usize, options: &[&str]) {
    egui::ComboBox::from_id_salt(id)
        .width(240.0)
        .height(400.0)
        .selected_text(options[*chosen])
        .show_ui(ui, |ui| {
            comfortable(ui);
            for (i, option) in options.iter().enumerate() {
                ui.selectable_value(chosen, i, *option);
            }
        });
}

/// Whether Escape leaves the page. Ask before showing the page, because an open list is closed
/// first, and by then it is gone.
fn escape(ui: &Ui) -> bool {
    ui.input(|i| i.key_pressed(Key::Escape)) && !egui::Popup::is_any_open(ui.ctx())
}

impl App {
    fn my_name(&self) -> String {
        match self.settings.name.trim() {
            "" => "Player 1".into(),
            name => name.into(),
        }
    }

    fn lobby_name(&self) -> String {
        match self.settings.rules.lobby.trim() {
            "" => format!("{}’s Lobby", self.my_name()),
            name => name.into(),
        }
    }

    /// Shows the choices of a page. `escape` does the same as the last one, which leads back.
    fn choices<const N: usize>(
        &self,
        ui: &mut Ui,
        area: Rect,
        labels: [(&str, bool); N],
        escape: bool,
    ) -> Option<usize> {
        let mut chosen = escape.then_some(N - 1);
        ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
            ui.spacing_mut().button_padding.x = 0.0;
            for (i, (label, ready)) in labels.into_iter().enumerate() {
                if choice(ui, label, ready) {
                    chosen = Some(i);
                }
            }
        });
        chosen
    }

    pub fn host_page(&mut self, ui: &mut Ui) {
        let escape = escape(ui);
        let (left, right) = self.menu_page(ui, "Host");
        let hint = self.lobby_name();
        ui.scope_builder(UiBuilder::new().max_rect(right), |ui| {
            comfortable(ui);
            let rules = &mut self.settings.rules;
            egui::ScrollArea::vertical()
                .auto_shrink(false)
                .show(ui, |ui| {
                    Grid::new("rules")
                        .num_columns(2)
                        .spacing([36.0, 14.0])
                        .show(ui, |ui| {
                            let name = ui.label("Lobby Name");
                            let field = egui::TextEdit::singleline(&mut rules.lobby)
                                .hint_text(hint)
                                .char_limit(24);
                            ui.add(field.desired_width(260.0).margin(vec2(10.0, 6.0)))
                                .labelled_by(name.id);
                            ui.end_row();

                            ui.label("Format");
                            let mut format = rules.format;
                            drop_down(ui, "format", &mut format, FORMATS);
                            if format != rules.format {
                                rules.set_format(format);
                            }
                            ui.end_row();

                            pick(ui, "Players", PLAYERS, &mut rules.players);
                            pick(ui, "Starting Life", LIVES, &mut rules.life);
                            pick(ui, "Starting Player", STARTERS, &mut rules.starter);
                            pick(ui, "Turn Timer", TIMERS, &mut rules.timer);
                            pick(ui, "Turn Limit", LIMITS, &mut rules.limit);
                            switch(ui, "Untap Automatically", &mut rules.untap);
                            switch(ui, "Draw Automatically", &mut rules.draw);
                            switch(ui, "Allow Undo", &mut rules.undo);
                        });
                });
        });
        match self.choices(ui, left, [("Open Lobby", true), ("Back", true)], escape) {
            Some(0) => {
                self.local = None;
                self.view = View::Lobby;
            }
            Some(_) => self.view = View::Play,
            None => {}
        }
    }

    pub fn join_page(&mut self, ui: &mut Ui) {
        let escape = escape(ui);
        let (left, right) = self.menu_page(ui, "Join");
        ui.scope_builder(UiBuilder::new().max_rect(right), |ui| {
            comfortable(ui);
            Grid::new("join")
                .num_columns(2)
                .spacing([36.0, 14.0])
                .show(ui, |ui| {
                    let name = ui.label("Lobby Code");
                    let field = egui::TextEdit::singleline(&mut self.lobby_code).char_limit(64);
                    ui.add(field.desired_width(260.0).margin(vec2(10.0, 6.0)))
                        .labelled_by(name.id);
                    ui.end_row();
                    ui.label("Your Deck");
                    self.deck_choice(ui);
                    ui.end_row();
                });
        });
        // Joining needs the online part, which isn't there yet.
        if self
            .choices(ui, left, [("Join", false), ("Back", true)], escape)
            .is_some()
        {
            self.view = View::Play;
        }
    }

    /// A lobby where you fill every seat, each with another deck if there are enough.
    pub fn open_local(&mut self) {
        let count = self.decks.len().max(1);
        self.local = Some([1, 2, 3].map(|seat| (self.deck + seat) % count));
        self.view = View::Lobby;
    }

    pub fn lobby_page(&mut self, ui: &mut Ui) {
        let escape = escape(ui);
        let title = match self.local {
            Some(_) => "Local".into(),
            None => self.lobby_name(),
        };
        let (left, right) = self.menu_page(ui, &title);
        // Below the title, because a long name reaches this far.
        let right = right.with_min_y(left.top() + 8.0);
        let (list, side) = right.split_left_right_at_fraction(0.62);
        self.my_commander(ui, side);

        let rules = self.settings.rules.clone();
        ui.scope_builder(UiBuilder::new().max_rect(list), |ui| {
            comfortable(ui);
            egui::ScrollArea::vertical()
                .auto_shrink(false)
                .show(ui, |ui| {
                    Grid::new("seats")
                        .num_columns(2)
                        .spacing([36.0, 12.0])
                        .show(ui, |ui| {
                            if self.local.is_some() {
                                pick(ui, "Players", PLAYERS, &mut self.settings.rules.players);
                            }
                            ui.colored_label(ACCENT, self.my_name());
                            self.deck_choice(ui);
                            ui.end_row();
                            for seat in 1..rules.players + 2 {
                                match &mut self.local {
                                    Some(decks) if !self.decks.is_empty() => {
                                        ui.label(format!("Player {}", seat + 1));
                                        let deck = &mut decks[seat - 1];
                                        *deck = (*deck).min(self.decks.len() - 1);
                                        drop_down(
                                            ui,
                                            &format!("deck {seat}"),
                                            deck,
                                            &names(&self.decks),
                                        );
                                    }
                                    _ => _ = ui.colored_label(DIM, "Open"),
                                }
                                ui.end_row();
                            }
                        });
                    if let Some(deck) = self.decks.get(self.deck) {
                        for remark in rules.remarks(deck).iter().take(3) {
                            ui.label(RichText::new(remark).color(LOST).size(14.0));
                        }
                    }
                    ui.add_space(22.0);
                    let on = |on: bool| if on { "On" } else { "Off" };
                    let shown = [
                        ("Format", FORMATS[rules.format]),
                        ("Starting Life", LIVES[rules.life]),
                        ("Starting Player", STARTERS[rules.starter]),
                        ("Turn Timer", TIMERS[rules.timer]),
                        ("Turn Limit", LIMITS[rules.limit]),
                        ("Automatic Untap", on(rules.untap)),
                        ("Automatic Draw", on(rules.draw)),
                        ("Undo", on(rules.undo)),
                    ];
                    ui.spacing_mut().interact_size.y = 22.0;
                    Grid::new("rules")
                        .num_columns(2)
                        .spacing([36.0, 4.0])
                        .show(ui, |ui| {
                            for (name, value) in shown {
                                ui.label(RichText::new(name).color(DIM).size(15.0));
                                ui.label(RichText::new(value).size(15.0));
                                ui.end_row();
                            }
                        });
                });
        });
        match self.choices(
            ui,
            left,
            [("Start", !self.decks.is_empty()), ("Leave", true)],
            escape,
        ) {
            Some(0) => self.start(rules),
            Some(_) if self.local.is_some() => self.view = View::Play,
            Some(_) => self.view = View::Host,
            None => {}
        }
    }

    fn deck_choice(&mut self, ui: &mut Ui) {
        self.deck = self.deck.min(self.decks.len().saturating_sub(1)); // one may have been deleted
        if self.decks.is_empty() {
            ui.colored_label(LOST, "No Decks");
            return;
        }
        drop_down(ui, "deck", &mut self.deck, &names(&self.decks));
    }

    /// The commander of the chosen deck, or a card back for a deck without one.
    fn my_commander(&mut self, ui: &Ui, area: Rect) {
        let width = (area.width() * 0.8)
            .min(area.height() * 0.62 * CARD_RATIO)
            .min(320.0);
        let min = pos2(area.center().x - width / 2.0, area.top());
        let place = Rect::from_min_size(min, vec2(width, width / CARD_RATIO));
        let entries = self.decks.get(self.deck).map(|deck| &deck.entries);
        let card =
            entries.and_then(|all| all.iter().find(|entry| entry.section == Section::Commander));
        match card.map(|entry| Arc::clone(&entry.card)) {
            Some(card) => _ = self.paint_face(ui.painter(), place, &card, 0, 0.0),
            None => self.printer.paint_back(ui.painter(), place, 0.0),
        }
        let below = pos2(place.center().x, place.bottom() + 12.0);
        let text = self
            .decks
            .get(self.deck)
            .map_or(String::new(), |deck| format!("{} Cards", deck.size()));
        ui.painter().text(
            below,
            Align2::CENTER_TOP,
            text,
            FontId::proportional(15.0),
            DIM,
        );
    }

    fn start(&mut self, rules: Rules) {
        let mut decks = vec![&self.decks[self.deck]];
        if let Some(others) = &self.local {
            decks.extend(
                others[..=rules.players]
                    .iter()
                    .map(|&deck| &self.decks[deck]),
            );
        }
        self.game = Game::new(&decks);
        self.game.players[0].name = self.my_name();
        self.game.apply(rules);
        self.shuffled = Default::default();
        self.history.clear();
        self.sit(if self.local.is_some() {
            self.game.active
        } else {
            0
        });
        self.view = View::Table;
    }

    /// Shows the table from a player's side, with their hand.
    pub fn sit(&mut self, player: usize) {
        self.me = player;
        self.preview = None;
        self.forget_picks();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{Library, sample};

    #[test]
    fn a_format_brings_its_usual_life_and_players() {
        let mut rules = Rules::default();
        assert_eq!((rules.starting_life(), PLAYERS[rules.players]), (40, "4"));
        rules.set_format(3);
        assert_eq!((rules.starting_life(), PLAYERS[rules.players]), (20, "2"));
        assert!(LIVES.iter().all(|life| life.parse::<i32>().is_ok()));
    }

    #[test]
    fn remarks_on_decks_for_another_format() {
        let library = Library::new(vec![
            sample("Forest", "Basic Land — Forest", "G"),
            sample("Bear King", "Legendary Creature — Bear", "G"),
        ]);
        let deck = |text| Deck::parse("Test", text, &library);
        let (plain, commander) = (
            deck("60 Forest"),
            deck("[Commander]\n1 Bear King\n[Main]\n99 Forest"),
        );
        let rules = |format| Rules {
            format,
            ..Rules::default()
        };
        assert!(rules(0).remarks(&commander).is_empty() && rules(3).remarks(&plain).is_empty());
        assert_eq!(rules(0).remarks(&plain), ["This deck has no commander"]);
        assert_eq!(rules(3).remarks(&commander), ["This is a Commander deck"]);
        assert!(rules(7).remarks(&deck("1 Forest")).is_empty());
    }
}
