use gpui_kit::component::Theme;
use gpui_kit::{App, BoxShadow, Hsla, Pixels, Rgba, SharedString, point, px, rgb, rgba};

pub struct Palette {
    pub paper: u32,
    pub grid: u32,
    pub ink: u32,
    pub ink_soft: u32,
    pub rust: u32,
    pub rust_soft: u32,
    pub peach: u32,
    pub white: u32,
    pub mut_bg: u32,
    pub panel: u32,
    pub steel: u32,
    pub good: u32,
    pub warn: u32,
    pub danger: u32,
    pub overlay: u32,
}

pub const PALETTE: Palette = Palette {
    paper: 0xEDF0F4,
    grid: 0xC9D2DC,
    ink: 0x1B2A41,
    ink_soft: 0x4A5A6E,
    rust: 0xC1440E,
    rust_soft: 0xFBE9E0,
    peach: 0xF4B08C,
    white: 0xFFFFFF,
    mut_bg: 0xE7EAEF,
    panel: 0xF4F6F8,
    steel: 0x9AA6B4,
    good: 0x2E7D5B,
    warn: 0x9A6A1F,
    danger: 0xA32020,
    overlay: 0x1B2A4159,
};

pub const FONT_SIZE: f32 = 12.;
pub const SMALL: f32 = 11.;
pub const KICKER: f32 = 10.;
pub const BORDER: f32 = 1.;
pub const SIDEBAR_WIDTH: f32 = 270.;
pub const MENU_WIDTH: f32 = 180.;
pub const GRID_STEP: f32 = 24.;

pub fn color(value: u32) -> Rgba {
    rgb(value)
}

pub fn alpha(value: u32) -> Rgba {
    rgba(value)
}

pub fn hsla(value: u32) -> Hsla {
    rgb(value).into()
}

pub fn mono_font() -> SharedString {
    if cfg!(target_os = "macos") {
        "Menlo".into()
    } else if cfg!(target_os = "windows") {
        "Consolas".into()
    } else {
        "DejaVu Sans Mono".into()
    }
}

pub fn hard_shadow(offset: f32) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: hsla(PALETTE.ink),
        offset: point(px(offset), px(offset)),
        blur_radius: px(0.),
        spread_radius: px(0.),
        inset: false,
    }]
}

pub fn method_color(method: &str) -> u32 {
    match method {
        "GET" => PALETTE.good,
        "POST" => PALETTE.rust,
        "PUT" | "PATCH" => PALETTE.warn,
        "DELETE" => PALETTE.danger,
        _ => PALETTE.ink_soft,
    }
}

pub fn status_color(status: u16) -> u32 {
    match status {
        0..300 => PALETTE.good,
        300..400 => PALETTE.ink,
        400..500 => PALETTE.warn,
        _ => PALETTE.rust,
    }
}

pub fn apply(cx: &mut App) {
    Theme::update(cx, |theme| {
        let font = mono_font();
        theme.font_family = font.clone();
        theme.mono_font_family = font;
        theme.font_size = px(FONT_SIZE);
        theme.mono_font_size = px(FONT_SIZE);
        theme.radius = Pixels::ZERO;
        theme.radius_lg = Pixels::ZERO;
        theme.shadow = false;
        theme.focus_ring = false;
        let colors = &mut theme.colors;
        colors.background = hsla(PALETTE.white);
        colors.foreground = hsla(PALETTE.ink);
        colors.input = hsla(PALETTE.ink_soft);
        colors.border = hsla(PALETTE.ink_soft);
        colors.ring = hsla(PALETTE.rust);
        colors.caret = hsla(PALETTE.rust);
        colors.selection = hsla(PALETTE.peach);
        colors.muted = hsla(PALETTE.mut_bg);
        colors.muted_foreground = hsla(PALETTE.steel);
        colors.accent = hsla(PALETTE.mut_bg);
        colors.accent_foreground = hsla(PALETTE.ink);
        colors.popover = hsla(PALETTE.white);
        colors.popover_foreground = hsla(PALETTE.ink);
        colors.primary = hsla(PALETTE.rust);
        colors.primary_foreground = hsla(PALETTE.white);
        colors.scrollbar = alpha(0x00000000).into();
        colors.scrollbar_thumb = hsla(PALETTE.steel);
        colors.scrollbar_thumb_hover = hsla(PALETTE.ink_soft);
    });
}
