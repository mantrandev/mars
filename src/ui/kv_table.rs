use crate::backend::model::KeyValue;
use crate::theme::{MONO_FONT, palette};
use crate::ui::widgets::{checkbox, icon_button, kicker};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

pub struct KvChanged;

struct Row {
    name: Entity<InputState>,
    value: Entity<InputState>,
    enabled: bool,
    _subscriptions: [Subscription; 2],
}

pub struct KvTable {
    rows: Vec<Row>,
    name_placeholder: SharedString,
    name_header: SharedString,
}

impl EventEmitter<KvChanged> for KvTable {}

impl KvTable {
    pub fn new(name_placeholder: &str, name_header: &str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut table = Self { rows: Vec::new(), name_placeholder: name_placeholder.to_string().into(), name_header: name_header.to_string().into() };
        table.push_row(KeyValue::on("", ""), window, cx);
        table
    }

    fn make_input(placeholder: SharedString, value: &str, window: &mut Window, cx: &mut Context<Self>) -> (Entity<InputState>, Subscription) {
        let value = value.to_string();
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).default_value(value));
        let subscription = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::Change) {
                this.after_edit(window, cx);
            }
        });
        (input, subscription)
    }

    fn push_row(&mut self, row: KeyValue, window: &mut Window, cx: &mut Context<Self>) {
        let (name, name_subscription) = Self::make_input(self.name_placeholder.clone(), &row.name, window, cx);
        let (value, value_subscription) = Self::make_input("value".into(), &row.value, window, cx);
        self.rows.push(Row { name, value, enabled: row.enabled, _subscriptions: [name_subscription, value_subscription] });
    }

    fn is_blank(row: &Row, cx: &App) -> bool {
        row.name.read(cx).value().is_empty() && row.value.read(cx).value().is_empty()
    }

    pub fn set_rows(&mut self, rows: &[KeyValue], window: &mut Window, cx: &mut Context<Self>) {
        self.rows.clear();
        for row in rows {
            self.push_row(row.clone(), window, cx);
        }
        self.push_row(KeyValue::on("", ""), window, cx);
        cx.notify();
    }

    pub fn rows(&self, cx: &App) -> Vec<KeyValue> {
        let last = self.rows.len().saturating_sub(1);
        self.rows
            .iter()
            .enumerate()
            .filter(|(index, row)| *index != last || !Self::is_blank(row, cx))
            .map(|(_, row)| KeyValue::new(row.name.read(cx).value().to_string(), row.value.read(cx).value().to_string(), row.enabled))
            .collect()
    }

    fn after_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.rows.last().is_none_or(|row| !Self::is_blank(row, cx)) {
            self.push_row(KeyValue::on("", ""), window, cx);
        }
        cx.emit(KvChanged);
        cx.notify();
    }

    fn toggle(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(row) = self.rows.get_mut(index) {
            row.enabled = !row.enabled;
            cx.emit(KvChanged);
            cx.notify();
        }
    }

    fn remove(&mut self, index: usize, cx: &mut Context<Self>) {
        if index + 1 < self.rows.len() {
            self.rows.remove(index);
            cx.emit(KvChanged);
            cx.notify();
        }
    }
}

impl Render for KvTable {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let last = self.rows.len().saturating_sub(1);
        let header = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(div().w(px(20.)).flex_none())
            .child(kicker(&p, self.name_header.clone()).w(relative(0.42)).flex_none())
            .child(kicker(&p, "VALUE").flex_1())
            .child(div().w(px(28.)).flex_none());
        div().flex().flex_col().gap(px(6.)).child(header).children(self.rows.iter().enumerate().map(|(index, row)| {
            let is_placeholder = index == last;
            let checked = is_placeholder || row.enabled;
            let dimmed = !is_placeholder && !row.enabled;
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .id(("kv-check", index))
                        .w(px(20.))
                        .flex_none()
                        .flex()
                        .justify_center()
                        .child(checkbox(&p, checked, is_placeholder))
                        .when(!is_placeholder, |this| this.cursor_pointer().on_click(cx.listener(move |this, _, _, cx| this.toggle(index, cx)))),
                )
                .child(
                    div()
                        .w(relative(0.42))
                        .flex_none()
                        .font_family(MONO_FONT)
                        .text_size(px(12.5))
                        .when(dimmed, |this| this.opacity(0.5))
                        .child(Input::new(&row.name).h(px(32.))),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .font_family(MONO_FONT)
                        .text_size(px(12.5))
                        .when(dimmed, |this| this.opacity(0.5))
                        .child(Input::new(&row.value).h(px(32.))),
                )
                .child(
                    icon_button(&p, ("kv-remove", index), "ui/close.svg", 12., 28.)
                        .when(is_placeholder, |this| this.opacity(0.35).cursor_default())
                        .when(!is_placeholder, |this| this.on_click(cx.listener(move |this, _, _, cx| this.remove(index, cx)))),
                )
        }))
    }
}
