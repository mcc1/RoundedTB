//! Look and feel: Windows' own fonts, light / dark following the system, and
//! the roomy card layout of the Windows 11 Settings app.

use std::sync::Arc;

use eframe::egui::{self, Color32, CornerRadius, FontData, FontFamily, FontId, Stroke, TextStyle};

/// Family used for section titles.
pub const SEMIBOLD: &str = "semibold";

pub struct Palette {
    pub window: Color32,
    pub card: Color32,
    pub card_border: Color32,
    pub divider: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub control: Color32,
    pub control_hover: Color32,
    pub control_border: Color32,
}

pub fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            window: Color32::from_rgb(0x20, 0x20, 0x20),
            card: Color32::from_rgb(0x2B, 0x2B, 0x2B),
            card_border: Color32::from_rgb(0x1D, 0x1D, 0x1D),
            divider: Color32::from_rgb(0x3A, 0x3A, 0x3A),
            text: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            muted: Color32::from_rgb(0xC5, 0xC5, 0xC5),
            accent: Color32::from_rgb(0x4C, 0xC2, 0xFF),
            on_accent: Color32::from_rgb(0x00, 0x00, 0x00),
            control: Color32::from_rgb(0x37, 0x37, 0x37),
            control_hover: Color32::from_rgb(0x41, 0x41, 0x41),
            control_border: Color32::from_rgb(0x4A, 0x4A, 0x4A),
        }
    } else {
        Palette {
            window: Color32::from_rgb(0xF3, 0xF3, 0xF3),
            card: Color32::from_rgb(0xFB, 0xFB, 0xFB),
            card_border: Color32::from_rgb(0xE5, 0xE5, 0xE5),
            divider: Color32::from_rgb(0xEA, 0xEA, 0xEA),
            text: Color32::from_rgb(0x1A, 0x1A, 0x1A),
            muted: Color32::from_rgb(0x5F, 0x5F, 0x5F),
            accent: Color32::from_rgb(0x00, 0x67, 0xC0),
            on_accent: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            control: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            control_hover: Color32::from_rgb(0xF6, 0xF6, 0xF6),
            control_border: Color32::from_rgb(0xD1, 0xD1, 0xD1),
        }
    }
}

fn system_font(file: &str) -> Option<Arc<FontData>> {
    let windir = std::env::var_os("WINDIR")?;
    let bytes = std::fs::read(std::path::Path::new(&windir).join("Fonts").join(file)).ok()?;
    Some(Arc::new(FontData::from_owned(bytes)))
}

/// Segoe UI for Latin text with Microsoft JhengHei behind it for Chinese.
/// egui's built-in fonts stay as the last fallback, so a missing file only
/// costs looks.
fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let mut regular = Vec::new();
    let mut semibold = Vec::new();
    for (name, file, families) in [
        ("segoe-ui", "segoeui.ttf", [true, false]),
        ("segoe-ui-semibold", "seguisb.ttf", [false, true]),
        ("jhenghei", "msjh.ttc", [true, false]),
        ("jhenghei-bold", "msjhbd.ttc", [false, true]),
    ] {
        if let Some(data) = system_font(file) {
            fonts.font_data.insert(name.to_owned(), data);
            if families[0] {
                regular.push(name.to_owned());
            }
            if families[1] {
                semibold.push(name.to_owned());
            }
        }
    }
    let builtin = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    // Semibold falls back to the regular faces, then to the built-in ones.
    semibold.extend(regular.iter().cloned());
    semibold.extend(builtin.iter().cloned());
    regular.extend(builtin);
    fonts.families.insert(FontFamily::Proportional, regular);
    fonts.families.insert(FontFamily::Name(SEMIBOLD.into()), semibold);
    ctx.set_fonts(fonts);
}

fn style_for(style: &mut egui::Style, dark: bool) {
    let p = palette(dark);

    style.text_styles = [
        (TextStyle::Small, FontId::new(12.0, FontFamily::Proportional)),
        (TextStyle::Body, FontId::new(14.0, FontFamily::Proportional)),
        (TextStyle::Button, FontId::new(14.0, FontFamily::Proportional)),
        (TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace)),
        (TextStyle::Heading, FontId::new(14.0, FontFamily::Name(SEMIBOLD.into()))),
    ]
    .into();

    let sp = &mut style.spacing;
    sp.item_spacing = egui::vec2(8.0, 8.0);
    sp.button_padding = egui::vec2(12.0, 6.0);
    sp.interact_size = egui::vec2(40.0, 30.0);
    sp.slider_width = 170.0;
    sp.combo_width = 190.0;

    let v = &mut style.visuals;
    v.dark_mode = dark;
    v.panel_fill = p.window;
    v.window_fill = p.card;
    v.extreme_bg_color = p.control;
    v.override_text_color = Some(p.text);
    v.selection.bg_fill = p.accent;
    v.selection.stroke = Stroke::new(1.0, p.on_accent);
    v.slider_trailing_fill = true;

    let radius = CornerRadius::same(5);
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = radius;
        w.bg_fill = p.control;
        w.weak_bg_fill = p.control;
        w.bg_stroke = Stroke::new(1.0, p.control_border);
        w.fg_stroke = Stroke::new(1.0, p.text);
        w.expansion = 0.0;
    }
    v.widgets.hovered.bg_fill = p.control_hover;
    v.widgets.hovered.weak_bg_fill = p.control_hover;
    v.widgets.active.bg_stroke = Stroke::new(1.0, p.accent);
    v.widgets.noninteractive.corner_radius = radius;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.divider);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
}

/// Installs the fonts and both the light and the dark style; egui then
/// follows the system's light / dark setting.
pub fn apply(ctx: &egui::Context) {
    install_fonts(ctx);
    ctx.style_mut_of(egui::Theme::Dark, |style| style_for(style, true));
    ctx.style_mut_of(egui::Theme::Light, |style| style_for(style, false));
    ctx.set_theme(egui::ThemePreference::System);
}

/// Both styles without touching fonts, for drawing in tests.
#[cfg(test)]
pub fn apply_styles_only(ctx: &egui::Context) {
    ctx.style_mut_of(egui::Theme::Dark, |style| style_for(style, true));
    ctx.style_mut_of(egui::Theme::Light, |style| style_for(style, false));
    ctx.all_styles_mut(|style| {
        // The semibold family only exists once the system fonts are loaded.
        style.text_styles.insert(TextStyle::Heading, FontId::new(14.0, FontFamily::Proportional));
    });
}
