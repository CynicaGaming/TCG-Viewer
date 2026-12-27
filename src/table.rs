//! The table: one open battlefield, with you at the bottom and your opponents along the top.

use std::sync::Arc;

use eframe::egui::{
    self, Align, Align2, Color32, FontId, Id, Layout, Popup, PopupCloseBehavior, Pos2, Rect,
    Response, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2,
};

use crate::{
    ACCENT, App, Board, CARD_RATIO, DIM, INK, LINE, LOST, MAT, TEXT, View,
    cards::Kind,
    game::{Card, Pile, STEPS, Target, Zone},
    line,
    lobby::LIMITS,
    scenery,
    tools::{Browse, badge},
};

const BAR: f32 = 46.0;
const CORNER: f32 = 188.0;
/// How wide your portrait is, and how far it stands out above the bar.
const FACE: f32 = 78.0;
const RISE: f32 = FACE + 8.0 - BAR;

/// Where everything goes. Nothing overlaps, so a dropped card always has one target.
struct Spots {
    opponents: Vec<Rect>,
    field: Rect,
    piles: Rect,
    /// The tools, with the turn buttons below them.
    corner: Rect,
    hand: Rect,
    bar: Rect,
}

/// `left` is where the boards of several opponents begin.
fn spots(area: Rect, opponents: usize, left: f32) -> Spots {
    let hand_height = (area.height() * 0.16).clamp(110.0, 230.0);
    let header = header_height(area);
    let bar_top = area.bottom() - BAR;
    let hand_top = bar_top - hand_height;
    // The two halves of the battlefield are equally high.
    let middle = (area.top() + header + hand_top) / 2.0;
    let start = if opponents > 1 { left } else { area.left() };
    let each = (area.right() - start) / opponents as f32;
    let column = |i: usize| {
        Rect::from_min_max(
            pos2(start + i as f32 * each, area.top()),
            pos2(start + (i + 1) as f32 * each, middle),
        )
    };
    let mine = Rect::from_min_max(pos2(area.left(), middle), area.max);
    let left = mine.left() + (mine.height() / 3.0 * CARD_RATIO).clamp(76.0, 150.0);
    let right = mine.right() - 190.0;
    let corner_top = mine.bottom() - CORNER;
    Spots {
        opponents: (0..opponents).map(column).collect(),
        field: Rect::from_min_max(
            pos2(left, middle),
            pos2(mine.right(), hand_top.min(corner_top)),
        ),
        piles: Rect::from_min_max(mine.min, pos2(left, mine.bottom())),
        corner: Rect::from_min_max(pos2(right, corner_top), mine.max),
        hand: Rect::from_min_max(pos2(left, hand_top), pos2(right, bar_top)),
        bar: Rect::from_min_max(pos2(left, bar_top), pos2(right, mine.bottom())),
    }
}

/// An opponent's hand and name plate.
fn header_height(area: Rect) -> f32 {
    (area.height() * 0.1).clamp(84.0, 130.0)
}

/// Where card `i` of a hand goes: its upright box and how far it leans. The cards spread like a
/// fan around the middle, and the ends hang lower.
fn fan(middle_top: Pos2, count: usize, width: f32, room: f32, i: usize) -> (Rect, f32) {
    let step = if count > 1 {
        ((room - width) / (count - 1) as f32).min(width * 0.98)
    } else {
        0.0
    };
    let from_middle = i as f32 - (count as f32 - 1.0) / 2.0;
    let lean = from_middle * (0.24 / count as f32).min(0.035);
    let drop = from_middle * lean * step * 0.5;
    let top = middle_top + vec2(from_middle * step - width / 2.0, drop);
    (
        Rect::from_min_size(top, vec2(width, width / CARD_RATIO)),
        lean,
    )
}

impl App {
    pub fn table(&mut self, ui: &mut Ui) {
        // Every action happens on a click, a drop or a key, so only then is a copy worth keeping.
        let acting = ui.input(|i| {
            i.pointer.any_released()
                || i.events
                    .iter()
                    .any(|e| matches!(e, egui::Event::Key { .. }))
        });
        let before = acting.then(|| self.game.clone());
        let taken_back = self.history.len();
        self.shortcuts(ui.ctx());
        self.last_places = std::mem::take(&mut self.places);
        self.last_plates = std::mem::take(&mut self.plates);
        self.last_zones = std::mem::take(&mut self.zones);
        self.return_commander(ui);
        self.dragged = egui::DragAndDrop::payload::<usize>(ui.ctx())
            .map(|id| self.group(*id))
            .unwrap_or_default();
        if self.settings.log {
            egui::Panel::right("side")
                .exact_size(210.0)
                .show(ui, |ui| self.game_log(ui));
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                let area = ui.max_rect();
                self.surface(ui, area);
                let count = self.game.players.len();
                self.floor = if self.settings.scene > 0 {
                    scenery::floor(area, header_height(area))
                } else {
                    area.x_range()
                };
                let spots = spots(area, (count - 1).max(1), self.floor.min); // alone, the other side stays empty
                let line = spots.opponents[0].bottom();
                ui.painter().hline(
                    area.x_range().shrink(area.width() * 0.08),
                    line,
                    Stroke::new(1.0, ACCENT.gamma_multiply(0.35)),
                );
                for (i, rect) in spots.opponents.iter().take(count - 1).enumerate() {
                    self.opponent(ui, *rect, header_height(area), (self.me + 1 + i) % count);
                }
                self.field(ui, spots.field, self.me, false);
                let height = spots.piles.height() / 3.0;
                for (i, zone) in [Zone::Exile, Zone::Graveyard, Zone::Library]
                    .into_iter()
                    .enumerate()
                {
                    let min = spots.piles.min + vec2(0.0, i as f32 * height);
                    self.pile(
                        ui,
                        Rect::from_min_size(min, vec2(spots.piles.width(), height)),
                        zone,
                        self.me,
                    );
                }
                self.corner(ui, spots.corner);
                self.hand(ui, spots.hand);
                self.bar(ui, spots.bar);
                self.arrows(ui);
                self.show_notice(ui, pos2(area.center().x, line));
                let menu = Rect::from_min_size(area.min + vec2(6.0, 3.0), vec2(34.0, 26.0));
                ui.scope_builder(UiBuilder::new().max_rect(menu), |ui| self.menu(ui));
            });
        self.browse_window(ui.ctx());
        self.token_window(ui.ctx());

        // Dragged cards follow the pointer.
        if let Some(pos) = ui.ctx().pointer_interact_pos() {
            let layer = egui::LayerId::new(egui::Order::Tooltip, Id::unique("dragged"));
            let painter = ui.ctx().layer_painter(layer);
            for (i, id) in self.dragged.clone().into_iter().enumerate() {
                let rect = Rect::from_center_size(
                    pos + Vec2::splat(i as f32 * 14.0),
                    vec2(100.0, 100.0 / CARD_RATIO),
                );
                let card = Card {
                    tapped: false,
                    ..self.game.card_mut(id).clone()
                };
                self.paint_card(&painter, rect, 0.0, &card, card.face_down, 0.0);
            }
        }

        if let Some(before) =
            before.filter(|before| self.history.len() == taken_back && !before.same(&self.game))
        {
            self.history.push(before);
            if self.history.len() > 200 {
                self.history.remove(0);
            }
        }
    }

    /// The table, filling the space.
    pub fn surface(&mut self, ui: &Ui, area: Rect) {
        match &mut self.board {
            Some(Board::Stone(stone)) => {
                let size = stone.resolution_vec2();
                let cover = (area.width() / size.x).max(area.height() / size.y);
                let view = Rect::from_center_size(pos2(0.5, 0.5), area.size() / (size * cover));
                _ = ui.painter().image(stone.id(), area, view, Color32::WHITE)
            }
            Some(Board::Land(land)) => {
                let view = scenery::view(area, header_height(area));
                let zones = if self.view == View::Table {
                    &self.last_zones[..]
                } else {
                    &[]
                };
                land.paint(ui, area, view, self.settings.moving, zones)
            }
            None => {}
        }
    }

    fn menu(&mut self, ui: &mut Ui) {
        ui.menu_button(egui::RichText::new("☰").size(18.0), |ui| {
            if ui.button("Decks").clicked() {
                self.view = View::Decks;
            }
            if ui.button("Main Menu").clicked() {
                self.view = View::Home;
            }
            ui.separator();
            ui.toggle_value(&mut self.settings.log, "Game Log");
            ui.toggle_value(&mut self.show_keywords, "Keywords");
            if ui.button("Settings").clicked() {
                self.open_settings();
            }
        });
    }

    /// Takes cards dropped on a zone, and shows an outline while one is over it.
    fn drop_zone(&mut self, ui: &mut Ui, rect: Rect, zone: Zone, player: usize) -> Response {
        let response = ui.interact(
            rect,
            Id::unique(("zone", zone as u8, player)),
            Sense::click_and_drag(),
        );
        if response.dnd_hover_payload::<usize>().is_some() {
            ui.painter().rect(
                rect.shrink(2.0),
                8.0,
                ACCENT.gamma_multiply(0.08),
                Stroke::new(2.0, ACCENT),
                StrokeKind::Inside,
            );
        }
        if let Some(id) = response.dnd_release_payload::<usize>() {
            self.drop_cards(*id, zone, player, ui.ctx().pointer_latest_pos());
        }
        response
    }

    fn drop_cards(&mut self, id: usize, zone: Zone, player: usize, pos: Option<Pos2>) {
        let ids = self.group(id);
        if zone == Zone::Battlefield && self.drop_on_stack(&ids, player, pos) {
            return;
        }
        for &id in &ids {
            let card = self.game.card_mut(id).clone();
            // An Aura or Equipment dropped on another permanent is attached to it.
            let onto = |(other, rect): &&(usize, Rect)| {
                !ids.contains(other) && pos.is_some_and(|pos| rect.contains(pos))
            };
            let host = self
                .last_places
                .iter()
                .rev()
                .find(onto)
                .map(|(host, _)| *host);
            match host.filter(|_| {
                card.zone == Zone::Battlefield && zone == Zone::Battlefield && card.attaches()
            }) {
                Some(host) => self.game.attach(id, host),
                // Playing it counts what a commander costs.
                None if zone == Zone::Battlefield
                    && matches!(card.zone, Zone::Hand | Zone::Command) =>
                {
                    self.game.play(id)
                }
                None => self.game.move_card(id, zone, player),
            }
        }
        if zone != Zone::Battlefield {
            self.selected.clear();
        }
    }

    /// An opponent: hand and name at the top, piles on the right, battlefield in between.
    fn opponent(&mut self, ui: &mut Ui, rect: Rect, header: f32, player: usize) {
        let pile_height = rect.height() / 3.0;
        let pile_width = (pile_height * CARD_RATIO).min(rect.width() * 0.17);
        let (rest, piles) = rect.split_left_right_at_x(rect.right() - pile_width - 4.0);
        for (i, zone) in [Zone::Library, Zone::Graveyard, Zone::Exile]
            .into_iter()
            .enumerate()
        {
            let min = piles.min + vec2(0.0, i as f32 * pile_height);
            self.pile(
                ui,
                Rect::from_min_size(min, vec2(pile_width, pile_height)),
                zone,
                player,
            );
        }
        let (top, field) = rest.split_top_bottom_at_y(rest.top() + header);
        self.field(ui, field, player, true);

        // Only the lower edge of the hand shows. The fan is turned to face the other way.
        let count = self.game.zone(Zone::Hand, player).len();
        let width = header * 0.62;
        let shown = header - 48.0;
        let painter = ui.painter_at(top);
        for i in 0..count {
            let (card, lean) = fan(
                pos2(top.center().x, 0.0),
                count,
                width,
                top.width() * 0.6,
                i,
            );
            let hang = card.top(); // the ends of this fan sit higher instead
            let card = card.translate(vec2(0.0, top.top() + shown - 2.0 * hang - card.height()));
            self.printer.paint_back(&painter, card, -lean);
        }
        let face = (header * 0.72).min(FACE);
        let middle = pos2(top.center().x, top.bottom() - 8.0 - face / 2.0);
        let strip = Rect::from_center_size(middle, vec2((top.width() - 8.0).min(310.0), 38.0));
        self.plate(ui, strip, middle, face, player);
    }

    /// Puts a commander dropped on its player's plate back in the command zone. Your portrait
    /// stands in front of your hand, so this has to come before the hand gets to see the drop.
    fn return_commander(&mut self, ui: &Ui) {
        if !ui.input(|i| i.pointer.any_released()) {
            return;
        }
        let Some((id, pos)) =
            egui::DragAndDrop::payload::<usize>(ui.ctx()).zip(ui.ctx().pointer_latest_pos())
        else {
            return;
        };
        let card = self.game.card_mut(*id).clone();
        let owns = |(player, rect): &(usize, Rect)| *player == card.owner && rect.contains(pos);
        if card.commander && self.last_plates.iter().any(owns) {
            egui::DragAndDrop::clear_payload(ui.ctx());
            self.game.move_card(card.id, Zone::Command, card.owner);
        }
    }

    /// A player's commander in a circle with their life below it, and their name on a strip
    /// behind. Clicking it opens everything else that is counted for a player.
    fn plate(&mut self, ui: &mut Ui, strip: Rect, middle: Pos2, face: f32, player: usize) {
        let mine = player == self.me;
        let leaders = self.leaders(player);
        // Two commanders are a little smaller and overlap.
        let (size, apart) = if leaders.len() > 1 {
            (face * 0.84, face * 0.33)
        } else {
            (face, 0.0)
        };
        let circles = [-apart, apart].map(|x| {
            Rect::from_center_size(middle + vec2(x, (face - size) / 2.0), Vec2::splat(size))
        });
        let whole = circles[0].union(circles[1]);
        let mut response = ui.interact(strip, Id::unique(("plate", player)), Sense::click())
            | ui.interact(whole, Id::unique(("face", player)), Sense::click());
        self.plates.extend([(player, whole), (player, strip)]);

        let picking = self.aim.is_some();
        let active = self.game.active == player;
        let ring = if active { ACCENT } else { LINE };
        if !mine {
            let fill = if response.hovered() {
                MAT
            } else {
                Color32::from_black_alpha(185)
            };
            let edge = Stroke::new(if active { 2.0 } else { 1.0 }, ring);
            ui.painter()
                .rect(strip, strip.height() / 2.0, fill, edge, StrokeKind::Inside);
        }
        let p = self.game.players[player].clone();
        let (note, color) = self.note(player);
        // The name left of the portrait and the note right of it, or both on the left on your bar.
        let write = |text: &str, size: f32, color: Color32, y: f32, right: bool| {
            let room = if right {
                strip.right() - whole.right()
            } else {
                whole.left() - strip.left()
            };
            let mut job = egui::text::LayoutJob::simple_singleline(
                text.into(),
                FontId::proportional(size),
                color,
            );
            job.wrap = egui::text::TextWrapping::truncate_at_width(room - 22.0);
            let galley = ui.painter().layout_job(job);
            let x = if right {
                whole.right() + 9.0
            } else {
                whole.left() - 9.0 - galley.size().x
            };
            let top = strip.center().y + y - galley.size().y / 2.0;
            ui.painter().galley(pos2(x, top), galley, color);
        };
        write(&p.name, 15.0, TEXT, if mine { -9.0 } else { 0.0 }, false);
        write(&note, 12.0, color, if mine { 9.0 } else { 0.0 }, !mine);

        for (card, circle) in leaders.iter().zip(circles) {
            self.portrait(ui, circle, card, ring, picking);
        }
        if leaders.is_empty() {
            let (painter, radius) = (ui.painter(), size / 2.0);
            painter.circle(
                middle,
                radius,
                Color32::from_rgb(84, 30, 38),
                Stroke::new(3.0, ring),
            );
            let letter = p
                .name
                .chars()
                .next()
                .unwrap_or(' ')
                .to_uppercase()
                .to_string();
            let font = FontId::new(size * 0.55, egui::FontFamily::Name("book bold".into()));
            painter.text(middle, Align2::CENTER_CENTER, letter, font, TEXT);
        }

        // The life total, on the lower edge of the portrait.
        let life = Rect::from_center_size(
            pos2(middle.x, middle.y + face / 2.0 - 6.0),
            vec2(if p.life.abs() > 999 { 74.0 } else { 58.0 }, 27.0),
        );
        response |= ui.interact(life, Id::unique(("life", player)), Sense::click());
        let fill = if response.hovered() { MAT } else { INK };
        ui.painter().rect(
            life,
            life.height() / 2.0,
            fill,
            Stroke::new(2.0, ring),
            StrokeKind::Inside,
        );
        let color = if self.game.loss(player).is_some() {
            LOST
        } else {
            TEXT
        };
        let font = FontId::proportional(22.0);
        ui.painter()
            .text(life.center(), Align2::CENTER_CENTER, p.life, font, color);

        if response.clicked() {
            self.aim_at(Target::Player(player));
        }
        if !picking {
            self.player_popup(&response, player);
        }
    }

    /// A player's commander, or two of them, wherever they are.
    fn leaders(&self, player: usize) -> Vec<Card> {
        let cards = self.game.cards.iter();
        let mut leaders: Vec<Card> = cards
            .filter(|c| c.commander && c.owner == player)
            .cloned()
            .collect();
        leaders.sort_by_key(|c| c.id); // so they don't trade places when one is played
        leaders.truncate(2);
        leaders
    }

    /// A commander's face on its player's plate. In the command zone it is the card itself, and
    /// it is dark while the card is somewhere else.
    fn portrait(&mut self, ui: &mut Ui, rect: Rect, card: &Card, ring: Color32, picking: bool) {
        let home = card.zone == Zone::Command;
        // Otherwise a click goes to the plate behind it.
        let sense = if home && card.controller == self.me && !picking {
            Sense::click_and_drag()
        } else {
            Sense::hover()
        };
        let response = ui.interact(rect, Id::unique(("portrait", card.id)), sense);
        let radius = rect.width() / 2.0;
        ui.painter().circle_filled(rect.center(), radius, INK);
        if let Some((texture, size)) = self.images.art(&card.info.faces[0]) {
            let square = vec2((size.y / size.x).min(1.0), (size.x / size.y).min(1.0));
            let part = Rect::from_center_size(pos2(0.5, square.y / 2.0), square);
            let tint = if !home || self.dragged.contains(&card.id) {
                Color32::from_gray(70)
            } else {
                Color32::WHITE
            };
            let picture = rect.shrink(1.0);
            ui.painter().add(
                egui::epaint::RectShape::filled(picture, picture.width() / 2.0, tint)
                    .with_texture(texture, part),
            );
        }
        // The corners of the box are outside the circle.
        let pointed = ui.rect_contains_pointer(rect)
            && ui
                .ctx()
                .pointer_latest_pos()
                .is_some_and(|pos| pos.distance(rect.center()) < radius);
        if pointed {
            self.point_at(ui, &card.info, card.side);
        }
        let ring = Stroke::new(3.0, if pointed { TEXT } else { ring });
        ui.painter()
            .circle_stroke(rect.center(), radius - 1.5, ring);
        let tax = 2 * card.casts; // 903.8
        if home && tax > 0 {
            let corner = rect.center() + vec2(0.72, -0.72) * radius;
            badge(ui.painter(), corner, &format!("+{tax}"), 13.0, ACCENT, 40.0);
        }
        if sense == Sense::hover() {
            return;
        }
        if self.plays(&response) {
            self.game.play(card.id);
        }
        if response.dragged_by(egui::PointerButton::Primary) {
            egui::DragAndDrop::set_payload(ui.ctx(), card.id);
        }
        self.card_menu(&response, card);
    }

    /// Why a player lost, or else what they are close to losing to.
    fn note(&self, player: usize) -> (String, Color32) {
        if let Some(reason) = self.game.loss(player) {
            return (format!("Lost: {reason}"), LOST);
        }
        let p = &self.game.players[player];
        let mut parts = vec![format!("Hand {}", self.game.zone(Zone::Hand, player).len())];
        let damage = p.commander_damage.iter().max().copied().unwrap_or(0);
        if damage > 0 {
            parts.push(format!("Commander {damage}/21"));
        }
        if p.poison > 0 {
            parts.push(format!("Poison {}/10", p.poison));
        }
        for (label, n) in [("Energy", p.energy), ("Experience", p.experience)] {
            if n > 0 {
                parts.push(format!("{label} {n}"));
            }
        }
        (parts.join(", "), DIM)
    }

    fn player_popup(&mut self, plate: &Response, player: usize) {
        Popup::from_toggle_button_response(plate)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_width(210.0);
                let names: Vec<String> = self.game.players.iter().map(|p| p.name.clone()).collect();
                let commander = self.game.commander;
                let p = &mut self.game.players[player];
                counter(ui, "Life", &mut p.life);
                counter(ui, "Poison", &mut p.poison);
                counter(ui, "Energy", &mut p.energy);
                counter(ui, "Experience", &mut p.experience);
                for n in [&mut p.poison, &mut p.energy, &mut p.experience] {
                    *n = (*n).max(0);
                }
                if commander {
                    ui.separator();
                    ui.label(egui::RichText::new("Commander Damage From").color(DIM));
                    for (from, damage) in p
                        .commander_damage
                        .iter_mut()
                        .enumerate()
                        .filter(|(from, _)| *from != player)
                    {
                        let before = *damage;
                        counter(ui, &names[from], damage);
                        *damage = (*damage).max(0);
                        p.life -= *damage - before; // commander damage is also ordinary damage (120.3a)
                    }
                }
                if self.local.is_some() && player != self.me {
                    ui.separator();
                    if ui.button("Sit Here").clicked() {
                        self.sit(player);
                        ui.close();
                    }
                }
            });
    }

    /// One player's half of the battlefield. Creatures sit nearest the middle of the table and
    /// lands nearest their player.
    fn field(&mut self, ui: &mut Ui, rect: Rect, player: usize, top: bool) {
        let ground = self.drop_zone(ui, rect, Zone::Battlefield, player);
        self.box_select(ui, &ground);
        self.field_menu(&ground, player);
        // Attached cards are drawn with the one they are on.
        let cards = self.game.zone(Zone::Battlefield, player);
        let (mut back, front): (Vec<_>, Vec<_>) = cards
            .into_iter()
            .filter(|c| c.attached.is_none())
            .partition(Card::behind);
        back.sort_by_key(|c| c.kind() != Kind::Land);
        // Cards stay on the ground of the arena, off the scenery at its sides.
        let ground = Rect::from_x_y_ranges(rect.x_range().intersection(self.floor), rect.y_range());
        let (upper, lower) = ground.split_top_bottom_at_fraction(0.5);
        let rows = if top {
            [(lower, front), (upper, back)]
        } else {
            [(upper, front), (lower, back)]
        };
        for (area, cards) in rows {
            let cards = self.game.piles(cards, self.settings.stack);
            if let Some(card) = self.row(ui, area.shrink2(vec2(6.0, 0.0)), &cards)
                && !self.aim_at(Target::Card(card.id))
            {
                if ui.input(|i| i.modifiers.shift || i.modifiers.command) {
                    match self.selected.iter().position(|id| *id == card.id) {
                        Some(i) => _ = self.selected.remove(i),
                        None => self.selected.push(card.id),
                    }
                } else {
                    self.tap(&self.group(card.id), !card.tapped);
                }
            }
        }
    }

    /// Dragging over empty table selects the cards in the box, and a click selects none.
    fn box_select(&mut self, ui: &Ui, ground: &Response) {
        if ground.clicked() {
            self.selected.clear();
            self.aim = None;
        }
        let Some(pointer) = ui.ctx().pointer_latest_pos() else {
            return;
        };
        if ground.drag_started_by(egui::PointerButton::Primary) {
            self.box_start = ui.input(|i| i.pointer.press_origin());
        }
        let Some(start) = self
            .box_start
            .filter(|_| ground.dragged() || ground.drag_stopped())
        else {
            return;
        };
        let area = Rect::from_two_pos(start, pointer);
        let color = Color32::from_rgb(120, 200, 235);
        ui.painter().rect(
            area,
            2.0,
            color.gamma_multiply(0.12),
            Stroke::new(1.5, color),
            StrokeKind::Inside,
        );
        self.selected = self
            .last_places
            .iter()
            .filter(|(_, rect)| area.intersects(*rect))
            .map(|(id, _)| *id)
            .collect();
        self.selected.retain(|&id| {
            self.game
                .cards
                .iter()
                .any(|c| c.id == id && c.zone == Zone::Battlefield)
        });
        if ground.drag_stopped() {
            self.box_start = None;
        }
    }

    /// Everything attached to a card, and what is attached to that.
    fn attachments(&self, host: usize) -> Vec<Card> {
        let direct: Vec<Card> = self
            .game
            .cards
            .iter()
            .filter(|c| c.attached == Some(host) && c.zone == Zone::Battlefield)
            .cloned()
            .collect();
        direct
            .into_iter()
            .flat_map(|card| std::iter::once(card.clone()).chain(self.attachments(card.id)))
            .collect()
    }

    /// The cards shown in one stack with this one, itself included. `whole` counts those that
    /// are only apart because they are tapped or untapped.
    pub fn pile_of(&self, id: usize, whole: bool) -> Vec<usize> {
        let Some(card) = self.game.cards.iter().find(|c| c.id == id) else {
            return Vec::new();
        };
        let mut cards = self.game.zone(Zone::Battlefield, card.controller);
        if whole {
            cards.iter_mut().for_each(|c| c.tapped = false);
        }
        let piles = self.game.piles(cards, self.settings.stack);
        let ids = piles
            .into_iter()
            .map(|pile| pile.iter().map(|c| c.id).collect::<Vec<_>>());
        ids.into_iter()
            .find(|ids| ids.contains(&id))
            .unwrap_or_default()
    }

    /// Stacks lands and tokens dropped on another, and takes one out that is dropped beside its
    /// stack.
    /// Whether that was all there was to do.
    fn drop_on_stack(&mut self, ids: &[usize], player: usize, pos: Option<Pos2>) -> bool {
        let cards = self.game.zone(Zone::Battlefield, player);
        let mine = |id: usize| cards.iter().find(|c| c.id == id && c.stacks());
        // An Aura or Equipment is dropped on something to attach it.
        if !ids
            .iter()
            .all(|&id| mine(id).is_some_and(|c| !c.attaches()))
        {
            return false;
        }
        let under = |(_, rect): &&(usize, Rect)| pos.is_some_and(|pos| rect.contains(pos));
        let onto = self.last_places.iter().rev().find(under).map(|(id, _)| *id);
        let Some(onto) = onto else {
            if ids.len() == 1 && self.pile_of(ids[0], false).len() > 1 {
                self.game.card_mut(ids[0]).pile = Pile::Alone;
            }
            return false;
        };
        let mut pile = self.pile_of(onto, true);
        if ids.iter().all(|id| pile.contains(id)) {
            return true; // let go where it already was
        }
        let row = |id: usize| mine(id).map(Card::behind);
        if row(onto).is_none() || ids.iter().any(|&id| row(id) != row(onto)) {
            return false;
        }
        pile.retain(|id| !ids.contains(id));
        pile.extend(ids);
        self.game.stack_cards(&pile, self.settings.stack);
        for &id in ids {
            self.game.move_card(id, Zone::Battlefield, player); // to the front
        }
        true
    }

    /// Cards side by side in the middle, shrinking and then overlapping when they run out of
    /// room. Attached cards peek out above, and stacked ones to the left. Returns the clicked card.
    fn row(&mut self, ui: &mut Ui, rect: Rect, piles: &[Vec<Card>]) -> Option<Card> {
        const PEEK: f32 = 0.16;
        // Only a card in a stack of its own can have something attached.
        let fronts: Vec<&Card> = piles.iter().filter_map(|pile| pile.last()).collect();
        let attached: Vec<Vec<Card>> = fronts.iter().map(|c| self.attachments(c.id)).collect();
        // How far each card in a stack is from the next, for a card one high.
        let step = |pile: &[Card]| 0.1_f32.min(0.5 / (pile.len() as f32 - 1.0).max(1.0));
        let extra = |pile: &[Card]| step(pile) * (pile.len() as f32 - 1.0);
        let most = attached.iter().map(Vec::len).max().unwrap_or(0) as f32;
        let full = (rect.height() - 8.0) / (1.0 + PEEK * most);
        let units: f32 = fronts
            .iter()
            .map(|c| if c.tapped { 1.0 } else { CARD_RATIO })
            .chain(piles.iter().map(|pile| extra(pile)))
            .sum();
        let gap = 6.0;
        let height = ((rect.width() - gap * piles.len() as f32) / units.max(0.1))
            .clamp(full.min(92.0), full);
        let width = |c: &Card| {
            if c.tapped {
                height
            } else {
                height * CARD_RATIO
            }
        };
        let whole = |pile: &[Card]| width(&pile[0]) + extra(pile) * height;
        let total: f32 = piles.iter().map(|pile| whole(pile) + gap).sum::<f32>() - gap;
        let widest = piles.iter().map(|pile| whole(pile)).fold(0.0, f32::max);
        let squeeze = ((rect.width() - widest) / (total - widest).max(1.0)).clamp(0.0, 1.0);
        let mut x = rect.center().x - total.min(rect.width()) / 2.0;
        let mut clicked = None;
        for ((pile, card), attached) in piles.iter().zip(fronts).zip(attached) {
            let size = |c: &Card| {
                vec2(
                    width(c),
                    if c.tapped {
                        height * CARD_RATIO
                    } else {
                        height
                    },
                )
            };
            let middle = pos2(
                x + extra(pile) * height + width(card) / 2.0,
                rect.center().y + PEEK * height * most / 2.0,
            );
            let spot = Rect::from_center_size(middle, size(card));
            for (i, other) in attached.iter().enumerate().rev() {
                let top = spot.top() - PEEK * height * (i + 1) as f32;
                let place =
                    Rect::from_min_size(pos2(middle.x - width(other) / 2.0, top), size(other));
                if self.card(ui, place, other, other.face_down).clicked() {
                    clicked = Some(other.clone());
                }
            }
            for (i, card) in pile.iter().enumerate() {
                let back = (pile.len() - 1 - i) as f32 * step(pile) * height;
                let place = spot.translate(vec2(-back, 0.0));
                if self.card(ui, place, card, card.face_down).clicked() {
                    clicked = Some(card.clone());
                }
            }
            if pile.len() > 1 {
                let size = (height * 0.12).clamp(12.0, 24.0);
                // The card's own top right corner, away from its name and numbers.
                let corner = if card.tapped {
                    spot.right_bottom() - vec2(size * 0.9, size * 0.9)
                } else {
                    spot.right_top() + vec2(-size * 0.9, size * 0.9)
                };
                badge(
                    ui.painter(),
                    corner,
                    &pile.len().to_string(),
                    size,
                    ACCENT,
                    height,
                );
            }
            x += (whole(pile) + gap) * squeeze;
        }
        clicked
    }

    /// Library, graveyard or exile, with its number of cards.
    fn pile(&mut self, ui: &mut Ui, rect: Rect, zone: Zone, player: usize) {
        let base = self.drop_zone(ui, rect, zone, player);
        let mut response = base.clone();
        let cards = self.game.zone(zone, player);
        let label = format!("{zone:?} {}", cards.len());
        let height = (rect.height() - 24.0).min((rect.width() - 12.0) / CARD_RATIO);
        let spot = Rect::from_center_size(
            rect.center() - vec2(0.0, 8.0),
            vec2(height * CARD_RATIO, height),
        );
        self.zones.push(spot);
        // An arena has a bed cut into a slab here.
        if self.settings.scene == 0 {
            ui.painter().rect(
                spot,
                5.0,
                Color32::from_black_alpha(80),
                Stroke::new(1.0, LINE.gamma_multiply(0.7)),
                StrokeKind::Inside,
            );
        }
        let size = if rect.width() < 70.0 { 9.5 } else { 11.5 };
        let galley = ui
            .painter()
            .layout_no_wrap(label, FontId::proportional(size), TEXT);
        let middle = pos2(rect.center().x, spot.bottom() + 9.0);
        let words = Rect::from_center_size(middle, galley.size());
        // Scenery can be as bright as the words.
        ui.painter().rect_filled(
            words.expand2(vec2(5.0, 0.0)),
            words.height() / 2.0,
            Color32::from_black_alpha(130),
        );
        ui.painter().galley(words.min, galley, TEXT);
        if let Some(top) = cards.last() {
            response = self.card(ui, spot, top, zone == Zone::Library);
        }
        if zone != Zone::Library {
            if response.clicked() && !cards.is_empty() {
                self.browse = Some(Browse {
                    zone,
                    player,
                    only: None,
                    filter: String::new(),
                });
            }
            self.pile_menu(&base, zone, player);
        } else {
            if response.clicked() && player == self.me {
                self.game.draw(player);
            }
            self.library_menu(&response, player);
            if cards.len() > 1 {
                self.riffle(ui, spot, player);
            }
        }
    }

    /// Splits a library that was just shuffled into halves, which fall back together, twice.
    fn riffle(&mut self, ui: &Ui, spot: Rect, player: usize) {
        const CARDS: usize = 12;
        let now = ui.input(|i| i.time);
        let count = self.game.players[player].shuffles;
        let (shown, start) = &mut self.shuffled[player];
        // Undo takes a shuffle back, which isn't one to show.
        if count > *shown {
            *start = now;
        }
        *shown = count;
        let length = f64::from(self.settings.seconds()) * 6.0;
        let done = (now - *start) / length;
        if count == 0 || length == 0.0 || done >= 1.0 {
            return;
        }
        ui.ctx().request_repaint();
        let half = (done * 2.0).fract() as f32;
        // Both halves stay on the screen, also for a library at its edge.
        let apart = spot.width() * 0.36;
        let inward = (apart * 1.4 - (spot.left() - ui.max_rect().left())).max(0.0);
        for i in 0..CARDS {
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            // Out together, then back one after the other.
            let out = (half / 0.3).min(1.0);
            let back = ((half - 0.4) * 2.6 - i as f32 * 0.05).clamp(0.0, 1.0);
            let away = (out - back).clamp(0.0, 1.0);
            let away = away * away * (3.0 - 2.0 * away);
            let place = vec2(side * apart + inward, -spot.height() * 0.06) * away;
            let lift = vec2(0.0, -(i as f32) * 0.6);
            self.printer.paint_back(
                ui.painter(),
                spot.translate(place + lift),
                side * 0.16 * away,
            );
        }
    }

    /// Your hand, half behind the bar. The card under the pointer comes up to be read.
    fn hand(&mut self, ui: &mut Ui, rect: Rect) {
        self.drop_zone(ui, rect, Zone::Hand, self.me);
        let cards = self.game.zone(Zone::Hand, self.me);
        let width = (rect.height() * 1.2 * CARD_RATIO).max(96.0);
        let spot = |i| {
            fan(
                pos2(rect.center().x, rect.top() + 12.0),
                cards.len(),
                width,
                rect.width() - 20.0,
                i,
            )
        };
        let raised_size = vec2(width, width / CARD_RATIO) * self.settings.raise();
        let raise = |i: usize| {
            let x = spot(i).0.center().x.clamp(
                rect.left() + raised_size.x / 2.0,
                rect.right() - raised_size.x / 2.0,
            );
            Rect::from_min_size(
                pos2(
                    x - raised_size.x / 2.0,
                    rect.bottom() - RISE - raised_size.y, // clear of your portrait
                ),
                raised_size,
            )
        };
        let dragging = egui::DragAndDrop::has_payload_of_type::<usize>(ui.ctx());
        let pointer = ui.ctx().pointer_latest_pos();
        // With the button down the card stays up, or a quick drag would lose it.
        let busy = ui.input(|i| i.pointer.any_down()) || Popup::is_any_open(ui.ctx());
        if !dragging && !busy {
            let raised = self
                .raised
                .and_then(|id| cards.iter().position(|c| c.id == id));
            // Along the hand itself, moving sideways picks the next card. Above it, the card that
            // is up stays up, so its keywords can be pointed at.
            let next = pointer.and_then(|p| {
                if self.last_plates.iter().any(|(_, plate)| plate.contains(p)) {
                    None
                } else if ui.rect_contains_pointer(rect) {
                    (0..cards.len())
                        .rev()
                        .find(|&i| spot(i).0.x_range().contains(p.x) && p.y > spot(i).0.top())
                } else {
                    raised.filter(|&i| ui.rect_contains_pointer(raise(i)))
                }
            });
            self.raised = next.map(|i| cards[i].id);
        }
        let painter = ui.painter_at(Rect::from_min_max(
            pos2(rect.left(), ui.max_rect().top()),
            rect.max,
        ));
        for (i, card) in cards.iter().enumerate() {
            if self.raised == Some(card.id) {
                continue;
            }
            let (place, lean) = spot(i);
            self.paint_card(&painter, place, lean, card, false, self.settings.seconds());
        }
        if let Some(i) = cards.iter().position(|c| Some(c.id) == self.raised) {
            let response = self.card(
                ui,
                if dragging { spot(i).0 } else { raise(i) },
                &cards[i],
                false,
            );
            if self.plays(&response) {
                self.game.play(cards[i].id);
            }
        }
    }

    /// Your life, whose turn it is, and the phases. Clicking a later phase goes there.
    fn bar(&mut self, ui: &mut Ui, rect: Rect) {
        ui.painter().rect_filled(
            rect,
            egui::CornerRadius {
                nw: 10,
                ne: 10,
                sw: 0,
                se: 0,
            },
            Color32::from_rgb(18, 24, 23),
        );
        let mine = self.game.active == self.me;
        let whose = if mine {
            "Your Turn".into()
        } else {
            format!("{}'s Turn", self.game.players[self.game.active].name)
        };
        let limit = match LIMITS[self.game.rules.limit] {
            "Off" => String::new(),
            limit => format!(" of {limit}"),
        };
        let when = format!(
            "Turn {}{limit}, {}",
            self.game.turn, STEPS[self.game.step].1
        );
        let half = rect.width() / 2.0;
        let left = rect.min + vec2(14.0, 4.0);
        let color = if mine { ACCENT } else { TEXT };
        line(ui.painter(), left, half * 0.5, &whose, 17.0, color);
        let below = left + vec2(0.0, 21.0);
        line(ui.painter(), below, half * 0.5, &when, 12.5, DIM);

        let middle = pos2(rect.center().x, rect.bottom() - 8.0 - FACE / 2.0);
        self.step_buttons(ui, rect.with_min_x(middle.x + FACE * 0.75 + 8.0));
        let strip = Rect::from_min_max(
            pos2(rect.left() + half * 0.55, rect.top()),
            pos2(middle.x, rect.bottom()),
        );
        self.plate(ui, strip, middle, FACE, self.me);
    }

    /// An icon for each step, which goes there when it is clicked.
    fn step_buttons(&mut self, ui: &mut Ui, rect: Rect) {
        let now = self.game.step;
        let each = ((rect.width() - 8.0) / STEPS.len() as f32).min(40.0);
        let left = rect.right() - 8.0 - each * STEPS.len() as f32;
        for (i, (_, name)) in STEPS.iter().enumerate() {
            let spot = Rect::from_center_size(
                pos2(left + each * (i as f32 + 0.5), rect.center().y),
                vec2(each - 2.0, 34.0),
            );
            let ready = i > now;
            let sense = if ready {
                Sense::click()
            } else {
                Sense::hover()
            };
            let response = ui.interact(spot, Id::unique(("step", i)), sense);
            let (fill, tint) = if i == now {
                (ACCENT, INK)
            } else if ready && response.hovered() {
                (MAT, TEXT)
            } else {
                (Color32::TRANSPARENT, if ready { TEXT } else { LINE })
            };
            ui.painter().rect_filled(spot, 6.0, fill);
            let icon = Rect::from_center_size(spot.center(), Vec2::splat((each - 6.0).min(24.0)));
            let all = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            if let Some(texture) = self.step_icons.get(i) {
                ui.painter().image(texture.id(), icon, all, tint);
            }
            let name = if *name == "Begin" {
                "Begin Combat"
            } else {
                name
            };
            if response.on_hover_text(name).clicked() {
                self.game.advance_to(i);
            }
        }
    }

    /// The tools, and the two buttons that move the game on.
    fn corner(&mut self, ui: &mut Ui, rect: Rect) {
        let (above, buttons) = rect.split_top_bottom_at_y(rect.bottom() - 92.0);
        let tools = Rect::from_min_max(above.min + vec2(8.0, 4.0), above.max - vec2(6.0, 0.0));
        ui.scope_builder(UiBuilder::new().max_rect(tools), |ui| self.toolbox(ui));

        let buttons = buttons.shrink(8.0);
        let (first, second) = buttons.split_top_bottom_at_y(buttons.top() + 44.0);
        let step = self.game.step;
        let label = match STEPS.get(step + 1) {
            Some((_, "Begin")) => "Go To Combat".into(),
            Some((_, next)) => format!("Go To {next}"),
            None => "Next Turn".into(),
        };
        let main = egui::Button::new(egui::RichText::new(label).size(16.0).strong().color(INK))
            .fill(ACCENT)
            .truncate();
        if ui
            .put(first, main)
            .on_hover_text(self.settings.keys[0].name())
            .clicked()
        {
            self.game.next_step();
        }
        let end = egui::Button::new(egui::RichText::new("End Turn").color(TEXT)).fill(MAT);
        if ui.put(second.with_min_y(second.top() + 5.0), end).clicked() {
            self.game.advance_to(0);
        }
    }

    /// Whether this click plays the card.
    fn plays(&self, response: &Response) -> bool {
        if self.settings.single_click() {
            response.clicked()
        } else {
            response.double_clicked()
        }
    }

    fn toolbox(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing = vec2(6.0, 5.0);
        let size = vec2(84.0, 25.0);
        let [_, draw, untap, token] = self.settings.keys.map(|key| key.name());
        ui.columns(2, |columns| {
            let [left, right] = columns else { return };
            left.spacing_mut().interact_size = size;
            let button = |ui: &mut Ui, label: &str, key: &str| {
                ui.add_sized(size, egui::Button::new(label))
                    .on_hover_text(key)
                    .clicked()
            };
            if button(left, "Token", token) {
                self.tokens = Some(String::new());
            }
            if button(left, "Untap All", untap) {
                self.game.untap_all(self.me);
            }
            if button(left, "Draw", draw) {
                self.game.draw(self.me);
            }
            right.vertical_centered_justified(|ui| {
                ui.spacing_mut().interact_size = size;
                self.roll_menu(ui);
            });
            if button(right, "Mulligan", "Shuffle your hand away and draw seven") {
                self.game.mulligan(self.me);
            }
            right.add_enabled_ui(self.game.rules.undo && !self.history.is_empty(), |ui| {
                if button(ui, "Undo", "Ctrl+Z") {
                    self.undo();
                }
            });
        });
    }

    fn game_log(&mut self, ui: &mut Ui) {
        ui.add_space(4.0);
        ui.label(egui::RichText::new("Game Log").strong().size(15.0));
        let mut pointed = None;
        egui::ScrollArea::vertical()
            .id_salt("log")
            .auto_shrink(false)
            .stick_to_bottom(true)
            .show(ui, |ui| {
                let mut last = None;
                for event in &self.game.log {
                    let phase = STEPS[event.step].0;
                    if last != Some((event.turn, phase)) {
                        last = Some((event.turn, phase));
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(format!("Turn {}, {phase}", event.turn))
                                .color(DIM)
                                .size(11.5),
                        );
                    }
                    let (before, after) = event.text.split_once("{}").unwrap_or((&event.text, ""));
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.label(format!("{} {before}", self.game.players[event.player].name));
                        if let Some(card) = &event.card {
                            let name = egui::RichText::new(&card.name).color(ACCENT);
                            if ui.label(name).hovered() {
                                pointed = Some(Arc::clone(card));
                            }
                        }
                        ui.label(after);
                    });
                }
            });
        if let Some(card) = pointed {
            self.point_at(ui, &card, 0);
        }
    }
}

fn counter(ui: &mut Ui, label: &str, value: &mut i32) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            *value += i32::from(ui.button(" + ").clicked());
            ui.add_sized(
                [34.0, 20.0],
                egui::Label::new(egui::RichText::new(value.to_string()).strong().size(17.0)),
            );
            *value -= i32::from(ui.button(" − ").clicked());
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_on_the_table_overlaps() {
        for size in [
            vec2(1020.0, 800.0),
            vec2(1140.0, 900.0),
            vec2(3040.0, 1390.0),
        ] {
            let area = Rect::from_min_size(Pos2::ZERO, size);
            for opponents in 1..=3 {
                let s = spots(area, opponents, 100.0);
                assert_eq!(s.opponents.len(), opponents);
                let all: Vec<Rect> = s
                    .opponents
                    .into_iter()
                    .chain([s.field, s.piles, s.corner, s.hand, s.bar])
                    .collect();
                for (i, a) in all.iter().enumerate() {
                    assert!(
                        area.expand(0.1).contains_rect(*a) && a.width() > 0.0 && a.height() > 0.0
                    );
                    assert!(
                        all[i + 1..]
                            .iter()
                            .all(|b| !a.shrink(0.1).intersects(b.shrink(0.1)))
                    );
                }
            }
        }
    }

    #[test]
    fn a_hand_of_any_size_stays_in_its_room() {
        for count in [1, 2, 7, 30] {
            let spots: Vec<_> = (0..count)
                .map(|i| fan(pos2(500.0, 0.0), count, 120.0, 800.0, i))
                .collect();
            assert!(spots[0].0.left() >= 99.9 && spots[count - 1].0.right() <= 900.1);
            assert!((spots[0].1 + spots[count - 1].1).abs() < 1e-5); // both ends lean equally
        }
    }
}
