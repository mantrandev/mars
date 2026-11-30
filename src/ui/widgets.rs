use crate::theme::{DISPLAY_FONT, MONO_FONT, Palette, TAB_HEIGHT, UI_FONT};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Outline,
    Primary,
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
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .child(label.into());
    let styled = match tone {
        Tone::Outline => base.border_1().border_color(p.line2).text_color(p.text),
        Tone::Primary => base.px(px(16.)).bg(p.accent).text_color(p.on_accent).font_weight(FontWeight::SEMIBOLD),
        Tone::Danger => base.px(px(16.)).bg(p.danger_bg).border_1().border_color(p.danger_line).text_color(p.danger).font_weight(FontWeight::SEMIBOLD),
    };
    if disabled {
        return styled.opacity(0.45).cursor_default();
    }
    let hover = p.hover;
    let accent = p.accent;
    match tone {
        Tone::Primary | Tone::Danger => styled.cursor_pointer().hover(|style| style.opacity(0.9)).active(|style| style.opacity(0.8)),
        Tone::Outline => styled.cursor_pointer().hover(move |style| style.bg(hover)).active(move |style| style.border_color(accent.opacity(0.5))),
    }
}

pub fn icon_button(p: &Palette, id: impl Into<ElementId>, path: &'static str, size: f32, box_size: f32) -> Stateful<Div> {
    let hover = p.hover;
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
        .child(svg().path(path).size(px(size)).text_color(p.muted))
}

pub fn kicker(p: &Palette, text: impl Into<SharedString>) -> Div {
    div().font_family(DISPLAY_FONT).text_size(px(10.5)).font_weight(FontWeight::SEMIBOLD).text_color(p.dim).child(text.into())
}

pub fn title(p: &Palette, text: impl Into<SharedString>) -> Div {
    div().font_family(DISPLAY_FONT).text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(text.into())
}

pub fn select_box(p: &Palette, id: impl Into<ElementId>, height: f32) -> Stateful<Div> {
    let accent = p.accent;
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.))
        .h(px(height))
        .pl(px(12.))
        .pr(px(10.))
        .bg(p.field)
        .border_1()
        .border_color(p.line2)
        .rounded(px(6.))
        .font_family(UI_FONT)
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.text)
        .cursor_pointer()
        .hover(move |style| style.border_color(accent.opacity(0.45)))
}

pub fn select_text(label: impl Into<SharedString>) -> Div {
    div().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(label.into())
}

pub fn count_badge(p: &Palette, count: usize) -> Div {
    div()
        .min_w(px(16.))
        .h(px(16.))
        .px(px(4.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.))
        .bg(p.line)
        .text_color(p.soft)
        .font_family(MONO_FONT)
        .text_size(px(10.5))
        .font_weight(FontWeight::SEMIBOLD)
        .child(count.to_string())
}

pub fn tab(p: &Palette, id: impl Into<ElementId>, label: impl Into<SharedString>, count: usize, active: bool) -> Stateful<Div> {
    let text = p.text;
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap(px(6.))
        .h(px(TAB_HEIGHT - 1.))
        .px(px(10.))
        .font_family(UI_FONT)
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .border_b_2()
        .border_color(if active { p.accent } else { transparent_black() })
        .text_color(if active { p.text } else { p.muted })
        .cursor_pointer()
        .when(!active, |this| this.hover(move |style| style.text_color(text)))
        .child(label.into())
        .when(count > 0, |this| this.child(count_badge(p, count)))
}

pub fn checkbox(p: &Palette, checked: bool, faded: bool) -> Div {
    div()
        .size(px(16.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .border_1()
        .map(|this| {
            if checked {
                this.bg(p.accent).border_color(p.accent).child(icon("ui/check.svg", 12., p.on_accent))
            } else {
                this.bg(p.field).border_color(p.line2)
            }
        })
        .when(faded, |this| this.opacity(0.4))
}

pub fn card(p: &Palette) -> Div {
    div().flex().flex_col().items_start().gap(px(8.)).p(px(14.)).bg(p.field).border_1().border_color(p.line).rounded(px(10.))
}

pub fn pill(text: impl Into<SharedString>, background: Hsla, color: Hsla) -> Div {
    div()
        .flex_none()
        .px(px(8.))
        .py(px(2.))
        .rounded(px(5.))
        .bg(background)
        .text_color(color)
        .font_family(MONO_FONT)
        .text_size(px(12.))
        .font_weight(FontWeight::BOLD)
        .child(text.into())
}
