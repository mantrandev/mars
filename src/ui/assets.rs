use crate::theme::Palette;
use gpui_kit::{AssetSource, Hsla, Image, ImageFormat, Result, SharedString};
use std::borrow::Cow;
use std::sync::Arc;

pub struct MarsAssets;

fn ui_icon(path: &str) -> Option<&'static [u8]> {
    Some(match path {
        "ui/braces.svg" => include_bytes!("../../assets/ui/braces.svg"),
        "ui/check.svg" => include_bytes!("../../assets/ui/check.svg"),
        "ui/chevron-down.svg" => include_bytes!("../../assets/ui/chevron-down.svg"),
        "ui/chevron-right.svg" => include_bytes!("../../assets/ui/chevron-right.svg"),
        "ui/chevrons.svg" => include_bytes!("../../assets/ui/chevrons.svg"),
        "ui/clock.svg" => include_bytes!("../../assets/ui/clock.svg"),
        "ui/close.svg" => include_bytes!("../../assets/ui/close.svg"),
        "ui/console.svg" => include_bytes!("../../assets/ui/console.svg"),
        "ui/copy.svg" => include_bytes!("../../assets/ui/copy.svg"),
        "ui/cpu.svg" => include_bytes!("../../assets/ui/cpu.svg"),
        "ui/database.svg" => include_bytes!("../../assets/ui/database.svg"),
        "ui/download.svg" => include_bytes!("../../assets/ui/download.svg"),
        "ui/ellipsis.svg" => include_bytes!("../../assets/ui/ellipsis.svg"),
        "ui/file.svg" => include_bytes!("../../assets/ui/file.svg"),
        "ui/filter.svg" => include_bytes!("../../assets/ui/filter.svg"),
        "ui/folder.svg" => include_bytes!("../../assets/ui/folder.svg"),
        "ui/gauge.svg" => include_bytes!("../../assets/ui/gauge.svg"),
        "ui/globe.svg" => include_bytes!("../../assets/ui/globe.svg"),
        "ui/hash.svg" => include_bytes!("../../assets/ui/hash.svg"),
        "ui/layers.svg" => include_bytes!("../../assets/ui/layers.svg"),
        "ui/link.svg" => include_bytes!("../../assets/ui/link.svg"),
        "ui/memory.svg" => include_bytes!("../../assets/ui/memory.svg"),
        "ui/moon.svg" => include_bytes!("../../assets/ui/moon.svg"),
        "ui/network.svg" => include_bytes!("../../assets/ui/network.svg"),
        "ui/paperclip.svg" => include_bytes!("../../assets/ui/paperclip.svg"),
        "ui/play.svg" => include_bytes!("../../assets/ui/play.svg"),
        "ui/plus.svg" => include_bytes!("../../assets/ui/plus.svg"),
        "ui/search.svg" => include_bytes!("../../assets/ui/search.svg"),
        "ui/server.svg" => include_bytes!("../../assets/ui/server.svg"),
        "ui/settings.svg" => include_bytes!("../../assets/ui/settings.svg"),
        "ui/stop.svg" => include_bytes!("../../assets/ui/stop.svg"),
        "ui/sun.svg" => include_bytes!("../../assets/ui/sun.svg"),
        "ui/terminal.svg" => include_bytes!("../../assets/ui/terminal.svg"),
        "ui/theme.svg" => include_bytes!("../../assets/ui/theme.svg"),
        "ui/trash.svg" => include_bytes!("../../assets/ui/trash.svg"),
        "ui/upload.svg" => include_bytes!("../../assets/ui/upload.svg"),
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
    format!("rgba({},{},{},{:.3})", (rgb.r * 255.).round(), (rgb.g * 255.).round(), (rgb.b * 255.).round(), rgb.a)
}

fn planet(palette: &Palette, size: u32) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="0 0 40 40" fill="none"><g transform="rotate(-22 20 20)"><ellipse cx="20" cy="20" rx="18" ry="5.4" stroke="{ring}" stroke-width="2"/></g><circle cx="20" cy="20" r="10" fill="{from}"/><path d="M11.3 15a10 10 0 0 1 17.4 0Q20 18 11.3 15Z" fill="{light}" opacity=".55"/><circle cx="16.5" cy="22.5" r="2" fill="#000" opacity=".16"/><circle cx="23.5" cy="25" r="1.3" fill="#000" opacity=".16"/><g transform="rotate(-22 20 20)"><path d="M2 20A18 5.4 0 0 0 38 20" stroke="{ring}" stroke-width="2" stroke-linecap="round"/></g><circle cx="35" cy="9" r="1.6" fill="{moon}"/></svg>"##,
        ring = css(palette.text2),
        from = css(palette.accent),
        light = css(palette.accent_text),
        moon = css(palette.var_text),
    )
}

pub fn small_logo(palette: &Palette) -> Arc<Image> {
    Arc::new(Image::from_bytes(ImageFormat::Svg, planet(palette, 48).into_bytes()))
}

pub fn large_logo(palette: &Palette) -> Arc<Image> {
    Arc::new(Image::from_bytes(ImageFormat::Svg, planet(palette, 160).into_bytes()))
}
