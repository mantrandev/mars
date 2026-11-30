use gpui_kit::component::highlighter::HighlightTheme;
use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{App, BoxShadow, Global, Hsla, SharedString, point, px, rgba};
use std::borrow::Cow;
use std::sync::Arc;

pub const UI_FONT: &str = "Inter";
pub const DISPLAY_FONT: &str = "Space Grotesk";
pub const MONO_FONT: &str = "JetBrains Mono";

pub const HEADER_HEIGHT: f32 = 48.;
pub const SIDEBAR_WIDTH: f32 = 272.;
pub const SIDEBAR_MIN: f32 = 200.;
pub const SIDEBAR_MAX: f32 = 480.;
pub const ROW_HEIGHT: f32 = 30.;
pub const STATUS_HEIGHT: f32 = 26.;
pub const TAB_HEIGHT: f32 = 38.;
pub const MENU_WIDTH: f32 = 200.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeName {
    Galaxy,
    Graphite,
}

impl ThemeName {
    pub const ALL: [ThemeName; 2] = [ThemeName::Galaxy, ThemeName::Graphite];

    pub fn key(self) -> &'static str {
        match self {
            ThemeName::Galaxy => "galaxy",
            ThemeName::Graphite => "graphite",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ThemeName::Galaxy => "Galaxy",
            ThemeName::Graphite => "Graphite",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|name| name.key() == value)
    }

    pub fn next(self) -> Self {
        match self {
            ThemeName::Galaxy => ThemeName::Graphite,
            ThemeName::Graphite => ThemeName::Galaxy,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub name: ThemeName,
    pub bg: Hsla,
    pub panel: Hsla,
    pub raised: Hsla,
    pub dialog: Hsla,
    pub field: Hsla,
    pub well: Hsla,
    pub scrim: Hsla,
    pub line: Hsla,
    pub line2: Hsla,
    pub text: Hsla,
    pub soft: Hsla,
    pub muted: Hsla,
    pub dim: Hsla,
    pub accent: Hsla,
    pub on_accent: Hsla,
    pub second: Hsla,
    pub select: Hsla,
    pub hover: Hsla,
    pub ice: Hsla,
    pub get: Hsla,
    pub post: Hsla,
    pub put: Hsla,
    pub patch: Hsla,
    pub del: Hsla,
    pub json_string: Hsla,
    pub json_number: Hsla,
    pub json_bool: Hsla,
    pub planet: Hsla,
    pub danger: Hsla,
    pub danger_bg: Hsla,
    pub danger_line: Hsla,
    pub danger_soft: Hsla,
    pub ok: Hsla,
    pub info: Hsla,
    pub warn: Hsla,
}

fn solid(value: u32) -> Hsla {
    rgba((value << 8) | 0xFF).into()
}

fn alpha(value: u32) -> Hsla {
    rgba(value).into()
}

impl Palette {
    pub fn galaxy() -> Self {
        Self {
            name: ThemeName::Galaxy,
            bg: solid(0x0A0C16),
            panel: alpha(0x0E111EDB),
            raised: solid(0x141829),
            dialog: solid(0x10142A),
            field: solid(0x0F1322),
            well: alpha(0x0A0C168C),
            scrim: alpha(0x04050CB3),
            line: solid(0x222741),
            line2: solid(0x2E3454),
            text: solid(0xE7E9F3),
            soft: solid(0xC9CEE6),
            muted: solid(0xA3A9C6),
            dim: solid(0x8A91B4),
            accent: solid(0xFF7A45),
            on_accent: solid(0x1B0E07),
            second: solid(0xB4A1FF),
            select: alpha(0xB4A1FF21),
            hover: alpha(0xB4A1FF12),
            ice: solid(0xE7E9F3),
            get: solid(0x4ADE80),
            post: solid(0xB4A1FF),
            put: solid(0xFBBF24),
            patch: solid(0x38BDF8),
            del: solid(0xFF8FA0),
            json_string: solid(0x86EFAC),
            json_number: solid(0xFFB38A),
            json_bool: solid(0x7DD3FC),
            planet: solid(0xFF7A45),
            danger: solid(0xFF8FA0),
            danger_bg: alpha(0xFF8FA01F),
            danger_line: solid(0x7A3344),
            danger_soft: solid(0xFFC2CB),
            ok: solid(0x4ADE80),
            info: solid(0x38BDF8),
            warn: solid(0xFBBF24),
        }
    }

    pub fn graphite() -> Self {
        Self {
            name: ThemeName::Graphite,
            bg: solid(0x1C1C1B),
            panel: alpha(0x212120E6),
            raised: solid(0x2A2A28),
            dialog: solid(0x242423),
            field: solid(0x252524),
            well: alpha(0x1616158C),
            scrim: alpha(0x080808A8),
            line: solid(0x30302E),
            line2: solid(0x42423F),
            text: solid(0xE4E2DD),
            soft: solid(0xCFCDC7),
            muted: solid(0xABA9A3),
            dim: solid(0x94928C),
            accent: solid(0xE4E2DD),
            on_accent: solid(0x1C1C1B),
            second: solid(0xD7A978),
            select: alpha(0xFFFFFF12),
            hover: alpha(0xFFFFFF0A),
            ice: solid(0xF2F0EB),
            get: solid(0x8FBF8F),
            post: solid(0xB7A6D9),
            put: solid(0xD9B777),
            patch: solid(0x8FB4CC),
            del: solid(0xD99292),
            json_string: solid(0xA9C7A0),
            json_number: solid(0xD9B777),
            json_bool: solid(0x9DB7D6),
            planet: solid(0xCDAE8A),
            danger: solid(0xE39A9A),
            danger_bg: alpha(0xE39A9A1F),
            danger_line: solid(0x6B4444),
            danger_soft: solid(0xEBC4C4),
            ok: solid(0x8FBF8F),
            info: solid(0x8FB4CC),
            warn: solid(0xD9B777),
        }
    }

    pub fn of(name: ThemeName) -> Self {
        match name {
            ThemeName::Galaxy => Self::galaxy(),
            ThemeName::Graphite => Self::graphite(),
        }
    }

    pub fn method(&self, method: &str) -> Hsla {
        match method {
            "GET" => self.get,
            "POST" => self.post,
            "PUT" => self.put,
            "PATCH" => self.patch,
            "DELETE" => self.del,
            _ => self.dim,
        }
    }

    pub fn status(&self, status: u16) -> Hsla {
        match status {
            0..300 => self.ok,
            300..400 => self.info,
            400..500 => self.warn,
            _ => self.danger,
        }
    }
}

pub fn method_label(method: &str) -> String {
    match method {
        "PATCH" => "PTCH".into(),
        "DELETE" => "DEL".into(),
        "OPTIONS" => "OPT".into(),
        other => other.chars().take(4).collect(),
    }
}

pub struct ActivePalette(pub Palette);

impl Global for ActivePalette {}

pub fn palette(cx: &App) -> Palette {
    cx.try_global::<ActivePalette>().map(|active| active.0).unwrap_or_else(Palette::galaxy)
}

pub fn shadow(color: Hsla, y: f32, blur: f32) -> Vec<BoxShadow> {
    vec![BoxShadow { color, offset: point(px(0.), px(y)), blur_radius: px(blur), spread_radius: px(0.), inset: false }]
}

pub fn menu_shadow() -> Vec<BoxShadow> {
    shadow(alpha(0x0000008C), 14., 36.)
}

pub fn dialog_shadow() -> Vec<BoxShadow> {
    shadow(alpha(0x00000099), 24., 80.)
}

pub fn load_fonts(cx: &mut App) {
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(include_bytes!("../assets/fonts/Inter-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/Inter-Medium.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/Inter-SemiBold.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/Inter-Bold.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/SpaceGrotesk-Medium.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/SpaceGrotesk-Bold.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/JetBrainsMono-SemiBold.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/JetBrainsMono-Bold.ttf")),
    ];
    if let Err(error) = cx.text_system().add_fonts(fonts) {
        eprintln!("mars: cannot load fonts ({error})");
    }
}

fn hex(color: Hsla) -> String {
    let rgba = color.to_rgb();
    format!(
        "#{:02X}{:02X}{:02X}{:02X}",
        (rgba.r * 255.).round() as u8,
        (rgba.g * 255.).round() as u8,
        (rgba.b * 255.).round() as u8,
        (rgba.a * 255.).round() as u8
    )
}

fn highlight_theme(palette: &Palette) -> Option<Arc<HighlightTheme>> {
    let style = |color: Hsla| serde_json::json!({ "color": hex(color) });
    let punctuation = style(palette.dim);
    let value = serde_json::json!({
        "name": palette.name.label(),
        "appearance": "dark",
        "style": {
            "editor.background": hex(palette.well),
            "editor.foreground": hex(palette.soft),
            "editor.active_line.background": hex(palette.hover),
            "editor.line_number": hex(palette.dim),
            "editor.active_line_number": hex(palette.soft),
            "editor.gutter.background": "#00000000",
            "syntax": {
                "property": style(palette.second),
                "string": style(palette.json_string),
                "string.special": style(palette.second),
                "number": style(palette.json_number),
                "boolean": style(palette.json_bool),
                "constant": style(palette.json_bool),
                "keyword": style(palette.json_bool),
                "punctuation": punctuation.clone(),
                "punctuation.bracket": punctuation.clone(),
                "punctuation.delimiter": punctuation,
                "comment": style(palette.dim),
                "tag": style(palette.second),
                "attribute": style(palette.json_number),
            }
        }
    });
    match serde_json::from_value::<HighlightTheme>(value) {
        Ok(theme) => Some(Arc::new(theme)),
        Err(error) => {
            eprintln!("mars: cannot build the syntax theme ({error})");
            None
        }
    }
}

pub fn apply(name: ThemeName, cx: &mut App) {
    let palette = Palette::of(name);
    cx.set_global(ActivePalette(palette));
    Theme::change(ThemeMode::Dark, None, cx);
    Theme::update(cx, |theme| {
        theme.font_family = SharedString::from(UI_FONT);
        theme.mono_font_family = SharedString::from(MONO_FONT);
        theme.font_size = px(13.);
        theme.mono_font_size = px(12.5);
        theme.radius = px(6.);
        theme.radius_lg = px(8.);
        theme.shadow = false;
        theme.focus_ring = false;
        if let Some(highlight) = highlight_theme(&palette) {
            theme.highlight_theme = highlight;
        }
        let colors = &mut theme.colors;
        colors.background = palette.field;
        colors.foreground = palette.text;
        colors.input = palette.line2;
        colors.border = palette.line2;
        colors.ring = palette.accent.opacity(0.7);
        colors.caret = palette.text;
        colors.selection = palette.second.opacity(0.32);
        colors.muted = palette.line;
        colors.muted_foreground = palette.dim;
        colors.accent = palette.select;
        colors.accent_foreground = palette.text;
        colors.popover = palette.raised;
        colors.popover_foreground = palette.text;
        colors.primary = palette.accent;
        colors.primary_foreground = palette.on_accent;
        colors.scrollbar = alpha(0x00000000);
        colors.scrollbar_thumb = palette.line2;
        colors.scrollbar_thumb_hover = palette.dim;
    });
    cx.refresh_windows();
}
