//! Cards drawn by the app: real artwork with the wording as live text, in the app's own design,
//! which is a clothbound book with brass edging and parchment plates. One layout covers every
//! card, and the text takes whatever space it needs from the art.

use std::{
    collections::{HashMap, hash_map::DefaultHasher},
    fs,
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    rc::Rc,
    sync::{Arc, OnceLock},
};

use eframe::egui::{
    Color32, ColorImage, Context, CornerRadius, FontData, FontDefinitions, FontFamily, Mesh,
    Painter, Pos2, Rect, Stroke, TextureFilter, TextureHandle, TextureId, TextureOptions, Vec2,
    emath::Rot2, epaint, pos2, text::LayoutJob, vec2,
};

use crate::{
    INK,
    cards::{CardInfo, Face, Kind},
    keywords::Keyword,
    settings::Settings,
    typeset::{
        self, BOOK_FONT_FROM, BORDER, CREDITS_FROM, Item, KEYWORD, Layout, PARCHMENT, Page, Panel,
        SMALLEST, Style, Words, font, tidy,
    },
};

const BRASS: Color32 = Color32::from_rgb(203, 164, 92);
const COVER: Color32 = Color32::from_rgb(24, 21, 19);

pub fn font_definitions() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    for (name, bytes) in [
        (
            "book",
            &include_bytes!("../data/fonts/Alegreya-Regular.ttf")[..],
        ),
        (
            "book bold",
            &include_bytes!("../data/fonts/Alegreya-Bold.ttf")[..],
        ),
        (
            "book italic",
            &include_bytes!("../data/fonts/Alegreya-Italic.ttf")[..],
        ),
    ] {
        fonts
            .font_data
            .insert(name.into(), Arc::new(FontData::from_static(bytes)));
        let family = std::iter::once(name.to_string())
            .chain(fallback.iter().cloned())
            .collect();
        fonts.families.insert(FontFamily::Name(name.into()), family);
    }
    // Only for the few characters that the interface font doesn't have.
    fonts
        .families
        .get_mut(&FontFamily::Proportional)
        .expect("a default family")
        .push("book".into());
    fonts
}

/// The official symbols by file name, and whether each is a full circle. Loaded once when the
/// app starts.
static SYMBOLS: OnceLock<HashMap<String, (TextureHandle, bool)>> = OnceLock::new();

/// Loads `cards/symbols`. Without it, symbols are drawn as plain beads.
pub fn load_symbols(ctx: &Context, folder: &Path) {
    if SYMBOLS.get().is_some() {
        return;
    }
    let mut symbols = HashMap::new();
    for file in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = file.path();
        let Some(name) = path
            .file_stem()
            .map(|name| name.to_string_lossy().into_owned())
        else {
            continue;
        };
        // Basic lands show these six across the whole page.
        let size = if ["W", "U", "B", "R", "G", "C"].contains(&name.as_str()) {
            512
        } else {
            128
        };
        if let Some(picture) = fs::read(&path).ok().and_then(|svg| draw_svg(&svg, size)) {
            let options = TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear));
            let round = is_round(&picture);
            symbols.insert(
                name.clone(),
                (ctx.load_texture(name, picture, options), round),
            );
        }
    }
    // There are none until the first download, which calls this again.
    if !symbols.is_empty() {
        let _ = SYMBOLS.set(symbols);
    }
}

pub fn draw_svg(svg: &[u8], pixels: u32) -> Option<ColorImage> {
    use resvg::{tiny_skia, usvg};
    let tree =
        usvg::Tree::from_data(svg, &usvg::Options::default(), &usvg::Resolvers::default()).ok()?;
    let (width, height) = (tree.size().width(), tree.size().height());
    let scale = pixels as f32 / width.max(height);
    let (x, y) = (
        (pixels as f32 - width * scale) / 2.0,
        (pixels as f32 - height * scale) / 2.0,
    );
    let mut canvas = tiny_skia::Pixmap::new(pixels, pixels)?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale).post_translate(x, y),
        &mut canvas.as_mut(),
    );
    Some(ColorImage::from_rgba_premultiplied(
        [pixels as usize; 2],
        canvas.data(),
    ))
}

fn is_round(picture: &ColorImage) -> bool {
    let middle = picture.width() as f32 / 2.0;
    (0..8).all(|i| {
        let edge = Vec2::splat(middle)
            + Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_4) * middle * 0.92;
        picture[(edge.x as usize, edge.y as usize)].a() > 200
    })
}

/// "W/U" is stored as WU.svg.
fn symbol_file(symbol: &str) -> String {
    match symbol {
        "½" => "HALF".into(),
        "∞" => "INFINITY".into(),
        _ => symbol.replace('/', "").to_uppercase(),
    }
}

pub fn symbol_texture(symbol: &str) -> Option<TextureId> {
    Some(SYMBOLS.get()?.get(&symbol_file(symbol))?.0.id())
}

fn mix(a: Color32, b: Color32, amount: f32) -> Color32 {
    a.lerp_to_gamma(b, amount)
}

/// Paints onto a card that may be turned sideways.
struct Pen<'a> {
    painter: &'a Painter,
    center: Pos2,
    angle: f32,
    /// Width of the card, which decides the font.
    width: f32,
    zoomed: bool,
}

impl Pen<'_> {
    fn at(&self, pos: Pos2) -> Pos2 {
        self.center + Rot2::from_angle(self.angle) * (pos - self.center)
    }

    fn block(&self, rect: Rect, radius: f32, fill: Color32) {
        let rect = Rect::from_center_size(self.at(rect.center()), rect.size());
        let radius = CornerRadius::same(radius as u8);
        self.painter
            .add(epaint::RectShape::filled(rect, radius, fill).with_angle(self.angle));
    }

    fn shape(&self, points: impl IntoIterator<Item = Pos2>, fill: Color32, stroke: Stroke) {
        let points = points.into_iter().map(|p| self.at(p)).collect();
        self.painter
            .add(epaint::PathShape::convex_polygon(points, fill, stroke));
    }

    /// A plate with its corners cut off.
    fn plate(&self, rect: Rect, cut: f32, fill: Color32, stroke: Stroke) {
        let (l, t, r, b) = (rect.left(), rect.top(), rect.right(), rect.bottom());
        let points = [
            (l + cut, t),
            (r - cut, t),
            (r, t + cut),
            (r, b - cut),
            (r - cut, b),
            (l + cut, b),
            (l, b - cut),
            (l, t + cut),
        ];
        self.shape(points.map(|(x, y)| pos2(x, y)), fill, stroke);
    }

    fn diamond(&self, center: Pos2, radius: f32, fill: Color32, stroke: Stroke) {
        let points = [
            vec2(0.0, -radius),
            vec2(radius, 0.0),
            vec2(0.0, radius),
            vec2(-radius, 0.0),
        ];
        self.shape(points.map(|offset| center + offset), fill, stroke);
    }

    /// Fills a rectangle with colors blended from left to right and top to bottom.
    /// `corners` is top left, top right, bottom left, bottom right.
    fn blend(&self, rect: Rect, corners: [Color32; 4]) {
        let mut mesh = Mesh::default();
        let points = [
            rect.left_top(),
            rect.right_top(),
            rect.left_bottom(),
            rect.right_bottom(),
        ];
        for (pos, color) in points.into_iter().zip(corners) {
            mesh.colored_vertex(self.at(pos), color);
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(1, 3, 2);
        self.painter.add(mesh);
    }

    /// Lays the cloth texture over a rectangle, repeated every `size` points.
    fn cloth(&self, rect: Rect, texture: TextureId, size: f32) {
        let mut mesh = Mesh::with_texture(texture);
        let uv = Rect::from_min_size(Pos2::ZERO, rect.size() / size);
        mesh.add_rect_with_uv(rect, uv, Color32::WHITE);
        for vertex in &mut mesh.vertices {
            vertex.pos = self.at(vertex.pos);
        }
        self.painter.add(mesh);
    }

    /// Text with its symbols in place. Keywords are in color on the card that is pointed at or
    /// zoomed in on. The keyword under the pointer is lit up and returned.
    fn words(
        &self,
        corner: Pos2,
        words: &Words,
        job: &LayoutJob,
        size: f32,
        pointer: Option<Pos2>,
    ) -> Option<Keyword> {
        let mut job = job.clone();
        if pointer.is_none() && !self.zoomed {
            for section in job
                .sections
                .iter_mut()
                .filter(|s| s.format.color == KEYWORD)
            {
                section.format.color = INK;
            }
        }
        let galley = self.painter.layout_job(job);
        let mut hit = None;
        let mut first = 0; // the number of characters before this row
        for row in &galley.rows {
            let origin = corner + row.pos.to_vec2();
            let glyphs = &row.row.glyphs;
            for (at, symbol) in &words.symbols {
                if let Some(glyph) = at.checked_sub(first).and_then(|i| glyphs.get(i)) {
                    let center = vec2(
                        glyph.pos.x + glyph.advance_width / 2.0,
                        glyph.pos.y - size * 0.3,
                    );
                    self.symbol(origin + center, symbol, size * 0.88);
                }
            }
            for (range, keyword) in words.keywords.iter().filter(|_| pointer.is_some()) {
                let (from, to) = (
                    range.start.max(first) - first,
                    range.end.min(first + glyphs.len()).saturating_sub(first),
                );
                if from < to {
                    let left = origin.x + glyphs[from].pos.x;
                    let right = origin.x + glyphs[to - 1].max_x();
                    let area =
                        Rect::from_x_y_ranges(left..=right, origin.y..=origin.y + row.row.size.y);
                    if pointer.is_some_and(|p| area.contains(p)) {
                        let glow = area.expand2(vec2(size * 0.18, 0.0));
                        self.block(glow, size * 0.25, BRASS.gamma_multiply(0.55));
                        hit = Some(*keyword);
                    }
                }
            }
            first += glyphs.len();
        }
        self.painter
            .add(epaint::TextShape::new(self.at(corner), galley, INK).with_angle(self.angle));
        hit
    }

    fn centered(&self, center: Pos2, text: &str, size: f32, color: Color32) {
        let galley =
            self.painter
                .layout_no_wrap(text.into(), font(self.width, Style::Bold, size), color);
        let corner = self.at(center - galley.size() / 2.0);
        self.painter
            .add(epaint::TextShape::new(corner, galley, color).with_angle(self.angle));
    }

    fn natural(&self, text: &str, style: Style, size: f32) -> f32 {
        self.painter
            .layout_no_wrap(text.into(), font(self.width, style, size), INK)
            .size()
            .x
    }

    fn fits(&self, text: &str, room: f32) -> bool {
        self.natural(text, Style::Bold, SMALLEST) <= room
    }

    /// The name and mana cost. When the name needs the whole plate, the cost is left for the
    /// caller to put elsewhere, and this returns false.
    fn name_plate(&self, area: Rect, face: &Face, fill: Color32, edge: Stroke, title: f32) -> bool {
        let plate = area.shrink2(vec2(0.0, area.height() * 0.04));
        let cut = area.height() * 0.24;
        self.plate(plate, cut, fill, edge);
        let shine = Rect::from_min_max(
            plate.min + vec2(cut, edge.width),
            pos2(plate.right() - cut, plate.center().y),
        );
        let white = Color32::from_white_alpha(110);
        self.blend(
            shine,
            [white, white, Color32::TRANSPARENT, Color32::TRANSPARENT],
        );
        let name = tidy(&face.name);
        let mana_size = title * 1.08;
        let whole = plate.width() - 2.0 * cut;
        let beside_cost =
            whole - symbols(&face.mana_cost).count() as f32 * mana_size * 1.08 - title * 0.25;
        let small = self.width < BOOK_FONT_FROM;
        let cost_shown = !small && self.fits(&name, beside_cost);
        if cost_shown {
            mana(
                self,
                pos2(plate.right() - cut, plate.center().y - mana_size / 2.0),
                &face.mana_cost,
                mana_size,
            );
        }
        let room = if cost_shown { beside_cost } else { whole };
        // "Borg Queen, Perfection Manifest" is Borg Queen for short.
        let short = name.split(", ").next().unwrap_or(&name);
        let text = if self.fits(&name, room) { &name } else { short };
        self.line(
            pos2(plate.left() + cut, plate.center().y),
            room,
            text,
            Style::Bold,
            title * 1.04,
            INK,
        );
        cost_shown
    }

    /// One line starting from the middle of its left edge. It shrinks to fit `width`, then is cut.
    fn line(&self, left: Pos2, width: f32, text: &str, style: Style, size: f32, color: Color32) {
        let natural = self.natural(text, style, size);
        let size = if natural > width {
            (size * width / natural * 0.99).max(SMALLEST.min(size))
        } else {
            size
        };
        let mut job =
            LayoutJob::simple_singleline(text.into(), font(self.width, style, size), color);
        job.wrap = epaint::text::TextWrapping::truncate_at_width(width.max(0.0));
        let galley = self.painter.layout_job(job);
        let corner = self.at(left - vec2(0.0, galley.size().y / 2.0));
        self.painter
            .add(epaint::TextShape::new(corner, galley, color).with_angle(self.angle));
    }

    /// Power and toughness, or something like it, on a dark clasp.
    fn clasp(&self, area: Rect, text: &str, size: f32, line: f32) {
        self.plate(area, area.height() / 2.0, COVER, Stroke::new(line, BRASS));
        self.centered(
            area.center(),
            &text.replace('*', "∗").replace('-', "−"),
            size,
            PARCHMENT,
        );
    }

    /// A mana or tap symbol. Without the official files, it is an enamel bead instead.
    fn symbol(&self, center: Pos2, symbol: &str, size: f32) {
        let radius = size / 2.0;
        if let Some((texture, round)) = SYMBOLS.get().and_then(|all| all.get(&symbol_file(symbol)))
        {
            if *round {
                // Pale mana needs an edge to stand out on parchment.
                self.painter
                    .circle_filled(self.at(center), radius + (size * 0.04).max(0.6), COVER);
            }
            return self.stamp(
                Rect::from_center_size(center, Vec2::splat(size)),
                texture.id(),
                Color32::WHITE,
            );
        }
        let rim = Stroke::new((size / 16.0).min(1.5), INK);
        let pale = |colors: &str| mix(blend_of(colors).0, Color32::WHITE, 0.55);
        let colors: Vec<Color32> = symbol
            .chars()
            .filter(|c| "WUBRG".contains(*c))
            .map(|c| pale(&c.to_string()))
            .collect();
        let plain = pale("");
        self.painter.circle(
            self.at(center),
            radius,
            *colors.first().unwrap_or(&plain),
            rim,
        );
        if let [_, second, ..] = colors[..] {
            let half = (0..=12).map(|i| {
                let angle = std::f32::consts::PI * (i as f32 / 12.0 - 0.25);
                center + (radius - rim.width / 2.0) * vec2(angle.cos(), angle.sin())
            });
            self.shape(half, second, Stroke::NONE);
        }
        if size > 14.0 {
            let shine = center - Vec2::splat(radius * 0.28);
            self.painter.circle_filled(
                self.at(shine),
                radius * 0.55,
                Color32::from_white_alpha(46),
            );
        }
        let text = match symbol {
            "T" => "⟳",
            "Q" => "⟲",
            _ => symbol,
        };
        self.centered(
            center,
            text,
            size * if text.chars().count() > 2 { 0.5 } else { 0.84 },
            INK,
        );
    }

    fn stamp(&self, rect: Rect, texture: TextureId, tint: Color32) {
        self.picture(
            rect,
            texture,
            Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
            tint,
        );
    }

    /// Fills a box with one share of a picture, trimming what hangs over the edges. More comes off
    /// the bottom than the top, because heads are at the top.
    fn art(
        &self,
        rect: Rect,
        texture: TextureId,
        picture: Vec2,
        share: &std::ops::Range<f32>,
        zoom: f32,
    ) {
        let own = vec2(picture.x * (share.end - share.start), picture.y);
        let scale = (rect.width() / own.x).max(rect.height() / own.y) * zoom;
        let shown = rect.size() / (own * scale);
        let trimmed = (Vec2::splat(1.0) - shown) * vec2(0.5, 0.08);
        let across = |x: f32| share.start + x * (share.end - share.start);
        let uv = Rect::from_min_max(
            pos2(across(trimmed.x), trimmed.y),
            pos2(across(trimmed.x + shown.x), trimmed.y + shown.y),
        );
        self.picture(rect, texture, uv, Color32::WHITE);
    }

    fn picture(&self, rect: Rect, texture: TextureId, uv: Rect, tint: Color32) {
        let mut mesh = Mesh::with_texture(texture);
        mesh.add_rect_with_uv(rect, uv, tint);
        for vertex in &mut mesh.vertices {
            vertex.pos = self.at(vertex.pos);
        }
        self.painter.add(mesh);
    }
}

/// A tile of bookbinding cloth: a quilted diamond pattern over a fine grain.
fn cloth(ctx: &Context) -> TextureHandle {
    const SIZE: usize = 128;
    let mut random = fastrand::Rng::with_seed(7); // the same cloth every time
    let mut pixels = Vec::with_capacity(SIZE * SIZE * 4);
    for y in 0..SIZE as i32 {
        for x in 0..SIZE as i32 {
            let seam = (x + y).rem_euclid(32).min((x - y).rem_euclid(32));
            let weave = if (x + y) % 2 == 0 { 5 } else { -5 };
            let shade = random.i32(-9..=9)
                + weave
                + if seam < 2 {
                    -44
                } else if seam < 4 {
                    24
                } else {
                    0
                };
            let light = if shade > 0 { 255 } else { 0 };
            pixels.extend([light, light, light, shade.unsigned_abs() as u8]);
        }
    }
    let options = TextureOptions::LINEAR_REPEAT.with_mipmap_mode(Some(TextureFilter::Linear));
    ctx.load_texture(
        "cloth",
        ColorImage::from_rgba_unmultiplied([SIZE, SIZE], &pixels),
        options,
    )
}

/// An expansion symbol in the color Magic uses for the rarity, outlined to show on any background.
fn set_symbol(pen: &Pen, center: Pos2, symbol: TextureId, size: f32, rarity: &str) {
    let (color, outline) = match rarity {
        "uncommon" => (Color32::from_rgb(176, 192, 204), COVER),
        "rare" => (Color32::from_rgb(222, 182, 84), COVER),
        "mythic" | "bonus" => (Color32::from_rgb(230, 92, 30), COVER),
        "special" => (Color32::from_rgb(160, 112, 196), COVER),
        _ => (Color32::from_rgb(20, 18, 17), PARCHMENT),
    };
    let edge = (size * 0.05).max(0.8);
    let area = Rect::from_center_size(center, Vec2::splat(size - 2.0 * edge));
    for i in 0..8 {
        let offset = edge * Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_4);
        pen.stamp(area.translate(offset), symbol, outline);
    }
    pen.stamp(area, symbol, color);
}

pub fn paint_set_symbol(painter: &Painter, area: Rect, symbol: TextureId, rarity: &str) {
    let pen = Pen {
        painter,
        center: area.center(),
        angle: 0.0,
        width: 0.0,
        zoomed: false,
    };
    set_symbol(&pen, area.center(), symbol, area.width(), rarity);
}

fn symbols(cost: &str) -> impl DoubleEndedIterator<Item = &str> {
    cost.split(['{', '}'])
        .filter(|s| !s.is_empty() && *s != " // ")
}

/// Mana symbols as colored dots, ending at `right`. Returns the width used.
pub fn paint_mana(painter: &Painter, right: Pos2, cost: &str, size: f32) -> f32 {
    mana(
        &Pen {
            painter,
            center: right,
            angle: 0.0,
            width: 0.0,
            zoomed: false,
        },
        right,
        cost,
        size,
    )
}

fn mana(pen: &Pen, right: Pos2, cost: &str, size: f32) -> f32 {
    let step = size * 1.08;
    let mut width = 0.0;
    for symbol in symbols(cost).rev() {
        pen.symbol(right - vec2(size / 2.0 + width, -size / 2.0), symbol, size);
        width += step;
    }
    width
}

type Key = (u64, u32, u32, u32);

/// Paints cards. Fitting the text is slow to repeat every frame, so the results are kept.
pub struct Printer {
    fitted: HashMap<Key, Rc<Layout>>,
    cloth: Option<TextureHandle>,
    set_folder: PathBuf,
    set_symbols: HashMap<String, Option<TextureHandle>>,
    /// The color of card backs, and their darker lower edge.
    pub back: [Color32; 2],
    /// Set while the large view is painted.
    pub zoomed: bool,
    /// Whether to print flavor text and reminders.
    wording: (bool, bool),
}

impl Printer {
    pub fn new(set_folder: PathBuf) -> Self {
        Self {
            fitted: HashMap::new(),
            cloth: None,
            set_folder,
            set_symbols: HashMap::new(),
            back: Settings::back_colors(0),
            wording: (true, true),
            zoomed: false,
        }
    }

    /// An expansion's symbol in white, to be tinted where it is drawn. Loaded on first use.
    pub fn set_symbol(&mut self, ctx: &Context, code: &str) -> Option<TextureId> {
        let load = || {
            let picture = draw_svg(
                &fs::read(self.set_folder.join(format!("set-{code}.svg"))).ok()?,
                128,
            )?;
            let white: Vec<u8> = picture.pixels().iter().flat_map(|p| [p.a(); 4]).collect();
            let picture = ColorImage::from_rgba_premultiplied(picture.resolution(), &white);
            let options = TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear));
            Some(ctx.load_texture(code, picture, options))
        };
        self.set_symbols
            .entry(code.into())
            .or_insert_with(load)
            .as_ref()
            .map(TextureHandle::id)
    }

    /// The back of a card: the same binding, with a brass diamond in the middle.
    pub fn paint_back(&mut self, painter: &Painter, rect: Rect, angle: f32) {
        let w = rect.width().min(rect.height());
        let pen = Pen {
            painter,
            center: rect.center(),
            angle,
            width: w,
            zoomed: false,
        };
        let brass = Stroke::new((w * 0.008).max(0.8), BRASS);
        let [color, shade] = self.back;
        pen.block(rect, w * 0.047, COVER);
        let cover = rect.shrink(w * BORDER);
        pen.blend(cover, [color, color, shade, shade]);
        pen.cloth(
            cover,
            self.cloth.get_or_insert_with(|| cloth(painter.ctx())).id(),
            (w * 0.3).max(48.0),
        );
        pen.plate(cover, 0.0, Color32::TRANSPARENT, brass);
        pen.plate(
            cover.shrink(w * 0.05),
            w * 0.08,
            Color32::TRANSPARENT,
            brass,
        );
        pen.diamond(rect.center(), w * 0.24, COVER, brass);
        pen.diamond(rect.center(), w * 0.18, color, brass);
        pen.diamond(rect.center(), w * 0.06, BRASS, Stroke::NONE);
    }

    pub fn show(&mut self, flavor: bool, reminders: bool) {
        if self.wording != (flavor, reminders) {
            self.wording = (flavor, reminders);
            self.fitted.clear();
        }
    }

    /// `art` is the size of the picture, once it has loaded.
    pub fn layout(
        &mut self,
        ctx: &Context,
        card: &CardInfo,
        side: usize,
        width: f32,
        art: Option<Vec2>,
    ) -> Rc<Layout> {
        if self.fitted.len() > 3000 {
            self.fitted.clear();
        }
        let ratio = art.map_or_else(|| usual_ratio(card, side), |size| size.x / size.y);
        // By what is printed, because a card's numbers can be changed.
        let mut face = DefaultHasher::new();
        let printed = &card.faces[side];
        (&card.id, side, &printed.name, &printed.text, &printed.stats).hash(&mut face);
        let key = (
            face.finish(),
            width.to_bits(),
            ratio.to_bits(),
            ctx.pixels_per_point().to_bits(),
        );
        let wording = self.wording;
        let new = || {
            Rc::new(ctx.fonts_mut(|fonts| typeset::fit(card, side, width, ratio, wording, fonts)))
        };
        Rc::clone(self.fitted.entry(key).or_insert_with(new))
    }

    /// Draws a card and returns the keyword under the pointer, if any.
    pub fn paint(
        &mut self,
        painter: &Painter,
        upright: Rect,
        angle: f32,
        card: &CardInfo,
        side: usize,
        art: Option<(TextureId, Vec2)>,
    ) -> Option<Keyword> {
        let ctx = painter.ctx();
        let layout = self.layout(ctx, card, side, upright.width(), art.map(|(_, size)| size));
        let pen = Pen {
            painter,
            center: upright.center(),
            angle,
            width: upright.width(),
            zoomed: self.zoomed,
        };
        let pointer = ctx
            .pointer_latest_pos()
            .filter(|p| painter.clip_rect().contains(*p));
        let pointer = pointer
            .map(|p| pen.center + Rot2::from_angle(-angle) * (p - pen.center))
            .filter(|p| upright.contains(*p));
        let press = Press {
            pen,
            card,
            layout: &layout,
            corner: upright.min.to_vec2(),
            thin: (upright.width() * 0.004).max(0.8),
            cloth: self.cloth.get_or_insert_with(|| cloth(ctx)).id(),
            set_symbol: self.set_symbol(ctx, &card.set_code),
            art,
            pointer,
        };
        press.cover(upright);
        let mut hit = None;
        for panel in &layout.panels {
            hit = hit.or(press.panel(panel));
        }
        if let Some(page) = &layout.shared {
            hit = hit.or(press.page(page));
        }
        press.fold();
        press.clasp(&card.faces[side]);
        press.credits(&card.faces[side], upright);
        hit
    }
}

/// The shape a card's picture most likely has, until it has loaded.
fn usual_ratio(card: &CardInfo, side: usize) -> f32 {
    let kind = &card.faces[side].type_line;
    if kind.contains("Saga") && kind.contains("Creature") {
        0.56
    } else if ["Saga", "Class", "Case"]
        .iter()
        .any(|tall| kind.contains(tall))
    {
        0.41
    } else if card.layout == "split" {
        2.87
    } else {
        1.37
    }
}

/// The cloth's color on the left and right. Two-color cards blend from one to the other.
fn cover_colors(card: &CardInfo, face: &Face) -> (Color32, Color32) {
    let land = face.kind() == Kind::Land;
    let mut colors = face.colors.clone();
    if land {
        // A land's color is the mana it makes and the colors in its rules.
        colors = "WUBRG"
            .chars()
            .filter(|&c| card.color_identity.contains(c) || card.produced_mana.contains(c))
            .collect();
        // Each side of a two-sided land makes its own mana.
        let own: String = colors
            .chars()
            .filter(|c| face.text.contains(&format!("{{{c}}}")))
            .collect();
        if card.faces.len() > 1 && !own.is_empty() {
            colors = own;
        }
    }
    let (left, right) = blend_of(&colors);
    let earth = |c| {
        if land {
            mix(c, Color32::from_rgb(104, 82, 58), 0.3)
        } else {
            c
        }
    };
    (earth(left), earth(right))
}

fn blend_of(colors: &str) -> (Color32, Color32) {
    let color = |letter: char| match letter {
        'W' => Color32::from_rgb(222, 213, 186),
        'U' => Color32::from_rgb(44, 92, 142),
        'B' => Color32::from_rgb(66, 56, 74),
        'R' => Color32::from_rgb(152, 56, 40),
        'G' => Color32::from_rgb(46, 104, 64),
        _ => Color32::from_rgb(166, 124, 50),
    };
    match colors.chars().collect::<Vec<_>>()[..] {
        [] => (
            Color32::from_rgb(112, 118, 124),
            Color32::from_rgb(112, 118, 124),
        ),
        [one] => (color(one), color(one)),
        // White goes on the right, so the type line is always light letters on a darker color.
        ['W', two] => (color(two), color('W')),
        [one, two] => (color(one), color(two)),
        _ => (color('*'), color('*')),
    }
}

/// Dark or light letters, whichever shows better on the cloth.
fn lettering(cloth: Color32) -> Color32 {
    if cloth.intensity() > 0.55 {
        INK
    } else {
        PARCHMENT
    }
}

/// One card being painted.
struct Press<'a> {
    pen: Pen<'a>,
    card: &'a CardInfo,
    layout: &'a Layout,
    /// Where the card's top left corner is.
    corner: Vec2,
    /// The thinnest line on the card.
    thin: f32,
    cloth: TextureId,
    set_symbol: Option<TextureId>,
    art: Option<(TextureId, Vec2)>,
    /// Where the pointer is, if it is on the card, as if the card were upright.
    pointer: Option<Pos2>,
}

impl Press<'_> {
    fn colors(&self, face: usize) -> (Color32, Color32) {
        cover_colors(self.card, &self.card.faces[face])
    }

    fn legendary(&self, face: usize) -> bool {
        self.card.faces[face].type_line.contains("Legendary")
    }

    /// The cover: a dark edge, colored cloth and brass edging. Legendary cards get a second brass
    /// line and a stud in each corner.
    fn cover(&self, upright: Rect) {
        let (pen, w) = (&self.pen, self.layout.width);
        let brass = Stroke::new(self.thin, BRASS);
        pen.block(upright, w * 0.047, COVER);
        let cover = self.layout.cover.translate(self.corner);
        let panels = &self.layout.panels;
        for (n, panel) in panels.iter().enumerate() {
            let middle =
                |a: &Panel, b: &Panel| (a.area.bottom() + b.area.top()) / 2.0 + self.corner.y;
            let top = if n == 0 {
                cover.top()
            } else {
                middle(&panels[n - 1], panel)
            };
            let bottom = panels
                .get(n + 1)
                .map_or(cover.bottom(), |next| middle(panel, next));
            let area = Rect::from_x_y_ranges(cover.x_range(), top..=bottom);
            let (left, right) = self.colors(panel.face);
            let color = mix(left, right, 0.5);
            let shade = |c: Color32| mix(c, COVER, 0.34);
            let half = area.split_left_right_at_fraction(0.5);
            pen.blend(half.0, [left, color, shade(left), shade(color)]);
            pen.blend(half.1, [color, right, shade(color), shade(right)]);
        }
        pen.cloth(cover, self.cloth, (w * 0.3).max(48.0));
        pen.plate(cover, 0.0, Color32::TRANSPARENT, brass);
        if self.legendary(panels[0].face) {
            pen.plate(cover.shrink(w * 0.011), 0.0, Color32::TRANSPARENT, brass);
            for corner in [
                cover.left_top(),
                cover.right_top(),
                cover.left_bottom(),
                cover.right_bottom(),
            ] {
                let center = corner + (cover.center() - corner).normalized() * w * 0.012;
                pen.diamond(center, w * 0.02, BRASS, Stroke::new(self.thin, COVER));
            }
        }
    }

    fn panel(&self, panel: &Panel) -> Option<Keyword> {
        let (pen, w, thin) = (&self.pen, self.layout.width, self.thin);
        let face = &self.card.faces[panel.face];
        let (left, right) = self.colors(panel.face);
        let color = mix(left, right, 0.5);
        let book = w >= BOOK_FONT_FROM;

        let edge = if self.legendary(panel.face) {
            BRASS
        } else {
            COVER
        };
        let name = panel.name.translate(self.corner);
        let cost_shown = pen.name_plate(
            name,
            face,
            mix(PARCHMENT, color, 0.1),
            Stroke::new(thin * 1.4, edge),
            panel.title,
        );

        // Art, in a brass frame with a shadow along the top
        let art = panel.art.translate(self.corner);
        if art.is_positive() {
            pen.block(art, 0.0, mix(color, COVER, 0.5));
            if let Some((texture, size)) = self.art {
                // Pictures of planeswalkers still have the round top corners of their window.
                let zoom = if face.kind() == Kind::Planeswalker {
                    1.09
                } else {
                    1.0
                };
                pen.art(art, texture, size, &panel.share, zoom);
            }
            let shadow = Color32::from_black_alpha(90);
            let band = Rect::from_min_size(art.min, vec2(art.width(), w * 0.025));
            pen.blend(
                band,
                [shadow, shadow, Color32::TRANSPARENT, Color32::TRANSPARENT],
            );
            pen.plate(
                art,
                0.0,
                Color32::TRANSPARENT,
                Stroke::new(thin * 1.8, BRASS),
            );
        }
        if !cost_shown {
            let count = symbols(&face.mana_cost).count().max(1) as f32;
            let size = (panel.title * 1.2).min((art.width() - w * 0.04) / count / 1.08);
            mana(
                pen,
                art.right_top() + vec2(-w * 0.02, w * 0.025),
                &face.mana_cost,
                size,
            );
        }

        // Type, lettered straight onto the cloth, with the expansion symbol in its rarity's color
        let kind = panel.kind.translate(self.corner);
        let ink = lettering(left);
        let size = (panel.title * 0.92).max(SMALLEST);
        let mut start = pos2(kind.left() + w * 0.022, kind.center().y);
        let mut room = kind.width() - w * 0.04;
        if let Some(symbol) = self.set_symbol.filter(|_| book) {
            let size = kind.height() * 0.84;
            set_symbol(
                pen,
                kind.right_center() - vec2(w * 0.02 + size / 2.0, 0.0),
                symbol,
                size,
                &self.card.rarity,
            );
            room -= size + w * 0.02;
        }
        // A color indicator is the color of a card that has no mana cost (204).
        for letter in face.color_indicator.chars() {
            let dot = match letter {
                'W' => Color32::from_rgb(249, 242, 212),
                'U' => Color32::from_rgb(38, 124, 196),
                'B' => Color32::from_rgb(38, 32, 34),
                'R' => Color32::from_rgb(218, 62, 44),
                _ => Color32::from_rgb(22, 130, 74),
            };
            let radius = size * 0.32;
            pen.painter.circle(
                pen.at(start + vec2(radius, 0.0)),
                radius,
                dot,
                Stroke::new(thin.max(1.0), PARCHMENT),
            );
            start.x += radius * 2.7;
            room -= radius * 2.7;
        }
        if !face.color_indicator.is_empty() {
            start.x += size * 0.1;
        }
        let full = tidy(&face.type_line);
        let main = full.trim_start_matches("Legendary ");
        let subtypes = main
            .split_once("—")
            .map_or(main, |(_, subtypes)| subtypes.trim());
        // What there is no room for is still in the large view.
        let more = if self.layout.cut && panel.pages.is_empty() {
            " …"
        } else {
            ""
        }; // none of its text fits
        let text = [full.as_str(), main]
            .into_iter()
            .find(|text| pen.fits(&format!("{text}{more}"), room))
            .unwrap_or(subtypes);
        let text = &format!("{text}{more}");
        if lettering(left) != lettering(right) {
            // Light letters that run onto a white half need a dark outline.
            for i in 0..8 {
                let offset =
                    (w * 0.004).max(0.9) * Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_4);
                pen.line(start + offset, room, text, Style::Bold, size, COVER);
            }
        }
        pen.line(start, room, text, Style::Bold, size, ink);

        let mut hit = None;
        for page in &panel.pages {
            hit = hit.or(self.page(page));
        }
        hit
    }

    fn page(&self, page: &Page) -> Option<Keyword> {
        let (pen, w, thin) = (&self.pen, self.layout.width, self.thin);
        let brass = Stroke::new(thin, BRASS);
        let (left, right) = self.colors(page.face);
        let color = mix(left, right, 0.5);
        let plate = mix(PARCHMENT, color, 0.1);
        let sheet = page.rect.translate(self.corner);
        pen.plate(sheet, w * 0.02, plate, Stroke::NONE);
        if w >= 200.0 {
            pen.plate(
                sheet.shrink(w * 0.01),
                w * 0.016,
                Color32::TRANSPARENT,
                Stroke::new(thin * 0.8, BRASS.gamma_multiply(0.7)),
            );
        }
        let origin = page.origin + self.corner;
        let place = |rect: &Rect| rect.translate(origin.to_vec2());
        let mut hit = None;
        for item in &page.items {
            match item {
                Item::Text {
                    pos,
                    words,
                    job,
                    size,
                } => hit = hit.or(pen.words(origin + *pos, words, job, *size, self.pointer)),
                Item::Tab { rect, text } => {
                    pen.plate(
                        place(rect),
                        rect.height() * 0.24,
                        mix(color, COVER, 0.45),
                        brass,
                    );
                    pen.centered(place(rect).center(), text, rect.height() * 0.82, PARCHMENT);
                }
                Item::Band {
                    rect,
                    colors,
                    strong,
                } => {
                    let own = colors
                        .as_ref()
                        .map(|colors| blend_of(colors))
                        .map_or(color, |(left, right)| mix(left, right, 0.5));
                    // Dark enough for light letters, even when the color is white.
                    let deep = if lettering(own) == INK { 0.62 } else { 0.3 };
                    let fill = if *strong {
                        mix(own, COVER, deep)
                    } else {
                        mix(plate, own, 0.32)
                    };
                    let area = place(rect);
                    let cut = if area.top() - sheet.top() < 1.0 {
                        w * 0.02
                    } else {
                        0.0
                    }; // follow the page's corners
                    let (l, t, r, b) = (area.left(), area.top(), area.right(), area.bottom());
                    pen.shape(
                        [
                            (l + cut, t),
                            (r - cut, t),
                            (r, t + cut),
                            (r, b),
                            (l, b),
                            (l, t + cut),
                        ]
                        .map(|(x, y)| pos2(x, y)),
                        fill,
                        Stroke::NONE,
                    );
                }
                Item::Stats { rect, text } => {
                    pen.clasp(place(rect), text, rect.height() * 0.76, thin * 1.2)
                }
                Item::Rule { from, width } => {
                    let line = Rect::from_min_size(origin + *from, vec2(*width, thin.max(1.0)));
                    let half = line.split_left_right_at_fraction(0.5);
                    pen.blend(half.0, [plate, BRASS, plate, BRASS]);
                    pen.blend(half.1, [BRASS, plate, BRASS, plate]);
                }
            }
        }
        if let Some(symbol) = &self.layout.symbol {
            let radius = sheet.height().min(w) * 0.36;
            pen.diamond(sheet.center(), radius, mix(plate, color, 0.4), brass);
            pen.symbol(sheet.center(), symbol, radius * 1.05);
        }
        pen.plate(
            sheet,
            w * 0.02,
            Color32::TRANSPARENT,
            Stroke::new(thin * 1.4, COVER),
        );
        hit
    }

    /// A folded corner in the color of the other side, on cards that have one.
    fn fold(&self) {
        let Some((corner, other)) = self.layout.fold else {
            return;
        };
        let (pen, corner) = (&self.pen, corner + self.corner);
        let (left, right) = self.colors(other);
        let size = typeset::fold_size(self.layout.width);
        let (below, beside, inside) = (
            corner + vec2(size, 0.0),
            corner - vec2(0.0, size),
            corner + vec2(size, -size),
        );
        pen.shape(
            [below, beside, corner],
            mix(left, right, 0.5),
            Stroke::new(self.thin, COVER),
        );
        pen.shape(
            [below, inside, beside],
            mix(PARCHMENT, BRASS, 0.25),
            Stroke::new(self.thin, COVER),
        );
    }

    /// Power and toughness, loyalty or defense on a clasp at the bottom right.
    fn clasp(&self, face: &Face) {
        let Some((area, size)) = self.layout.clasp else {
            return;
        };
        let (pen, area, line) = (&self.pen, area.translate(self.corner), self.thin * 1.6);
        let lights = &self.card.attraction_lights;
        if lights.is_empty() {
            return pen.clasp(area, &face.stats, size, line);
        }
        // An Attraction is visited when the die shows one of its lit numbers (717.3).
        pen.plate(area, area.height() / 2.0, COVER, Stroke::new(line, BRASS));
        for number in 1..=6 {
            let center = area.center() + vec2((number as f32 - 3.5) * size, 0.0);
            let lit = lights.contains(&number.to_string());
            if lit {
                pen.painter.circle_filled(pen.at(center), size * 0.5, BRASS);
            }
            let ink = if lit {
                INK
            } else {
                PARCHMENT.gamma_multiply(0.45)
            };
            pen.centered(center, &number.to_string(), size * 0.88, ink);
        }
    }

    /// The artist and copyright, in the bottom border.
    fn credits(&self, face: &Face, upright: Rect) {
        let (pen, w) = (&self.pen, self.layout.width);
        if w < CREDITS_FROM {
            return;
        }
        let cover = self.layout.cover.translate(self.corner);
        let room = cover.width() / 2.0 - w * 0.015;
        let y = (cover.bottom() + upright.bottom()) / 2.0;
        let mut credit = format!(
            "{} {}",
            self.card.set_code.to_uppercase(),
            self.card.collector_number
        );
        if !face.artist.is_empty() {
            credit = format!("{credit} · {}", tidy(&face.artist));
        }
        let rights = format!("™ & © {} Wizards of the Coast", self.card.year);
        for (text, at_right) in [(credit, false), (rights, true)] {
            let natural = pen.natural(&text, Style::Rules, w * 0.028);
            let size = w * 0.028 * (room / natural).min(1.0);
            let left = if at_right {
                cover.right() - pen.natural(&text, Style::Rules, size)
            } else {
                cover.left()
            };
            pen.line(
                pos2(left, y),
                room + 2.0,
                &text,
                Style::Rules,
                size,
                PARCHMENT.gamma_multiply(0.85),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::sample;

    #[test]
    fn symbols_find_their_files() {
        assert_eq!(
            ["W/U", "g/P", "10", "½"].map(symbol_file),
            ["WU", "GP", "10", "HALF"]
        );
        let svg = b"<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 10 10'><rect width='10' height='10' fill='red'/></svg>";
        assert_eq!(
            draw_svg(svg, 128).unwrap().pixels()[0],
            Color32::from_rgb(255, 0, 0)
        );
        assert!(draw_svg(b"not a picture", 128).is_none());
    }

    #[test]
    fn only_full_circles_get_a_dark_edge() {
        let picture = |shape: &str| {
            draw_svg(
                format!(
                    "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 10 10'>{shape}</svg>"
                )
                .as_bytes(),
                64,
            )
            .unwrap()
        };
        assert!(is_round(&picture("<circle cx='5' cy='5' r='5'/>")));
        assert!(!is_round(&picture("<circle cx='5' cy='5' r='3'/>")));
        assert!(!is_round(&picture("<path d='M0 0H5V10H0z'/>")));
    }

    #[test]
    fn covers_show_the_colors_that_matter() {
        let mut land = sample("City", "Land", "");
        assert_eq!(
            cover_colors(&land, &land.faces[0]).0,
            cover_colors(&land, &land.faces[0]).1
        );
        land.produced_mana = "WUBRG".into();
        let gold = blend_of("WUB").0;
        assert_eq!(
            cover_colors(&land, &land.faces[0]).0,
            mix(gold, Color32::from_rgb(104, 82, 58), 0.3)
        );
        assert_eq!(blend_of("WU"), (blend_of("U").0, blend_of("W").0)); // light letters need the dark color first
    }
}
