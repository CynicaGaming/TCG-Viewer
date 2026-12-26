//! Sets a card in type: what is italic, where symbols and keywords sit, what stands on a tab or
//! a band, and how large it can all be. `drawn` paints the result.

use std::ops::Range;

use eframe::egui::{
    Color32, FontFamily, FontId, Pos2, Rect, TextFormat, Vec2,
    epaint::text::FontsView,
    pos2,
    text::{Galley, LayoutJob},
    vec2,
};

use crate::{
    CARD_RATIO, INK,
    cards::{CardInfo, Face},
    keywords::{self, Keyword},
};

/// Stands in for a mana symbol so that it takes its place in the line. The fonts in `data/fonts`
/// have a blank letter for it, 0.96 times as wide as the text is high.
const SYMBOL: char = '\u{E000}';
/// Text is never smaller than this. Whole paragraphs are left out instead.
pub const SMALLEST: f32 = 9.5;
/// Cards narrower than this use the plain interface font, which reads better when tiny.
pub const BOOK_FONT_FROM: f32 = 150.0;
/// An Adventure gets a page beside its creature from this width. Below it, it goes underneath.
const TWO_PAGES_FROM: f32 = 250.0;
const LINE: f32 = 1.16;
/// The black border, as a part of the card's width.
pub const BORDER: f32 = 0.045;
/// The artist and copyright are printed in the bottom border from this width, which makes it
/// deeper. Scryfall asks for them beside cropped art, and smaller cards show them in the Alt view.
pub const CREDITS_FROM: f32 = 200.0;
pub const KEYWORD: Color32 = Color32::from_rgb(158, 50, 14);
pub const PARCHMENT: Color32 = Color32::from_rgb(243, 235, 216);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Style {
    Rules,
    /// Italic or not, and in a color of its own.
    Keyword {
        italic: bool,
    },
    Italic,
    Bold,
}

/// `card` is the width of the card the text is on.
pub fn font(card: f32, style: Style, size: f32) -> FontId {
    let family = match style {
        _ if card < BOOK_FONT_FROM => FontFamily::Proportional,
        Style::Rules | Style::Keyword { italic: false } => FontFamily::Name("book".into()),
        Style::Italic | Style::Keyword { italic: true } => FontFamily::Name("book italic".into()),
        Style::Bold => FontFamily::Name("book bold".into()),
    };
    FontId::new(size, family)
}

/// The character a printer would use for `c`, given the one before it and the text after it.
fn typographic(last: char, c: char, rest: &str) -> char {
    let opening = last.is_whitespace() || "([—“‘".contains(last);
    // An apostrophe can also start a word, as in 'til, so a quotation has to end somewhere.
    let ends = || {
        rest.match_indices('\'')
            .any(|(i, _)| !rest[i + 1..].starts_with(char::is_alphanumeric))
    };
    match c {
        '"' if opening => '“',
        '"' => '”',
        '\'' if opening && ends() => '‘',
        '\'' => '’',
        '-' if !last.is_alphanumeric()
            && rest.starts_with(|n: char| n.is_ascii_digit() || n == 'X') =>
        {
            '−'
        }
        ' ' if rest.starts_with('—') => '\u{A0}', // so a dash never starts a line
        '꞉' => ':',
        _ => c,
    }
}

/// Text with its styles, symbols and keywords worked out. Positions count characters,
/// because egui lays out exactly one glyph for each.
#[derive(Clone, Default)]
pub struct Words {
    pub text: String,
    /// The byte where each style starts.
    styles: Vec<(usize, Style)>,
    pub symbols: Vec<(usize, String)>,
    pub keywords: Vec<(Range<usize>, Keyword)>,
}

impl Words {
    /// `name` is the card's own name, which isn't searched for keywords. The first `lead` bytes
    /// are italic, and so is anything in parentheses.
    fn rules(text: &str, name: &str, lead: usize) -> Self {
        Self::set(text, Style::Rules, lead, &keywords::in_text(text, name))
    }

    pub fn plain(text: &str, style: Style) -> Self {
        Self::set(text, style, 0, &[])
    }

    fn set(text: &str, style: Style, lead: usize, keywords: &[(Range<usize>, Keyword)]) -> Self {
        // Asterisks and underscores around words turn italics on and off, unless one is missing.
        let paired = |mark| text.matches(mark).count() % 2 == 0;
        let mut words = Self::default();
        let (mut at, mut count, mut depth, mut turned, mut last) = (0, 0, 0, false, ' ');
        while let Some(c) = text[at..].chars().next() {
            let rest = &text[at..];
            let run = rest.chars().take_while(|&next| next == c).count();
            if "*_".contains(c) && run < 3 && paired(c) {
                turned ^= true;
                at += run;
                continue;
            }
            depth += usize::from(c == '(');
            let now = match style {
                Style::Rules if depth > 0 || at < lead || turned => Style::Italic,
                Style::Italic if turned => Style::Rules,
                _ => style,
            };
            // Reminder text already explains its keywords.
            let keyword = keywords
                .iter()
                .find(|(range, _)| depth == 0 && range.contains(&at));
            let now = match keyword {
                Some(_) => Style::Keyword {
                    italic: now == Style::Italic,
                },
                None => now,
            };
            if words.styles.last().is_none_or(|(_, style)| *style != now) {
                words.styles.push((words.text.len(), now));
            }
            if let Some((range, keyword)) = keyword {
                if range.start == at {
                    words.keywords.push((count..count, *keyword));
                }
                if let Some((marked, _)) = words.keywords.last_mut() {
                    marked.end = count + 1;
                }
            }
            depth -= usize::from(c == ')' && depth > 0);
            let (shown, length) = match rest.find('}').filter(|_| c == '{') {
                Some(end) => {
                    words.symbols.push((count, rest[1..end].into()));
                    (SYMBOL, end + 1)
                }
                None => {
                    let shown = typographic(last, c, &rest[c.len_utf8()..]);
                    let starts = !last.is_alphanumeric() && !"’-".contains(last);
                    let capital = keyword.is_some() && starts;
                    (
                        if capital {
                            shown.to_ascii_uppercase()
                        } else {
                            shown
                        },
                        c.len_utf8(),
                    )
                }
            };
            at += length;
            // No font here has these two, but g and an accent make the first.
            match shown {
                'ǵ' => words.text += "g\u{301}",
                '\u{336}' => continue,
                _ => words.text.push(shown),
            }
            count += if shown == 'ǵ' { 2 } else { 1 };
            last = shown;
        }
        words
    }

    /// Marks that more text follows than there was room for.
    fn more(&mut self) {
        self.text += "\u{A0}…";
    }

    pub fn job(&self, card: f32, size: f32, width: f32, color: Color32) -> LayoutJob {
        let mut job = LayoutJob::default();
        job.wrap.max_width = width;
        for (i, &(start, style)) in self.styles.iter().enumerate() {
            let end = self
                .styles
                .get(i + 1)
                .map_or(self.text.len(), |(next, _)| *next);
            let format = TextFormat {
                font_id: font(card, style, size),
                color: if matches!(style, Style::Keyword { .. }) {
                    KEYWORD
                } else {
                    color
                },
                line_height: Some(size * LINE),
                italics: matches!(style, Style::Italic | Style::Keyword { italic: true })
                    && card < BOOK_FONT_FROM, // the book font has its own
                ..Default::default()
            };
            job.append(&self.text[start..end], 0.0, format);
        }
        job
    }
}

/// Text for a single line, such as a name.
pub fn tidy(text: &str) -> String {
    Words::plain(text, Style::Bold).text
}

/// A paragraph on a band of color: a level, or the title of an Adventure.
struct Heading {
    /// Set at the right end.
    end: Words,
    /// Power and toughness on a clasp of their own, after `end`.
    stats: String,
    colors: Option<String>,
    strong: bool,
}

#[derive(Default)]
struct Paragraph {
    words: Words,
    /// Shown on a tab to the left: a loyalty cost, a chapter, a die roll.
    tab: String,
    /// Belongs to the tab of the paragraph before, so it lines up with that text.
    under: bool,
    bullet: bool,
    heading: Option<Heading>,
    /// Has a thin rule above it.
    rule: bool,
    /// Follows without a gap, as the lines of flavor text do.
    tight: bool,
}

/// Splits "+3: Destroy...", "I, II — Create..." and "10—19 | Draw..." into the tab and the rest.
fn split_tab(line: &str) -> (String, &str) {
    let number = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit() || c == 'X');
    let loyalty = |tab: &str| tab == "0" || tab.strip_prefix(['+', '−']).is_some_and(number);
    let chapter = |tab: &str| !tab.is_empty() && tab.chars().all(|c| "IVX, ".contains(c));
    let roll = |tab: &str| tab.len() <= 16 && tab.starts_with(|c: char| c.is_ascii_digit());
    let split = (line.split_once(": ").filter(|(tab, _)| loyalty(tab)))
        .or_else(|| line.split_once(" — ").filter(|(tab, _)| chapter(tab)))
        .or_else(|| line.split_once(" | ").filter(|(tab, _)| roll(tab)));
    split.map_or((String::new(), line), |(tab, rest)| {
        (chapters(&tab.replace(['—', '-'], "–")), rest)
    })
}

/// "I, II, III, IV" is so wide that it leaves no room for the text, so it becomes "I–IV".
fn chapters(tab: &str) -> String {
    const NUMBERS: [&str; 6] = ["I", "II", "III", "IV", "V", "VI"];
    let list: Vec<&str> = tab.split(", ").collect();
    let in_a_row = NUMBERS.windows(list.len()).any(|numbers| numbers == list);
    if list.len() > 2 && in_a_row {
        format!("{}–{}", list[0], list[list.len() - 1])
    } else {
        tab.into()
    }
}

/// Whether a word is too long for its line and continues on the next one.
fn splits_a_word(galley: &Galley) -> bool {
    galley.rows.windows(2).any(|rows| {
        let last = rows[0].row.glyphs.last().map(|glyph| glyph.chr);
        let next = rows[1].row.glyphs.first().map(|glyph| glyph.chr);
        !rows[0].ends_with_newline
            && last.is_some_and(char::is_alphanumeric)
            && next.is_some_and(|c| c.is_alphanumeric() || "!?.,;:’".contains(c))
    })
}

/// How many bytes at the start of a line are an ability word or a flavor word. Those are italic
/// (207.2c, 207.2d), unlike keywords and words the card itself gives a meaning.
fn italic_lead(line: &str, text: &str) -> usize {
    let start = if line.starts_with("• ") {
        "• ".len()
    } else {
        0
    };
    let Some((lead, _)) = line[start..].split_once(" — ") else {
        return 0;
    };
    let upright = !lead.contains(char::is_uppercase)
        || lead.contains(['{', '"', '('])
        || lead.ends_with(" choice")
        || ["Choose", "To solve", "Prize"]
            .iter()
            .any(|word| lead.starts_with(word))
        || text.lines().any(|other| {
            other.contains("choose ") && other.contains(lead) && !other.contains(line)
        })
        || keywords::all().any(|k| k.kind == "ability" && k.name.eq_ignore_ascii_case(lead));
    if upright { 0 } else { start + lead.len() }
}

/// Rules text without its reminders, unless reminders are all there is.
fn without_reminders(text: &str) -> String {
    let mut short = String::new();
    let mut depth = 0;
    for c in text.chars() {
        match c {
            '(' => depth += 1,
            ')' if depth > 0 => depth -= 1,
            _ if depth == 0 || c == '\n' => short.push(c),
            _ => {}
        }
    }
    let lines: Vec<&str> = short
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    if lines.is_empty() {
        text.into()
    } else {
        lines.join("\n")
    }
}

fn rules(text: &str, name: &str) -> Vec<Paragraph> {
    let band = |words: &str, end: &str, stats: &str, colors: Option<String>| Paragraph {
        words: Words::rules(words, name, 0),
        heading: Some(Heading {
            end: Words::plain(end, Style::Bold),
            stats: stats.into(),
            colors,
            strong: false,
        }),
        ..Default::default()
    };
    let mut all = Vec::new();
    // The last tab, while the text after it may still belong to it.
    let mut open = String::new();
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        if let Some(levels) = line.strip_prefix("LEVEL ") {
            let stats = lines
                .next_if(|next| next.contains('/') && next.len() < 8)
                .unwrap_or_default();
            all.push(band(
                &format!("Level {}", levels.replace('-', "–")),
                "",
                stats,
                None,
            ));
            continue;
        }
        if let Some((cost, level)) = line
            .split_once(": ")
            .filter(|(_, l)| l.starts_with("Level ") && l.len() < 10)
        {
            all.push(band(&format!("{cost}:"), level, "", None));
            continue;
        }
        if let Some((cost, rest)) = line
            .strip_prefix("Prototype ")
            .and_then(|rest| rest.split_once(" — "))
        {
            let (stats, reminder) = rest.split_once(' ').unwrap_or((rest, ""));
            let colors = "WUBRG".chars().filter(|&c| cost.contains(c)).collect();
            all.push(band("Prototype", cost, stats, Some(colors)));
            if !reminder.is_empty() {
                all.push(Paragraph {
                    words: Words::rules(reminder, name, 0),
                    tight: true,
                    ..Default::default()
                });
            }
            continue;
        }
        let (tab, rest) = split_tab(line);
        let bullet = rest.starts_with("• ") || rest.starts_with("+ ");
        if !tab.is_empty() {
            open.clone_from(&tab);
        } else if !bullet && !open.ends_with('+') {
            open.clear(); // only a Station level, such as 8+, goes on for several lines
        }
        all.push(Paragraph {
            words: Words::rules(rest, name, italic_lead(rest, text)),
            under: tab.is_empty() && !open.is_empty(),
            tab,
            bullet,
            rule: rest.starts_with("To solve — ") || rest.starts_with("Solved — "),
            ..Default::default()
        });
    }
    all
}

fn wording(text: &str, face: &Face, plan: &Plan) -> Vec<Paragraph> {
    let mut all = if plan.reminders {
        rules(text, &face.name)
    } else {
        rules(&without_reminders(text), &face.name)
    };
    let has_rules = !all.is_empty();
    for (i, line) in face.flavor.lines().filter(|_| plan.flavor).enumerate() {
        let words = Words::plain(line, Style::Italic);
        all.push(Paragraph {
            words,
            rule: i == 0 && has_rules,
            tight: i > 0,
            ..Default::default()
        });
    }
    all
}

/// The faces printed on the same side of the card as `side`, starting with that one.
fn halves(card: &CardInfo, side: usize) -> Vec<usize> {
    let others = (0..card.faces.len())
        .filter(|&i| i != side && card.faces[i].image == card.faces[side].image);
    std::iter::once(side).chain(others).collect()
}

/// The mana a basic land makes, which is shown as one large symbol instead of in words.
fn basic_mana(card: &CardInfo) -> Option<String> {
    let text = card.faces[0].text.trim_matches(['(', ')']);
    let symbol = text.strip_prefix("{T}: Add {")?.strip_suffix("}.")?;
    (card.is_basic() && symbol.len() == 1).then(|| symbol.into())
}

/// The folded corner that shows a card has another side.
pub fn fold_size(width: f32) -> f32 {
    (width * 0.07).max(12.0)
}

/// Something on a page. Positions start at the page's `origin`.
pub enum Item {
    Text {
        pos: Vec2,
        words: Words,
        job: LayoutJob,
        size: f32,
    },
    Tab {
        rect: Rect,
        text: String,
    },
    Band {
        rect: Rect,
        colors: Option<String>,
        strong: bool,
    },
    Stats {
        rect: Rect,
        text: String,
    },
    Rule {
        from: Vec2,
        width: f32,
    },
}

pub struct Page {
    pub rect: Rect,
    pub face: usize,
    pub origin: Pos2,
    pub items: Vec<Item>,
}

/// A name, picture, type line and text. Split cards have one for each half.
pub struct Panel {
    pub face: usize,
    pub area: Rect,
    pub name: Rect,
    pub art: Rect,
    /// How much of the picture this half shows, from left to right.
    pub share: Range<f32>,
    pub kind: Rect,
    pub title: f32,
    pub pages: Vec<Page>,
}

/// Where everything goes on one card at one size, measured from its top left corner.
pub struct Layout {
    pub width: f32,
    /// Everything inside the black border.
    pub cover: Rect,
    /// Where the power and toughness go, or the lights of an Attraction, and how large.
    pub clasp: Option<(Rect, f32)>,
    pub panels: Vec<Panel>,
    /// The line that belongs to both halves of a split card.
    pub shared: Option<Page>,
    /// The large symbol on a basic land.
    pub symbol: Option<String>,
    /// The bottom left corner that is folded to show there is another side, and that side.
    pub fold: Option<(Pos2, usize)>,
    /// Some text was left out because it didn't fit.
    pub cut: bool,
}

struct Plan {
    flavor: bool,
    reminders: bool,
    /// Whether tall pictures may stand beside the text.
    beside: bool,
    /// The most of the space shared by art and text that art may take.
    art: f32,
    /// Text sizes as a part of the card's width.
    largest: f32,
    smallest: f32,
    /// Paragraphs to keep.
    keep: usize,
}

/// What to try, best first. Large cards give up art to keep all their words. Smaller ones keep
/// the picture and drop flavor text, then reminders.
fn plans(width: f32) -> Vec<Plan> {
    // Flavor text, reminders, tall pictures beside the text, most art, largest and smallest text
    let table: &[(bool, bool, bool, f32, f32, f32)] = if width >= 400.0 {
        &[
            (true, true, true, 1.0, 0.053, 0.044),
            (true, true, true, 0.55, 0.047, 0.041),
            (true, true, true, 0.48, 0.043, 0.037),
            (true, true, true, 0.4, 0.04, 0.032),
            (true, true, true, 0.3, 0.036, 0.026),
            (false, true, true, 0.3, 0.032, 0.024),
            (false, false, false, 0.25, 0.03, 0.02),
        ]
    } else if width >= BOOK_FONT_FROM {
        &[
            (true, true, true, 1.0, 0.055, 0.044),
            (true, true, true, 0.55, 0.048, 0.041),
            (true, true, true, 0.48, 0.044, 0.035),
            (false, true, true, 0.55, 0.05, 0.036),
            (false, true, true, 0.45, 0.046, 0.034),
            (false, false, true, 0.55, 0.05, 0.034),
            (false, false, true, 0.4, 0.045, 0.034),
            (false, false, false, 0.45, 0.045, 0.0),
            (false, false, false, 0.3, 0.04, 0.0),
        ]
    } else if width >= 115.0 {
        &[
            (false, false, false, 0.7, 0.0, 0.0),
            (false, false, false, 0.5, 0.0, 0.0),
        ] // about the size of a hand
    } else {
        &[(false, false, false, 0.7, 0.0, 0.0)]
    };
    let plan = |&(flavor, reminders, beside, art, largest, smallest)| Plan {
        flavor,
        reminders,
        beside,
        art,
        largest,
        smallest,
        keep: usize::MAX,
    };
    table.iter().map(plan).collect()
}

struct Setter<'a, 'b> {
    fonts: &'a mut FontsView<'b>,
    card: f32,
    size: f32,
}

impl Setter<'_, '_> {
    fn measure(&mut self, words: &Words, size: f32, width: f32) -> Vec2 {
        self.fonts
            .layout_job(words.job(self.card, size, width, INK))
            .size()
    }

    /// Paragraphs one below the other. Returns the height they need. Bands reach `margin` further
    /// than the text on both sides, to the edges of the page.
    fn column(&mut self, paragraphs: Vec<Paragraph>, width: f32, margin: f32) -> (Vec<Item>, f32) {
        let size = self.size;
        let mut items = Vec::new();
        let mut tabs: f32 = 0.0;
        for paragraph in paragraphs.iter().filter(|p| !p.tab.is_empty()) {
            let tab = Words::plain(&paragraph.tab, Style::Bold);
            tabs = tabs
                .max(self.measure(&tab, size * 0.92, f32::INFINITY).x + size * 0.8)
                .max(size * 1.7);
        }
        let mut y = 0.0;
        let mut after_band = false;
        let mut split = false;
        for (i, paragraph) in paragraphs.into_iter().enumerate() {
            let Paragraph {
                mut words,
                tab,
                under,
                bullet,
                heading,
                rule,
                tight,
            } = paragraph;
            if rule {
                y += size * 0.42;
                items.push(Item::Rule {
                    from: vec2(0.0, y),
                    width,
                });
                y += size * 0.36;
            } else if i > 0 && !tight && !(after_band && heading.is_some()) {
                y += size
                    * if heading.is_some() || after_band {
                        0.3
                    } else {
                        0.4
                    };
            }
            after_band = heading.is_some();
            if let Some(Heading {
                end,
                stats,
                colors,
                strong,
            }) = heading
            {
                let color = if strong { PARCHMENT } else { INK };
                let mut right = width;
                let mut clasp = 0.0;
                if !stats.is_empty() {
                    clasp = self
                        .measure(&Words::plain(&stats, Style::Bold), size, f32::INFINITY)
                        .x
                        + size * 1.5;
                    right -= clasp + size * 0.4;
                }
                let end_size = self.measure(&end, size, f32::INFINITY);
                let end_left = right - end_size.x;
                if !end.text.is_empty() {
                    right = end_left - size * 0.4;
                }
                for (_, style) in &mut words.styles {
                    *style = Style::Bold;
                }
                // A long name shrinks, then does without "Legendary", then takes two lines.
                let mut fitting =
                    size * (right / self.measure(&words, size, f32::INFINITY).x).min(1.0);
                if fitting < SMALLEST
                    && let Some(short) = words.text.strip_prefix("Legendary ")
                {
                    words = Words::plain(short, Style::Bold);
                    fitting = size * (right / self.measure(&words, size, f32::INFINITY).x).min(1.0);
                }
                let fitting = fitting.max(SMALLEST.min(size));
                let height = self.measure(&words, fitting, right + 1.0).y;
                let band = Rect::from_min_size(
                    pos2(-margin, y),
                    vec2(width + 2.0 * margin, (height + size * 0.34).max(size * 1.5)),
                );
                items.push(Item::Band {
                    rect: band,
                    colors,
                    strong,
                });
                let middle = |height: f32| y + (band.height() - height) / 2.0;
                let job = words.job(self.card, fitting, right + 1.0, color);
                items.push(Item::Text {
                    pos: vec2(0.0, middle(height)),
                    words,
                    job,
                    size: fitting,
                });
                if !end.text.is_empty() {
                    let job = end.job(self.card, size, f32::INFINITY, color);
                    items.push(Item::Text {
                        pos: vec2(end_left, middle(end_size.y)),
                        words: end,
                        job,
                        size,
                    });
                }
                if !stats.is_empty() {
                    let rect = Rect::from_min_size(
                        pos2(width - clasp, middle(size * 1.3)),
                        vec2(clasp, size * 1.3),
                    );
                    items.push(Item::Stats { rect, text: stats });
                }
                y += band.height();
                continue;
            }
            let left = if !tab.is_empty() || under {
                tabs + size * 0.5
            } else {
                0.0
            };
            if !tab.is_empty() {
                let rect = Rect::from_min_size(pos2(0.0, y + size * 0.02), vec2(tabs, size * 1.12));
                items.push(Item::Tab { rect, text: tab });
            }
            let mut job = words.job(self.card, size, width - left, INK);
            if bullet
                && let Some(first) = self.fonts.layout_job(job.clone()).rows[0].row.glyphs.get(2)
            {
                job.sections[0].wrap_indent = first.pos.x; // under the first letter after the bullet
            }
            let galley = self.fonts.layout_job(job.clone());
            split |= splits_a_word(&galley);
            let height = galley.size().y;
            items.push(Item::Text {
                pos: vec2(left, y),
                words,
                job,
                size,
            });
            y += height;
        }
        // Never fits, because a smaller size may keep its words whole.
        (items, if split { f32::INFINITY } else { y })
    }
}

/// Lays the card out at one text size, or gives up if the text doesn't fit.
fn arrange(
    card: &CardInfo,
    side: usize,
    width: f32,
    ratio: f32,
    plan: &Plan,
    size: f32,
    fonts: &mut FontsView,
) -> Option<Layout> {
    let mut setter = Setter {
        fonts,
        card: width,
        size,
    };
    let edge = width * 0.02;
    let gap = width * 0.012;
    let title = (width * 0.058).max(10.5);
    let parts = halves(card, side);
    let split = card.layout == "split" && parts.len() > 1;
    let basic = basic_mana(card);
    // A small one has no room for the symbol, and its picture says enough.
    let symbol = basic.clone().filter(|_| width >= BOOK_FONT_FROM);
    let border = width * BORDER;
    let below = if width >= CREDITS_FROM {
        width * 0.062
    } else {
        border
    };
    let cover = Rect::from_min_max(
        pos2(border, border),
        pos2(width - border, width / CARD_RATIO - below),
    );
    let mut body = cover.shrink(edge);
    let stats = &card.faces[side].stats;
    let high = title * 1.5;
    let (wide, large) = if !card.attraction_lights.is_empty() {
        (title * 6.8, title * 0.98)
    } else if !split && !stats.is_empty() {
        let large = title * if stats.len() > 7 { 0.95 } else { 1.25 };
        let words = Words::plain(stats, Style::Bold);
        (
            (setter.measure(&words, large, f32::INFINITY).x + high).max(width * 0.22),
            large,
        )
    } else {
        (0.0, 0.0)
    };
    // It hangs over the bottom of the page, and the text stays above it.
    let clasp = (wide > 0.0).then(|| {
        let corner = pos2(body.right(), cover.bottom() - edge * 0.5);
        body.max.y -= title * 0.55;
        (Rect::from_min_max(corner - vec2(wide, high), corner), large)
    });
    let over = |rect: &Rect| {
        clasp
            .map(|(clasp, _)| clasp)
            .filter(|clasp| clasp.shrink(0.5).intersects(*rect))
    };
    let (across, down) = (width * 0.031, width * 0.019); // from the edge of a page to its text
    let mut cut = false;
    let mut shorten = |mut paragraphs: Vec<Paragraph>| {
        if paragraphs.len() > plan.keep {
            paragraphs.truncate(plan.keep);
            while paragraphs.pop_if(|last| last.heading.is_some()).is_some() {}
            if let Some(last) = paragraphs.last_mut() {
                last.words.more();
            }
            cut = true;
        }
        paragraphs
    };

    // Fuse, and how to unlock a Room, are printed once for both halves.
    let last_line = |i: usize| card.faces[i].text.lines().last().unwrap_or_default();
    let shared_line = last_line(side);
    let is_shared =
        split && !shared_line.is_empty() && parts.iter().all(|&i| last_line(i) == shared_line);
    let mut shared = None;
    if is_shared && (plan.reminders || !shared_line.starts_with('(')) && plan.keep > 0 {
        let line = if plan.reminders {
            shared_line.into()
        } else {
            without_reminders(shared_line)
        };
        let (items, height) =
            setter.column(rules(&line, ""), body.width() - 2.0 * (gap + across), 0.0);
        let rect = Rect::from_min_max(
            pos2(body.left() + gap, body.bottom() - height - 2.0 * down),
            pos2(body.right() - gap, body.bottom()),
        );
        body.max.y = rect.top() - gap;
        shared = Some(Page {
            rect,
            face: side,
            origin: rect.min + vec2(across, down),
            items,
        });
    }

    let count = if split { parts.len() } else { 1 };
    let each = (body.height() - gap * (count - 1) as f32) / count as f32;
    let other = (0..card.faces.len()).find(|&i| card.faces[i].image != card.faces[side].image);
    let mut fold = None;
    let mut panels = Vec::new();
    for (n, &face) in parts.iter().take(count).enumerate() {
        let area = Rect::from_min_size(
            body.min + vec2(0.0, n as f32 * (each + gap)),
            vec2(body.width(), each),
        );
        let title = title.min(each * 0.13);
        let bar = title * 1.42;
        let name = Rect::from_min_size(area.min, vec2(area.width(), bar));
        let picture = area.shrink2(vec2(gap, 0.0)); // as wide as the pages
        // An Aftermath half has less of the picture, because it is printed sideways.
        let share = if split
            && card
                .faces
                .iter()
                .any(|face| face.text.contains("Aftermath"))
        {
            [0.0..0.613, 0.613..1.0][n.min(1)].clone()
        } else {
            n as f32 / count as f32..(n + 1) as f32 / count as f32
        };
        let ratio = ratio * (share.end - share.start);

        // What it says
        let own = &card.faces[face];
        let text = if is_shared {
            own.text.trim_end_matches(shared_line).trim_end()
        } else {
            &own.text
        };
        let mut texts = vec![(
            face,
            if basic.is_some() {
                Vec::new()
            } else {
                wording(text, own, plan)
            },
        )];
        for &half in parts.iter().skip(1).filter(|_| !split) {
            let second = &card.faces[half];
            let heading = |words: &str, end: &str, stats: &str, strong| Paragraph {
                words: Words::plain(words, Style::Bold),
                heading: Some(Heading {
                    end: Words::plain(end, Style::Bold),
                    stats: stats.into(),
                    colors: Some(second.colors.clone()),
                    strong,
                }),
                ..Default::default()
            };
            let mut below = vec![
                heading(&second.name, &second.mana_cost, "", true),
                heading(&second.type_line, "", &second.stats, false),
            ];
            below.extend(wording(&second.text, second, plan));
            if width >= TWO_PAGES_FROM && ["adventure", "prepare"].contains(&card.layout.as_str()) {
                texts.push((half, below));
            } else {
                texts[0].1.extend(below);
            }
        }
        if card.layout == "adventure" {
            texts.reverse(); // printed on the left page
        }
        let texts: Vec<_> = texts
            .into_iter()
            .map(|(face, paragraphs)| (face, shorten(paragraphs)))
            .collect();
        let blank = symbol.is_none() && texts.iter().all(|(_, paragraphs)| paragraphs.is_empty());

        // Where it goes. Tall pictures, and those of split cards, stand beside the text.
        let beside = plan.beside && !blank && (split || ratio < 0.8);
        let (art, mut kind, space);
        if beside {
            // Beside the clasp there is no room for "Enchantment Creature — Saga Elemental".
            let floor = clasp.map_or(area.bottom(), |(clasp, _)| clasp.top());
            kind = Rect::from_min_max(pos2(area.left(), floor - bar), pos2(area.right(), floor));
            let row = Rect::from_x_y_ranges(picture.x_range(), name.bottom() + gap..=kind.top());
            // Cards with three or five parts have no picture for each.
            let wide = if count > 2 {
                0.0
            } else {
                (row.height() * ratio).min(row.width() * (0.33 + 0.16 * plan.art))
            };
            if own.type_line.contains("Saga") {
                (space, art) = row.split_left_right_at_x(row.right() - wide);
            } else {
                (art, space) = row.split_left_right_at_x(row.left() + wide);
            }
        } else {
            let mut room = each - 2.0 * bar - gap;
            // On small cards the type needs the whole line, so it goes above the clasp.
            if let Some((clasp, _)) = clasp.filter(|_| blank && width < BOOK_FONT_FROM) {
                room -= area.bottom() - clasp.top();
            }
            let natural = picture.width() / ratio;
            let high = if blank {
                room
            } else {
                natural.min(room * plan.art)
            };
            art = Rect::from_min_size(
                pos2(picture.left(), name.bottom() + gap),
                vec2(picture.width(), high),
            );
            kind = Rect::from_min_size(pos2(area.left(), art.bottom()), vec2(area.width(), bar));
            space = Rect::from_min_max(pos2(picture.left(), kind.bottom()), picture.max);
        }

        if let Some(clasp) = over(&kind) {
            kind.max.x = clasp.left();
        }

        let mut pages = Vec::new();
        let columns = texts.len() as f32;
        let page_width = (space.width() - gap * 0.5 * (columns - 1.0)) / columns;
        for (i, (face, paragraphs)) in texts.into_iter().enumerate().filter(|_| !blank) {
            let rect = Rect::from_min_size(
                space.min + vec2(i as f32 * (page_width + gap * 0.5), 0.0),
                vec2(page_width, space.height()),
            );
            let headed = paragraphs.first().is_some_and(|p| p.heading.is_some());
            let mut inner = rect.shrink2(vec2(across, down));
            if let Some(clasp) = over(&rect) {
                inner.max.y = inner.max.y.min(clasp.top());
            }
            // The other side's name goes along the bottom of the last page.
            let mut turn = None;
            if let Some(other) = other.filter(|_| i as f32 + 1.0 == columns && n + 1 == count) {
                fold = Some((rect.left_bottom(), other));
                inner.max.y = inner.max.y.min(rect.bottom() - fold_size(width));
                if width >= TWO_PAGES_FROM {
                    let other = &card.faces[other];
                    let detail = if other.mana_cost.is_empty() {
                        &other.stats
                    } else {
                        &other.mana_cost
                    };
                    let words =
                        Words::plain(format!("{} {detail}", other.name).trim_end(), Style::Italic);
                    let small = (width * 0.034).max(SMALLEST);
                    let left = rect.left() + fold_size(width) + across * 0.3;
                    let room = over(&rect).map_or(rect.right(), |clasp| clasp.left())
                        - left
                        - across * 0.7;
                    let small =
                        small * (room / setter.measure(&words, small, f32::INFINITY).x).min(1.0);
                    let area = setter.measure(&words, small, f32::INFINITY);
                    let corner = pos2(left, rect.bottom() - area.y - down * 0.6);
                    turn = Some((corner, words, small));
                }
            }
            let (mut items, needed) = setter.column(paragraphs, inner.width(), across);
            if needed > inner.height() + 0.5 {
                return None;
            }
            let top = if headed {
                -down
            } else {
                (inner.height() - needed) / 2.0
            };
            let origin = inner.min + vec2(0.0, top);
            if let Some((corner, words, small)) = turn {
                let job = words.job(width, small, f32::INFINITY, INK);
                items.push(Item::Text {
                    pos: corner - origin,
                    words,
                    job,
                    size: small,
                });
            }
            pages.push(Page {
                rect,
                face,
                origin,
                items,
            });
        }
        if blank && n + 1 == count {
            fold = other.map(|other| (art.left_bottom(), other));
        }
        panels.push(Panel {
            face,
            area,
            name,
            art,
            share,
            kind,
            title,
            pages,
        });
    }
    Some(Layout {
        width,
        cover,
        clasp,
        panels,
        shared,
        symbol,
        fold,
        cut,
    })
}

/// Lays out a card, with its text as large as fits. `ratio` is the picture's width over its height.
/// `wording` is whether to print flavor text and reminders.
pub fn fit(
    card: &CardInfo,
    side: usize,
    width: f32,
    ratio: f32,
    wording: (bool, bool),
    fonts: &mut FontsView,
) -> Layout {
    let mut plans = plans(width);
    for plan in &mut plans {
        plan.flavor &= wording.0;
        plan.reminders &= wording.1;
    }
    for plan in &plans {
        // Half steps, so the font texture doesn't fill up with nearly equal sizes.
        let smallest = (2.0 * (width * plan.smallest).max(SMALLEST)).ceil();
        let steps = (2.0 * width * plan.largest - smallest).max(0.0) as u32;
        let mut at = |step: u32| {
            arrange(
                card,
                side,
                width,
                ratio,
                plan,
                (smallest + step as f32) / 2.0,
                fonts,
            )
        };
        let Some(mut best) = at(0) else { continue };
        let (mut fits, mut fails) = (0, steps + 1);
        while fits + 1 < fails {
            let middle = (fits + fails) / 2;
            match at(middle) {
                Some(layout) => (fits, best) = (middle, layout),
                None => fails = middle,
            }
        }
        return best;
    }
    // Still too long, so keep as many whole paragraphs as fit.
    let plan = plans.last_mut().expect("every width has a plan");
    let size = (width * plan.smallest).max(SMALLEST);
    let longest = card
        .faces
        .iter()
        .map(|f| f.text.lines().count())
        .sum::<usize>()
        + 2 * card.faces.len();
    (0..longest)
        .rev()
        .find_map(|keep| {
            plan.keep = keep;
            arrange(card, side, width, ratio, plan, size, fonts)
        })
        .expect("a card without text always fits")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{cards::sample, drawn};
    use eframe::egui::epaint::text::{Fonts, TextOptions};

    fn fitted(card: &CardInfo, width: f32, ratio: f32) -> Layout {
        let mut fonts = Fonts::new(TextOptions::default(), drawn::font_definitions());
        fit(
            card,
            0,
            width,
            ratio,
            (true, true),
            &mut fonts.with_pixels_per_point(1.0),
        )
    }

    fn bear(text: &str) -> CardInfo {
        let mut card = sample("Bear", "Creature — Bear", "G");
        card.faces[0].text = text.into();
        card
    }

    fn texts(layout: &Layout) -> Vec<&str> {
        let items = layout
            .panels
            .iter()
            .flat_map(|panel| &panel.pages)
            .flat_map(|page| &page.items);
        items
            .filter_map(|item| {
                if let Item::Text { words, .. } = item {
                    Some(words.text.as_str())
                } else {
                    None
                }
            })
            .collect()
    }

    #[test]
    fn words_know_their_styles_symbols_and_keywords() {
        let words = Words::rules(
            "{1}{W/U}: Gain first strike. (It deals {T} first strike damage.)",
            "Bear",
            0,
        );
        assert_eq!(
            words.text,
            format!(
                "{0}{0}: Gain First Strike. (It deals {0} first strike damage.)",
                SYMBOL
            )
        );
        assert_eq!(
            words.symbols,
            [(0, "1".into()), (1, "W/U".into()), (33, "T".into())]
        );
        // The one in the reminder isn't marked.
        assert_eq!(
            words
                .keywords
                .iter()
                .map(|(range, _)| (range.start, range.end))
                .collect::<Vec<_>>(),
            [(9, 21)]
        );
        let styles: Vec<Style> = words.styles.iter().map(|(_, style)| *style).collect();
        let keyword = Style::Keyword { italic: false };
        assert_eq!(styles, [Style::Rules, keyword, Style::Rules, Style::Italic]);
        assert_eq!(Words::plain("a { b", Style::Bold).text, "a { b"); // an unclosed brace must not hang
    }

    #[test]
    fn quotes_dashes_and_stars_look_printed() {
        let set = |text: &str| Words::plain(text, Style::Italic).text;
        assert_eq!(
            set("\"Let's go,\" she said. 'Now?'"),
            "“Let’s go,” she said. ‘Now?’"
        );
        assert_eq!(set("\"'Til then.\""), "“’Til then.”");
        assert_eq!(set("gets -1/-X, not co-op"), "gets −1/−X, not co-op");
        assert_eq!(set("Ward — Pay"), "Ward\u{A0}— Pay");
        assert_eq!(set("It was *so* big"), "It was so big");
        assert_eq!(set("Knight in _____ Armor *"), "Knight in _____ Armor *");
        assert_eq!(set("Volkan Baǵa"), "Volkan Bag\u{301}a");
    }

    #[test]
    fn tabs_hold_loyalty_chapters_and_die_rolls() {
        assert_eq!(
            split_tab("+3: Destroy target permanent."),
            ("+3".into(), "Destroy target permanent.")
        );
        assert_eq!(split_tab("−X: Draw."), ("−X".into(), "Draw."));
        assert_eq!(
            split_tab("I, II — Create a Knight."),
            ("I, II".into(), "Create a Knight.")
        );
        assert_eq!(split_tab("I, II, III, IV — Draw.").0, "I–IV");
        assert_eq!(split_tab("I, III — Draw.").0, "I, III");
        assert_eq!(split_tab("10—19 | Draw."), ("10–19".into(), "Draw."));
        assert_eq!(split_tab("8+ | Flying"), ("8+".into(), "Flying"));
        for plain in [
            "{T}: Add {G}.",
            "Landfall — Draw a card.",
            "+1/+1: odd",
            "Flying",
        ] {
            assert_eq!(split_tab(plain), (String::new(), plain));
        }
    }

    #[test]
    fn ability_and_flavor_words_are_italic_but_rules_words_are_not() {
        let siege = "As this enters, choose Khans or Dragons.\n• Khans — Draw.";
        assert_eq!(
            italic_lead("Landfall — Whenever a land enters, choose one —", ""),
            "Landfall".len()
        );
        assert_eq!(
            italic_lead("• Siege Monster — Roll a d20.", ""),
            "• Siege Monster".len()
        );
        for upright in [
            "Boast — {1}: Draw.",
            "To solve — Win.",
            "{2} — Draw.",
            "• 3 — flying",
            "Flying",
        ] {
            assert_eq!(italic_lead(upright, ""), 0, "{upright}");
        }
        assert_eq!(italic_lead("• Khans — Draw.", siege), 0);
    }

    #[test]
    fn reminders_are_dropped_unless_they_are_all_there_is() {
        assert_eq!(
            without_reminders("Flying (It flies.)\n(Remember.)\nHaste"),
            "Flying\nHaste"
        );
        assert_eq!(without_reminders("({T}: Add {G}.)"), "({T}: Add {G}.)");
    }

    #[test]
    fn levels_and_station_rows_group_their_text() {
        let set = rules(
            "LEVEL 1-2\n3/3\nFlying\n{2}{U}: Level 2\n8+ | Flying\nHaste",
            "x",
        );
        let band = |p: &Paragraph| {
            p.heading
                .as_ref()
                .map(|h| (p.words.text.clone(), h.end.text.clone(), h.stats.clone()))
        };
        assert_eq!(
            band(&set[0]),
            Some(("Level 1–2".into(), String::new(), "3/3".into()))
        );
        assert_eq!(band(&set[2]).map(|(_, end, _)| end), Some("Level 2".into()));
        assert_eq!((set[3].tab.as_str(), set[4].under), ("8+", true));
        // Lines after the last loyalty ability stand on their own.
        assert!(!rules("−3: Draw.\nThis can be your commander.", "x")[1].under);
    }

    #[test]
    fn long_text_takes_space_from_the_art_and_is_never_cut_mid_sentence() {
        let long = ["Whenever this creature attacks, draw a card."; 12].join("\n");
        let (short, wordy) = (
            fitted(&bear("Flying"), 548.0, 1.37),
            fitted(&bear(&long), 548.0, 1.37),
        );
        assert!(!short.cut && !wordy.cut);
        assert!(wordy.panels[0].art.height() < short.panels[0].art.height());
        let small = fitted(&bear(&format!("Flying\n{long}")), 100.0, 1.37);
        assert!(small.cut);
        assert_eq!(texts(&small), ["Flying\u{A0}…"]);
        // Without room for a single line, the art fills the card.
        assert!(
            fitted(&bear(&long.replace('\n', " ")), 100.0, 1.37).panels[0]
                .pages
                .is_empty()
        );
    }

    #[test]
    fn everything_stays_on_its_page() {
        let mut card = bear(
            "I — Draw a card.\nII, III — Create a 1/1 white Soldier creature token.\n• Option\nLEVEL 1-2\n1/1\nFlying",
        );
        card.faces[0].flavor = "Bears are *big*.\n—A bear".into();
        for (width, ratio) in [(600.0, 1.37), (274.0, 0.41), (180.0, 0.41), (90.0, 1.37)] {
            let mut fonts = Fonts::new(TextOptions::default(), drawn::font_definitions());
            let mut view = fonts.with_pixels_per_point(1.0);
            let layout = fit(&card, 0, width, ratio, (true, true), &mut view);
            for page in layout.panels.iter().flat_map(|panel| &panel.pages) {
                assert!(
                    Rect::from_min_size(Pos2::ZERO, vec2(width, width / CARD_RATIO))
                        .contains_rect(page.rect)
                );
                for item in &page.items {
                    if let Item::Text { pos, job, .. } = item {
                        let area = view
                            .layout_job(job.clone())
                            .rect
                            .translate(page.origin.to_vec2() + *pos);
                        assert!(
                            page.rect.expand(0.5).contains_rect(area),
                            "{} at {width}: {area} on {}",
                            job.text,
                            page.rect
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn text_stays_clear_of_the_power_and_toughness() {
        let mut card = bear("Whenever this creature attacks, draw a card.\nFlying");
        card.faces[0].stats = "10/10".into();
        for width in [600.0, 274.0, 180.0, 104.0] {
            let layout = fitted(&card, width, 1.37);
            let (clasp, _) = layout.clasp.unwrap();
            let panel = &layout.panels[0];
            assert!(layout.cover.contains_rect(clasp) && clasp.center().x > width * 0.6);
            assert!(!panel.kind.shrink(0.1).intersects(clasp), "type at {width}");
            for page in &panel.pages {
                for item in &page.items {
                    if let Item::Text { pos, size, job, .. } = item {
                        let lines = if job.text.len() > 30 { 1.0 } else { 0.0 };
                        assert!(page.origin.y + pos.y + size * (1.0 + lines) < clasp.top() + 0.5);
                    }
                }
            }
        }
    }

    #[test]
    fn special_cards_get_their_own_layouts() {
        let mut card = sample("Fire // Ice", "Instant", "UR");
        card.layout = "split".into();
        for face in &mut card.faces {
            face.text = "Draw a card.\nFuse (You may cast both.)".into();
        }
        let split = fitted(&card, 300.0, 2.87);
        assert_eq!((split.panels.len(), split.shared.is_some()), (2, true));
        assert_eq!(texts(&split), ["Draw a card.", "Draw a card."]);

        card.layout = "adventure".into();
        assert_eq!(fitted(&card, 300.0, 1.37).panels[0].pages.len(), 2);
        assert_eq!(fitted(&card, 200.0, 1.37).panels[0].pages.len(), 1);

        card.layout = "transform".into();
        card.faces[1].image = "back".into();
        let front = fitted(&card, 300.0, 1.37);
        assert_eq!(front.fold.map(|(_, other)| other), Some(1));
        assert!(texts(&front).contains(&"Ice"));

        let mut forest = sample("Forest", "Basic Land — Forest", "G");
        forest.faces[0].text = "({T}: Add {G}.)".into();
        assert_eq!(fitted(&forest, 300.0, 1.37).symbol.as_deref(), Some("G"));
    }
}
