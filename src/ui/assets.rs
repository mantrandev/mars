use crate::theme::Palette;
use gpui_kit::{AssetSource, Hsla, Image, ImageFormat, Result, SharedString};
use std::borrow::Cow;
use std::sync::Arc;

pub struct MarsAssets;

fn ui_icon(path: &str) -> Option<&'static [u8]> {
    Some(match path {
        "ui/chevron-down.svg" => include_bytes!("../../assets/ui/chevron-down.svg"),
        "ui/chevron-right.svg" => include_bytes!("../../assets/ui/chevron-right.svg"),
        "ui/plus.svg" => include_bytes!("../../assets/ui/plus.svg"),
        "ui/ellipsis.svg" => include_bytes!("../../assets/ui/ellipsis.svg"),
        "ui/close.svg" => include_bytes!("../../assets/ui/close.svg"),
        "ui/check.svg" => include_bytes!("../../assets/ui/check.svg"),
        "ui/theme.svg" => include_bytes!("../../assets/ui/theme.svg"),
        "ui/copy.svg" => include_bytes!("../../assets/ui/copy.svg"),
        "ui/search.svg" => include_bytes!("../../assets/ui/search.svg"),
        "ui/terminal.svg" => include_bytes!("../../assets/ui/terminal.svg"),
        "ui/download.svg" => include_bytes!("../../assets/ui/download.svg"),
        "ui/trash.svg" => include_bytes!("../../assets/ui/trash.svg"),
        "ui/network.svg" => include_bytes!("../../assets/ui/network.svg"),
        "ui/gauge.svg" => include_bytes!("../../assets/ui/gauge.svg"),
        "ui/console.svg" => include_bytes!("../../assets/ui/console.svg"),
        "ui/cpu.svg" => include_bytes!("../../assets/ui/cpu.svg"),
        "ui/memory.svg" => include_bytes!("../../assets/ui/memory.svg"),
        "ui/clock.svg" => include_bytes!("../../assets/ui/clock.svg"),
        "ui/hash.svg" => include_bytes!("../../assets/ui/hash.svg"),
        _ => return None,
    })
}

impl AssetSource for MarsAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some(bytes) = ui_icon(path) {
            return Ok(Some(Cow::Borrowed(bytes)));
        }
        gpui_kit::assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        gpui_kit::assets::Assets.list(path)
    }
}

fn css(color: Hsla) -> String {
    let rgb = color.to_rgb();
    format!("rgb({},{},{})", (rgb.r * 255.).round(), (rgb.g * 255.).round(), (rgb.b * 255.).round())
}

pub fn small_logo(palette: &Palette) -> Arc<Image> {
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48" viewBox="0 0 24 24" fill="none"><circle cx="11" cy="13" r="7.5" fill="{planet}"/><path d="M6.25 7.2A7.5 7.5 0 0 1 15.75 7.2Q11 9 6.25 7.2Z" fill="{ice}"/><path d="M5 14.4c2.6-1.4 6.3-1.3 9.8.5" stroke="#000" stroke-opacity=".3" stroke-width="1.3" stroke-linecap="round"/><circle cx="8.8" cy="17.4" r="1" fill="#000" opacity=".2"/><circle cx="20.6" cy="5" r="1.3" fill="{second}"/><circle cx="22" cy="11.4" r=".8" fill="{muted}"/></svg>"##,
        planet = css(palette.planet),
        ice = css(palette.ice),
        second = css(palette.second),
        muted = css(palette.muted),
    );
    Arc::new(Image::from_bytes(ImageFormat::Svg, svg.into_bytes()))
}

pub fn large_logo(palette: &Palette) -> Arc<Image> {
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="296" height="264" viewBox="0 0 148 132" fill="none"><ellipse cx="74" cy="70" rx="68" ry="19" stroke="{line}" stroke-width="1" transform="rotate(-14 74 70)"/><ellipse cx="74" cy="70" rx="48" ry="13" stroke="{line}" stroke-width="1" transform="rotate(-14 74 70)"/><circle cx="74" cy="70" r="30" fill="{planet}"/><path d="M54.7 47A30 30 0 0 1 93.3 47Q74 54 54.7 47Z" fill="{ice}"/><path d="M48 74c12-6 30-5 50 5" stroke="#000" stroke-opacity=".3" stroke-width="4" stroke-linecap="round"/><circle cx="62" cy="62" r="5" fill="#000" opacity=".16"/><circle cx="62" cy="62" r="2" fill="#000" opacity=".2"/><circle cx="84" cy="88" r="3.5" fill="#000" opacity=".18"/><circle cx="68" cy="90" r="2" fill="#000" opacity=".18"/><circle cx="139" cy="52" r="3.5" fill="{second}"/><circle cx="28" cy="80" r="2.2" fill="{muted}"/></svg>"##,
        line = css(palette.line2),
        planet = css(palette.planet),
        ice = css(palette.ice),
        second = css(palette.second),
        muted = css(palette.muted),
    );
    Arc::new(Image::from_bytes(ImageFormat::Svg, svg.into_bytes()))
}
