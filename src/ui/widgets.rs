use crate::theme::{BORDER, KICKER, PALETTE, SMALL, color, hard_shadow};
use gpui_kit::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Normal,
    Primary,
    Danger,
    Ghost,
}

pub fn button(id: impl Into<ElementId>, label: impl Into<SharedString>, tone: Tone, disabled: bool) -> Stateful<Div> {
    let base = div().id(id).flex().items_center().justify_center().px(px(10.)).py(px(5.)).whitespace_nowrap().child(label.into());
    let styled = match tone {
        Tone::Normal => base.bg(color(PALETTE.white)).border(px(BORDER)).border_color(color(PALETTE.ink)).text_color(color(PALETTE.ink)),
        Tone::Primary => base
            .bg(color(PALETTE.rust))
            .border(px(BORDER))
            .border_color(color(PALETTE.rust))
            .text_color(color(PALETTE.white))
            .font_weight(FontWeight::BOLD),
        Tone::Danger => base.bg(color(PALETTE.white)).border(px(BORDER)).border_color(color(PALETTE.rust)).text_color(color(PALETTE.rust)),
        Tone::Ghost => base.px(px(6.)).py(px(2.)).text_size(px(14.)).text_color(color(PALETTE.ink)),
    };
    if disabled {
        return styled.opacity(0.45);
    }
    match tone {
        Tone::Ghost => styled.cursor_pointer().hover(|style| style.text_color(color(PALETTE.rust))),
        _ => styled.cursor_pointer().hover(|style| style.shadow(hard_shadow(3.))).active(|style| style.shadow(Vec::new())),
    }
}

pub fn kicker(text: impl Into<SharedString>) -> Div {
    div().text_size(px(KICKER)).font_weight(FontWeight::BOLD).text_color(color(PALETTE.ink_soft)).child(text.into())
}

pub fn tab(id: impl Into<ElementId>, label: impl Into<SharedString>, count: usize, active: bool) -> Stateful<Div> {
    let base = div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(6.))
        .px(px(10.))
        .py(px(4.))
        .text_size(px(SMALL))
        .border(px(BORDER))
        .border_color(color(PALETTE.ink))
        .cursor_pointer()
        .whitespace_nowrap()
        .child(label.into());
    let base = if active {
        base.bg(color(PALETTE.ink)).text_color(color(PALETTE.white))
    } else {
        base.bg(color(PALETTE.white)).text_color(color(PALETTE.ink)).hover(|style| style.shadow(hard_shadow(3.)))
    };
    if count == 0 {
        return base;
    }
    base.child(
        div()
            .font_weight(FontWeight::BOLD)
            .text_color(color(if active { PALETTE.peach } else { PALETTE.rust }))
            .child(count.to_string()),
    )
}

pub fn select_box(id: impl Into<ElementId>, label: impl Into<SharedString>, width: Pixels) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.))
        .w(width)
        .px(px(8.))
        .py(px(5.))
        .bg(color(PALETTE.white))
        .border(px(BORDER))
        .border_color(color(PALETTE.ink_soft))
        .cursor_pointer()
        .hover(|style| style.border_color(color(PALETTE.rust)))
        .child(div().flex_1().overflow_hidden().whitespace_nowrap().text_ellipsis().child(label.into()))
        .child(div().text_color(color(PALETTE.ink_soft)).child("▾"))
}

pub fn flag(text: impl Into<SharedString>, hot: bool) -> Div {
    let base = div().px(px(10.)).py(px(6.)).border(px(BORDER)).border_dashed().font_weight(FontWeight::BOLD).child(text.into());
    if hot {
        base.text_color(color(PALETTE.rust)).border_color(color(PALETTE.rust)).bg(color(PALETTE.rust_soft))
    } else {
        base.border_color(color(PALETTE.steel)).bg(color(PALETTE.panel))
    }
}

pub fn card() -> Div {
    div().flex().flex_col().items_start().gap(px(6.)).p(px(12.)).bg(color(PALETTE.white)).border(px(BORDER)).border_color(color(PALETTE.ink))
}
