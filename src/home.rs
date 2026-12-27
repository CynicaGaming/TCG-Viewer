//! The main menu, which is where the app starts.

use eframe::egui::{
    self, Align2, Color32, FontFamily, FontId, Mesh, Pos2, Rect, Response, RichText, Stroke, Ui,
    UiBuilder, epaint, pos2, vec2,
};

use crate::{
    ACCENT, App, CARD_RATIO, DIM, NAME, TEXT, View, decks, decks::Deck, drawn, scryfall::State,
    update::Step,
};

/// A choice in the menu.
pub fn choice(ui: &mut Ui, label: &str, ready: bool) -> bool {
    marked(ui, label, ready, false)
}

/// Has a brass diamond when it is chosen, or while the pointer or the keyboard is on it.
pub fn marked(ui: &mut Ui, label: &str, ready: bool, chosen: bool) -> bool {
    let id = ui.next_auto_id();
    let lit = chosen
        || ui
            .ctx()
            .read_response(id)
            .is_some_and(|last: Response| last.enabled() && (last.hovered() || last.has_focus()));
    let shift = ui.ctx().animate_bool_with_time(id.with("lit"), lit, 0.12);
    let text = RichText::new(label)
        .size(28.0)
        .color(TEXT.lerp_to_gamma(ACCENT, shift));
    let response = ui.add_enabled(
        ready,
        egui::Button::new(text)
            .frame(false)
            .min_size(vec2(260.0, 50.0)),
    );
    let center = response.rect.left_center() - vec2(22.0, 0.0);
    let size = 7.0 * shift;
    let diamond = [
        vec2(0.0, -size),
        vec2(size, 0.0),
        vec2(0.0, size),
        vec2(-size, 0.0),
    ]
    .map(|corner| center + corner);
    ui.painter().add(epaint::Shape::convex_polygon(
        diamond.to_vec(),
        ACCENT,
        Stroke::NONE,
    ));
    response.clicked()
}

impl App {
    /// Whether there is a game to go back to.
    pub fn playing(&self) -> bool {
        !self.game.players.is_empty()
    }

    /// The stone, dimmed to sit behind a menu.
    pub fn backdrop(&mut self, ui: &Ui, area: Rect) {
        self.surface(ui, area);
        // Darker behind the words, so they stand out from the stone.
        let (dark, light) = (
            Color32::from_black_alpha(215),
            Color32::from_black_alpha(70),
        );
        let mut shade = Mesh::default();
        for (corner, color) in [
            (area.left_top(), dark),
            (area.right_top(), light),
            (area.left_bottom(), dark),
            (area.right_bottom(), light),
        ] {
            shade.colored_vertex(corner, color);
        }
        shade.add_triangle(0, 1, 2);
        shade.add_triangle(1, 3, 2);
        ui.painter().add(shade);
    }

    /// `foot` is the bottom left corner.
    pub fn title(&self, ui: &Ui, foot: Pos2, text: &str) {
        let font = FontId::new(68.0, FontFamily::Name("book bold".into()));
        ui.painter()
            .text(foot, Align2::LEFT_BOTTOM, text, font, TEXT);
    }

    pub fn home(&mut self, ui: &mut Ui) {
        let area = ui.max_rect();
        self.backdrop(ui, area);
        let (left, right) = area.split_left_right_at_fraction(0.42);
        self.fan(ui, right);

        let edge = area.left() + area.width() * 0.09;
        let middle = area.center().y;
        let play = self.view == View::Play;
        let title = if play { "Play" } else { NAME };
        self.title(ui, pos2(edge, middle - 120.0), title);
        let choices = Rect::from_min_max(pos2(edge, middle - 80.0), left.max);
        ui.scope_builder(UiBuilder::new().max_rect(choices), |ui| {
            ui.spacing_mut().button_padding.x = 0.0;
            if play {
                if choice(ui, "Host", true) {
                    self.view = View::Host;
                }
                if choice(ui, "Join", true) {
                    self.view = View::Join;
                }
                if choice(ui, "Local", true) {
                    self.open_local();
                }
                let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
                if choice(ui, "Back", true) || escape {
                    self.view = View::Home;
                }
                return;
            }
            if self.playing() && choice(ui, "Resume Game", true) {
                self.view = View::Table;
            }
            let ready = !self.library.cards.is_empty();
            if choice(ui, "Play", ready) {
                self.view = View::Play;
            }
            if choice(ui, "Decks", ready) {
                self.view = View::Decks;
            }
            if choice(ui, "Settings", true) {
                self.open_settings();
            }
            if choice(ui, "Quit", true) {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
        if !play {
            let foot = Rect::from_min_max(pos2(edge, area.bottom() - 100.0), left.max);
            ui.scope_builder(UiBuilder::new().max_rect(foot), |ui| {
                ui.horizontal(|ui| self.picture_status(ui));
                ui.horizontal(|ui| self.card_status(ui));
                ui.horizontal(|ui| self.version(ui));
            });
        }
    }

    /// Starts using newly downloaded cards. Only on the menu, so nothing changes under a game.
    pub fn take_cards(&mut self, ctx: &egui::Context) {
        let Some(library) = self.cards.take() else {
            return;
        };
        drawn::load_symbols(ctx, &self.deck_folder.with_file_name("cards/symbols"));
        if let Ok(decks) = decks::load_all(&self.deck_folder, &library) {
            if self.decks.is_empty() {
                self.deck = decks.iter().position(Deck::has_commander).unwrap_or(0);
            }
            self.decks = decks;
        }
        self.cards.get_pictures(&library);
        self.library = library;
        self.builder.search_again();
    }

    /// How the pictures are coming along, or an empty line once they are all there.
    fn picture_status(&self, ui: &mut Ui) {
        let small = |text: String| RichText::new(text).size(15.0);
        let pictures = *self.cards.pictures.lock().unwrap();
        if pictures.running {
            // Rounded down, so it never says 100 before it is done.
            let percent = (pictures.done + pictures.failed) * 100 / pictures.total.max(1);
            ui.label(small(format!("Downloading Pictures, {percent}%")).color(DIM));
            ui.ctx().request_repaint_after_secs(1.0);
        } else if pictures.failed > 0 {
            let label = format!("{} Pictures Missing, Try Again", pictures.failed);
            if ui
                .add(egui::Button::new(small(label)).frame(false))
                .clicked()
            {
                self.cards.get_pictures(&self.library);
            }
        } else {
            ui.label(small(String::new()));
        }
    }

    /// How many cards there are, and a button that gets the newest.
    fn card_status(&self, ui: &mut Ui) {
        let small = |text: &str| RichText::new(text).size(15.0);
        let count = self.library.cards.len();
        if count > 0 {
            ui.label(small(&format!("{count} Cards")).color(DIM));
            ui.add_space(8.0);
        }
        let (label, busy) = match *self.cards.state.lock().unwrap() {
            State::Ready => ("Update Cards", false),
            State::Failed => ("Card Update Failed, Try Again", false),
            _ if count == 0 => ("Downloading Cards", true),
            _ => ("Updating Cards", true),
        };
        let button = egui::Button::new(small(label)).frame(false);
        if ui.add_enabled(!busy, button).clicked() {
            self.cards.update();
        }
    }

    /// The version, and a button that walks through updating it.
    fn version(&self, ui: &mut Ui) {
        let small = |text: &str| RichText::new(text).size(15.0);
        ui.label(small(env!("CARGO_PKG_VERSION")).color(DIM));
        ui.add_space(8.0);
        let step = self.updater.step();
        let label = match step {
            Step::Checking => "Checking For Updates",
            Step::Latest => "Check For Updates",
            Step::Available => "Download Update",
            Step::Downloading => "Downloading Update",
            Step::Ready => "Restart To Update",
            Step::CheckFailed => "Update Check Failed, Try Again",
            Step::UpdateFailed => "Update Failed, Try Again",
        };
        if matches!(step, Step::Available | Step::Ready) {
            let (dot, _) = ui.allocate_exact_size(vec2(8.0, 8.0), egui::Sense::hover());
            ui.painter()
                .circle_filled(dot.center(), 4.0, Color32::from_rgb(110, 200, 120));
        }
        let busy = matches!(step, Step::Checking | Step::Downloading);
        let button = egui::Button::new(small(label)).frame(false);
        if ui.add_enabled(!busy, button).clicked() {
            match step {
                Step::Available | Step::UpdateFailed => self.updater.download(),
                Step::Ready => {
                    if self.updater.restart() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
                _ => self.updater.check(),
            }
        }
    }

    /// Card backs, fanned like a hand of cards.
    fn fan(&mut self, ui: &Ui, area: Rect) {
        const COUNT: usize = 5;
        let height = (area.height() * 0.5).min(area.width() * 0.6);
        let size = vec2(height * CARD_RATIO, height);
        // They turn around a point far below, as a held hand does.
        let hold: Pos2 = area.center() + vec2(-area.width() * 0.04, height * 1.65);
        for i in 0..COUNT {
            let angle = (i as f32 - (COUNT as f32 - 1.0) / 2.0) * 0.13;
            let center = hold + egui::emath::Rot2::from_angle(angle) * vec2(0.0, -height * 1.65);
            self.printer
                .paint_back(ui.painter(), Rect::from_center_size(center, size), angle);
        }
    }
}
