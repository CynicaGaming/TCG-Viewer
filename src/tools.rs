//! What players use to carry out their cards by hand: menus, tokens, looking through zones,
//! arrows, dice and undo. Nothing here checks whether a card allows it.

use std::sync::Arc;

use eframe::egui::{
    self, Align2, Color32, FontId, Id, Key, Popup, PopupCloseBehavior, Pos2, Rect, Response, Sense,
    Stroke, Ui, emath::Rot2, epaint, vec2,
};

use crate::{
    ACCENT, App, CARD_RATIO, DIM, INK, TEXT,
    cards::{CardInfo, fold},
    game::{COLORS, Card, Pile, Target, Zone},
};

/// The window for looking through a zone.
pub struct Browse {
    pub zone: Zone,
    pub player: usize,
    /// Only these cards, when looking at the top of a library.
    pub only: Option<Vec<usize>>,
    pub filter: String,
}

/// Waiting for the player to pick what these cards attach to or point at.
pub struct Aim {
    pub cards: Vec<usize>,
    pub attach: bool,
    /// The right button is held down, so letting go picks.
    pub held: bool,
}

const MOVES: [(&str, Zone); 6] = [
    ("Hand", Zone::Hand),
    ("Battlefield", Zone::Battlefield),
    ("Graveyard", Zone::Graveyard),
    ("Exile", Zone::Exile),
    ("Command Zone", Zone::Command),
    ("Top Of Library", Zone::Library),
];

/// In the order of `COLORS`.
const PAINTS: [Color32; COLORS.len()] = [
    Color32::from_rgb(200, 48, 44),
    Color32::from_rgb(232, 128, 36),
    Color32::from_rgb(240, 206, 60),
    Color32::from_rgb(52, 148, 72),
    Color32::from_rgb(48, 112, 204),
    Color32::from_rgb(136, 72, 184),
    Color32::from_rgb(240, 238, 230),
    Color32::from_rgb(84, 80, 90),
];

/// A right-click menu that stays open while its counters are being clicked.
fn menu(response: &Response, content: impl FnOnce(&mut Ui)) {
    Popup::context_menu(response)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(content);
}

/// A menu item that closes the menu.
fn item(ui: &mut Ui, label: &str) -> bool {
    let clicked = ui.button(label).clicked();
    if clicked {
        ui.close();
    }
    clicked
}

/// What a player did to a number.
#[derive(Clone, Copy)]
enum Change {
    By(i32),
    To(i32),
}

impl Change {
    fn of(self, old: i32) -> i32 {
        match self {
            Self::By(n) => old.saturating_add(n),
            Self::To(n) => n,
        }
    }
}

/// A number with buttons to change it by one, which can also be typed over.
fn steps(ui: &mut Ui, value: i32, label: impl Into<egui::WidgetText>) -> Option<Change> {
    ui.horizontal(|ui| {
        let less = ui.button(" − ").clicked();
        let mut typed = value;
        let field = egui::DragValue::new(&mut typed)
            .range(-999..=9999)
            .speed(0.1);
        ui.add_sized([38.0, 18.0], field);
        let more = ui.button(" + ").clicked();
        ui.label(label);
        match (less, more) {
            (true, _) => Some(Change::By(-1)),
            (_, true) => Some(Change::By(1)),
            _ => (typed != value).then_some(Change::To(typed)),
        }
    })
    .inner
}

impl App {
    /// The cards an action on this one applies to: all selected ones if it is one of them.
    pub fn group(&self, id: usize) -> Vec<usize> {
        if self.selected.contains(&id) {
            self.selected.clone()
        } else {
            vec![id]
        }
    }

    pub fn card_menu(&mut self, response: &Response, card: &Card) {
        menu(response, |ui| {
            ui.set_min_width(170.0);
            let ids = self.group(card.id);
            if ids.len() > 1 {
                ui.label(egui::RichText::new(format!("{} Cards", ids.len())).color(DIM));
            }
            if card.zone == Zone::Battlefield {
                if item(ui, if card.tapped { "Untap" } else { "Tap" }) {
                    self.tap(&ids, !card.tapped);
                }
                self.number_menu(ui, card, &ids);
                self.stack_menu(ui, card, &ids);
            }
            if card.zone == Zone::Battlefield {
                if item(ui, "Point At...") {
                    self.aim = Some(Aim {
                        cards: ids.clone(),
                        attach: false,
                        held: false,
                    });
                }
                if item(ui, "Attach To...") {
                    self.aim = Some(Aim {
                        cards: ids.clone(),
                        attach: true,
                        held: false,
                    });
                }
                if card.attached.is_some() && item(ui, "Detach") {
                    self.game.card_mut(card.id).attached = None;
                }
                if item(ui, "Create Copy") {
                    ids.iter().for_each(|&id| self.game.copy(id, self.me));
                }
            }
            for token in self.library.tokens_of(&card.info) {
                if item(ui, &format!("Create {}", token.faces[0].name)) {
                    self.game.create_token(&token, card.controller);
                }
            }
            if card.two_sided() && item(ui, "Turn Over") {
                let turned = self.game.card_mut(card.id);
                turned.side = (card.side + 1) % card.info.faces.len();
                turned.numbers = [None; 2];
            }
            if card.zone == Zone::Battlefield {
                if item(
                    ui,
                    if card.face_down {
                        "Turn Face Up"
                    } else {
                        "Turn Face Down"
                    },
                ) {
                    ids.iter()
                        .for_each(|&id| self.game.card_mut(id).face_down = !card.face_down);
                }
                let note = &mut self.game.card_mut(card.id).note;
                ui.add(
                    egui::TextEdit::singleline(note)
                        .hint_text("Note")
                        .desired_width(150.0),
                );
            } else if item(ui, "Play Face Down") {
                self.game.play_face_down(card.id, self.me);
            }
            ui.separator();
            // Only a player's commander is shown there.
            let leads = ids.iter().all(|&id| self.game.card_mut(id).commander);
            for (label, zone) in MOVES
                .into_iter()
                .filter(|(_, zone)| *zone != card.zone && (leads || *zone != Zone::Command))
            {
                if item(ui, &format!("To {label}")) {
                    self.move_all(&ids, zone);
                }
            }
            if item(ui, "To Bottom Of Library") {
                ids.iter().for_each(|&id| self.game.move_to_bottom(id));
                self.selected.clear();
            }
        });
    }

    fn stack_menu(&mut self, ui: &mut Ui, card: &Card, ids: &[usize]) {
        let fits = |id: &usize| {
            self.game.cards.iter().any(|c| {
                c.id == *id
                    && c.stacks()
                    && c.controller == card.controller
                    && c.behind() == card.behind()
            })
        };
        if !ids.iter().all(fits) {
            return;
        }
        let pile = self.pile_of(card.id, false);
        let whole = self.pile_of(card.id, true);
        let apart = ids.iter().any(|id| !whole.contains(id));
        let back = card.pile == Pile::Alone && self.settings.stack;
        if (apart || back) && item(ui, "Stack Cards") {
            // From one alone, gather every card like it, so this undoes Unstack Cards.
            let like = |c: &&Card| {
                c.zone == Zone::Battlefield
                    && c.controller == card.controller
                    && c.info.id == card.info.id
                    && c.token == card.token
                    && c.pile == Pile::Alone
            };
            let mut ids = ids.to_vec();
            if !apart {
                ids.extend(self.game.cards.iter().filter(like).map(|c| c.id));
            }
            self.game.stack_cards(&ids, self.settings.stack);
        }
        if pile.len() > 1 {
            if ids.len() < pile.len() && item(ui, &format!("Select All {}", pile.len())) {
                self.selected.clone_from(&pile);
            }
            if item(ui, "Unstack Cards") {
                whole
                    .iter()
                    .for_each(|&id| self.game.card_mut(id).pile = Pile::Alone);
            }
        }
    }

    fn move_all(&mut self, ids: &[usize], zone: Zone) {
        for &id in ids {
            let controller = self.game.card_mut(id).controller;
            self.game.move_card(id, zone, controller);
        }
        self.selected.clear();
    }

    pub fn tap(&mut self, ids: &[usize], tapped: bool) {
        ids.iter()
            .for_each(|&id| self.game.card_mut(id).tapped = tapped);
    }

    /// Sets the numbers on a card and its counters, or on all selected ones.
    fn number_menu(&mut self, ui: &mut Ui, card: &Card, ids: &[usize]) {
        for (i, name) in card.number_names().iter().enumerate() {
            if let Some(change) = steps(ui, card.number(i), *name) {
                for &id in ids {
                    let card = self.game.card_mut(id);
                    if card.number_names().contains(name) {
                        card.set_number(i, change.of(card.number(i)));
                    }
                }
            }
        }
        // Always there, because the rows above would move under the pointer if it came and went.
        let changed = card.stats().is_some();
        let reset = ui.add_enabled_ui(changed, |ui| item(ui, "Reset"));
        if reset.inner {
            ids.iter()
                .for_each(|&id| self.game.card_mut(id).numbers = [None; 2]);
        }
        ui.menu_button("Counters", |ui| {
            for (i, name) in COLORS.iter().enumerate() {
                let mut label = egui::text::LayoutJob::default();
                let size = FontId::proportional(14.0);
                label.append("⏺ ", 0.0, egui::TextFormat::simple(size.clone(), PAINTS[i]));
                label.append(name, 0.0, egui::TextFormat::simple(size, TEXT));
                if let Some(change) = steps(ui, card.counters[i], label) {
                    for &id in ids {
                        let count = &mut self.game.card_mut(id).counters[i];
                        *count = change.of(*count).max(0);
                    }
                }
            }
            let any = card.counters.iter().any(|n| *n > 0);
            if ui
                .add_enabled(any, egui::Button::new("Remove All"))
                .clicked()
            {
                ids.iter()
                    .for_each(|&id| self.game.card_mut(id).counters = [0; COLORS.len()]);
            }
        });
    }

    pub fn library_menu(&mut self, response: &Response, player: usize) {
        menu(response, |ui| self.library_options(ui, player));
    }

    fn library_options(&mut self, ui: &mut Ui, player: usize) {
        if let Some(change) = steps(ui, self.amount as i32, "Cards") {
            self.amount = change.of(self.amount as i32).clamp(1, 99) as usize;
        }
        let n = self.amount;
        let cards = if n == 1 {
            "Card".into()
        } else {
            format!("{n} Cards")
        };
        if item(ui, &format!("Draw {cards}")) {
            (0..n).for_each(|_| self.game.draw(player));
        }
        if item(ui, &format!("Look At Top {cards}")) {
            let only = Some(self.game.top(player, n));
            self.game.note(
                self.me,
                &format!("looks at the top {}", cards.to_lowercase()),
            );
            self.browse = Some(Browse {
                zone: Zone::Library,
                player,
                only,
                filter: String::new(),
            });
        }
        if item(ui, &format!("Mill {cards}")) {
            self.game
                .top(player, n)
                .into_iter()
                .for_each(|id| self.game.move_card(id, Zone::Graveyard, player));
        }
        if item(ui, &format!("Exile Top {cards}")) {
            self.game
                .top(player, n)
                .into_iter()
                .for_each(|id| self.game.move_card(id, Zone::Exile, player));
        }
        ui.separator();
        if item(ui, "Search") {
            self.game.note(
                self.me,
                &format!("searches {}'s library", self.game.players[player].name),
            );
            self.browse = Some(Browse {
                zone: Zone::Library,
                player,
                only: None,
                filter: String::new(),
            });
        }
        if item(ui, "Shuffle") {
            self.shuffle(player);
        }
    }

    fn shuffle(&mut self, player: usize) {
        self.game.shuffle(player);
        self.game.note(player, "shuffles");
    }

    /// For graveyards and exile.
    pub fn pile_menu(&mut self, response: &Response, zone: Zone, player: usize) {
        menu(response, |ui| self.pile_options(ui, zone, player));
    }

    fn view(&mut self, ui: &mut Ui, zone: Zone, player: usize) {
        if item(ui, "View") {
            self.browse = Some(Browse {
                zone,
                player,
                only: None,
                filter: String::new(),
            });
        }
    }

    fn pile_options(&mut self, ui: &mut Ui, zone: Zone, player: usize) {
        self.view(ui, zone, player);
        let all: Vec<usize> = self.game.zone(zone, player).iter().map(|c| c.id).collect();
        if item(ui, "Shuffle Into Library") {
            self.move_all(&all, Zone::Library);
            self.shuffle(player);
        }
        if zone == Zone::Graveyard && item(ui, "Exile All") {
            self.move_all(&all, Zone::Exile);
        }
    }

    fn hand_options(&mut self, ui: &mut Ui, player: usize) {
        let all: Vec<usize> = self
            .game
            .zone(Zone::Hand, player)
            .iter()
            .map(|c| c.id)
            .collect();
        if item(ui, "Draw") {
            self.game.draw(player);
        }
        if item(ui, "Mulligan") {
            self.game.mulligan(player);
        }
        ui.separator();
        if item(ui, "Discard At Random") {
            self.game.discard_at_random(player);
        }
        if item(ui, "Discard All") {
            self.move_all(&all, Zone::Graveyard);
        }
        if item(ui, "Shuffle Into Library") {
            self.move_all(&all, Zone::Library);
            self.shuffle(player);
        }
    }

    /// Right-clicking empty table: what can be done with each zone. Another player's hand,
    /// library and sideboard are left out.
    pub fn field_menu(&mut self, ground: &Response, player: usize) {
        let mine = player == self.me;
        menu(ground, |ui| {
            ui.set_min_width(130.0);
            if !mine {
                let name = &self.game.players[player].name;
                ui.label(egui::RichText::new(name).color(DIM));
            }
            if mine {
                ui.menu_button("Hand", |ui| self.hand_options(ui, player));
                ui.menu_button("Library", |ui| self.library_options(ui, player));
            }
            for (name, zone) in [("Graveyard", Zone::Graveyard), ("Exile", Zone::Exile)] {
                ui.menu_button(name, |ui| {
                    if mine {
                        self.pile_options(ui, zone, player);
                    } else {
                        self.view(ui, zone, player);
                    }
                });
            }
            if !mine {
                return;
            }
            ui.menu_button("Sideboard", |ui| self.view(ui, Zone::Sideboard, player));
            ui.menu_button("Battlefield", |ui| {
                if item(ui, "Create Token") {
                    self.tokens = Some(String::new());
                }
                if item(ui, "Untap All") {
                    self.game.untap_all(player);
                }
            });
            ui.separator();
            self.roll_menu(ui);
            let undo = self.game.rules.undo && !self.history.is_empty();
            if ui.add_enabled_ui(undo, |ui| item(ui, "Undo")).inner {
                self.undo();
            }
        });
    }

    /// Everything in a zone, or the top of a library, with a way to send each card on.
    pub fn browse_window(&mut self, ctx: &egui::Context) {
        let Some(mut browse) = self.browse.take() else {
            return;
        };
        let mut open = true;
        let library = browse.zone == Zone::Library;
        let wanted = |c: &Card| browse.only.as_ref().is_none_or(|only| only.contains(&c.id));
        let cards: Vec<Card> = self
            .game
            .zone(browse.zone, browse.player)
            .into_iter()
            .rev()
            .filter(wanted)
            .collect();
        let name = &self.game.players[browse.player].name;
        let title = if browse.only.is_some() {
            format!("{name}: Top Of Library")
        } else {
            format!("{name}: {:?}", browse.zone)
        };
        let mut decided = None;
        egui::Window::new(title).id(Id::unique("browse")).open(&mut open).default_size([884.0, 640.0]).show(ctx, |ui| {
            ui.horizontal(|ui| {
                if browse.only.is_none() {
                    ui.add(egui::TextEdit::singleline(&mut browse.filter).hint_text("Search"));
                    if library && ui.button("Shuffle And Close").clicked() {
                        self.shuffle(browse.player);
                        ui.close();
                    }
                } else {
                    ui.label("The top card is first. Send each where it belongs: Top puts it above the others.");
                }
            });
            let filter = fold(&browse.filter);
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for card in cards.iter().filter(|c| c.info.search.contains(&filter)) {
                        let (rect, _) = ui.allocate_exact_size(vec2(200.0, 200.0 / CARD_RATIO + 28.0), Sense::hover());
                        if !ui.is_rect_visible(rect) {
                            continue;
                        }
                        let (image, buttons) = rect.split_top_bottom_at_y(rect.bottom() - 28.0);
                        self.card(ui, image, card, false);
                        let area = egui::UiBuilder::new().id_salt(card.id).max_rect(buttons);
                        ui.new_child(area).horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 2.0;
                                ui.spacing_mut().button_padding.x = 3.0;
                                let send = |ui: &mut Ui, label: &str, hint: &str| {
                                    let small = egui::Button::new(egui::RichText::new(label).size(11.5));
                                    ui.add(small).on_hover_text(hint).clicked()
                                };
                                for (label, hint, zone) in [
                                    ("Hand", "Into hand", Zone::Hand),
                                    ("Play", "Onto the battlefield", Zone::Battlefield),
                                    ("Grave", "Into the graveyard", Zone::Graveyard),
                                    ("Exile", "Into exile", Zone::Exile),
                                    ("Top", "On top of the library", Zone::Library),
                                ] {
                                    let useful = zone != card.zone || browse.only.is_some();
                                    if useful && send(ui, label, hint) {
                                        self.game.move_card(card.id, zone, browse.player);
                                        decided = Some(card.id);
                                    }
                                }
                                if send(ui, "Bottom", "On the bottom of the library") {
                                    self.game.move_to_bottom(card.id);
                                    decided = Some(card.id);
                                }
                        });
                    }
                });
            });
        });
        if let (Some(only), Some(id)) = (&mut browse.only, decided) {
            only.retain(|other| *other != id);
        }
        let finished = browse.only.as_ref().is_some_and(Vec::is_empty);
        if open && !finished {
            self.browse = Some(browse);
        }
    }

    /// Tokens your own cards make first, or any token by name.
    pub fn token_window(&mut self, ctx: &egui::Context) {
        let Some(mut filter) = self.tokens.take() else {
            return;
        };
        let mut open = true;
        egui::Window::new("Create Token")
            .open(&mut open)
            .default_size([690.0, 560.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut filter).hint_text("Search all tokens"));
                    if let Some(change) = steps(ui, self.amount as i32, "At A Time") {
                        self.amount = change.of(self.amount as i32).clamp(1, 99) as usize;
                    }
                });
                let mut found: Vec<Arc<CardInfo>> = Vec::new();
                if filter.trim().is_empty() {
                    for card in self
                        .game
                        .cards
                        .iter()
                        .filter(|c| c.owner == self.me && !c.token)
                    {
                        for token in self.library.tokens_of(&card.info) {
                            if !found.iter().any(|f| f.id == token.id) {
                                found.push(token);
                            }
                        }
                    }
                    ui.label(
                        egui::RichText::new(if found.is_empty() {
                            "Your deck makes no tokens."
                        } else {
                            "Made by your deck"
                        })
                        .color(DIM),
                    );
                } else {
                    let wanted = fold(filter.trim());
                    let token = |c: &&Arc<CardInfo>| {
                        ["token", "double_faced_token", "emblem"].contains(&c.layout.as_str())
                    };
                    found = self
                        .library
                        .cards
                        .iter()
                        .filter(token)
                        .filter(|c| c.search.contains(&wanted))
                        .cloned()
                        .collect();
                    // The exact name first, then names, then rules text.
                    found.sort_by_key(|c| {
                        let name = fold(&c.name);
                        (name != wanted, !name.contains(&wanted))
                    });
                    found.truncate(60); // shortcut: 60 results, add paging if a search needs more
                }
                egui::ScrollArea::vertical()
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for token in &found {
                                let (rect, response) = ui.allocate_exact_size(
                                    vec2(160.0, 160.0 / CARD_RATIO),
                                    Sense::click(),
                                );
                                self.paint_face(&ui.painter_at(rect), rect, token, 0, 0.0);
                                if response.hovered() {
                                    self.point_at(ui, token, 0);
                                    ui.painter().rect_stroke(
                                        rect,
                                        5.0,
                                        Stroke::new(2.0, TEXT),
                                        egui::StrokeKind::Outside,
                                    );
                                }
                                if response.clicked() {
                                    (0..self.amount)
                                        .for_each(|_| self.game.create_token(token, self.me));
                                }
                            }
                        });
                    });
            });
        if open {
            self.tokens = Some(filter);
        }
    }

    /// Finishes picking a target. False if nothing was being picked.
    pub fn aim_at(&mut self, target: Target) -> bool {
        let Some(aim) = self.aim.take() else {
            return false;
        };
        for id in aim.cards {
            match target {
                Target::Card(host) if aim.attach => self.game.attach(id, host),
                Target::Card(other) if other == id => {}
                _ if aim.attach => {}
                _ => self.game.point(id, target),
            }
        }
        true
    }

    fn target_at(&self, pos: Pos2) -> Option<Target> {
        let player = self
            .plates
            .iter()
            .find(|(_, rect)| rect.contains(pos))
            .map(|(player, _)| Target::Player(*player));
        // Where cards overlap, the later one is on top.
        player.or_else(|| {
            self.places
                .iter()
                .rev()
                .find(|(_, rect)| rect.contains(pos))
                .map(|(id, _)| Target::Card(*id))
        })
    }

    /// All arrows, and the one being drawn.
    pub fn arrows(&mut self, ui: &Ui) {
        let place = |id: usize| {
            self.places
                .iter()
                .rev()
                .find(|(other, _)| *other == id)
                .map(|(_, rect)| rect.center())
        };
        for (from, target) in &self.game.arrows {
            let to = match target {
                Target::Card(id) => place(*id),
                Target::Player(player) => self
                    .plates
                    .iter()
                    .find(|(p, _)| p == player)
                    .map(|(_, rect)| rect.center()),
            };
            if let (Some(from), Some(to)) = (place(*from), to) {
                arrow(ui, from, to);
            }
        }
        let Some(aim) = &self.aim else { return };
        let Some(pointer) = ui.ctx().pointer_latest_pos() else {
            return;
        };
        for from in aim.cards.iter().filter_map(|id| place(*id)) {
            arrow(ui, from, pointer);
        }
        let hint = if aim.attach {
            "Click the card to attach to"
        } else {
            "Click a card or player"
        };
        if aim.held {
            if ui.input(|i| i.pointer.secondary_released()) {
                match self.target_at(pointer) {
                    Some(target) => _ = self.aim_at(target),
                    None => self.aim = None,
                }
            }
        } else {
            let font = FontId::proportional(14.0);
            ui.painter().text(
                pointer + vec2(16.0, 18.0),
                Align2::LEFT_TOP,
                hint,
                font,
                TEXT,
            );
        }
    }

    pub fn roll_menu(&mut self, ui: &mut Ui) {
        ui.menu_button("Roll", |ui| {
            ui.set_min_width(80.0);
            if ui.button("Coin").clicked() {
                self.announce(
                    ui,
                    format!("flips {}", if fastrand::bool() { "heads" } else { "tails" }),
                );
            }
            for sides in [4, 6, 8, 10, 12, 20] {
                if ui.button(format!("d{sides}")).clicked() {
                    self.announce(
                        ui,
                        format!("rolls {} on a d{sides}", fastrand::i32(1..=sides)),
                    );
                }
            }
        });
    }

    fn announce(&mut self, ui: &Ui, text: String) {
        self.game.note(self.me, &text);
        self.notice = Some((
            format!("{} {text}", self.game.players[self.me].name),
            ui.input(|i| i.time),
        ));
    }

    /// The last roll, large, for a moment.
    pub fn show_notice(&mut self, ui: &Ui, center: Pos2) {
        const SECONDS: f64 = 2.5;
        let Some((text, since)) = &self.notice else {
            return;
        };
        let left = SECONDS - (ui.input(|i| i.time) - since);
        if left <= 0.0 {
            self.notice = None;
            return;
        }
        let galley = ui
            .painter()
            .layout_no_wrap(text.clone(), FontId::proportional(26.0), ACCENT);
        let rect = Rect::from_center_size(center, galley.size() + vec2(48.0, 28.0));
        ui.painter().rect(
            rect,
            12.0,
            Color32::from_black_alpha(225),
            Stroke::new(1.5, ACCENT),
            egui::StrokeKind::Inside,
        );
        ui.painter()
            .galley(rect.center() - galley.size() / 2.0, galley, ACCENT);
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs_f64(left));
    }

    pub fn undo(&mut self) {
        if !self.game.rules.undo {
            return;
        }
        if let Some(game) = self.history.pop() {
            self.game = game;
            self.game.note(self.me, "takes back the last action");
            self.forget_picks();
        }
    }

    /// Selections and windows that may be about cards that have since moved.
    pub fn forget_picks(&mut self) {
        self.selected.clear();
        (self.raised, self.browse, self.aim) = (None, None, None);
    }

    pub fn shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let [next, draw, untap, token] = self.settings.keys;
        // These look at the modifiers when the key went down, so a quick tap is not missed.
        let pressed = |key| ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key));
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::Z)) {
            self.undo();
        }
        // Not consumed, because Escape also closes menus.
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.forget_picks();
        }
        if pressed(draw) {
            self.game.draw(self.me);
        }
        if pressed(untap) {
            self.game.untap_all(self.me);
        }
        if pressed(token) {
            self.tokens = Some(String::new());
        }
        if pressed(next) {
            self.game.next_step();
        }
    }
}

/// A curved arrow, with a dark edge so it shows on any card.
fn arrow(ui: &Ui, from: Pos2, to: Pos2) {
    let along = to - from;
    if along.length() < 12.0 {
        return;
    }
    let bend = from + along * 0.5 + along.rot90() * 0.12;
    let direction = (to - bend).normalized();
    let neck = to - direction * 16.0;
    for (width, color) in [(9.0, INK), (5.0, Color32::from_rgb(236, 104, 62))] {
        let curve = epaint::QuadraticBezierShape::from_points_stroke(
            [from, bend, neck],
            false,
            Color32::TRANSPARENT,
            Stroke::new(width, color),
        );
        ui.painter().add(curve);
        let grow = (width - 5.0) / 2.0;
        let side = direction.rot90() * (10.0 + grow);
        let head = vec![
            to + direction * grow,
            neck + side - direction * grow,
            neck - side - direction * grow,
        ];
        ui.painter()
            .add(epaint::Shape::convex_polygon(head, color, Stroke::NONE));
    }
}

/// A dark label with a brass edge, for numbers and notes on a card.
pub fn badge(
    painter: &egui::Painter,
    center: Pos2,
    text: &str,
    size: f32,
    color: Color32,
    widest: f32,
) {
    let mut job =
        egui::text::LayoutJob::simple_singleline(text.into(), FontId::proportional(size), color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(widest);
    let galley = painter.layout_job(job);
    let rect = Rect::from_center_size(center, galley.size() + vec2(size * 0.9, size * 0.3));
    painter.rect(
        rect,
        rect.height() / 2.0,
        INK,
        Stroke::new(1.5, ACCENT),
        egui::StrokeKind::Inside,
    );
    painter.galley(rect.center() - galley.size() / 2.0, galley, color);
}

/// Covers the numbers on the picture of a printed card with others, at the same size.
pub fn cover_stats(painter: &egui::Painter, upright: Rect, angle: f32, stats: &str) {
    let (w, h) = (upright.width(), upright.height());
    let foot = Rot2::from_angle(angle) * vec2(w * 0.355, h * 0.424);
    badge(
        painter,
        upright.center() + foot,
        stats,
        w * 0.072,
        ACCENT,
        w,
    );
}

/// A card's counters and note, on top of the drawn card.
pub fn paint_marks(painter: &egui::Painter, upright: Rect, card: &Card) {
    let w = upright.width();
    let size = (w * 0.13).clamp(11.0, 24.0);
    let badge = |center: Pos2, text: &str, size: f32, color: Color32| {
        badge(painter, center, text, size, color, w * 1.1);
    };
    // Counters in rows of four over the picture, and the note below them.
    let each = (w * 0.23).clamp(14.0, 38.0);
    let shown: Vec<usize> = (0..COLORS.len())
        .filter(|&i| card.counters[i] > 0)
        .collect();
    let middle = upright.center() - vec2(0.0, w * 0.14);
    let rows = shown.len().div_ceil(4) as f32;
    for (row, some) in shown.chunks(4).enumerate() {
        for (column, &i) in some.iter().enumerate() {
            let across = column as f32 - (some.len() as f32 - 1.0) / 2.0;
            let down = row as f32 - (rows - 1.0) / 2.0;
            let center = middle + vec2(across, down) * each;
            painter.circle(center, each * 0.45, PAINTS[i], Stroke::new(1.5, INK));
            painter.circle_stroke(
                center,
                each * 0.45 - 1.5,
                Stroke::new(1.0, TEXT.gamma_multiply(0.5)),
            );
            let dark = ["Yellow", "White", "Orange"].contains(&COLORS[i]);
            let n = card.counters[i].to_string();
            let font = FontId::proportional(each * if n.len() > 2 { 0.38 } else { 0.56 });
            let color = if dark { INK } else { Color32::WHITE };
            painter.text(center, Align2::CENTER_CENTER, n, font, color);
        }
    }
    if !card.note.is_empty() {
        let below = middle + vec2(0.0, rows * each / 2.0 + size);
        badge(below, &card.note, size, DIM);
    }
}
