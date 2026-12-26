//! The deck builder: every card on the left, the deck on the right.

use super::*;
use crate::decks::Section;

const TYPES: [&str; 12] = [
    "Any Type",
    "Creature",
    "Planeswalker",
    "Instant",
    "Sorcery",
    "Artifact",
    "Enchantment",
    "Land",
    "Battle",
    "Legendary",
    "Token",
    "Extra",
];

#[derive(Clone, PartialEq, Default)]
struct Query {
    text: String,
    /// Shows cards that fit inside these colors, as a Commander deck needs. "C" is colorless.
    colors: String,
    kind: usize,
    /// 7 means 7 or more.
    mana_value: Option<u32>,
}

impl Query {
    fn matches(&self, card: &CardInfo) -> bool {
        let is = |kind| card.faces.iter().any(|f| f.type_line.contains(kind));
        let kind = match TYPES[self.kind] {
            "Any Type" => true,
            "Token" => !card.playable() && is("Token"),
            // Emblems, dungeons, planes, schemes and so on.
            "Extra" => !card.playable() && !is("Token"),
            kind => card.playable() && is(kind),
        };
        kind && (self.colors.is_empty()
            || card.color_identity.chars().all(|c| self.colors.contains(c)))
            && self.mana_value.is_none_or(|v| {
                if v == 7 {
                    card.mana_value >= 7.0
                } else {
                    card.mana_value == f64::from(v)
                }
            })
            && cards::fold(&self.text)
                .split_whitespace()
                .all(|word| card.search.contains(word))
    }

    /// Matching cards by name, with matches in the name itself first and joke cards last.
    fn run(&self, library: &Library) -> Vec<Arc<CardInfo>> {
        let mut found: Vec<_> = library
            .cards
            .iter()
            .filter(|c| self.matches(c))
            .cloned()
            .collect();
        let text = cards::fold(self.text.trim());
        found.sort_by_cached_key(|c| {
            let name = cards::fold(&c.name);
            (
                !name.starts_with(&text),
                !name.contains(&text),
                !c.commander_legal,
            )
        });
        found
    }
}

#[derive(Default)]
pub struct State {
    pub current: usize,
    query: Query,
    /// The query `found` answers, so searching only happens when something changed.
    answered: Option<Query>,
    found: Vec<Arc<CardInfo>>,
    /// The deck's name while it is being typed.
    rename: Option<String>,
    /// The pasted list, while the import window is open.
    import: Option<String>,
    /// Until when the import and export button shows that the list was copied.
    copied: f64,
    error: Option<String>,
}

impl State {
    /// For when the cards have changed.
    pub fn search_again(&mut self) {
        self.answered = None;
    }
}

impl App {
    pub fn deck_builder(&mut self, ui: &mut Ui) {
        let window = ui.max_rect().width();
        egui::Panel::left("details")
            .exact_size((window * 0.22).clamp(290.0, 460.0))
            .show(ui, |ui| self.details(ui));
        egui::Panel::right("deck")
            .exact_size((window * 0.2).clamp(310.0, 400.0))
            .show(ui, |ui| self.deck_panel(ui));
        egui::CentralPanel::default().show(ui, |ui| {
            self.search_bar(ui);
            self.card_grid(ui);
        });
        self.import_window(ui.ctx());
    }

    fn search_bar(&mut self, ui: &mut Ui) {
        let query = &mut self.builder.query;
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut query.text)
                    .hint_text("Search")
                    .desired_width(170.0),
            );
            for color in "WUBRGC".chars() {
                let on = query.colors.contains(color);
                let (rect, response) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
                if on {
                    ui.painter().circle_filled(rect.center(), 12.0, ACCENT);
                }
                paint_mana(
                    ui.painter(),
                    rect.center() + vec2(9.0, -9.0),
                    &format!("{{{color}}}"),
                    18.0,
                );
                if response.clicked() {
                    query.colors.retain(|c| c != color);
                    if !on {
                        query.colors.push(color);
                    }
                }
            }
            egui::ComboBox::from_id_salt("type")
                .selected_text(TYPES[query.kind])
                .height(400.0)
                .show_ui(ui, |ui| {
                    for (i, name) in TYPES.iter().enumerate() {
                        ui.selectable_value(&mut query.kind, i, *name);
                    }
                });
            let label = |v: Option<u32>| match v {
                None => "Any Cost".to_string(),
                Some(7) => "Cost 7+".to_string(),
                Some(v) => format!("Cost {v}"),
            };
            egui::ComboBox::from_id_salt("cost")
                .selected_text(label(query.mana_value))
                .height(400.0)
                .show_ui(ui, |ui| {
                    for value in std::iter::once(None).chain((0..=7).map(Some)) {
                        ui.selectable_value(&mut query.mana_value, value, label(value));
                    }
                });
            let count = self.builder.found.len();
            ui.label(
                egui::RichText::new(format!("{count} Card{}", if count == 1 { "" } else { "s" }))
                    .color(DIM),
            );
        });
        ui.add_space(4.0);
    }

    fn card_grid(&mut self, ui: &mut Ui) {
        let mut scroll = egui::ScrollArea::vertical()
            .id_salt("grid")
            .auto_shrink(false);
        if self.builder.answered.as_ref() != Some(&self.builder.query) {
            self.builder.found = self.builder.query.run(&self.library);
            self.builder.answered = Some(self.builder.query.clone());
            scroll = scroll.vertical_scroll_offset(0.0);
        }
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        let room = ui.available_width() - 12.0;
        // Wide enough to read the text on the cards.
        let smallest = (ui.ctx().content_rect().width() * 0.142).clamp(190.0, 330.0);
        let columns = (room / (smallest + 8.0)).floor().max(1.0);
        let width = room / columns - 8.0;
        let size = vec2(width, width / CARD_RATIO);
        let columns = columns as usize;
        let rows = self.builder.found.len().div_ceil(columns);
        scroll.show_rows(ui, size.y, rows, |ui, range| {
            for row in range {
                ui.horizontal(|ui| {
                    for i in row * columns..((row + 1) * columns).min(self.builder.found.len()) {
                        let card = Arc::clone(&self.builder.found[i]);
                        self.grid_card(ui, size, &card);
                    }
                });
            }
        });
    }

    fn grid_card(&mut self, ui: &mut Ui, size: egui::Vec2, card: &Arc<CardInfo>) {
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        let keyword = self.paint_face(&ui.painter_at(rect), rect, card, 0, 0.0);
        let response = explain(response, keyword);
        if response.hovered() {
            self.point_at(ui, card, 0);
            ui.painter()
                .rect_stroke(rect, 5.0, Stroke::new(2.0, TEXT), StrokeKind::Outside);
        }
        let count = self
            .decks
            .get(self.builder.current)
            .map_or(0, |d| d.count(card));
        if count > 0 {
            let badge = rect.center();
            ui.painter()
                .circle(badge, 17.0, INK, Stroke::new(2.0, ACCENT));
            ui.painter().text(
                badge,
                Align2::CENTER_CENTER,
                count,
                FontId::proportional(18.0),
                ACCENT,
            );
        }
        if !card.playable() || self.decks.is_empty() {
            return;
        }
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        let mut add = response.clicked().then_some(Section::Main);
        response.context_menu(|ui| {
            for (label, section) in [
                ("Add To Deck", Section::Main),
                ("Set As Commander", Section::Commander),
                ("Add To Sideboard", Section::Sideboard),
            ] {
                if ui.button(label).clicked() {
                    add = Some(section);
                }
            }
        });
        if let Some(section) = add {
            self.decks[self.builder.current].add(card, section, 1);
            self.save_deck();
        }
    }

    fn save_deck(&mut self) {
        let result = decks::save(&self.deck_folder, &self.decks[self.builder.current]);
        self.builder.error = result.err().map(|e| format!("Couldn't save the deck: {e}"));
    }

    /// A name no other deck uses, ignoring case because Windows file names do.
    fn free_name(&self, wanted: &str) -> String {
        let taken = |name: &str| {
            self.decks
                .iter()
                .any(|d| d.name.to_lowercase() == name.to_lowercase())
        };
        let wanted = decks::clean_name(wanted);
        let numbered = (2..).map(|n| format!("{wanted} {n}"));
        std::iter::once(wanted.clone())
            .chain(numbered)
            .find(|name| !taken(name))
            .expect("numbers don't run out")
    }

    fn add_deck(&mut self, deck: Deck) {
        self.decks.push(deck);
        self.builder.current = self.decks.len() - 1;
        self.save_deck();
    }

    fn deck_panel(&mut self, ui: &mut Ui) {
        ui.add_space(6.0);
        let mut delete = false;
        ui.horizontal(|ui| {
            let selected = self.decks.get(self.builder.current).map_or("", |d| &d.name);
            egui::ComboBox::from_id_salt("decks")
                .width(140.0)
                .selected_text(selected)
                .show_ui(ui, |ui| {
                    for (i, deck) in self.decks.iter().enumerate() {
                        ui.selectable_value(&mut self.builder.current, i, &deck.name);
                    }
                });
            if ui.button("➕").on_hover_text("New Deck").clicked() {
                self.add_deck(Deck {
                    name: self.free_name("New Deck"),
                    ..Default::default()
                });
            }
            // A check mark for a moment, to show that the list was copied.
            let now = ui.input(|i| i.time);
            let done = now < self.builder.copied;
            if done {
                let left = (self.builder.copied - now) as f32;
                ui.ctx().request_repaint_after_secs(left + 0.05);
            }
            let deck = self.decks.get(self.builder.current);
            let menu = ui.menu_button(if done { "✔" } else { "⬍" }, |ui| {
                if ui.button("Import").clicked() {
                    self.builder.import = Some(String::new());
                }
                let export = ui.add_enabled(deck.is_some(), egui::Button::new("Export"));
                if let Some(deck) = deck.filter(|_| export.clicked()) {
                    ui.ctx().copy_text(deck.to_text());
                    self.builder.copied = now + 1.5;
                }
            });
            menu.response.on_hover_text("Import Or Export");
            if let Some(deck) = deck {
                ui.menu_button("🗑", |ui| {
                    delete = ui.button(format!("Delete {}", deck.name)).clicked()
                });
            }
        });
        if let Some(error) = &self.builder.error {
            ui.label(egui::RichText::new(error).color(LOST));
        }
        if delete {
            match decks::delete(&self.deck_folder, &self.decks[self.builder.current].name) {
                Ok(()) => {
                    self.decks.remove(self.builder.current);
                    self.builder.current = 0;
                }
                Err(e) => self.builder.error = Some(format!("Couldn't delete the deck: {e}")),
            }
        }
        if self.builder.current < self.decks.len() {
            self.deck_name(ui);
            self.deck_list(ui);
        }
    }

    fn deck_name(&mut self, ui: &mut Ui) {
        let mut name = self
            .builder
            .rename
            .take()
            .unwrap_or_else(|| self.decks[self.builder.current].name.clone());
        let id = Id::unique(("deck name", self.builder.current));
        let edit = ui.add(
            egui::TextEdit::singleline(&mut name)
                .id(id)
                .desired_width(f32::INFINITY),
        );
        if edit.has_focus() {
            self.builder.rename = Some(name);
        } else if edit.lost_focus() {
            let old = self.decks[self.builder.current].name.clone();
            let same_file = decks::clean_name(&name).to_lowercase() == old.to_lowercase();
            if !name.trim().is_empty() && !same_file {
                self.decks[self.builder.current].name = self.free_name(&name);
                self.save_deck();
                // Only drop the old file once the new one is safely written.
                if self.builder.error.is_none()
                    && let Err(e) = decks::delete(&self.deck_folder, &old)
                {
                    self.builder.error = Some(format!("Couldn't remove the old file: {e}"));
                }
            }
        }
    }

    fn deck_list(&mut self, ui: &mut Ui) {
        let deck = &mut self.decks[self.builder.current];
        ui.label(egui::RichText::new(format!("{} Cards", deck.size())).strong());
        for problem in deck.problems().iter().take(5) {
            ui.label(egui::RichText::new(problem).color(LOST).size(12.0));
        }
        let mut changed = false;
        let mut preview = None;
        egui::ScrollArea::vertical()
            .id_salt("list")
            .auto_shrink(false)
            .show(ui, |ui| {
                let mut forget = None;
                for (i, (_, text)) in deck.unknown.iter().enumerate() {
                    ui.horizontal(|ui| {
                        if ui.small_button("✖").on_hover_text("Remove").clicked() {
                            forget = Some(i);
                        }
                        ui.label(egui::RichText::new(format!("Not found: {text}")).color(LOST));
                    });
                }
                if let Some(i) = forget {
                    deck.unknown.remove(i);
                    changed = true;
                }
                const KINDS: [(&str, Kind); 8] = [
                    ("Creatures", Kind::Creature),
                    ("Planeswalkers", Kind::Planeswalker),
                    ("Battles", Kind::Battle),
                    ("Instants", Kind::Instant),
                    ("Sorceries", Kind::Sorcery),
                    ("Artifacts", Kind::Artifact),
                    ("Enchantments", Kind::Enchantment),
                    ("Lands", Kind::Land),
                ];
                let groups = std::iter::once(("Commander", Section::Commander, None))
                    .chain(KINDS.map(|(label, kind)| (label, Section::Main, Some(kind))))
                    .chain(std::iter::once(("Sideboard", Section::Sideboard, None)));
                for (label, section, kind) in groups {
                    let belongs = |e: &decks::Entry| {
                        e.section == section && kind.is_none_or(|k| e.card.faces[0].kind() == k)
                    };
                    let mut rows: Vec<usize> = (0..deck.entries.len())
                        .filter(|&i| belongs(&deck.entries[i]))
                        .collect();
                    if rows.is_empty() {
                        continue;
                    }
                    rows.sort_by(|&a, &b| {
                        let (a, b) = (&deck.entries[a].card, &deck.entries[b].card);
                        a.mana_value
                            .total_cmp(&b.mana_value)
                            .then_with(|| a.name.cmp(&b.name))
                    });
                    let total: u32 = rows.iter().map(|&i| deck.entries[i].count).sum();
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(format!("{label} {total}")).color(DIM));
                    for i in rows {
                        let entry = &mut deck.entries[i];
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            if ui.small_button("−").on_hover_text("Remove 1").clicked() {
                                entry.count -= 1;
                                changed = true;
                            }
                            if ui.small_button("+").on_hover_text("Add 1").clicked() {
                                entry.count += 1;
                                changed = true;
                            }
                            let (rect, row) = ui.allocate_exact_size(
                                vec2(ui.available_width() - 8.0, 20.0),
                                Sense::click(),
                            );
                            if row.hovered() {
                                preview = Some(Arc::clone(&entry.card));
                                ui.painter().rect_filled(rect, 3.0, MAT);
                            }
                            let mana = paint_mana(
                                ui.painter(),
                                rect.right_top() + vec2(-2.0, 2.0),
                                &entry.card.faces[0].mana_cost,
                                16.0,
                            );
                            let name = format!("{}  {}", entry.count, entry.card.name);
                            line(
                                ui.painter(),
                                rect.min + vec2(4.0, 2.0),
                                rect.width() - mana - 10.0,
                                &name,
                                14.0,
                                TEXT,
                            );
                            row.context_menu(|ui| {
                                for (label, to) in [
                                    ("Move To Deck", Section::Main),
                                    ("Set As Commander", Section::Commander),
                                    ("Move To Sideboard", Section::Sideboard),
                                ] {
                                    if to != entry.section && ui.button(label).clicked() {
                                        entry.section = to;
                                        changed = true;
                                    }
                                }
                            });
                        });
                    }
                }
            });
        if changed {
            deck.entries.retain(|e| e.count > 0);
            self.save_deck();
        }
        if let Some(card) = preview {
            self.point_at(ui, &card, 0);
        }
    }

    fn import_window(&mut self, ctx: &egui::Context) {
        let Some(mut text) = self.builder.import.take() else {
            return;
        };
        let (mut open, mut import) = (true, false);
        let mut deck = Deck::parse("", &text, &self.library);
        egui::Window::new("Import Deck")
            .open(&mut open)
            .collapsible(false)
            .default_size([420.0, 520.0])
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(400.0)
                    .show(ui, |ui| {
                        let hint =
                            "[Commander]\n1 Krenko, Mob Boss\n\n[Main]\n1 Sol Ring\n30 Mountain";
                        ui.add(
                            egui::TextEdit::multiline(&mut text)
                                .hint_text(hint)
                                .desired_rows(20)
                                .desired_width(f32::INFINITY),
                        );
                    });
                let ready = !text.trim().is_empty();
                if ready {
                    let commander = deck.commander().unwrap_or("None");
                    ui.label(format!("Commander: {commander}"));
                    ui.label(format!("{} Cards", deck.size()));
                    for (_, line) in deck.unknown.iter().take(5) {
                        let text = egui::RichText::new(format!("Not found: {line}")).color(LOST);
                        ui.add(egui::Label::new(text).truncate());
                    }
                    if deck.unknown.len() > 5 {
                        let more = format!("And {} more", deck.unknown.len() - 5);
                        ui.label(egui::RichText::new(more).color(LOST));
                    }
                }
                import = ui.add_enabled(ready, egui::Button::new("Import")).clicked();
            });
        if import {
            deck.name = self.free_name(deck.commander().unwrap_or("Imported Deck"));
            self.builder.rename = None; // a name being typed belongs to the deck before
            self.add_deck(deck);
        } else if open {
            self.builder.import = Some(text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::sample;

    #[test]
    fn search_filters_and_puts_name_matches_first() {
        let library = Library::new(vec![
            sample("Angel of Mercy", "Creature — Angel", "W"),
            sample("Bear Cub", "Creature — Bear", "G"),
            sample("Aardvark", "Creature — Bear", "G"),
            sample("Fire // Ice", "Instant", "UR"),
            sample("Mox", "Artifact", ""),
        ]);
        let names = |query: Query| {
            query
                .run(&library)
                .iter()
                .map(|c| c.name.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            names(Query {
                text: "bear".into(),
                ..Default::default()
            }),
            ["Bear Cub", "Aardvark"]
        );
        assert_eq!(
            names(Query {
                colors: "U".into(),
                ..Default::default()
            }),
            ["Mox"]
        );
        assert_eq!(
            names(Query {
                colors: "UR".into(),
                kind: 3,
                ..Default::default()
            }),
            ["Fire // Ice"]
        );
    }

    #[test]
    fn tokens_and_extras_show_until_another_type_is_chosen() {
        let mut token = sample("Bear", "Token Creature — Bear", "G");
        token.layout = "token".into();
        let mut emblem = sample("Bear Emblem", "Emblem — Bear", "");
        emblem.layout = "emblem".into();
        let cub = sample("Bear Cub", "Creature — Bear", "G");
        let library = Library::new(vec![cub, token, emblem]);
        let names = |kind: &str| {
            let kind = TYPES.iter().position(|name| *name == kind).unwrap();
            let query = Query {
                kind,
                ..Default::default()
            };
            let found = query.run(&library);
            found.iter().map(|c| c.name.clone()).collect::<Vec<_>>()
        };
        assert_eq!(names("Any Type").len(), 3);
        assert_eq!(names("Creature"), ["Bear Cub"]);
        assert_eq!(names("Token"), ["Bear"]);
        assert_eq!(names("Extra"), ["Bear Emblem"]);
    }
}
