use crate::theme::{MONO_FONT, Palette, SUBTAB_HEIGHT, UI_FONT, glow, method_label};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

pub fn icon(path: &'static str, size: f32, color: Hsla) -> Svg {
    svg().path(path).size(px(size)).flex_none().text_color(color)
}

pub fn button(p: &Palette, id: impl Into<ElementId>, label: impl Into<SharedString>, tone: Tone, disabled: bool) -> Stateful<Div> {
    let base = div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .h(px(30.))
        .px(px(12.))
        .rounded(px(6.))
        .font_family(UI_FONT)
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .child(label.into());
    let (hover, active) = (p.hover, p.active);
    let styled = match tone {
        Tone::Primary => base
            .bg(linear_gradient(180., linear_color_stop(p.grad_from, 0.), linear_color_stop(p.grad_to, 1.)))
            .text_color(p.on_accent)
            .font_weight(FontWeight::SEMIBOLD)
            .when(!disabled, |this| this.shadow(glow(p))),
        Tone::Secondary => base.bg(p.elevated).border_1().border_color(p.border).text_color(p.text),
        Tone::Ghost => base.text_color(p.text2),
        Tone::Danger => base.bg(p.danger_solid).text_color(gpui_kit::white()).font_weight(FontWeight::SEMIBOLD),
    };
    if disabled {
        return styled.opacity(0.4).cursor_default();
    }
    let (elevated_hover, text) = (p.elevated_hover, p.text);
    match tone {
        Tone::Primary | Tone::Danger => styled.cursor_pointer().hover(|style| style.opacity(0.92)).active(|style| style.opacity(0.82)),
        Tone::Secondary => styled.cursor_pointer().hover(move |style| style.bg(elevated_hover)).active(move |style| style.bg(active)),
        Tone::Ghost => styled.cursor_pointer().hover(move |style| style.bg(hover).text_color(text)).active(move |style| style.bg(active)),
    }
}

pub fn icon_button(p: &Palette, id: impl Into<ElementId>, path: &'static str, size: f32, box_size: f32) -> Stateful<Div> {
    let (hover, active) = (p.hover, p.active);
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(box_size))
        .rounded(px(6.))
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .active(move |style| style.bg(active))
        .child(svg().path(path).size(px(size)).text_color(p.text3))
}

pub fn kbd(p: &Palette, keys: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .px(px(5.))
        .h(px(18.))
        .flex()
        .items_center()
        .rounded(px(4.))
        .bg(p.hover)
        .border_1()
        .border_color(p.border_subtle)
        .font_family(MONO_FONT)
        .text_size(px(10.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.text2)
        .child(keys.into())
}

pub fn section_label(p: &Palette, text: impl Into<SharedString>) -> Div {
    div().text_size(px(12.)).font_weight(FontWeight::MEDIUM).text_color(p.text2).child(text.into())
}

pub fn title(p: &Palette, text: impl Into<SharedString>) -> Div {
    div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(text.into())
}

pub fn method_text(p: &Palette, method: &str, size: f32) -> Div {
    div().flex_none().font_family(MONO_FONT).text_size(px(size)).font_weight(FontWeight::SEMIBOLD).text_color(p.method(method)).child(method_label(method))
}

pub fn method_chip(p: &Palette, method: &str) -> Div {
    let color = p.method(method);
    div()
        .flex_none()
        .flex()
        .items_center()
        .h(px(22.))
        .px(px(7.))
        .rounded(px(5.))
        .bg(p.soft(color))
        .font_family(MONO_FONT)
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(color)
        .child(method.to_string())
}

pub fn status_pill(p: &Palette, text: impl Into<SharedString>, color: Hsla) -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.))
        .h(px(22.))
        .px(px(8.))
        .rounded(px(11.))
        .bg(p.soft(color))
        .font_family(MONO_FONT)
        .text_size(px(11.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(color)
        .child(div().size(px(6.)).rounded_full().bg(color))
        .child(text.into())
}

pub fn count_badge(p: &Palette, count: usize) -> Div {
    div()
        .flex_none()
        .min_w(px(16.))
        .h(px(16.))
        .px(px(4.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.))
        .bg(p.hover)
        .font_family(MONO_FONT)
        .text_size(px(10.5))
        .text_color(p.text2)
        .child(count.to_string())
}

pub fn tab(p: &Palette, id: impl Into<ElementId>, label: impl Into<SharedString>, count: usize, active: bool) -> Stateful<Div> {
    let text = p.text;
    div()
        .id(id)
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(6.))
        .h(px(SUBTAB_HEIGHT))
        .px(px(10.))
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if active { p.text } else { p.text3 })
        .cursor_pointer()
        .when(!active, |this| this.hover(move |style| style.text_color(text)))
        .child(label.into())
        .when(count > 0, |this| this.child(count_badge(p, count)))
        .when(active, |this| this.child(div().absolute().bottom_0().left(px(10.)).right(px(10.)).h(px(2.)).rounded_t(px(2.)).bg(p.accent)))
}

pub fn checkbox(p: &Palette, checked: bool, faded: bool) -> Div {
    div()
        .size(px(14.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .map(|this| {
            if checked {
                this.bg(p.accent).child(icon("ui/check.svg", 10., p.on_accent))
            } else {
                this.border_1().border_color(p.border_strong)
            }
        })
        .when(faded, |this| this.opacity(0.35))
}

pub fn dot(color: Hsla) -> Div {
    div().size(px(7.)).flex_none().rounded_full().bg(color)
}

pub fn empty_note(p: &Palette, text: impl Into<SharedString>) -> Div {
    div().flex().items_center().justify_center().py(px(28.)).text_size(px(12.5)).text_color(p.text3).child(text.into())
}
