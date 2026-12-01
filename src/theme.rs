use gpui_kit::component::highlighter::HighlightTheme;
use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{App, BoxShadow, Global, Hsla, SharedString, point, px, rgba};
use std::borrow::Cow;
use std::sync::Arc;

pub const UI_FONT: &str = "Geist";
pub const MONO_FONT: &str = "Geist Mono";

pub const TITLEBAR_HEIGHT: f32 = 44.;
pub const TRAFFIC_LIGHTS_INSET: f32 = 88.;
pub const SIDEBAR_WIDTH: f32 = 264.;
pub const SIDEBAR_MIN: f32 = 200.;
pub const SIDEBAR_MAX: f32 = 480.;
pub const TABBAR_HEIGHT: f32 = 40.;
pub const ROW_HEIGHT: f32 = 28.;
pub const TABLE_ROW: f32 = 32.;
pub const SUBTAB_HEIGHT: f32 = 38.;
pub const TOOLBAR_HEIGHT: f32 = 36.;
pub const STATUS_HEIGHT: f32 = 28.;
pub const PANEL_GAP: f32 = 6.;
pub const PANEL_MARGIN: f32 = 8.;
pub const MENU_WIDTH: f32 = 220.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeName {
    Ghostty,
    Normal,
    Galaxy,
    Daylight,
}

impl ThemeName {
    pub const ALL: [ThemeName; 4] = [ThemeName::Ghostty, ThemeName::Normal, ThemeName::Galaxy, ThemeName::Daylight];

    pub fn key(self) -> &'static str {
        match self {
            ThemeName::Ghostty => "ghostty",
            ThemeName::Normal => "normal",
            ThemeName::Galaxy => "galaxy",
            ThemeName::Daylight => "daylight",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ThemeName::Ghostty => "Ghostty",
            ThemeName::Normal => "Normal",
            ThemeName::Galaxy => "Galaxy",
            ThemeName::Daylight => "Daylight",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|name| name.key() == value)
    }

    pub fn next(self) -> Self {
        match self {
            ThemeName::Ghostty => ThemeName::Normal,
            ThemeName::Normal => ThemeName::Galaxy,
            ThemeName::Galaxy => ThemeName::Daylight,
            ThemeName::Daylight => ThemeName::Ghostty,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub name: ThemeName,
    pub dark: bool,
    pub window: Hsla,
    pub panel: Hsla,
    pub inset: Hsla,
    pub elevated: Hsla,
    pub elevated_hover: Hsla,
    pub overlay: Hsla,
    pub hover: Hsla,
    pub active: Hsla,
    pub selected: Hsla,
    pub scrim: Hsla,
    pub line_current: Hsla,
    pub glow: Hsla,
    pub border_subtle: Hsla,
    pub border: Hsla,
    pub border_strong: Hsla,
    pub text: Hsla,
    pub text2: Hsla,
    pub text3: Hsla,
    pub text_disabled: Hsla,
    pub on_accent: Hsla,
    pub accent: Hsla,
    pub accent_text: Hsla,
    pub accent_soft: Hsla,
    pub grad_from: Hsla,
    pub grad_to: Hsla,
    pub accent_glow: Hsla,
    pub focus: Hsla,
    pub selection: Hsla,
    pub var_text: Hsla,
    pub var_bg: Hsla,
    pub var_missing_text: Hsla,
    pub var_missing_bg: Hsla,
    pub get: Hsla,
    pub post: Hsla,
    pub put: Hsla,
    pub patch: Hsla,
    pub delete: Hsla,
    pub head: Hsla,
    pub options: Hsla,
    pub json_key: Hsla,
    pub json_string: Hsla,
    pub json_number: Hsla,
    pub json_boolean: Hsla,
    pub json_null: Hsla,
    pub json_punctuation: Hsla,
    pub success: Hsla,
    pub warning: Hsla,
    pub danger: Hsla,
    pub info: Hsla,
    pub danger_solid: Hsla,
    pub shadow: Hsla,
}

fn solid(value: u32) -> Hsla {
    rgba((value << 8) | 0xFF).into()
}

fn alpha(value: u32, opacity: f32) -> Hsla {
    solid(value).opacity(opacity)
}

impl Palette {
    pub fn ghostty() -> Self {
        Self {
            name: ThemeName::Ghostty,
            dark: true,
            window: solid(0x22252C),
            panel: solid(0x292C33),
            inset: solid(0x25282F),
            elevated: solid(0x30333C),
            elevated_hover: solid(0x393C47),
            overlay: solid(0x30333C),
            hover: alpha(0xFFFFFF, 0.05),
            active: alpha(0xFFFFFF, 0.09),
            selected: solid(0x393C47),
            scrim: alpha(0x15171B, 0.6),
            line_current: alpha(0xFFFFFF, 0.035),
            glow: alpha(0x6FA8F0, 0.05),
            border_subtle: alpha(0xFFFFFF, 0.05),
            border: solid(0x363A46),
            border_strong: solid(0x4B4F5D),
            text: solid(0xFAFAFA),
            text2: solid(0xC9CCD7),
            text3: solid(0x8A8D96),
            text_disabled: solid(0x595C61),
            on_accent: solid(0x0F1A2A),
            accent: solid(0x6FA8F0),
            accent_text: solid(0x8DBBF5),
            accent_soft: alpha(0x6FA8F0, 0.14),
            grad_from: solid(0x7FB3F3),
            grad_to: solid(0x5F9AE8),
            accent_glow: alpha(0x6FA8F0, 0.30),
            focus: alpha(0x6FA8F0, 0.45),
            selection: alpha(0x6FA8F0, 0.28),
            var_text: solid(0xA99BFF),
            var_bg: alpha(0xA99BFF, 0.14),
            var_missing_text: solid(0xFF6369),
            var_missing_bg: alpha(0xFF6369, 0.14),
            get: solid(0x3DD68C),
            post: solid(0xF2B441),
            put: solid(0x5AA9FF),
            patch: solid(0xB49CFF),
            delete: solid(0xFF6369),
            head: solid(0x2DD4BF),
            options: solid(0xF27DB8),
            json_key: solid(0x8DB7FF),
            json_string: solid(0x9EDFA6),
            json_number: solid(0xFFB56B),
            json_boolean: solid(0xC3A6FF),
            json_null: solid(0xFF7B93),
            json_punctuation: solid(0x70707D),
            success: solid(0x3DD68C),
            warning: solid(0xF2B441),
            danger: solid(0xFF6369),
            info: solid(0x5AA9FF),
            danger_solid: solid(0xE5484D),
            shadow: alpha(0x000000, 0.5),
        }
    }

    pub fn normal() -> Self {
        Self {
            name: ThemeName::Normal,
            dark: true,
            window: solid(0x1C1C1B),
            panel: solid(0x212120),
            inset: solid(0x1A1A19),
            elevated: solid(0x2A2A28),
            elevated_hover: solid(0x323230),
            overlay: solid(0x242423),
            hover: alpha(0xFFFFFF, 0.05),
            active: alpha(0xFFFFFF, 0.09),
            selected: alpha(0xFFFFFF, 0.07),
            scrim: alpha(0x080808, 0.66),
            line_current: alpha(0xFFFFFF, 0.035),
            glow: alpha(0xCDAE8A, 0.05),
            border_subtle: alpha(0xFFFFFF, 0.05),
            border: solid(0x30302E),
            border_strong: solid(0x42423F),
            text: solid(0xE4E2DD),
            text2: solid(0xABA9A3),
            text3: solid(0x94928C),
            text_disabled: solid(0x5E5D59),
            on_accent: solid(0x1C1C1B),
            accent: solid(0xE4E2DD),
            accent_text: solid(0xF2F0EB),
            accent_soft: alpha(0xE4E2DD, 0.10),
            grad_from: solid(0xF2F0EB),
            grad_to: solid(0xD6D4CF),
            accent_glow: alpha(0xE4E2DD, 0.14),
            focus: alpha(0xE4E2DD, 0.35),
            selection: alpha(0xD7A978, 0.28),
            var_text: solid(0xD7A978),
            var_bg: alpha(0xD7A978, 0.14),
            var_missing_text: solid(0xE39A9A),
            var_missing_bg: alpha(0xE39A9A, 0.12),
            get: solid(0x8FBF8F),
            post: solid(0xB7A6D9),
            put: solid(0xD9B777),
            patch: solid(0x8FB4CC),
            delete: solid(0xD99292),
            head: solid(0x8FC4BC),
            options: solid(0xD3A0BF),
            json_key: solid(0xD7A978),
            json_string: solid(0xA9C7A0),
            json_number: solid(0xD9B777),
            json_boolean: solid(0x9DB7D6),
            json_null: solid(0xD99292),
            json_punctuation: solid(0x94928C),
            success: solid(0x8FBF8F),
            warning: solid(0xD9B777),
            danger: solid(0xE39A9A),
            info: solid(0x8FB4CC),
            danger_solid: solid(0xC96F6F),
            shadow: alpha(0x000000, 0.5),
        }
    }

    pub fn galaxy() -> Self {
        Self {
            name: ThemeName::Galaxy,
            window: solid(0x0A0C16),
            panel: solid(0x0F1322),
            inset: solid(0x0C0F1B),
            elevated: solid(0x161B2E),
            elevated_hover: solid(0x1D2338),
            overlay: solid(0x181D31),
            hover: alpha(0xB4A1FF, 0.06),
            active: alpha(0xB4A1FF, 0.11),
            selected: alpha(0xFF7A45, 0.13),
            scrim: alpha(0x04050C, 0.7),
            line_current: alpha(0xB4A1FF, 0.05),
            glow: alpha(0x8C78DC, 0.10),
            border_subtle: alpha(0xB4BEFF, 0.07),
            border: alpha(0xB4BEFF, 0.11),
            border_strong: alpha(0xB4BEFF, 0.18),
            text: solid(0xE7E9F3),
            text2: solid(0xA3A9C6),
            text3: solid(0x737A9C),
            text_disabled: solid(0x4B5170),
            on_accent: solid(0x1B0E07),
            accent: solid(0xFF7A45),
            accent_text: solid(0xFF9466),
            accent_soft: alpha(0xFF7A45, 0.14),
            grad_from: solid(0xFF915F),
            grad_to: solid(0xF56A33),
            accent_glow: alpha(0xFF7A45, 0.36),
            focus: alpha(0xFF7A45, 0.45),
            selection: alpha(0xB4A1FF, 0.30),
            var_text: solid(0xB4A1FF),
            var_bg: alpha(0xB4A1FF, 0.15),
            json_key: solid(0xB4A1FF),
            json_string: solid(0x86EFAC),
            json_number: solid(0xFFB38A),
            json_boolean: solid(0x7DD3FC),
            json_null: solid(0xFF8FA0),
            json_punctuation: solid(0x737A9C),
            ..Self::ghostty()
        }
    }

    pub fn daylight() -> Self {
        Self {
            name: ThemeName::Daylight,
            dark: false,
            window: solid(0xF1F0EE),
            panel: solid(0xFFFFFF),
            inset: solid(0xF6F5F3),
            elevated: solid(0xFFFFFF),
            elevated_hover: solid(0xF3F2F0),
            overlay: solid(0xFFFFFF),
            hover: alpha(0x171410, 0.05),
            active: alpha(0x171410, 0.09),
            selected: alpha(0xE24E1B, 0.10),
            scrim: alpha(0x171410, 0.36),
            line_current: alpha(0x171410, 0.035),
            glow: alpha(0xE24E1B, 0.05),
            border_subtle: alpha(0x171410, 0.07),
            border: alpha(0x171410, 0.12),
            border_strong: alpha(0x171410, 0.22),
            text: solid(0x18171B),
            text2: solid(0x55535D),
            text3: solid(0x84828C),
            text_disabled: solid(0xB5B3BB),
            on_accent: solid(0xFFFFFF),
            accent: solid(0xE24E1B),
            accent_text: solid(0xC9431A),
            accent_soft: alpha(0xE24E1B, 0.10),
            grad_from: solid(0xF0642F),
            grad_to: solid(0xDC4716),
            accent_glow: alpha(0xE24E1B, 0.28),
            focus: alpha(0xE24E1B, 0.35),
            selection: alpha(0xE24E1B, 0.22),
            var_text: solid(0x6A52E0),
            var_bg: alpha(0x6A52E0, 0.10),
            var_missing_text: solid(0xD93A40),
            var_missing_bg: alpha(0xD93A40, 0.10),
            get: solid(0x0E9A58),
            post: solid(0xB0700F),
            put: solid(0x2468D0),
            patch: solid(0x7550E8),
            delete: solid(0xD93A40),
            head: solid(0x0C8F84),
            options: solid(0xBE3585),
            json_key: solid(0x2459BE),
            json_string: solid(0x19794A),
            json_number: solid(0xB2560C),
            json_boolean: solid(0x7550E8),
            json_null: solid(0xC22F4B),
            json_punctuation: solid(0x84828C),
            success: solid(0x0E9A58),
            warning: solid(0xB0700F),
            danger: solid(0xD93A40),
            info: solid(0x2468D0),
            danger_solid: solid(0xD93A40),
            shadow: alpha(0x171410, 0.16),
        }
    }

    pub fn of(name: ThemeName) -> Self {
        match name {
            ThemeName::Ghostty => Self::ghostty(),
            ThemeName::Normal => Self::normal(),
            ThemeName::Galaxy => Self::galaxy(),
            ThemeName::Daylight => Self::daylight(),
        }
    }

    pub fn method(&self, method: &str) -> Hsla {
        match method {
            "GET" => self.get,
            "POST" => self.post,
            "PUT" => self.put,
            "PATCH" => self.patch,
            "DELETE" => self.delete,
            "HEAD" => self.head,
            "OPTIONS" => self.options,
            _ => self.text3,
        }
    }

    pub fn status(&self, status: u16) -> Hsla {
        match status {
            0..300 => self.success,
            300..400 => self.info,
            400..500 => self.warning,
            _ => self.danger,
        }
    }

    pub fn soft(&self, color: Hsla) -> Hsla {
        color.opacity(if self.dark { 0.14 } else { 0.10 })
    }
}

pub fn method_label(method: &str) -> String {
    match method {
        "DELETE" => "DEL".into(),
        "OPTIONS" => "OPT".into(),
        other => other.chars().take(5).collect(),
    }
}

pub struct ActivePalette(pub Palette);

impl Global for ActivePalette {}

pub fn palette(cx: &App) -> Palette {
    cx.try_global::<ActivePalette>().map(|active| active.0).unwrap_or_else(Palette::ghostty)
}

pub fn shadow(color: Hsla, y: f32, blur: f32) -> Vec<BoxShadow> {
    vec![BoxShadow { color, offset: point(px(0.), px(y)), blur_radius: px(blur), spread_radius: px(0.), inset: false }]
}

pub fn shadow_md(p: &Palette) -> Vec<BoxShadow> {
    shadow(p.shadow, 10., 28.)
}

pub fn shadow_lg(p: &Palette) -> Vec<BoxShadow> {
    shadow(p.shadow.opacity(if p.dark { 1.2 } else { 1.3 }), 28., 72.)
}

pub fn glow(p: &Palette) -> Vec<BoxShadow> {
    shadow(p.accent_glow, 6., 20.)
}

pub fn load_fonts(cx: &mut App) {
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(include_bytes!("../assets/fonts/Geist-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/Geist-Medium.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/Geist-SemiBold.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/GeistMono-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/GeistMono-Medium.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/GeistMono-SemiBold.ttf")),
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

fn highlight_theme(p: &Palette) -> Option<Arc<HighlightTheme>> {
    let style = |color: Hsla| serde_json::json!({ "color": hex(color) });
    let punctuation = style(p.json_punctuation);
    let value = serde_json::json!({
        "name": p.name.label(),
        "appearance": if p.dark { "dark" } else { "light" },
        "style": {
            "editor.background": "#00000000",
            "editor.foreground": hex(p.text),
            "editor.active_line.background": hex(p.line_current),
            "editor.line_number": hex(p.text3),
            "editor.active_line_number": hex(p.text),
            "editor.gutter.background": "#00000000",
            "syntax": {
                "property": style(p.json_key),
                "string": style(p.json_string),
                "string.special": style(p.json_key),
                "number": style(p.json_number),
                "boolean": style(p.json_boolean),
                "constant": style(p.json_null),
                "constant.builtin": style(p.json_null),
                "keyword": style(p.json_boolean),
                "punctuation": punctuation.clone(),
                "punctuation.bracket": punctuation.clone(),
                "punctuation.delimiter": punctuation,
                "comment": style(p.text3),
                "tag": style(p.json_key),
                "attribute": style(p.json_number),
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
    let p = Palette::of(name);
    cx.set_global(ActivePalette(p));
    Theme::change(if p.dark { ThemeMode::Dark } else { ThemeMode::Light }, None, cx);
    Theme::update(cx, |theme| {
        theme.font_family = SharedString::from(UI_FONT);
        theme.mono_font_family = SharedString::from(MONO_FONT);
        theme.font_size = px(13.);
        theme.mono_font_size = px(12.);
        theme.radius = px(6.);
        theme.radius_lg = px(8.);
        theme.shadow = false;
        theme.focus_ring = false;
        if let Some(highlight) = highlight_theme(&p) {
            theme.highlight_theme = highlight;
        }
        let colors = &mut theme.colors;
        colors.background = p.panel;
        colors.foreground = p.text;
        colors.input = p.border;
        colors.border = p.border;
        colors.ring = p.focus;
        colors.caret = p.accent;
        colors.selection = p.selection;
        colors.muted = p.hover;
        colors.muted_foreground = p.text3;
        colors.accent = p.hover;
        colors.accent_foreground = p.text;
        colors.popover = p.overlay;
        colors.popover_foreground = p.text;
        colors.primary = p.accent;
        colors.primary_foreground = p.on_accent;
        colors.scrollbar = p.panel.opacity(0.);
        colors.scrollbar_thumb = p.border_strong;
        colors.scrollbar_thumb_hover = p.text3;
    });
    cx.refresh_windows();
}
