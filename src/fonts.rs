//! Embedded Noto fonts, so that every language renders the same on every system.

use std::sync::Arc;

use eframe::egui::epaint::text::VariationCoords;
use eframe::egui::{Context, FontData, FontDefinitions, FontFamily, FontTweak};

const LATIN: &str = "Noto Sans";

const FONTS: [(&str, &[u8]); 10] = [
    (LATIN, include_bytes!("../assets/fonts/NotoSans.ttf")),
    (
        "Noto Sans Devanagari",
        include_bytes!("../assets/fonts/NotoSansDevanagari.ttf"),
    ),
    (
        "Noto Sans Bengali",
        include_bytes!("../assets/fonts/NotoSansBengali.ttf"),
    ),
    (
        "Noto Sans Tamil",
        include_bytes!("../assets/fonts/NotoSansTamil.ttf"),
    ),
    (
        "Noto Sans Telugu",
        include_bytes!("../assets/fonts/NotoSansTelugu.ttf"),
    ),
    (
        "Noto Sans Thai",
        include_bytes!("../assets/fonts/NotoSansThai.ttf"),
    ),
    (
        "Noto Sans Ethiopic",
        include_bytes!("../assets/fonts/NotoSansEthiopic.ttf"),
    ),
    (
        "Noto Sans SC",
        include_bytes!("../assets/fonts/NotoSansSC.ttf"),
    ),
    (
        "Noto Sans JP",
        include_bytes!("../assets/fonts/NotoSansJP.ttf"),
    ),
    (
        "Noto Sans KR",
        include_bytes!("../assets/fonts/NotoSansKR.ttf"),
    ),
];

/// Han characters are shared by Chinese, Japanese and Korean but drawn differently.
fn cjk_order(lang: &str) -> [&'static str; 3] {
    match lang {
        "ja" => ["Noto Sans JP", "Noto Sans SC", "Noto Sans KR"],
        "ko" => ["Noto Sans KR", "Noto Sans SC", "Noto Sans JP"],
        _ => ["Noto Sans SC", "Noto Sans JP", "Noto Sans KR"],
    }
}

fn definitions(lang: &str) -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    for (name, data) in FONTS {
        // The variable CJK fonts default to their thinnest weight.
        let tweak = FontTweak {
            coords: VariationCoords::new([(b"wght", 400.0)]),
            ..Default::default()
        };
        fonts.font_data.insert(
            name.to_owned(),
            Arc::new(FontData::from_static(data).tweak(tweak)),
        );
    }
    let cjk = cjk_order(lang);
    let fallbacks = FONTS
        .iter()
        .map(|(name, _)| *name)
        .filter(|name| !cjk.contains(name))
        .chain(cjk);
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        let names = fonts.families.entry(family).or_default();
        names.extend(fallbacks.clone().map(str::to_owned));
        // The default fonts lack some letters of these languages, which would mix two fonts in a word.
        if matches!(lang, "ha" | "vi") {
            names.retain(|name| name != LATIN);
            names.insert(0, LATIN.to_owned());
        }
    }
    fonts
}

pub fn apply(ctx: &Context, lang: &str) {
    ctx.set_fonts(definitions(lang));
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{FontId, RawInput};

    /// Arrows and emoji are drawn by egui's own fonts and the system ones.
    fn is_pictogram(c: char) -> bool {
        matches!(c, '\u{2190}'..='\u{2bff}' | '\u{fe0f}' | '\u{1f000}'..='\u{1faff}')
    }

    #[test]
    fn every_character_of_every_language_has_a_glyph() {
        for language in crate::lang::LANGUAGES {
            let ctx = Context::default();
            apply(&ctx, language.id);
            ctx.begin_pass(RawInput::default());
            let text = format!("{}{}", language.name, language.source);
            let missing: String = ctx.fonts_mut(|fonts| {
                text.chars()
                    .filter(|c| !c.is_control() && !is_pictogram(*c))
                    .filter(|c| !fonts.has_glyph(&FontId::proportional(14.0), *c))
                    .collect()
            });
            ctx.end_pass().textures_delta.clear();
            assert!(missing.is_empty(), "{}: {missing:?}", language.id);
        }
    }
}
