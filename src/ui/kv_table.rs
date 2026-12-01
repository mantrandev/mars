use crate::backend::model::KeyValue;
use crate::theme::{MONO_FONT, Palette, TABLE_ROW, palette};
use crate::ui::widgets::{checkbox, icon};
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

pub struct KvChanged;

struct Row {
    name: Entity<InputState>,
    value: Entity<InputState>,
    enabled: bool,
    tag: usize,
    _subscriptions: [Subscription; 2],
}

pub struct KvTable {
    rows: Vec<Row>,
    name_placeholder: SharedString,
    name_header: SharedString,
    tags: Vec<&'static str>,
    flush: bool,
    bulk: Option<(Entity<TextareaState>, Subscription)>,
}

impl EventEmitter<KvChanged> for KvTable {}

pub const CHECK_COLUMN: f32 = 36.;
pub const ACTION_COLUMN: f32 = 36.;
pub const NAME_SHARE: f32 = 0.38;
const TAG_COLUMN: f32 = 120.;

pub fn bulk_text(rows: &[KeyValue]) -> String {
    rows.iter()
        .map(|row| format!("{}{}: {}", if row.enabled { "" } else { "# " }, row.name, row.value))
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn parse_bulk(text: &str) -> Vec<KeyValue> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| {
            let (enabled, line) = match line.strip_prefix('#') {
                Some(rest) => (false, rest.trim_start()),
                None => (true, line),
            };
            match line.split_once(':') {
                Some((name, value)) => KeyValue::new(name.trim(), value.trim(), enabled),
                None => KeyValue::new(line, "", enabled),
            }
        })
        .collect()
}

pub fn header_cell(p: &Palette, text: impl Into<SharedString>) -> Div {
    div().px(px(10.)).text_size(px(12.)).font_weight(FontWeight::MEDIUM).text_color(p.text3).child(text.into())
}

pub fn frame(p: &Palette) -> Div {
    div().flex().flex_col().w_full().rounded(px(8.)).border_1().border_color(p.border_subtle).overflow_hidden()
}

pub fn group_row(p: &Palette, id: impl Into<ElementId>, title: impl Into<SharedString>, open: bool) -> Stateful<Div> {
    let hover = p.hover;
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(8.))
        .h(px(TABLE_ROW))
        .px(px(12.))
        .border_t_1()
        .border_color(p.border_subtle)
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .child(icon(if open { "ui/chevron-down.svg" } else { "ui/chevron-right.svg" }, 12., p.text3))
        .child(div().text_size(px(12.5)).font_weight(FontWeight::MEDIUM).text_color(p.text).child(title.into()))
}

pub fn readonly_row(p: &Palette, name: impl Into<SharedString>, value: impl Into<SharedString>, note: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .h(px(TABLE_ROW))
        .border_t_1()
        .border_color(p.border_subtle)
        .child(div().w(px(CHECK_COLUMN)).flex_none().flex().justify_center().child(checkbox(p, true, true)))
        .child(
            div()
                .w(relative(NAME_SHARE))
                .flex_none()
                .h_full()
                .flex()
                .items_center()
                .px(px(10.))
                .border_l_1()
                .border_color(p.border_subtle)
                .font_family(MONO_FONT)
                .text_size(px(12.))
                .italic()
                .text_color(p.text2)
                .overflow_hidden()
                .whitespace_nowrap()
                .child(name.into()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(10.))
                .border_l_1()
                .border_color(p.border_subtle)
                .font_family(MONO_FONT)
                .text_size(px(12.))
                .italic()
                .text_color(p.text3)
                .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(value.into()))
                .child(div().flex_none().font_family(crate::theme::UI_FONT).not_italic().text_size(px(11.)).text_color(p.text3).child(note.into())),
        )
        .child(div().w(px(ACTION_COLUMN)).flex_none().h_full().border_l_1().border_color(p.border_subtle))
}

impl KvTable {
    pub fn new(name_placeholder: &str, name_header: &str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut table = Self {
            rows: Vec::new(),
            name_placeholder: name_placeholder.to_string().into(),
            name_header: name_header.to_string().into(),
            tags: Vec::new(),
            flush: false,
            bulk: None,
        };
        table.push_row(KeyValue::on("", ""), 0, window, cx);
        table
    }

    pub fn flush(mut self) -> Self {
        self.flush = true;
        self
    }

    pub fn with_tags(mut self, tags: Vec<&'static str>) -> Self {
        self.tags = tags;
        self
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

    fn push_row(&mut self, row: KeyValue, tag: usize, window: &mut Window, cx: &mut Context<Self>) {
        let (name, name_subscription) = Self::make_input(self.name_placeholder.clone(), &row.name, window, cx);
        let (value, value_subscription) = Self::make_input("Value".into(), &row.value, window, cx);
        self.rows.push(Row { name, value, enabled: row.enabled, tag, _subscriptions: [name_subscription, value_subscription] });
    }

    fn is_blank(row: &Row, cx: &App) -> bool {
        row.name.read(cx).value().is_empty() && row.value.read(cx).value().is_empty()
    }

    pub fn set_rows(&mut self, rows: &[KeyValue], window: &mut Window, cx: &mut Context<Self>) {
        self.set_tagged_rows(&rows.iter().map(|row| (0, row.clone())).collect::<Vec<_>>(), window, cx);
    }

    pub fn set_tagged_rows(&mut self, rows: &[(usize, KeyValue)], window: &mut Window, cx: &mut Context<Self>) {
        self.rows.clear();
        self.bulk = None;
        for (tag, row) in rows {
            self.push_row(row.clone(), *tag, window, cx);
        }
        self.push_row(KeyValue::on("", ""), 0, window, cx);
        cx.notify();
    }

    pub fn rows(&self, cx: &App) -> Vec<KeyValue> {
        self.tagged_rows(cx).into_iter().map(|(_, row)| row).collect()
    }

    pub fn tagged_rows(&self, cx: &App) -> Vec<(usize, KeyValue)> {
        if let Some((state, _)) = &self.bulk {
            return parse_bulk(&state.read(cx).value()).into_iter().map(|row| (0, row)).collect();
        }
        let last = self.rows.len().saturating_sub(1);
        self.rows
            .iter()
            .enumerate()
            .filter(|(index, row)| *index != last || !Self::is_blank(row, cx))
            .map(|(_, row)| (row.tag, KeyValue::new(row.name.read(cx).value().to_string(), row.value.read(cx).value().to_string(), row.enabled)))
            .collect()
    }

    pub fn active_count(&self, cx: &App) -> (usize, usize) {
        let rows = self.rows(cx);
        (rows.iter().filter(|row| row.is_active()).count(), rows.len())
    }

    pub fn is_bulk(&self) -> bool {
        self.bulk.is_some()
    }

    pub fn toggle_bulk(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.bulk.take() {
            Some((state, _)) => {
                let rows = parse_bulk(&state.read(cx).value());
                self.set_rows(&rows, window, cx);
            }
            None => {
                let text = bulk_text(&self.rows(cx));
                let state = cx.new(|cx| TextareaState::new(window, cx).rows(8).placeholder("Name: value, one per line. Start a line with # to disable it.").default_value(text));
                let subscription = cx.subscribe_in(&state, window, |_, _, event: &InputEvent, _, cx| {
                    if matches!(event, InputEvent::Change) {
                        cx.emit(KvChanged);
                    }
                });
                self.bulk = Some((state, subscription));
            }
        }
        cx.emit(KvChanged);
        cx.notify();
    }

    fn after_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.rows.last().is_none_or(|row| !Self::is_blank(row, cx)) {
            self.push_row(KeyValue::on("", ""), 0, window, cx);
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

    fn cycle_tag(&mut self, index: usize, cx: &mut Context<Self>) {
        let count = self.tags.len().max(1);
        if let Some(row) = self.rows.get_mut(index) {
            row.tag = (row.tag + 1) % count;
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

    pub fn render_rows(&self, p: &Palette, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let last = self.rows.len().saturating_sub(1);
        let hover = p.hover;
        let has_tags = !self.tags.is_empty();
        self.rows
            .iter()
            .enumerate()
            .map(|(index, row)| {
                let placeholder = index == last;
                let dimmed = !placeholder && !row.enabled;
                let cell = |child: AnyElement| {
                    div()
                        .h_full()
                        .flex()
                        .items_center()
                        .border_l_1()
                        .border_color(p.border_subtle)
                        .font_family(MONO_FONT)
                        .text_size(px(12.))
                        .when(dimmed, |this| this.opacity(0.45))
                        .child(child)
                };
                div()
                    .id(("kv-row", index))
                    .group("kv-row")
                    .flex()
                    .items_center()
                    .h(px(TABLE_ROW))
                    .border_t_1()
                    .border_color(p.border_subtle)
                    .hover(move |style| style.bg(hover))
                    .child(
                        div()
                            .id(("kv-check", index))
                            .w(px(CHECK_COLUMN))
                            .flex_none()
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(!placeholder, |this| this.cursor_pointer().on_click(cx.listener(move |this, _, _, cx| this.toggle(index, cx))))
                            .when(!placeholder, |this| this.child(checkbox(p, row.enabled, false))),
                    )
                    .when(has_tags, |this| {
                        let label = self.tags.get(row.tag).copied().unwrap_or("");
                        this.child(
                            cell(
                                div()
                                    .id(("kv-tag", index))
                                    .w_full()
                                    .h_full()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .px(px(10.))
                                    .font_family(crate::theme::UI_FONT)
                                    .text_color(p.text2)
                                    .cursor_pointer()
                                    .child(label)
                                    .child(icon("ui/chevron-down.svg", 10., p.text3))
                                    .on_click(cx.listener(move |this, _, _, cx| this.cycle_tag(index, cx)))
                                    .into_any_element(),
                            )
                            .w(px(TAG_COLUMN))
                            .flex_none(),
                        )
                    })
                    .child(cell(Input::new(&row.name).appearance(false).h(px(TABLE_ROW - 2.)).px(px(10.)).into_any_element()).w(relative(NAME_SHARE)).flex_none())
                    .child(cell(Input::new(&row.value).appearance(false).h(px(TABLE_ROW - 2.)).px(px(10.)).into_any_element()).flex_1().min_w_0())
                    .child(
                        div()
                            .id(("kv-remove", index))
                            .w(px(ACTION_COLUMN))
                            .flex_none()
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .border_l_1()
                            .border_color(p.border_subtle)
                            .when(!placeholder, |this| {
                                this.cursor_pointer()
                                    .child(icon("ui/trash.svg", 13., p.text3).invisible().group_hover("kv-row", |style| style.visible()))
                                    .on_click(cx.listener(move |this, _, _, cx| this.remove(index, cx)))
                            }),
                    )
                    .into_any_element()
            })
            .collect()
    }

    pub fn render_header(&self, p: &Palette) -> Div {
        div()
            .flex()
            .items_center()
            .h(px(28.))
            .child(div().w(px(CHECK_COLUMN)).flex_none())
            .when(!self.tags.is_empty(), |this| this.child(header_cell(p, "Source").w(px(TAG_COLUMN)).flex_none().border_l_1().border_color(p.border_subtle).h_full().flex().items_center()))
            .child(header_cell(p, self.name_header.clone()).w(relative(NAME_SHARE)).flex_none().border_l_1().border_color(p.border_subtle).h_full().flex().items_center())
            .child(header_cell(p, "Value").flex_1().border_l_1().border_color(p.border_subtle).h_full().flex().items_center())
            .child(div().w(px(ACTION_COLUMN)).flex_none().h_full().border_l_1().border_color(p.border_subtle))
    }
}

impl Render for KvTable {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        if let Some((state, _)) = &self.bulk {
            return div()
                .w_full()
                .rounded(px(8.))
                .border_1()
                .border_color(p.border_subtle)
                .p(px(4.))
                .font_family(MONO_FONT)
                .text_size(px(12.))
                .child(Textarea::new(state).appearance(false))
                .into_any_element();
        }
        if self.flush {
            return div().flex().flex_col().children(self.render_rows(&p, cx)).into_any_element();
        }
        frame(&p).child(self.render_header(&p)).children(self.render_rows(&p, cx)).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{bulk_text, parse_bulk};
    use crate::backend::model::KeyValue;

    #[test]
    fn bulk_text_round_trips_enabled_and_disabled_rows() {
        let rows = vec![KeyValue::on("Accept", "application/json"), KeyValue::new("X-Trace", "on", false), KeyValue::on("Empty", "")];
        let text = bulk_text(&rows);
        assert_eq!(text, "Accept: application/json\n# X-Trace: on\nEmpty: ");
        assert_eq!(parse_bulk(&text), rows);
        assert_eq!(parse_bulk("  a:b:c \n\n#c"), vec![KeyValue::on("a", "b:c"), KeyValue::new("c", "", false)]);
    }
}
