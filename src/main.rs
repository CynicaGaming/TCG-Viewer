#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! A card table for 2-4 players, and a deck builder.

mod builder;
mod cards;
mod decks;
mod drawn;
mod game;
mod home;
mod icons;
mod images;
mod keywords;
mod lobby;
mod scenery;
mod scryfall;
mod settings;
mod table;
mod tools;
mod typeset;
mod update;

use std::{path::PathBuf, sync::Arc};

use cards::{CardInfo, Face, Kind, Library};
use decks::Deck;
use drawn::paint_mana;
use eframe::egui::{
    self, Align2, Color32, FontId, Id, Rect, Response, Sense, Stroke, StrokeKind, Ui,
    text::LayoutJob, vec2,
};
use game::{Card, Game, Zone};
use images::Images;
use keywords::Keyword;

use settings::Settings;

const TABLE: Color32 = Color32::from_rgb(28, 36, 33);
const MAT: Color32 = Color32::from_rgb(38, 49, 45);
/// Not tied to one game, because others will follow Magic.
const NAME: &str = "TCG Viewer";
const LINE: Color32 = Color32::from_rgb(66, 82, 75);
const TEXT: Color32 = Color32::from_rgb(222, 226, 217);
const DIM: Color32 = Color32::from_rgb(158, 172, 163);
const ACCENT: Color32 = Color32::from_rgb(226, 178, 88);
const INK: Color32 = Color32::from_rgb(32, 30, 27);
const LOST: Color32 = Color32::from_rgb(232, 130, 110);
const CARD_RATIO: f32 = 63.0 / 88.0;

fn main() -> eframe::Result {
    let settings = Settings::load();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(format!("{NAME} {}", env!("CARGO_PKG_VERSION")))
            .with_fullscreen(settings.fullscreen)
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([1280.0, 800.0]),
        ..Default::default()
    };
    eframe::run_native(
        NAME,
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_theme(egui::Theme::Dark);
            settings.first_look(&cc.egui_ctx);
            cc.egui_ctx.set_fonts(drawn::font_definitions());
            let app: Box<dyn eframe::App> = match App::new(&cc.egui_ctx, settings) {
                Ok(app) => Box::new(app),
                Err(problem) => Box::new(Problem(problem)),
            };
            Ok(app)
        }),
    )
}

/// Shown instead of the table when the decks can't be read.
struct Problem(String);

impl eframe::App for Problem {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.centered_and_justified(|ui| ui.label(egui::RichText::new(&self.0).size(16.0)));
        });
    }
}

/// The folder holding `cards` and `decks`: next to the app, or the current folder under cargo.
fn data_folder() -> PathBuf {
    let beside = std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.to_path_buf()))
        .unwrap_or_default();
    if !beside.join("cards").is_dir() && PathBuf::from("cards").is_dir() {
        return PathBuf::new();
    }
    beside
}

#[derive(Clone, Copy, PartialEq, Default)]
enum View {
    #[default]
    Home,
    Play,
    Host,
    Join,
    Lobby,
    Settings,
    Table,
    Decks,
}

struct App {
    view: View,
    library: Library,
    images: Images,
    printer: drawn::Printer,
    settings: Settings,
    /// The settings as they are in the file and in use.
    saved: Settings,
    page: settings::Page,
    deck_folder: PathBuf,
    decks: Vec<Deck>,
    builder: builder::State,
    /// The deck to play with, by position.
    deck: usize,
    lobby_code: String,
    updater: update::Updater,
    cards: scryfall::Cards,
    /// The decks of the other seats when you play all sides yourself, which is for testing.
    /// shortcut: shows every hand to whoever sits here, remove it once online play works
    local: Option<[usize; 3]>,
    /// Has no players until a game is started.
    game: Game,
    /// The seat at the bottom of the screen, whose hand is shown.
    me: usize,
    /// The card in the deck builder's side panel, and which face is up.
    preview: Option<(Arc<CardInfo>, usize)>,
    /// The card under the pointer in this frame.
    pointed: Option<(Arc<CardInfo>, usize)>,
    /// The card shown large. It stays put for as long as Alt is held.
    zoom: Option<(Arc<CardInfo>, usize)>,
    browse: Option<tools::Browse>,
    /// The search text of the token window, while it is open.
    tokens: Option<String>,
    /// How many cards or tokens at a time.
    amount: usize,
    selected: Vec<usize>,
    /// Where the pointer started drawing a box around cards.
    box_start: Option<egui::Pos2>,
    /// The cards following the pointer.
    dragged: Vec<usize>,
    aim: Option<tools::Aim>,
    /// Where permanents, spells and players are in this frame, and permanents in the last one.
    places: Vec<(usize, Rect)>,
    last_places: Vec<(usize, Rect)>,
    plates: Vec<(usize, Rect)>,
    last_plates: Vec<(usize, Rect)>,
    /// Where piles of cards lie in this frame and in the last one.
    zones: Vec<Rect>,
    last_zones: Vec<Rect>,
    /// From where to where the ground of the arena reaches.
    floor: egui::Rangef,
    /// For each player, how many shuffles were shown and when the last one began.
    shuffled: [(u32, f64); 4],
    /// One for each step of a turn.
    step_icons: Vec<egui::TextureHandle>,
    /// The last roll, and when it was made.
    notice: Option<(String, f64)>,
    /// The game before each action, for undo.
    history: Vec<Game>,
    /// The card of your hand that is up to be read.
    raised: Option<usize>,
    /// Loaded in the first frame, because only then is it known how large a picture can be.
    board: Option<Board>,
    show_keywords: bool,
    filter: String,
    /// Which kind of keyword the window lists, or all if empty.
    keyword_kind: &'static str,
}

/// What the table looks like.
enum Board {
    Stone(egui::TextureHandle),
    Land(Box<scenery::Scenery>),
}

/// The table: stone in its own color or another, or one of the lands.
fn board(ctx: &egui::Context, settings: &Settings) -> Board {
    if settings.scene > 0 {
        return Board::Land(Box::new(scenery::Scenery::new(ctx, settings.scene)));
    }
    let mut picture = image::load_from_memory(include_bytes!("../data/board.jpg"))
        .expect("a valid picture")
        .into_rgb8();
    let tint = settings.tint();
    for pixel in picture.pixels_mut().filter(|_| tint.is_some()) {
        let light = pixel.0.iter().map(|&part| part as f32).sum::<f32>() / 3.0;
        pixel.0 = tint.unwrap_or_default().map(|part| (light * part) as u8);
    }
    let size = [picture.width() as usize, picture.height() as usize];
    Board::Stone(ctx.load_texture(
        "board",
        egui::ColorImage::from_rgb(size, &picture),
        egui::TextureOptions::LINEAR,
    ))
}

/// One line of text cut to the width it has.
fn line(
    painter: &egui::Painter,
    pos: egui::Pos2,
    width: f32,
    text: &str,
    size: f32,
    color: Color32,
) {
    let mut job = LayoutJob::simple_singleline(text.into(), FontId::proportional(size), color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);
    let galley = painter.layout_job(job);
    painter.galley(pos, galley, color);
}

/// The side that is up, then the other one if the card has two.
fn sides(card: &CardInfo, side: usize) -> Vec<usize> {
    let other = card
        .faces
        .iter()
        .position(|f| f.image != card.faces[side].image);
    std::iter::once(side).chain(other).collect()
}

fn printing(ui: &mut Ui, card: &CardInfo, symbol: Option<egui::TextureId>) {
    ui.horizontal(|ui| {
        if let Some(symbol) = symbol {
            let (rect, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
            drawn::paint_set_symbol(ui.painter(), rect, symbol, &card.rarity);
        }
        let text = format!(
            "{} #{}, {}",
            card.expansion, card.collector_number, card.rarity
        );
        ui.add(egui::Label::new(egui::RichText::new(text).color(DIM)).wrap());
    });
}

/// A card's wording. Keywords are colored and explain themselves when pointed at.
fn card_text(ui: &mut Ui, card: &CardInfo, symbol: Option<egui::TextureId>) {
    let dim = |text: String| egui::RichText::new(text).color(DIM);
    printing(ui, card, symbol);
    for face in &card.faces {
        ui.add_space(6.0);
        ui.label(egui::RichText::new(&face.name).strong().size(16.0));
        ui.label(&face.type_line);
        for paragraph in face.text.lines() {
            rules_text(ui, paragraph, &face.name);
        }
        if !face.stats.is_empty() {
            ui.label(egui::RichText::new(&face.stats).strong());
        }
        if !face.flavor.is_empty() {
            ui.label(dim(face.flavor.clone()).italics());
        }
        if !face.artist.is_empty() {
            ui.label(dim(format!("Art by {}", face.artist)));
        }
    }
}

/// Shows what a keyword means while the pointer is on it.
fn explain(response: Response, keyword: Option<Keyword>) -> Response {
    let Some(keyword) = keyword else {
        return response;
    };
    response.on_hover_ui_at_pointer(|ui| {
        ui.set_max_width(320.0);
        meaning(ui, &keyword);
    })
}

/// A keyword's name with what kind it is, and its description below.
fn meaning(ui: &mut Ui, keyword: &Keyword) {
    ui.spacing_mut().item_spacing.y = 4.0;
    ui.horizontal(|ui| {
        let name = FontId::new(19.0, egui::FontFamily::Name("book bold".into()));
        ui.label(egui::RichText::new(keyword.name).font(name).color(ACCENT));
        ui.label(
            egui::RichText::new(keywords::title(keyword.kind))
                .color(DIM)
                .size(12.0),
        );
    });
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.style_mut()
            .text_styles
            .insert(egui::TextStyle::Body, FontId::proportional(14.5));
        text_and_symbols(ui, keyword.description);
    });
}

fn rules_text(ui: &mut Ui, text: &str, card_name: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.style_mut().interaction.tooltip_delay = 0.0;
        let mut done = 0;
        for (range, keyword) in keywords::in_text(text, card_name) {
            text_and_symbols(ui, &text[done..range.start]);
            let word = egui::RichText::new(keywords::title(&text[range.clone()])).color(ACCENT);
            explain(ui.label(word), Some(keyword));
            done = range.end;
        }
        text_and_symbols(ui, &text[done..]);
    });
}

fn text_and_symbols(ui: &mut Ui, mut text: &str) {
    while let Some(start) = text.find('{')
        && let Some(length) = text[start..].find('}')
        && let Some(texture) = drawn::symbol_texture(&text[start + 1..start + length])
    {
        ui.label(&text[..start]);
        ui.image((
            texture,
            egui::Vec2::splat(ui.text_style_height(&egui::TextStyle::Body)),
        ));
        text = &text[start + length + 1..];
    }
    ui.label(text);
}

impl App {
    fn new(ctx: &egui::Context, settings: Settings) -> Result<Self, String> {
        let folder = data_folder();
        let cards = scryfall::Cards::new(ctx, folder.join("cards"));
        // None before the first download, or if a newer app needs them built again.
        let library = Library::load(&folder.join("cards/cards.db")).unwrap_or_default();
        if library.cards.is_empty() || cards.old() {
            cards.update(); // which gets the pictures afterwards
        } else {
            cards.get_pictures(&library);
        }
        drawn::load_symbols(ctx, &folder.join("cards/symbols"));
        let deck_folder = folder.join("decks");
        // Without cards to look up, every deck would read as empty.
        let decks = if library.cards.is_empty() {
            Vec::new()
        } else {
            decks::load_all(&deck_folder, &library)
                .map_err(|e| format!("Couldn't read the decks folder\n{e}"))?
        };
        Ok(Self {
            view: View::Home,
            me: 0,
            game: Game::default(),
            images: Images::new(folder.join("cards"), ctx.clone()),
            printer: drawn::Printer::new(folder.join("cards/sets")),
            saved: settings.clone(),
            page: settings::Page::default(),
            library,
            deck_folder,
            deck: decks.iter().position(Deck::has_commander).unwrap_or(0),
            decks,
            builder: builder::State::default(),
            lobby_code: String::new(),
            updater: update::Updater::new(ctx),
            cards,
            local: None,
            preview: None,
            pointed: None,
            zoom: None,
            browse: None,
            tokens: None,
            amount: 1,
            selected: Vec::new(),
            box_start: None,
            dragged: Vec::new(),
            aim: None,
            places: Vec::new(),
            last_places: Vec::new(),
            plates: Vec::new(),
            last_plates: Vec::new(),
            zones: Vec::new(),
            last_zones: Vec::new(),
            floor: egui::Rangef::EVERYTHING,
            shuffled: Default::default(),
            step_icons: icons::load(ctx),
            notice: None,
            history: Vec::new(),
            raised: None,
            board: None,
            settings,
            show_keywords: false,
            filter: String::new(),
            keyword_kind: "",
        })
    }

    /// Whether to show the printed card instead of drawing it. Dungeons always are, because they
    /// are maps and their paths aren't in the text.
    fn as_image(&self, face: &Face) -> bool {
        self.settings.legacy() || face.type_line.starts_with("Dungeon")
    }

    /// Draws one side of a card, turned by `angle`. Cards are only turned, never recolored, because Scryfall
    /// asks for images to be shown unaltered. Returns the keyword under the pointer.
    fn paint_face(
        &mut self,
        painter: &egui::Painter,
        upright: Rect,
        card: &CardInfo,
        side: usize,
        angle: f32,
    ) -> Option<Keyword> {
        let face = &card.faces[side];
        let pixels = upright.width() * painter.pixels_per_point();
        // Cards are also drawn while their image is still loading, or if it is missing.
        let image = if self.as_image(face) {
            self.images.get(&face.image, pixels > 230.0)
        } else {
            None
        };
        let Some((texture, _)) = image else {
            let art = self.images.art(face);
            return self.printer.paint(painter, upright, angle, card, side, art);
        };
        let radius = upright.width() * 0.047; // a real card's corners
        // RectShape can turn the outline but not the picture, so build the shape by hand.
        let mut outline = Vec::new();
        egui::epaint::tessellator::path::rounded_rectangle(
            &mut outline,
            egui::epaint::RoundedRect::new(upright, radius),
        );
        let mut mesh = egui::Mesh::with_texture(texture);
        let turn = egui::emath::Rot2::from_angle(angle);
        for &pos in std::iter::once(&upright.center()).chain(&outline) {
            let uv = ((pos - upright.min) / upright.size()).to_pos2();
            let pos = upright.center() + turn * (pos - upright.center());
            mesh.vertices.push(egui::epaint::Vertex {
                pos,
                uv,
                color: Color32::WHITE,
            });
        }
        let n = outline.len() as u32;
        for i in 0..n {
            mesh.add_triangle(0, i + 1, (i + 1) % n + 1);
        }
        painter.add(mesh);
        None
    }

    /// Draws a card on the table with everything on it. Cards glide to where they belong instead
    /// of jumping, and turn when tapped.
    fn paint_card(
        &mut self,
        painter: &egui::Painter,
        rect: Rect,
        lean: f32,
        card: &Card,
        hidden: bool,
        seconds: f32,
    ) -> Option<Keyword> {
        let size = if card.tapped {
            rect.size().yx()
        } else {
            rect.size()
        };
        let angle = if card.tapped {
            std::f32::consts::FRAC_PI_2
        } else {
            lean
        };
        let ctx = painter.ctx().clone();
        let glide = |part: &str, to: f32| {
            ctx.animate_value_with_time(Id::unique(("glide", part, card.id)), to, seconds)
        };
        let center = egui::pos2(glide("x", rect.center().x), glide("y", rect.center().y));
        let upright = Rect::from_center_size(center, size * (glide("size", size.x) / size.x));
        let angle = glide("angle", angle);
        if self.settings.scene > 0 {
            let lifted = self.dragged.contains(&card.id);
            scenery::lay(painter, upright, angle, self.settings.scene, lifted);
        }
        if hidden {
            self.printer.paint_back(painter, upright, angle);
            if card.zone != Zone::Library {
                tools::paint_marks(painter, upright, card);
            }
            return None;
        }
        // Numbers a player has set are printed like the ones they replace.
        let stats = card.stats();
        let changed = stats.as_ref().map(|stats| {
            let mut info = CardInfo::clone(&card.info);
            info.faces[card.side].stats.clone_from(stats);
            info
        });
        let info = changed.as_ref().unwrap_or(&card.info);
        let keyword = self.paint_face(painter, upright, info, card.side, angle);
        if let Some(stats) = stats.filter(|_| self.as_image(card.face())) {
            tools::cover_stats(painter, upright, angle, &stats);
        }
        let selected = self.selected.contains(&card.id);
        if card.commander || selected {
            let stroke = if selected {
                Stroke::new(4.0, Color32::from_rgb(120, 200, 235))
            } else {
                Stroke::new(2.0, ACCENT)
            };
            painter.add(
                egui::epaint::RectShape::stroke(upright, 5.0, stroke, StrokeKind::Inside)
                    .with_angle(angle),
            );
        }
        tools::paint_marks(painter, upright, card);
        keyword
    }

    /// Draws a card and handles hover, drag and right-click. The caller handles clicks.
    fn card(&mut self, ui: &mut Ui, rect: Rect, card: &Card, hidden: bool) -> Response {
        // The zone is part of the id so one click can't also hit the card where it lands.
        let id = Id::unique(("card", card.id, card.zone as u8, ui.layer_id()));
        let response = ui.interact(rect, id, Sense::click_and_drag());
        let on_table = ui.layer_id().order == egui::Order::Background;
        if on_table && card.zone == Zone::Battlefield {
            self.places.push((card.id, rect));
        }
        let mut keyword = None;
        if !self.dragged.contains(&card.id) {
            keyword = if on_table {
                self.paint_card(
                    ui.painter(),
                    rect,
                    0.0,
                    card,
                    hidden,
                    self.settings.seconds(),
                )
            } else {
                self.paint_face(ui.painter(), rect, &card.info, card.side, 0.0)
            };
        }
        let response = explain(response, keyword);
        if hidden && card.zone != Zone::Battlefield {
            return response;
        }
        if response.hovered() {
            if !hidden || card.controller == self.me {
                self.point_at(ui, &card.info, card.side);
            }
            ui.painter()
                .rect_stroke(rect, 5.0, Stroke::new(2.0, TEXT), StrokeKind::Outside);
        }
        if response.dragged_by(egui::PointerButton::Primary) {
            egui::DragAndDrop::set_payload(ui.ctx(), card.id);
        }
        if response.drag_started_by(egui::PointerButton::Secondary) && on_table {
            self.aim = Some(tools::Aim {
                cards: self.group(card.id),
                attach: false,
                held: true,
            });
        }
        self.card_menu(&response, card);
        response
    }

    /// Call for the card under the pointer.
    fn point_at(&mut self, ui: &Ui, card: &Arc<CardInfo>, side: usize) {
        self.pointed = Some((Arc::clone(card), side));
        // Sweeping past cards on the way to the side panel shouldn't change what it shows.
        if ui.input(|i| i.pointer.velocity().length() > 500.0) {
            ui.ctx().request_repaint();
        } else {
            self.preview = self.pointed.clone();
        }
    }

    /// The card last pointed at: image, current wording and what its keywords mean.
    fn details(&mut self, ui: &mut Ui) {
        let Some((card, side)) = self.preview.clone() else {
            return;
        };
        egui::ScrollArea::vertical()
            .id_salt("details")
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.style_mut().interaction.tooltip_delay = 0.0;
                let mut cut = false;
                for side in sides(&card, side) {
                    let width = ui.available_width();
                    let art = self.images.art(&card.faces[side]);
                    cut |= self
                        .printer
                        .layout(ui.ctx(), &card, side, width, art.map(|(_, size)| size))
                        .cut;
                    let (rect, response) =
                        ui.allocate_exact_size(vec2(width, width / CARD_RATIO), Sense::hover());
                    let keyword = self.paint_face(&ui.painter_at(rect), rect, &card, side, 0.0);
                    if explain(response, keyword).hovered() {
                        self.pointed = Some((Arc::clone(&card), side));
                    }
                }
                let symbol = self.printer.set_symbol(ui.ctx(), &card.set_code);
                // A drawn card already is the text, unless some of it didn't fit.
                if cut || self.as_image(&card.faces[side]) {
                    card_text(ui, &card, symbol);
                } else {
                    printing(ui, &card, symbol);
                    let credit = format!(
                        "Art by {}. ™ & © Wizards of the Coast",
                        card.faces[side].artist
                    );
                    ui.label(egui::RichText::new(credit).color(DIM).size(11.0));
                }
            });
    }

    /// While Alt is held: the card as large as fits, with its text beside it.
    fn zoom_view(&mut self, ctx: &egui::Context) {
        let pointed = self.pointed.take();
        if !ctx.input(|i| i.modifiers.alt) {
            self.zoom = None;
            return;
        }
        self.zoom = self.zoom.take().or(pointed);
        let Some((card, side)) = self.zoom.clone() else {
            return;
        };
        let symbol = self.printer.set_symbol(ctx, &card.set_code);
        let sides = sides(&card, side);
        let screen = ctx.content_rect();
        let as_image = self.as_image(&card.faces[side]);
        let height = screen.height() - 60.0;
        // A drawn card already is the text, unless some of it didn't fit.
        let art = self.images.art(&card.faces[side]).map(|(_, size)| size);
        let with_text = as_image
            || self
                .printer
                .layout(ctx, &card, side, height * CARD_RATIO, art)
                .cut;
        let text_width = if with_text { 320.0 } else { 0.0 };
        let width =
            (height * CARD_RATIO).min((screen.width() - text_width - 60.0) / sides.len() as f32);
        let area = egui::Area::new(Id::unique("zoom")).order(egui::Order::Foreground);
        area.anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                egui::Frame::window(ui.style()).show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        ui.style_mut().interaction.tooltip_delay = 0.0;
                        for side in sides {
                            let (rect, response) = ui.allocate_exact_size(
                                vec2(width, width / CARD_RATIO),
                                Sense::hover(),
                            );
                            self.printer.zoomed = true;
                            let keyword =
                                self.paint_face(&ui.painter_at(rect), rect, &card, side, 0.0);
                            self.printer.zoomed = false;
                            explain(response, keyword);
                        }
                        if !with_text {
                            return;
                        }
                        ui.vertical(|ui| {
                            ui.set_width(text_width);
                            ui.style_mut()
                                .text_styles
                                .insert(egui::TextStyle::Body, FontId::proportional(16.0));
                            egui::ScrollArea::vertical()
                                .max_height(width / CARD_RATIO)
                                .show(ui, |ui| card_text(ui, &card, symbol));
                        });
                    });
                });
            });
    }

    fn top_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if ui.button("Main Menu").clicked() {
                self.view = View::Home;
            }
            if self.playing() && ui.button("Resume Game").clicked() {
                self.view = View::Table;
            }
            ui.separator();
            ui.toggle_value(&mut self.show_keywords, "Keywords");
            if ui.button("Settings").clicked() {
                self.open_settings();
            }
        });
    }

    fn keywords_window(&mut self, ctx: &egui::Context) {
        egui::Window::new("Keywords")
            .open(&mut self.show_keywords)
            .default_size([560.0, 620.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.filter)
                            .hint_text("Search")
                            .desired_width(200.0),
                    );
                    for (label, kind) in [
                        ("All", ""),
                        ("Abilities", "ability"),
                        ("Actions", "action"),
                        ("Ability Words", "ability word"),
                    ] {
                        ui.selectable_value(&mut self.keyword_kind, kind, label);
                    }
                });
                ui.add_space(6.0);
                let filter = self.filter.trim().to_lowercase();
                let mut found: Vec<Keyword> = keywords::all()
                    .filter(|k| self.keyword_kind.is_empty() || k.kind == self.keyword_kind)
                    .filter(|k| {
                        k.name.to_lowercase().contains(&filter)
                            || k.description.to_lowercase().contains(&filter)
                    })
                    .collect();
                // Names that match come before descriptions that do.
                found.sort_by_key(|k| (!k.name.to_lowercase().contains(&filter), k.name));
                egui::ScrollArea::vertical()
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        for keyword in &found {
                            meaning(ui, keyword);
                            ui.add_space(10.0);
                        }
                    });
            });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.apply_settings(ui.ctx());
        match self.view {
            View::Home | View::Play => {
                self.take_cards(ui.ctx());
                self.home(ui);
            }
            View::Host => self.host_page(ui),
            View::Join => self.join_page(ui),
            View::Lobby => self.lobby_page(ui),
            View::Settings => self.settings_page(ui),
            View::Table => self.table(ui),
            View::Decks => {
                egui::Panel::top("top").show(ui, |ui| self.top_bar(ui));
                self.deck_builder(ui);
            }
        }
        self.keywords_window(ui.ctx());
        self.zoom_view(ui.ctx());
        self.images.end_frame();
    }
}
