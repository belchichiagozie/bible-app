//! Fonts and colours.
use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle, Theme, Visuals,
};
use fontique::{Attributes, Collection, CollectionOptions, FontStyle, FontWeight, FontWidth, GenericFamily, QueryFamily, QueryStatus, SourceCache};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq)]
pub struct Palette {
    pub bg: Color32,
    pub panel: Color32,
    pub ink: Color32,
    pub muted: Color32,
    pub line: Color32,
    pub accent: Color32,
    /// Directions in a prayer book, which are printed in red.
    pub rubric: Color32,
    pub yellow: Color32,
    pub green: Color32,
    pub blue: Color32,
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

pub const LIGHT: Palette = Palette {
    bg: rgb(0xfaf8f3), panel: rgb(0xf2efe7), ink: rgb(0x23211d), muted: rgb(0x746f65), line: rgb(0xddd7ca),
    accent: rgb(0x7a3b2e), rubric: rgb(0xb3261e), yellow: rgb(0xfbe58a), green: rgb(0xc5e8b0), blue: rgb(0xbcdcf5),
};
pub const DARK: Palette = Palette {
    bg: rgb(0x191816), panel: rgb(0x211f1c), ink: rgb(0xe6e2d9), muted: rgb(0x999388), line: rgb(0x37342e),
    accent: rgb(0xe09a86), rubric: rgb(0xf08078), yellow: rgb(0x6a5a12), green: rgb(0x2f5520), blue: rgb(0x1f4766),
};

pub fn palette(ctx: &egui::Context) -> Palette {
    if ctx.theme() == Theme::Dark { DARK } else { LIGHT }
}

impl Palette {
    pub fn highlight(&self, colour: &str) -> Color32 {
        match colour {
            "y" => self.yellow,
            "g" => self.green,
            "b" => self.blue,
            _ => Color32::TRANSPARENT,
        }
    }
}

pub const SERIF: &str = "serif";
pub const SANS: &str = "sans";

pub fn family(name: &str, bold: bool) -> FontFamily {
    FontFamily::Name(if bold { format!("{name}-bold") } else { name.to_owned() }.into())
}

/// Use this device's own fonts, as the app has none of its own beyond egui's.
fn fonts() -> FontDefinitions {
    let mut definitions = FontDefinitions::default();
    let fallback = definitions.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mut collection = Collection::new(CollectionOptions { shared: false, system_fonts: true });
    let mut sources = SourceCache::default();
    let choices: [(&str, &[&str], GenericFamily); 2] = [
        (SERIF, &["Iowan Old Style", "Palatino", "Georgia", "Noto Serif"], GenericFamily::Serif),
        (SANS, &["Helvetica Neue", "Cantarell", "Roboto"], GenericFamily::SystemUi),
    ];
    for (name, named, generic) in choices {
        for bold in [false, true] {
            let mut chain = Vec::new();
            let mut query = collection.query(&mut sources);
            let named = named.iter().map(|n| QueryFamily::Named(n));
            query.set_families(named.chain([QueryFamily::Generic(generic), QueryFamily::Generic(GenericFamily::SansSerif)]));
            let weight = if bold { FontWeight::SEMI_BOLD } else { FontWeight::NORMAL };
            query.set_attributes(Attributes::new(FontWidth::NORMAL, FontStyle::Normal, weight));
            query.matches_with(|font| {
                let key = format!("{name}{}", if bold { "-bold" } else { "" });
                let (blob, _) = font.blob.clone().into_raw_parts();
                definitions.font_data.insert(key.clone(), Arc::new(FontData::from_blob(blob, font.index)));
                chain.push(key);
                QueryStatus::Stop
            });
            chain.extend(fallback.iter().cloned());
            definitions.families.insert(family(name, bold), chain.clone());
            if name == SANS && !bold {
                definitions.families.insert(FontFamily::Proportional, chain);
            }
        }
    }
    definitions
}

pub fn install(ctx: &egui::Context) {
    ctx.set_fonts(fonts());
    // Hebrew, Greek and symbols that those lack come from whichever font on the device has them.
    ctx.add_font_provider(Arc::new(egui_system_font_provider::SystemFontProvider::new()));
    for (theme, p) in [(Theme::Light, LIGHT), (Theme::Dark, DARK)] {
        ctx.style_mut_of(theme, |style| {
            let mut v = if theme == Theme::Dark { Visuals::dark() } else { Visuals::light() };
            v.panel_fill = p.bg;
            v.window_fill = p.panel;
            v.window_stroke = Stroke::new(1.0, p.line);
            v.extreme_bg_color = p.bg;
            v.text_edit_bg_color = Some(p.bg);
            v.faint_bg_color = p.panel;
            v.hyperlink_color = p.accent;
            v.weak_text_color = Some(p.muted);
            v.selection.bg_fill = p.accent.gamma_multiply(0.35);
            v.selection.stroke = Stroke::new(1.0, p.accent);
            let w = &mut v.widgets;
            for (state, line) in [
                (&mut w.noninteractive, p.line),
                (&mut w.inactive, p.line),
                (&mut w.hovered, p.muted),
                (&mut w.active, p.accent),
                (&mut w.open, p.muted),
            ] {
                state.bg_fill = p.bg;
                state.weak_bg_fill = p.bg;
                state.bg_stroke = Stroke::new(1.0, line);
                state.fg_stroke = Stroke::new(1.0, p.ink);
                state.corner_radius = CornerRadius::same(6);
                state.expansion = 0.0;
            }
            style.visuals = v;
            style.spacing.button_padding = egui::vec2(10.0, 6.0);
            style.spacing.interact_size.y = 32.0;
            style.spacing.item_spacing = egui::vec2(6.0, 6.0);
            style.spacing.combo_height = 420.0;
            for (text, size) in [(TextStyle::Body, 15.0), (TextStyle::Button, 15.0), (TextStyle::Small, 13.0)] {
                style.text_styles.insert(text, FontId::new(size, family(SANS, false)));
            }
            style.text_styles.insert(TextStyle::Heading, FontId::new(19.0, family(SANS, true)));
        });
    }
}
