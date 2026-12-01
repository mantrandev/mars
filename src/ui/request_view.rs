use crate::backend::model::{AuthMode, BodyMode};
use crate::backend::request::runtime_headers;
use crate::theme::{MONO_FONT, Palette, SUBTAB_HEIGHT, TABLE_ROW, TOOLBAR_HEIGHT, glow};
use crate::ui::app::{Drag, METHODS, MarsApp, MenuEntry, RequestTab, ResponseState, ResponseTab};
use crate::ui::kv_table::{frame, group_row, header_cell, readonly_row, ACTION_COLUMN, CHECK_COLUMN, NAME_SHARE};
use crate::ui::shell::shortcut;
use crate::ui::widgets::{Tone, button, empty_note, icon, icon_button, kbd, method_chip, section_label, status_pill, tab};
use gpui_kit::component::input::{Editor, Input};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

pub fn format_size(bytes: usize) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1_048_576 {
        format!("{:.1} KB", bytes as f64 / 1024.)
    } else {
        format!("{:.2} MB", bytes as f64 / 1_048_576.)
    }
}

pub fn url_segments(text: &str) -> Vec<(String, Option<String>)> {
    let mut segments = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("{{") {
        let Some(end) = rest[start + 2..].find("}}").map(|end| start + 2 + end) else {
            break;
        };
        let name = rest[start + 2..end].trim();
        if name.is_empty() || name.contains('{') || name.contains('}') {
            segments.push((rest[..start + 2].to_string(), None));
            rest = &rest[start + 2..];
            continue;
        }
        if start > 0 {
            segments.push((rest[..start].to_string(), None));
        }
        segments.push((rest[start..end + 2].to_string(), Some(name.to_string())));
        rest = &rest[end + 2..];
    }
    if !rest.is_empty() {
        segments.push((rest.to_string(), None));
    }
    segments
}

pub fn parse_cookie(header: &str) -> (String, String, String) {
    let mut parts = header.split(';');
    let first = parts.next().unwrap_or("").trim();
    let (name, value) = first.split_once('=').unwrap_or((first, ""));
    let attributes = parts.map(str::trim).filter(|part| !part.is_empty()).collect::<Vec<_>>().join("; ");
    (name.to_string(), value.to_string(), attributes)
}

fn content_kind(headers: &[(String, String)], body: &str) -> &'static str {
    let content_type = headers.iter().find(|(name, _)| name.eq_ignore_ascii_case("content-type")).map(|(_, value)| value.to_lowercase()).unwrap_or_default();
    if content_type.contains("json") || serde_json::from_str::<serde_json::Value>(body).is_ok() {
        "JSON"
    } else if content_type.contains("html") {
        "HTML"
    } else if content_type.contains("xml") {
        "XML"
    } else {
        "Text"
    }
}

impl MarsApp {
    fn mode_menu_body(&mut self, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.selected_data().map(|data| data.body.mode).unwrap_or_default();
        let entries = BodyMode::ALL.into_iter().map(|mode| MenuEntry::new(mode.label(), move |this, window, cx| this.set_body_mode(mode, window, cx)).active(mode == current)).collect();
        self.open_menu(position, entries, window, cx);
    }

    fn mode_menu_auth(&mut self, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.selected_data().map(|data| data.auth.mode).unwrap_or_default();
        let entries = AuthMode::ALL.into_iter().map(|mode| MenuEntry::new(mode.label(), move |this, window, cx| this.set_auth_mode(mode, window, cx)).active(mode == current)).collect();
        self.open_menu(position, entries, window, cx);
    }

    fn method_menu(&mut self, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.selected_data().map(|data| data.method).unwrap_or_default();
        let mut methods: Vec<String> = METHODS.iter().map(|method| method.to_string()).collect();
        if !methods.contains(&current) {
            methods.insert(0, current.clone());
        }
        let entries = methods
            .into_iter()
            .map(|method| {
                let active = method == current;
                MenuEntry::new(method.clone(), move |this, window, cx| this.set_method(&method, window, cx)).active(active)
            })
            .collect();
        self.open_menu(position, entries, window, cx);
    }

    fn dropdown(&self, p: &Palette, id: &'static str, label: &'static str) -> Stateful<Div> {
        let hover = p.active;
        div()
            .id(id)
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .h(px(28.))
            .px(px(10.))
            .rounded(px(6.))
            .bg(p.hover)
            .text_size(px(12.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(p.text)
            .cursor_pointer()
            .hover(move |style| style.bg(hover))
            .child(label)
            .child(icon("ui/chevron-down.svg", 11., p.text3))
    }

    fn filled_field(p: &Palette, label: &'static str, field: impl IntoElement) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(section_label(p, label))
            .child(div().h(px(32.)).px(px(10.)).flex().items_center().rounded(px(6.)).bg(p.hover).font_family(MONO_FONT).text_size(px(12.)).child(field))
    }

    fn render_url_field(&self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let state = self.inputs.url.read(cx);
        let text = state.value().to_string();
        let offset = state.scroll_offset().x;
        self.url_offset.set(offset);
        let defined: std::collections::HashSet<String> =
            self.environment_variables().into_iter().filter(|variable| variable.is_active()).map(|variable| variable.name).collect();
        let segments: Vec<AnyElement> = url_segments(&text)
            .into_iter()
            .map(|(segment, variable)| match variable {
                Some(name) => {
                    let known = defined.contains(&name) || name.starts_with('$');
                    div()
                        .rounded(px(3.))
                        .bg(if known { p.var_bg } else { p.var_missing_bg })
                        .text_color(if known { p.var_text } else { p.var_missing_text })
                        .child(segment)
                        .into_any_element()
                }
                None => div().text_color(p.text).child(segment).into_any_element(),
            })
            .collect();
        div()
            .relative()
            .flex_1()
            .min_w_0()
            .h(px(38.))
            .overflow_hidden()
            .font_family(MONO_FONT)
            .text_size(px(13.))
            .child(div().absolute().top_0().left(px(12.) + offset).h_full().flex().items_center().line_height(px(18.)).whitespace_nowrap().children(segments))
            .child(Input::new(&self.inputs.url).appearance(false).h(px(33.)).mt(px(5.)).px(px(12.)).py_0().font_family(MONO_FONT).text_size(px(13.)).line_height(px(18.)).text_color(transparent_black()))
    }

    fn render_request_pane(&mut self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let data = self.selected_data().unwrap_or_default();
        let counts = |tab: RequestTab| match tab {
            RequestTab::Params => data.params.iter().filter(|row| row.is_active()).count(),
            RequestTab::Headers => data.headers.iter().filter(|row| row.is_active()).count(),
            RequestTab::Body => usize::from(data.body.mode != BodyMode::None),
            RequestTab::Auth => usize::from(data.auth.mode != AuthMode::None),
        };
        let bulk_link = |table: &'static str| {
            let accent = p.accent_text;
            div()
                .id(table)
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(accent)
                .cursor_pointer()
                .hover(|style| style.opacity(0.8))
        };
        let content = match self.request_tab {
            RequestTab::Params => {
                let (active, total) = self.inputs.params.read(cx).active_count(cx);
                let bulk = self.inputs.params.read(cx).is_bulk();
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(self.inputs.params.clone())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_size(px(12.))
                            .text_color(p.text3)
                            .child(format!("{active} of {total} sent · appended to the URL"))
                            .child(bulk_link("params-bulk").child(if bulk { "Key/value edit" } else { "Bulk edit" }).on_click(cx.listener(|this, _, window, cx| {
                                this.inputs.params.update(cx, |table, cx| table.toggle_bulk(window, cx));
                            }))),
                    )
                    .into_any_element()
            }
            RequestTab::Headers => {
                let runtime = runtime_headers(&data, &self.environment_variables());
                let open = self.runtime_open;
                let (active, total) = self.inputs.headers.read(cx).active_count(cx);
                let bulk = self.inputs.headers.read(cx).is_bulk();
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        frame(p)
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .h(px(28.))
                                    .child(div().w(px(CHECK_COLUMN)).flex_none())
                                    .child(header_cell(p, "Name").w(relative(NAME_SHARE)).flex_none().border_l_1().border_color(p.border_subtle).h_full().flex().items_center())
                                    .child(header_cell(p, "Value").flex_1().border_l_1().border_color(p.border_subtle).h_full().flex().items_center())
                                    .child(div().w(px(ACTION_COLUMN)).flex_none().h_full().border_l_1().border_color(p.border_subtle)),
                            )
                            .child(group_row(p, "runtime-group", format!("Inherited & Runtime Headers ({})", runtime.len()), open).on_click(cx.listener(|this, _, _, cx| {
                                this.runtime_open = !this.runtime_open;
                                cx.notify();
                            })))
                            .when(open, |this| this.children(runtime.into_iter().map(|header| readonly_row(p, header.name, header.value, header.source))))
                            .child(group_row(p, "request-group", format!("Request Headers ({total})"), true))
                            .child(self.inputs.headers.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_size(px(12.))
                            .text_color(p.text3)
                            .child(format!("{active} of {total} sent"))
                            .child(bulk_link("headers-bulk").child(if bulk { "Key/value edit" } else { "Bulk edit" }).on_click(cx.listener(|this, _, window, cx| {
                                this.inputs.headers.update(cx, |table, cx| table.toggle_bulk(window, cx));
                            }))),
                    )
                    .into_any_element()
            }
            RequestTab::Body => div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .gap(px(10.))
                .child(self.dropdown(p, "body-mode", data.body.mode.label()).on_click(cx.listener(|this, event: &ClickEvent, window, cx| this.mode_menu_body(event.position(), window, cx))))
                .when(data.body.mode == BodyMode::Form, |this| this.child(self.inputs.form.clone()))
                .when(data.body.mode == BodyMode::None, |this| this.child(empty_note(p, "This request has no body.")))
                .when(!matches!(data.body.mode, BodyMode::None | BodyMode::Form), |this| {
                    this.child(div().flex_1().min_h(px(240.)).mx(px(-16.)).font_family(MONO_FONT).text_size(px(12.)).child(Editor::new(&self.inputs.body).appearance(false).h_full()))
                })
                .into_any_element(),
            RequestTab::Auth => div()
                .flex()
                .flex_col()
                .gap(px(14.))
                .child(self.dropdown(p, "auth-mode", data.auth.mode.label()).on_click(cx.listener(|this, event: &ClickEvent, window, cx| this.mode_menu_auth(event.position(), window, cx))))
                .when(data.auth.mode == AuthMode::None, |this| this.child(div().text_size(px(12.5)).text_color(p.text3).child("No Authorization header is added.")))
                .when(data.auth.mode == AuthMode::Bearer, |this| this.child(Self::filled_field(p, "Token", Input::new(&self.inputs.token).appearance(false).h(px(30.)))))
                .when(data.auth.mode == AuthMode::Basic, |this| {
                    this.child(
                        div()
                            .flex()
                            .gap(px(12.))
                            .child(Self::filled_field(p, "Username", Input::new(&self.inputs.username).appearance(false).h(px(30.))).flex_1())
                            .child(Self::filled_field(p, "Password", Input::new(&self.inputs.password).appearance(false).h(px(30.)).mask_toggle()).flex_1()),
                    )
                })
                .into_any_element(),
        };
        div()
            .flex()
            .flex_col()
            .min_w_0()
            .h_full()
            .child(
                div().flex().flex_none().gap(px(2.)).h(px(SUBTAB_HEIGHT)).px(px(6.)).border_b_1().border_color(p.border_subtle).children(RequestTab::ALL.into_iter().map(|request_tab| {
                    tab(p, request_tab.label(), request_tab.label(), counts(request_tab), request_tab == self.request_tab).on_click(cx.listener(move |this, _, _, cx| {
                        this.request_tab = request_tab;
                        cx.notify();
                    }))
                })),
            )
            .child(div().id("request-body").flex().flex_col().flex_1().min_h_0().overflow_y_scroll().px(px(16.)).py(px(14.)).child(content))
    }

    fn response_tabs(&self, p: &Palette, headers: usize, cookies: usize, cx: &mut Context<Self>) -> Div {
        let current = self.response_tab;
        let entries = [(ResponseTab::Body, "Body", 0), (ResponseTab::Headers, "Headers", headers), (ResponseTab::Cookies, "Cookies", cookies), (ResponseTab::Timeline, "Timeline", 0)];
        div().flex().gap(px(2.)).children(entries.into_iter().map(|(value, label, count)| {
            tab(p, label, label, count, value == current).on_click(cx.listener(move |this, _, _, cx| {
                this.response_tab = value;
                cx.notify();
            }))
        }))
    }

    fn render_response_pane(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let header = div().flex().flex_none().items_center().gap(px(12.)).h(px(SUBTAB_HEIGHT)).pl(px(6.)).pr(px(14.)).border_b_1().border_color(p.border_subtle);
        let shell = div().flex().flex_col().min_w_0().h_full();
        let id = self.selected_id.unwrap_or_default();
        match self.responses.get(&id) {
            None => shell
                .child(header.child(self.response_tabs(p, 0, 0, cx)))
                .child(div().flex().flex_1().items_center().justify_center().gap(px(8.)).text_size(px(13.)).text_color(p.text3).child("Send the request to see a response.").child(kbd(p, shortcut("↵"))))
                .into_any_element(),
            Some(ResponseState::Loading { started, .. }) => shell
                .child(header.child(self.response_tabs(p, 0, 0, cx)))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .items_center()
                        .justify_center()
                        .gap(px(10.))
                        .child(div().font_family(MONO_FONT).text_size(px(26.)).font_weight(FontWeight::MEDIUM).text_color(p.text).child(format!("{:.1}s", started.elapsed().as_secs_f32())))
                        .child(div().text_size(px(13.)).text_color(p.text3).child("Sending request…"))
                        .child(button(p, "cancel-response", "Cancel", Tone::Secondary, false).mt(px(6.)).on_click(cx.listener(|this, _, window, cx| {
                            this.cancel_send(window, cx);
                        })))
                        .child(div().flex().items_center().gap(px(6.)).text_size(px(12.)).text_color(p.text3).child(kbd(p, "Esc")).child("to cancel")),
                )
                .into_any_element(),
            Some(ResponseState::Failed(error)) => shell
                .child(header.child(self.response_tabs(p, 0, 0, cx)).child(div().flex_1()).child(status_pill(p, "Request failed", p.danger)))
                .child(
                    div()
                        .id("error")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .px(px(16.))
                        .py(px(14.))
                        .font_family(MONO_FONT)
                        .text_size(px(12.))
                        .line_height(px(20.))
                        .text_color(p.danger)
                        .child(error.clone()),
                )
                .into_any_element(),
            Some(ResponseState::Done(response)) => {
                let response = response.clone();
                let tone = p.status(response.status);
                let cookies: Vec<(String, String, String)> = response.headers.iter().filter(|(name, _)| name.eq_ignore_ascii_case("set-cookie")).map(|(_, value)| parse_cookie(value)).collect();
                let raw = self.response_raw;
                let hover = p.hover;
                let toolbar = div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(8.))
                    .h(px(TOOLBAR_HEIGHT))
                    .px(px(12.))
                    .border_b_1()
                    .border_color(p.border_subtle)
                    .child(div().flex().items_center().gap(px(6.)).text_size(px(12.5)).font_weight(FontWeight::MEDIUM).text_color(p.text2).child(icon("ui/braces.svg", 12., p.text3)).child(content_kind(&response.headers, &response.body)))
                    .child(div().flex().p(px(2.)).rounded(px(7.)).bg(p.hover).children([("Pretty", false), ("Raw", true)].into_iter().map(|(label, value)| {
                        let on = raw == value;
                        div()
                            .id(label)
                            .px(px(10.))
                            .h(px(22.))
                            .flex()
                            .items_center()
                            .rounded(px(5.))
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if on { p.text } else { p.text3 })
                            .when(on, |this| this.bg(p.elevated))
                            .when(!on, |this| this.hover(move |style| style.bg(hover)))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, window, cx| this.set_response_raw(value, window, cx)))
                            .child(label)
                    })))
                    .child(div().flex_1())
                    .child(icon_button(p, "copy-response", "ui/copy.svg", 13., 26.).tooltip(|window, cx| Tooltip::new("Copy").build(window, cx)).on_click(cx.listener(|this, _, _, cx| this.copy_response(cx))))
                    .child(icon_button(p, "save-response", "ui/download.svg", 13., 26.).tooltip(|window, cx| Tooltip::new("Save to a file").build(window, cx)).on_click(cx.listener(|this, _, _, cx| this.save_response(cx))))
                    .child(icon_button(p, "clear-response", "ui/trash.svg", 13., 26.).tooltip(|window, cx| Tooltip::new("Clear").build(window, cx)).on_click(cx.listener(|this, _, window, cx| this.clear_response(window, cx))));
                let body = match self.response_tab {
                    ResponseTab::Body if response.body.is_empty() => div().flex().flex_1().items_center().justify_center().text_color(p.text3).child("Empty body").into_any_element(),
                    ResponseTab::Body => div()
                        .flex_1()
                        .min_h_0()
                        .pt(px(6.))
                        .font_family(MONO_FONT)
                        .text_size(px(12.))
                        .child(Editor::new(&self.inputs.response_body).readonly(true).appearance(false).h_full())
                        .into_any_element(),
                    ResponseTab::Headers => self.render_pairs(p, "response-headers", response.headers.clone(), "No headers.").into_any_element(),
                    ResponseTab::Cookies => self
                        .render_pairs(p, "response-cookies", cookies.iter().map(|(name, value, attributes)| (name.clone(), if attributes.is_empty() { value.clone() } else { format!("{value}  ·  {attributes}") })).collect(), "The response set no cookies.")
                        .into_any_element(),
                    ResponseTab::Timeline => self.render_timeline(p, id, &response).into_any_element(),
                };
                shell
                    .child(
                        header
                            .child(self.response_tabs(p, response.headers.len(), cookies.len(), cx))
                            .child(div().flex_1())
                            .child(status_pill(p, format!("{} {}", response.status, response.status_text), tone))
                            .child(div().font_family(MONO_FONT).text_size(px(12.)).text_color(p.text2).child(format!("{} ms", response.duration_ms)))
                            .child(div().font_family(MONO_FONT).text_size(px(12.)).text_color(p.text2).child(format_size(response.size))),
                    )
                    .when(self.response_tab == ResponseTab::Body, |this| this.child(toolbar))
                    .child(body)
                    .into_any_element()
            }
        }
    }

    fn render_pairs(&self, p: &Palette, id: &'static str, pairs: Vec<(String, String)>, empty: &'static str) -> impl IntoElement + use<> {
        div()
            .id(id)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p(px(14.))
            .when(pairs.is_empty(), |this| this.child(empty_note(p, empty)))
            .when(!pairs.is_empty(), |this| {
                this.child(frame(p).children(pairs.into_iter().enumerate().map(|(index, (name, value))| {
                    div()
                        .flex()
                        .min_h(px(TABLE_ROW))
                        .when(index > 0, |this| this.border_t_1().border_color(p.border_subtle))
                        .font_family(MONO_FONT)
                        .text_size(px(12.))
                        .child(div().w(relative(0.35)).flex_none().px(px(12.)).py(px(7.)).text_color(p.text2).child(name))
                        .child(div().flex_1().min_w_0().px(px(12.)).py(px(7.)).border_l_1().border_color(p.border_subtle).text_color(p.text).child(value))
                })))
            })
    }

    fn render_timeline(&self, p: &Palette, id: i64, response: &crate::backend::model::HttpResponse) -> impl IntoElement + use<> {
        let request = self.sent.get(&id).cloned();
        let line = |color: Hsla, text: String| div().font_family(MONO_FONT).text_size(px(12.)).line_height(px(20.)).text_color(color).child(text);
        div()
            .id("timeline")
            .flex()
            .flex_col()
            .gap(px(16.))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p(px(16.))
            .when_some(request, |this, request| {
                this.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(section_label(p, "Request").mb(px(6.)))
                        .child(line(p.text, format!("{} {}", request.method, request.url)))
                        .children(request.headers.iter().map(|(name, value)| line(p.text2, format!("{name}: {value}"))))
                        .when_some(request.body.clone(), |this, body| this.child(line(p.text3, body).mt(px(6.)))),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(section_label(p, "Response").mb(px(6.)))
                    .child(line(p.status(response.status), format!("{} {} · {} ms · {}", response.status, response.status_text, response.duration_ms, format_size(response.size))))
                    .children(response.headers.iter().map(|(name, value)| line(p.text2, format!("{name}: {value}")))),
            )
    }

    pub fn render_request(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let item = self.selected().cloned().expect("selected request");
        let data = item.data.clone().unwrap_or_default();
        let sending = self.is_sending();
        let can_send = !sending && !data.url.trim().is_empty();
        let method = data.method.clone();
        let request_pane = self.render_request_pane(p, cx).into_any_element();
        let response_pane = self.render_response_pane(p, cx);
        let split = self.split;
        let url_field = self.render_url_field(p, cx).into_any_element();
        let send = if sending {
            button(p, "send", "Cancel", Tone::Secondary, false).h(px(40.)).min_w(px(104.)).rounded(px(8.)).on_click(cx.listener(|this, _, window, cx| {
                this.cancel_send(window, cx);
            }))
        } else {
            button(p, "send", "Send", Tone::Primary, !can_send)
                .h(px(40.))
                .min_w(px(104.))
                .px(px(14.))
                .rounded(px(8.))
                .child(div().px(px(5.)).h(px(18.)).flex().items_center().rounded(px(4.)).bg(p.on_accent.opacity(0.14)).font_family(MONO_FONT).text_size(px(10.5)).child(shortcut("↵")))
                .tooltip(|window, cx| Tooltip::new("Send request").build(window, cx))
                .when(can_send, |this| this.on_click(cx.listener(|this, _, window, cx| this.send(window, cx))))
        };
        let accent = p.accent;
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(8.))
                    .p(px(12.))
                    .border_b_1()
                    .border_color(p.border_subtle)
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_w_0()
                            .items_center()
                            .h(px(40.))
                            .pl(px(6.))
                            .rounded(px(8.))
                            .bg(p.inset)
                            .border_1()
                            .border_color(p.border_subtle)
                            .child(
                                div()
                                    .id("method")
                                    .flex()
                                    .flex_none()
                                    .items_center()
                                    .gap(px(4.))
                                    .cursor_pointer()
                                    .child(method_chip(p, &method))
                                    .child(icon("ui/chevron-down.svg", 11., p.text3))
                                    .on_click(cx.listener(|this, event: &ClickEvent, window, cx| this.method_menu(event.position(), window, cx))),
                            )
                            .child(url_field),
                    )
                    .child(send.when(!sending && can_send, |this| this.shadow(glow(p)))),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(div().h_full().min_w_0().w(relative(split)).flex_none().child(request_pane))
                    .child(
                        div()
                            .id("split-handle")
                            .w(px(5.))
                            .ml(px(-2.))
                            .mr(px(-3.))
                            .h_full()
                            .flex_none()
                            .flex()
                            .justify_center()
                            .cursor_col_resize()
                            .group("split")
                            .child(div().w(px(1.)).h_full().bg(if self.drag == Some(Drag::Split) { accent.opacity(0.6) } else { p.border_subtle }).group_hover("split", move |style| style.bg(accent.opacity(0.45))))
                            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                                this.drag = Some(Drag::Split);
                                cx.stop_propagation();
                                cx.notify();
                            })),
                    )
                    .child(div().h_full().min_w_0().flex_1().child(response_pane)),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{content_kind, parse_cookie, url_segments};

    #[test]
    fn splits_variables_out_of_a_url() {
        assert_eq!(
            url_segments("{{host}}/users/{{ id }}?x={"),
            vec![
                ("{{host}}".to_string(), Some("host".to_string())),
                ("/users/".to_string(), None),
                ("{{ id }}".to_string(), Some("id".to_string())),
                ("?x={".to_string(), None),
            ]
        );
        assert_eq!(url_segments("plain"), vec![("plain".to_string(), None)]);
    }

    #[test]
    fn reads_set_cookie_headers() {
        assert_eq!(
            parse_cookie("session=abc123; Path=/; HttpOnly"),
            ("session".to_string(), "abc123".to_string(), "Path=/; HttpOnly".to_string())
        );
        assert_eq!(parse_cookie("flag"), ("flag".to_string(), String::new(), String::new()));
    }

    #[test]
    fn detects_the_response_kind() {
        assert_eq!(content_kind(&[], "{\"a\":1}"), "JSON");
        assert_eq!(content_kind(&[("Content-Type".into(), "text/html".into())], "<p>"), "HTML");
        assert_eq!(content_kind(&[], "plain"), "Text");
    }
}
