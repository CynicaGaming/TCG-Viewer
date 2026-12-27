//! The icons for the steps of a turn, drawn for this app.

use eframe::egui::{Context, TextureFilter, TextureHandle, TextureOptions};

use crate::{drawn::draw_svg, game::STEPS};

/// Lines on a 24 by 24 sheet, in the order of `STEPS`.
const LINES: [&str; STEPS.len()] = [
    // A card turning upright
    "M8 10h8v11H8z M4 9a8.5 8.5 0 0 1 14-4 M18.5 1.8V5.5h-3.7",
    // A rising sun
    "M3 18h18 M7 18a5 5 0 0 1 10 0 M12 6v3 M4.5 10.5l2 1.6 M19.5 10.5l-2 1.6",
    // A card coming off the library
    "M5 8h10v13H5z M9 4.5h10v13 M10 18v-6 M7.5 14l2.5-2.5 2.5 2.5",
    "M4 4h16v16H4z M10 9.5L12.5 8v8.5",
    // Crossed swords
    "M5 4l12 12 M19 4L7 16 M13.5 18.5l5-5 M10.5 18.5l-5-5 M17 17l3 3 M7 17l-3 3",
    "M19.5 4.5L9.5 14.5 M6 11.5l6.5 6.5 M8.5 15.5L4 20",
    "M12 3l7.5 3v5.5c0 4.5-3.2 7.7-7.5 9.5-4.3-1.8-7.5-5-7.5-9.5V6z",
    // A burst
    "M12 2.5l2.2 5.8 5.3-2.8-2.3 5.6 5 2.4-5.6 1.7 1.2 5.8-4.8-3.4-3.6 4-.9-5.5-6 .4 4.2-4.2-3.7-4.6 6 .6z",
    "M6 21.5V3 M6 4h12l-3 4 3 4H6",
    "M4 4h16v16H4z M9.3 10a2.7 2.4 0 1 1 4.6 1.7L9.3 16.5h5.4",
    // The moon
    "M19.5 14.5A8.2 8.2 0 1 1 9.5 4.5a6.6 6.6 0 0 0 10 10z",
    // A broom
    "M20 4l-8.5 8.5 M8.5 10.5l5 5 M8.5 10.5c-1.5 3-3 4.500-5.500 5.500l5.500 5c2-1 4-3 5-5.500 M7 18l2-2.300",
];

/// White, to be tinted where they are drawn.
pub fn load(ctx: &Context) -> Vec<TextureHandle> {
    let options = TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear));
    LINES
        .iter()
        .filter_map(|lines| {
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="{lines}" fill="none" stroke="white" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/></svg>"#
            );
            Some(ctx.load_texture("step", draw_svg(svg.as_bytes(), 96)?, options))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_has_an_icon() {
        assert_eq!(load(&Context::default()).len(), STEPS.len());
    }
}
