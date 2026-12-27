//! What can be changed about the app, the file that remembers it, and the page to change it on.
//! The file sits next to the app, so the whole folder can be moved.

use std::{fs, io, path::Path, sync::Arc};

use eframe::egui::{
    self, Color32, Context, FontId, Key, Rect, Sense, Stroke, StrokeKind, TextStyle, Ui, UiBuilder,
    pos2, vec2,
};

use crate::{
    ACCENT, App, CARD_RATIO, DIM, LOST, MAT, TABLE, TEXT, View, board,
    cards::CardInfo,
    data_folder,
    home::{choice, marked},
    lobby::{FORMATS, LIMITS, LIVES, PLAYERS, Rules, STARTERS, TIMERS},
};

const FILE: &str = "settings.ini";
/// What the file was called up to version 0.12.3.
const OLD_FILE: &str = "settings.txt";
/// The headings in the file, which are the pages, and what goes under each.
const LAYOUT: [(&str, &[&str]); 6] = [
    (
        "Cards",
        &["Card Style", "Flavor Text", "Reminder Text", "Card Back"],
    ),
    (
        "Table",
        &[
            "Scenery",
            "Moving Scenery",
            "Stone",
            "Animations",
            "Raised Card Size",
            "Stack Lands And Tokens",
            "Game Log",
        ],
    ),
    ("Game", &["Your Name", "Play Cards With"]),
    (
        "Host",
        &[
            "Lobby Name",
            "Format",
            "Players",
            "Starting Life",
            "Starting Player",
            "Turn Timer",
            "Turn Limit",
            "Untap Automatically",
            "Draw Automatically",
            "Allow Undo",
        ],
    ),
    ("Controls", &KEYS),
    ("Display", &["Interface Size", "Fullscreen"]),
];
const STYLES: &[&str] = &["Custom", "Legacy"];
const BACKS: &[&str] = &["Wine", "Navy", "Forest", "Charcoal"];
pub const SCENES: &[&str] = &["None", "Plains", "Island", "Swamp", "Mountain", "Forest"];
const STONES: &[&str] = &["Slate", "Forest", "Midnight", "Wine", "Sand"];
const SPEEDS: &[&str] = &["Off", "Fast", "Normal", "Slow"];
const SIZES: &[&str] = &["Small", "Medium", "Large"];
const CLICKS: &[&str] = &["Double-Click", "Single-Click"];
const SCALES: &[&str] = &["80%", "90%", "100%", "110%", "125%", "150%"];
const KEYS: [&str; 4] = ["Next Step", "Draw A Card", "Untap All", "Create Token"];

#[derive(Clone, PartialEq, Debug)]
pub struct Settings {
    pub style: usize,
    pub flavor: bool,
    pub reminders: bool,
    pub back: usize,
    /// The land around the table, instead of plain stone.
    pub scene: usize,
    /// Whether it moves.
    pub moving: bool,
    pub stone: usize,
    pub speed: usize,
    pub raised: usize,
    /// Whether lands and tokens that are alike are shown as one stack.
    pub stack: bool,
    pub log: bool,
    pub name: String,
    pub click: usize,
    /// The rules last used to host a game.
    pub rules: Rules,
    pub scale: usize,
    pub fullscreen: bool,
    /// In the order of `KEYS`.
    pub keys: [Key; 4],
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            style: 0,
            flavor: true,
            reminders: true,
            back: 0,
            scene: 0,
            moving: true,
            stone: 0,
            speed: 2,
            raised: 1,
            stack: true,
            log: true,
            name: String::new(),
            click: 0,
            rules: Rules::default(),
            scale: 2,
            fullscreen: false,
            keys: [Key::Space, Key::D, Key::U, Key::T],
        }
    }
}

impl Settings {
    fn choices(&mut self) -> [(&'static str, &'static [&'static str], &mut usize); 14] {
        [
            ("Card Style", STYLES, &mut self.style),
            ("Card Back", BACKS, &mut self.back),
            ("Scenery", SCENES, &mut self.scene),
            ("Stone", STONES, &mut self.stone),
            ("Animations", SPEEDS, &mut self.speed),
            ("Raised Card Size", SIZES, &mut self.raised),
            ("Play Cards With", CLICKS, &mut self.click),
            ("Interface Size", SCALES, &mut self.scale),
            ("Format", FORMATS, &mut self.rules.format),
            ("Players", PLAYERS, &mut self.rules.players),
            ("Starting Life", LIVES, &mut self.rules.life),
            ("Starting Player", STARTERS, &mut self.rules.starter),
            ("Turn Timer", TIMERS, &mut self.rules.timer),
            ("Turn Limit", LIMITS, &mut self.rules.limit),
        ]
    }

    fn switches(&mut self) -> [(&'static str, &mut bool); 9] {
        [
            ("Flavor Text", &mut self.flavor),
            ("Reminder Text", &mut self.reminders),
            ("Moving Scenery", &mut self.moving),
            ("Stack Lands And Tokens", &mut self.stack),
            ("Game Log", &mut self.log),
            ("Untap Automatically", &mut self.rules.untap),
            ("Draw Automatically", &mut self.rules.draw),
            ("Allow Undo", &mut self.rules.undo),
            ("Fullscreen", &mut self.fullscreen),
        ]
    }

    /// Reads "Card Style = Legacy" and so on. Anything missing or unknown keeps its usual value.
    fn parse(text: &str) -> Self {
        let mut settings = Self::default();
        for (name, value) in text.lines().filter_map(|line| line.split_once('=')) {
            let (name, value) = (name.trim(), value.trim());
            // Its name up to version 0.22.0.
            let name = if name == "Resolve Or Next Step" {
                "Next Step"
            } else {
                name
            };
            for (own, labels, chosen) in settings.choices() {
                if let Some(i) = labels
                    .iter()
                    .position(|label| *label == value)
                    .filter(|_| own == name)
                {
                    *chosen = i;
                }
            }
            for (own, on) in settings.switches() {
                if own == name && ["On", "Off"].contains(&value) {
                    *on = value == "On";
                }
            }
            let written = || value.chars().take(24).collect();
            match name {
                "Your Name" => settings.name = written(),
                "Lobby Name" => settings.rules.lobby = written(),
                _ => {}
            }
            if let (Some(i), Some(key)) = (
                KEYS.iter().position(|own| *own == name),
                Key::from_name(value),
            ) {
                settings.bind(i, key);
            }
        }
        settings
    }

    fn to_text(&self) -> String {
        let mut copy = self.clone();
        let mut values = vec![
            ("Your Name", self.name.trim()),
            ("Lobby Name", self.rules.lobby.trim()),
        ];
        values.extend(
            copy.choices()
                .map(|(name, labels, chosen)| (name, labels[*chosen])),
        );
        values.extend(
            copy.switches()
                .map(|(name, on)| (name, if *on { "On" } else { "Off" })),
        );
        values.extend(KEYS.into_iter().zip(self.keys.iter().map(|key| key.name())));
        let page = |(heading, names): (&str, &[&str])| {
            let lines = names.iter().filter_map(|name| {
                let (_, value) = values.iter().find(|(own, _)| own == name)?;
                Some(format!("{name} = {value}\n"))
            });
            format!("[{heading}]\n{}", lines.collect::<String>())
        };
        LAYOUT.map(page).join("\n")
    }

    pub fn load() -> Self {
        let folder = data_folder();
        if let Ok(text) = fs::read_to_string(folder.join(FILE)) {
            return Self::parse(&text);
        }
        let Ok(text) = fs::read_to_string(folder.join(OLD_FILE)) else {
            return Self::default();
        };
        let settings = Self::parse(&text);
        let _ = settings.save(&folder); // if it fails, the old file is still there to read
        settings
    }

    fn save(&self, folder: &Path) -> io::Result<()> {
        let part = folder.join("settings.part");
        fs::write(&part, self.to_text())?;
        fs::rename(part, folder.join(FILE))?;
        let _ = fs::remove_file(folder.join(OLD_FILE)); // usually not there
        Ok(())
    }

    /// Two actions never share a key: the other one gets the key this one had.
    fn bind(&mut self, action: usize, key: Key) {
        if let Some(other) = self.keys.iter().position(|own| *own == key) {
            self.keys[other] = self.keys[action];
        }
        self.keys[action] = key;
    }

    pub fn legacy(&self) -> bool {
        self.style == 1
    }

    /// How long a card takes to glide to its place.
    pub fn seconds(&self) -> f32 {
        [0.0, 0.08, 0.16, 0.32][self.speed]
    }

    /// How much larger a card of your hand gets when it comes up.
    pub fn raise(&self) -> f32 {
        [1.3, 1.6, 2.0][self.raised]
    }

    pub fn single_click(&self) -> bool {
        self.click == 1
    }

    /// The color to give the stone, if not its own.
    pub fn tint(&self) -> Option<[f32; 3]> {
        [
            None,
            Some([0.78, 1.16, 0.84]),
            Some([0.76, 0.92, 1.46]),
            Some([1.34, 0.76, 0.86]),
            Some([1.42, 1.2, 0.9]),
        ][self.stone]
    }

    /// The color of a card back, and its darker lower edge.
    pub fn back_colors(back: usize) -> [Color32; 2] {
        [
            [
                Color32::from_rgb(112, 42, 48),
                Color32::from_rgb(70, 26, 34),
            ],
            [
                Color32::from_rgb(40, 62, 108),
                Color32::from_rgb(24, 36, 68),
            ],
            [Color32::from_rgb(38, 86, 62), Color32::from_rgb(22, 52, 40)],
            [Color32::from_rgb(70, 72, 78), Color32::from_rgb(38, 40, 45)],
        ][back]
    }

    /// What has to be right before the first frame.
    pub fn first_look(&self, ctx: &Context) {
        ctx.options_mut(|options| options.zoom_with_keyboard = false); // the size is a setting
        ctx.set_visuals(self.visuals());
    }

    fn visuals(&self) -> egui::Visuals {
        let tinted = |color: Color32| match self.tint() {
            None => color,
            Some(tint) => {
                let light = (color.r() as f32 + color.g() as f32 + color.b() as f32) / 3.0;
                let [r, g, b] = tint.map(|part| (light * part) as u8);
                Color32::from_rgb(r, g, b)
            }
        };
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = tinted(TABLE);
        visuals.window_fill = tinted(MAT);
        visuals.override_text_color = Some(TEXT);
        visuals.selection.bg_fill = tinted(Color32::from_rgb(78, 104, 90));
        visuals
    }
}

#[derive(Clone, Copy, PartialEq, Default)]
pub enum Section {
    #[default]
    Cards,
    Table,
    Game,
    Controls,
    Display,
}

/// The state of the settings page.
#[derive(Default)]
pub struct Page {
    section: Section,
    /// Where the page was opened from.
    from: View,
    /// The action that gets the next key pressed.
    binding: Option<usize>,
    /// Why the settings couldn't be saved.
    problem: Option<String>,
}

pub fn pick(ui: &mut Ui, label: &str, options: &[&str], chosen: &mut usize) {
    ui.label(label);
    ui.horizontal(|ui| {
        for (i, option) in options.iter().enumerate() {
            ui.selectable_value(chosen, i, *option);
        }
    });
    ui.end_row();
}

pub fn switch(ui: &mut Ui, label: &str, on: &mut bool) {
    let name = ui.label(label);
    ui.checkbox(on, "").labelled_by(name.id);
    ui.end_row();
}

/// Larger text and controls, for pages without much on them.
pub fn comfortable(ui: &mut Ui) {
    for style in [TextStyle::Body, TextStyle::Button] {
        ui.style_mut()
            .text_styles
            .insert(style, FontId::proportional(18.0));
    }
    ui.spacing_mut().button_padding = vec2(12.0, 6.0);
    ui.spacing_mut().interact_size.y = 33.0;
    ui.spacing_mut().icon_width = 22.0;
}

/// A picture to click, outlined when chosen, with its name below.
fn picture(ui: &mut Ui, width: f32, label: &str, chosen: bool) -> (Rect, bool) {
    let size = vec2(width, width / CARD_RATIO);
    let (whole, response) = ui.allocate_exact_size(size + vec2(0.0, 32.0), Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, chosen, label));
    let rect = Rect::from_min_size(whole.min, size);
    let lit = response.hovered() || response.has_focus();
    let color = if chosen {
        ACCENT
    } else if lit {
        TEXT
    } else {
        DIM
    };
    if chosen || lit {
        ui.painter().rect_stroke(
            rect.expand(1.0),
            width * 0.05,
            Stroke::new(3.0, color),
            StrokeKind::Outside,
        );
    }
    let below = pos2(rect.center().x, whole.bottom());
    ui.painter().text(
        below,
        egui::Align2::CENTER_BOTTOM,
        label,
        FontId::proportional(17.0),
        color,
    );
    (rect, response.clicked())
}

impl App {
    pub fn open_settings(&mut self) {
        self.page.from = self.view;
        self.view = View::Settings;
    }

    /// Puts changed settings to use and saves them. Called every frame.
    pub fn apply_settings(&mut self, ctx: &Context) {
        let settings = &self.settings;
        // The window can be too small for a large interface, which is then as large as fits.
        let window = ctx.content_rect().size() * ctx.zoom_factor();
        let largest = (window.x / 1180.0).min(window.y / 740.0).max(0.5);
        let scale = [0.8, 0.9, 1.0, 1.1, 1.25, 1.5][settings.scale];
        ctx.set_zoom_factor(f32::min(scale, largest));
        self.printer.show(settings.flavor, settings.reminders);
        self.printer.back = Settings::back_colors(settings.back);

        if self.board.is_none() {
            self.board = Some(board(ctx, settings));
        }
        if self.settings == self.saved || ctx.input(|i| i.pointer.any_down()) {
            return;
        }
        if (settings.scene, settings.stone) != (self.saved.scene, self.saved.stone) {
            self.board = Some(board(ctx, settings));
            ctx.set_visuals(settings.visuals());
        }
        if settings.fullscreen != self.saved.fullscreen {
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(settings.fullscreen));
        }
        let result = settings.save(&data_folder());
        self.page.problem = result
            .err()
            .map(|e| format!("Couldn't save the settings: {e}"));
        self.saved = self.settings.clone();
    }

    /// A menu page with its title. Returns the space for the choices and for what they show.
    pub fn menu_page(&mut self, ui: &mut Ui, title: &str) -> (Rect, Rect) {
        let area = ui.max_rect();
        self.backdrop(ui, area);
        let edge = area.left() + area.width() * 0.09;
        let top = area.top() + area.height() * 0.13;
        self.title(ui, pos2(edge, top + 68.0), title);
        let middle = area.left() + area.width() * 0.37;
        (
            Rect::from_min_max(pos2(edge, top + 108.0), pos2(middle - 40.0, area.bottom())),
            Rect::from_min_max(pos2(middle, top + 12.0), area.max - vec2(40.0, 24.0)),
        )
    }

    pub fn settings_page(&mut self, ui: &mut Ui) {
        let (sections, content) = self.menu_page(ui, "Settings");

        let mut leave = false;
        ui.scope_builder(UiBuilder::new().max_rect(sections), |ui| {
            ui.spacing_mut().button_padding.x = 0.0;
            for (label, section) in [
                ("Cards", Section::Cards),
                ("Table", Section::Table),
                ("Game", Section::Game),
                ("Controls", Section::Controls),
                ("Display", Section::Display),
            ] {
                if marked(ui, label, true, self.page.section == section) {
                    self.page.section = section;
                    self.page.binding = None;
                }
            }
            ui.add_space(24.0);
            leave = choice(ui, "Back", true);
        });
        // While a key is being chosen, Escape only cancels that.
        let escape = self.page.binding.is_none() && ui.input(|i| i.key_pressed(Key::Escape));
        self.take_key(ui);

        ui.scope_builder(UiBuilder::new().max_rect(content), |ui| {
            comfortable(ui);
            egui::ScrollArea::vertical()
                .auto_shrink(false)
                .show(ui, |ui| {
                    if self.page.section == Section::Cards {
                        ui.add_space(6.0); // for the outline
                        self.style_pictures(ui);
                    }
                    egui::Grid::new("settings")
                        .num_columns(2)
                        .spacing([36.0, 14.0])
                        .show(ui, |ui| self.rows(ui));
                    if self.page.section == Section::Cards {
                        self.back_pictures(ui);
                    }
                    ui.add_space(26.0);
                    if ui.button("Reset This Page").clicked() {
                        self.reset();
                    }
                    if let Some(problem) = &self.page.problem {
                        ui.colored_label(LOST, problem);
                    }
                });
        });
        if leave || escape {
            self.page.binding = None;
            self.view = self.page.from;
        }
    }

    fn rows(&mut self, ui: &mut Ui) {
        let s = &mut self.settings;
        match self.page.section {
            Section::Cards => {
                // The printed cards are pictures, so their text stays as it is.
                if s.legacy() {
                    ui.disable();
                }
                switch(ui, "Flavor Text", &mut s.flavor);
                switch(ui, "Reminder Text", &mut s.reminders);
            }
            Section::Table => {
                pick(ui, "Scenery", SCENES, &mut s.scene);
                switch(ui, "Moving Scenery", &mut s.moving);
                pick(ui, "Stone", STONES, &mut s.stone);
                pick(ui, "Animations", SPEEDS, &mut s.speed);
                pick(ui, "Raised Card Size", SIZES, &mut s.raised);
                switch(ui, "Stack Lands And Tokens", &mut s.stack);
                switch(ui, "Game Log", &mut s.log);
            }
            Section::Game => {
                let name = ui.label("Your Name");
                let field = egui::TextEdit::singleline(&mut s.name)
                    .hint_text("Player 1")
                    .char_limit(24);
                ui.add(field.desired_width(240.0).margin(vec2(10.0, 6.0)))
                    .labelled_by(name.id);
                ui.end_row();
                pick(ui, "Play Cards With", CLICKS, &mut s.click);
            }
            Section::Controls => {
                for (i, action) in KEYS.iter().enumerate() {
                    ui.label(*action);
                    let waiting = self.page.binding == Some(i);
                    let text = if waiting {
                        "Press A Key"
                    } else {
                        s.keys[i].name()
                    };
                    let button = egui::Button::new(text)
                        .selected(waiting)
                        .min_size(vec2(150.0, 33.0));
                    if ui.add(button).clicked() {
                        self.page.binding = Some(i);
                    }
                    ui.end_row();
                }
            }
            Section::Display => {
                pick(ui, "Interface Size", SCALES, &mut s.scale);
                switch(ui, "Fullscreen", &mut s.fullscreen);
            }
        }
    }

    /// Gives the next key pressed to the action that waits for one.
    fn take_key(&mut self, ui: &Ui) {
        let Some(action) = self.page.binding else {
            return;
        };
        let mut pressed = None;
        // Taken out, so the key doesn't also press the button that has the focus.
        ui.input_mut(|i| {
            i.events.retain(|event| {
                let egui::Event::Key {
                    key, pressed: true, ..
                } = event
                else {
                    return true;
                };
                pressed = Some(*key);
                false
            });
        });
        if let Some(key) = pressed {
            if key != Key::Escape {
                self.settings.bind(action, key);
            }
            self.page.binding = None;
        }
    }

    /// The same card in both styles.
    fn style_pictures(&mut self, ui: &mut Ui) {
        let mut own = self
            .decks
            .iter()
            .flat_map(|deck| &deck.entries)
            .map(|entry| &entry.card);
        let Some(card): Option<Arc<CardInfo>> = own.next().or(self.library.cards.first()).cloned()
        else {
            return;
        };
        let width = (ui.available_height() * 0.3).clamp(200.0, 300.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 30.0;
            ui.add_space(4.0);
            for (i, label) in STYLES.iter().enumerate().rev() {
                let chosen = self.settings.style;
                let (rect, clicked) = picture(ui, width, label, chosen == i);
                self.settings.style = i;
                self.paint_face(ui.painter(), rect, &card, 0, 0.0);
                self.settings.style = if clicked { i } else { chosen };
            }
        });
        ui.add_space(22.0);
    }

    fn back_pictures(&mut self, ui: &mut Ui) {
        ui.add_space(22.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 22.0;
            ui.add_space(4.0);
            for (i, label) in BACKS.iter().enumerate() {
                let (rect, clicked) = picture(ui, 84.0, label, self.settings.back == i);
                self.printer.back = Settings::back_colors(i);
                self.printer.paint_back(ui.painter(), rect, 0.0);
                if clicked {
                    self.settings.back = i;
                }
            }
            self.printer.back = Settings::back_colors(self.settings.back);
        });
    }

    fn reset(&mut self) {
        let (s, usual) = (&mut self.settings, Settings::default());
        match self.page.section {
            Section::Cards => {
                (s.style, s.flavor, s.reminders, s.back) =
                    (usual.style, usual.flavor, usual.reminders, usual.back)
            }
            Section::Table => {
                (s.scene, s.moving) = (usual.scene, usual.moving);
                (s.stone, s.speed) = (usual.stone, usual.speed);
                (s.raised, s.stack, s.log) = (usual.raised, usual.stack, usual.log);
            }
            Section::Game => (s.name, s.click) = (usual.name, usual.click),
            Section::Controls => s.keys = usual.keys,
            Section::Display => (s.scale, s.fullscreen) = (usual.scale, usual.fullscreen),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_the_file() {
        let mut settings = Settings {
            name: "Name = 1".into(),
            rules: Rules {
                lobby: "Friday".into(),
                undo: false,
                ..Rules::default()
            },
            fullscreen: true,
            ..Settings::default()
        };
        for (_, labels, chosen) in settings.choices() {
            *chosen = labels.len() - 1;
        }
        settings.bind(0, Key::D);
        assert_eq!(settings.keys[..2], [Key::D, Key::Space]); // swapped, not shared
        let text = settings.to_text();
        assert_eq!(Settings::parse(&text), settings);
        assert!(text.starts_with("[Cards]\nCard Style = Legacy\n"));
    }

    #[test]
    fn a_key_chosen_under_its_old_name_is_kept() {
        let settings = Settings::parse("Resolve Or Next Step = N");
        assert_eq!(settings.keys[0], Key::N);
        assert!(settings.to_text().contains("Next Step = N"));
    }

    #[test]
    fn a_damaged_file_keeps_the_usual_settings() {
        let text = "Card Style = Legacy\nStone = Lava\nAnimations\nFullscreen = maybe\nDraw A Card = Nope\n\u{0}=\u{0}";
        assert_eq!(
            Settings::parse(text),
            Settings {
                style: 1,
                ..Settings::default()
            }
        );
    }

    #[test]
    fn every_choice_has_a_meaning() {
        for (name, labels, _) in Settings::default().choices() {
            for i in 0..labels.len() {
                let mut settings = Settings::default();
                *settings
                    .choices()
                    .into_iter()
                    .find(|(own, ..)| *own == name)
                    .unwrap()
                    .2 = i;
                let _ = (settings.seconds(), settings.raise(), settings.tint());
                let _ = Settings::back_colors(settings.back);
            }
        }
    }
}
