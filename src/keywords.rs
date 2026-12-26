//! The keyword list in `data/keywords.tsv`: keyword abilities (rule 702),
//! keyword actions (rule 701) and ability words (rule 207.2c).

use std::{ops::Range, sync::LazyLock};

#[derive(Clone, Copy)]
pub struct Keyword {
    pub kind: &'static str,
    pub name: &'static str,
    pub description: &'static str,
}

pub fn all() -> impl Iterator<Item = Keyword> {
    include_str!("../data/keywords.tsv")
        .lines()
        .skip(1)
        .map(|line| {
            let mut columns = line.split('\t');
            let mut next = || columns.next().expect("keywords.tsv needs 4 columns");
            let kind = next();
            next(); // the rule, for looking it up
            Keyword {
                kind,
                name: next(),
                description: next(),
            }
        })
}

/// Everyday verbs that are technically keywords. Marking them would color half of every card.
const PLAIN: [&str; 19] = [
    "Activate",
    "Attach",
    "Cast",
    "Counter",
    "Create",
    "Destroy",
    "Discard",
    "Double",
    "Triple",
    "Exchange",
    "Exile",
    "Play",
    "Reveal",
    "Ring", // only in the phrases below
    "Sacrifice",
    "Search",
    "Shuffle",
    "Tap and Untap",
    "Visit", // only in the phrase below
];

/// Other ways cards write a keyword from the list. What follows a | has to be there too, but isn't
/// part of the keyword.
const VARIANTS: [(&str, &str); 21] = [
    ("visit| —", "Visit"),
    ("ring| tempts", "Ring"),
    ("ring-bearer", "Ring"),
    ("daybound", "Daybound and Nightbound"),
    ("nightbound", "Daybound and Nightbound"),
    ("multikicker", "Kicker"),
    ("megamorph", "Morph"),
    ("totem armor", "Umbra Armor"),
    ("double agenda", "Hidden Agenda"),
    ("commander ninjutsu", "Ninjutsu"),
    ("choose a background", "Partner"),
    ("doctor's companion", "Partner"),
    ("plainswalk", "Landwalk"),
    ("islandwalk", "Landwalk"),
    ("swampwalk", "Landwalk"),
    ("mountainwalk", "Landwalk"),
    ("forestwalk", "Landwalk"),
    ("desertwalk", "Landwalk"),
    ("scries", "Scry"),
    ("plotted", "Plot"),
    ("∞", "Infinity"),
];

/// Always written with a capital, so that says nothing about whether it is a name.
const CAPITALS: [&str; 3] = ["attraction", "ring| tempts", "ring-bearer"];

/// A keyword as cards show it, with capitals: "first strike" becomes "First Strike".
pub fn title(text: &str) -> String {
    let mut last = ' ';
    let capital = |c: char| {
        let start = !last.is_alphanumeric() && !"'’-".contains(last);
        last = c;
        if start { c.to_ascii_uppercase() } else { c }
    };
    text.chars().map(capital).collect()
}

/// What to look for in lower case, longest first so "first strike" comes before "strike".
static TERMS: LazyLock<Vec<(String, Keyword)>> = LazyLock::new(|| {
    let mut terms: Vec<(String, Keyword)> =
        all()
            .filter(|k| !PLAIN.contains(&k.name))
            .map(|k| (k.name.to_ascii_lowercase(), k))
            .chain(VARIANTS.iter().filter_map(|(term, name)| {
                Some((term.to_string(), all().find(|k| k.name == *name)?))
            }))
            .collect();
    terms.sort_by_key(|(term, _)| std::cmp::Reverse(term.len()));
    terms
});

/// Finds keywords in rules text, in order, as byte ranges. `name` is the card's own name,
/// which is skipped so "Fear of Death" isn't taken for the fear ability.
pub fn in_text(text: &str, name: &str) -> Vec<(Range<usize>, Keyword)> {
    // ASCII lower case keeps every byte position the same as in `text`.
    let lower = text.to_ascii_lowercase();
    let name = name.to_ascii_lowercase();
    let short_name = name.split(',').next().unwrap_or_default();

    let mut found = Vec::new();
    let mut at = 0;
    while at < lower.len() {
        let rest = &lower[at..];
        let word = rest
            .find(|c: char| !c.is_alphanumeric())
            .unwrap_or(rest.len());
        let skip = [name.as_str(), short_name]
            .into_iter()
            .find(|n| !n.is_empty() && rest.starts_with(n));
        // A capital in the middle of a sentence belongs to a name, as in "Bruna, the Fading Light",
        // unless the word before it says that something has the ability.
        let before = text[..at]
            .strip_suffix(' ')
            .filter(|_| text[at..].starts_with(char::is_uppercase))
            .unwrap_or_default();
        let in_name = before.ends_with(|c: char| c.is_alphanumeric() || c == '\'')
            && !["has", "have", "gain", "gains", "with"]
                .iter()
                .any(|word| before.ends_with(word));
        let hit = TERMS
            .iter()
            .filter(|(term, _)| !in_name || CAPITALS.contains(&term.as_str()))
            .find_map(|(term, keyword)| {
                let (term, next) = term.split_once('|').unwrap_or((term, ""));
                let after = rest.strip_prefix(term)?;
                if !next.is_empty() {
                    return after.starts_with(next).then_some((term.len(), *keyword));
                }
                let ending = &after[..after
                    .find(|c: char| !c.is_alphanumeric())
                    .unwrap_or(after.len())];
                let fits = ending.is_empty()
                    || keyword.kind == "action" && ["s", "es", "d", "ed"].contains(&ending);
                fits.then_some((term.len() + ending.len(), *keyword))
            });
        // "Forestcycling", "basic landcycling" and so on
        let cycling = || {
            rest[..word]
                .ends_with("cycling")
                .then(|| all().find(|k| k.name == "Cycling"))?
                .map(|k| (word, k))
        };
        at += if let Some(name) = skip {
            name.len()
        } else if let Some((length, keyword)) = hit.or_else(cycling) {
            found.push((at..at + length, keyword));
            length
        } else {
            word.max(rest.chars().next().map_or(1, char::len_utf8))
        };
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marked(text: &str, name: &str) -> Vec<(String, &'static str)> {
        in_text(text, name)
            .into_iter()
            .map(|(range, k)| (text[range].to_string(), k.name))
            .collect()
    }

    #[test]
    fn finds_keywords_in_rules_text() {
        let text = "Flying, double strike\nWhenever Fear of Death attacks, it explores. Put a +1/+1 counter on it.\nForestcycling {2}";
        let expected = [
            ("Flying", "Flying"),
            ("double strike", "Double Strike"),
            ("explores", "Explore"),
            ("Forestcycling", "Cycling"),
        ];
        assert_eq!(
            marked(text, "Fear of Death"),
            expected.map(|(a, b)| (a.to_string(), b))
        );
        // Capitals in the middle of a sentence are names, except after "has" and the like.
        assert_eq!(
            marked("Meld with Bruna, the Fading Light. It has Toxic 1.", "x").len(),
            2
        );
        // Only the word that matters in a phrase, wherever it is.
        let phrases = "When it dies, open an Attraction. Whenever you roll to visit your Attractions, the Ring tempts you. Equip Sol Ring.";
        let expected = [
            ("Attraction", "Attraction"),
            ("Attractions", "Attraction"),
            ("Ring", "Ring"),
            ("Equip", "Equip"),
        ];
        assert_eq!(
            marked(phrases, "x"),
            expected.map(|(a, b)| (a.to_string(), b))
        );
        assert_eq!(title("first strike"), "First Strike");
        // Whole words only, and accents don't break the positions.
        assert_eq!(
            marked("Lim-Dûl hastens — haste", "x"),
            [("haste".to_string(), "Haste")]
        );
    }

    #[test]
    fn list_matches_the_rulebook_counts() {
        let count = |kind| all().filter(|k| k.kind == kind).count();
        assert_eq!(
            (count("ability"), count("action"), count("ability word")),
            (195, 70, 66) // 701.52 is part of Attraction
        );
        assert!(all().all(|k| !k.description.is_empty()));
    }
}
