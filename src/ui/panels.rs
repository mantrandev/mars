use crate::backend::model::KeyValue;
use crate::backend::request::runtime_headers;
use crate::theme::{MONO_FONT, Palette, TAB_HEIGHT, UI_FONT, dialog_shadow, method_label};
use crate::ui::app::{Drag, MarsApp, MenuEntry};
use crate::ui::devtools::{DevTab, LogLevel, NetOutcome, memory, uptime};
use crate::ui::widgets::{icon, icon_button, kicker};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

fn shortcut(key: &str) -> String {
    if cfg!(target_os = "macos") { format!("⌘{key}") } else { format!("Ctrl+{key}") }
}

fn status_button(p: &Palette, id: &'static str, path: &'static str, label: impl Into<SharedString>, active: bool) -> Stateful<Div> {
    let hover = p.hover;
    let text = p.text;
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(5.))
        .h(px(20.))
        .px(px(6.))
        .rounded(px(4.))
        .cursor_pointer()
        .text_color(if active { p.text } else { p.dim })
        .hover(move |style| style.bg(hover).text_color(text))
        .child(icon(path, 12., if active { p.text } else { p.dim }))
        .child(label.into())
}

impl MarsApp {
    pub fn environment_variables(&self) -> Vec<KeyValue> {
        self.environments.iter().find(|environment| Some(environment.id) == self.environment_id).map(|environment| environment.variables.clone()).unwrap_or_default()
    }

    pub fn render_request_tabs(&self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let hover = p.hover;
        let tabs: Vec<AnyElement> = self
            .open_tabs
            .iter()
            .filter_map(|id| self.item_name(*id).map(|(method, name)| (*id, method, name)))
            .map(|(id, method, name)| {
                let active = Some(id) == self.selected_id;
                let sending = matches!(self.responses.get(&id), Some(crate::ui::app::ResponseState::Loading { .. }));
                div()
                    .id(("request-tab", id as u64))
                    .group("request-tab")
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(6.))
                    .h_full()
                    .max_w(px(220.))
                    .pl(px(12.))
                    .pr(px(6.))
                    .border_r_1()
                    .border_color(p.line)
                    .cursor_pointer()
                    .map(|this| if active { this.bg(p.bg).border_t_2().border_color(p.accent) } else { this.hover(move |style| style.bg(hover)) })
                    .on_click(cx.listener(move |this, _, window, cx| this.select(id, window, cx)))
                    .on_mouse_down(
                        MouseButton::Middle,
                        cx.listener(move |this, _, window, cx| this.close_tab(id, window, cx)),
                    )
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                            let entries = vec![
                                MenuEntry::new("Close tab", move |this, window, cx| this.close_tab(id, window, cx)),
                                MenuEntry::new("Close other tabs", move |this, window, cx| this.close_other_tabs(id, window, cx)),
                            ];
                            this.open_menu(event.position, entries, window, cx);
                        }),
                    )
                    .child(
                        div()
                            .flex_none()
                            .font_family(MONO_FONT)
                            .text_size(px(10.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.method(&method))
                            .child(method_label(&method)),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(12.5))
                            .text_color(if active { p.text } else { p.muted })
                            .child(name),
                    )
                    .child(
                        div()
                            .id(("close-tab", id as u64))
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(px(18.))
                            .rounded(px(4.))
                            .when(!active && !sending, |this| this.invisible().group_hover("request-tab", |style| style.visible()))
                            .hover(move |style| style.bg(hover))
                            .child(if sending {
                                div().size(px(6.)).rounded_full().bg(p.accent).into_any_element()
                            } else {
                                icon("ui/close.svg", 10., p.dim).into_any_element()
                            })
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.close_tab(id, window, cx);
                            })),
                    )
                    .into_any_element()
            })
            .collect();
        div()
            .id("request-tabs")
            .flex()
            .flex_none()
            .h(px(36.))
            .bg(p.panel)
            .border_b_1()
            .border_color(p.line)
            .overflow_x_scroll()
            .children(tabs)
            .child(
                icon_button(p, "new-request-tab", "ui/plus.svg", 12., 28.)
                    .mx(px(4.))
                    .my(px(4.))
                    .tooltip(|window, cx| Tooltip::new(format!("New request ({})", shortcut("N"))).build(window, cx))
                    .on_click(cx.listener(|this, _, window, cx| this.new_request_here(window, cx))),
            )
    }

    pub fn render_runtime_headers(&self, p: &Palette) -> impl IntoElement + use<> {
        let data = self.selected_data().unwrap_or_default();
        let rows = runtime_headers(&data, &self.environment_variables());
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .mb(px(14.))
            .child(kicker(p, format!("INHERITED & RUNTIME HEADERS ({})", rows.len())).mb(px(2.)))
            .children(rows.into_iter().map(|header| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .h(px(28.))
                    .px(px(10.))
                    .rounded(px(6.))
                    .bg(p.well)
                    .font_family(MONO_FONT)
                    .text_size(px(12.))
                    .child(div().w(relative(0.3)).flex_none().text_color(p.soft).overflow_hidden().whitespace_nowrap().text_ellipsis().child(header.name))
                    .child(div().flex_1().min_w_0().text_color(p.muted).overflow_hidden().whitespace_nowrap().text_ellipsis().child(header.value))
                    .child(div().flex_none().font_family(UI_FONT).text_size(px(11.)).text_color(p.dim).child(header.source))
            }))
    }

    pub fn render_statusbar_actions(&self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(4.))
            .child(
                status_button(p, "status-search", "ui/search.svg", format!("Search {}", shortcut("K")), false)
                    .on_click(cx.listener(|this, _, window, cx| this.open_search(window, cx))),
            )
            .child(
                status_button(p, "status-devtools", "ui/terminal.svg", "Dev Tools", self.devtools.open)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_devtools(cx))),
            )
            .child(div().pl(px(6.)).font_family(MONO_FONT).text_color(p.dim).child(concat!("v", env!("CARGO_PKG_VERSION"))))
    }

    pub fn render_devtools(&self, p: &Palette, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.devtools.open {
            return None;
        }
        let tab = self.devtools.tab;
        let accent = p.accent;
        let handle = div()
            .id("devtools-handle")
            .h(px(5.))
            .mt(px(-2.))
            .mb(px(-2.))
            .w_full()
            .flex_none()
            .flex()
            .items_center()
            .cursor_row_resize()
            .group("devtools-handle")
            .child(
                div()
                    .h(px(1.))
                    .w_full()
                    .bg(if self.drag == Some(Drag::DevTools) { accent.opacity(0.6) } else { p.line })
                    .group_hover("devtools-handle", move |style| style.bg(accent.opacity(0.45))),
            )
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                this.drag = Some(Drag::DevTools);
                cx.stop_propagation();
                cx.notify();
            }));
        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(2.))
            .h(px(TAB_HEIGHT))
            .px(px(10.))
            .border_b_1()
            .border_color(p.line)
            .children(DevTab::ALL.into_iter().map(|candidate| {
                let active = candidate == tab;
                let text = p.text;
                div()
                    .id(candidate.label())
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .h(px(TAB_HEIGHT - 1.))
                    .px(px(10.))
                    .border_b_2()
                    .border_color(if active { p.accent } else { transparent_black() })
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if active { p.text } else { p.muted })
                    .cursor_pointer()
                    .when(!active, |this| this.hover(move |style| style.text_color(text)))
                    .child(icon(candidate.icon(), 13., if active { p.text } else { p.muted }))
                    .child(candidate.label())
                    .on_click(cx.listener(move |this, _, _, cx| this.set_dev_tab(candidate, cx)))
            }))
            .child(div().flex_1())
            .when(tab != DevTab::Performance, |this| {
                this.child(
                    icon_button(p, "devtools-clear", "ui/trash.svg", 13., 26.)
                        .tooltip(|window, cx| Tooltip::new("Clear").build(window, cx))
                        .on_click(cx.listener(|this, _, _, cx| this.clear_dev_tab(cx))),
                )
            })
            .child(
                icon_button(p, "devtools-close", "ui/close.svg", 11., 26.)
                    .tooltip(|window, cx| Tooltip::new("Close Dev Tools").build(window, cx))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_devtools(cx))),
            );
        let body = match tab {
            DevTab::Console => self.render_console(p).into_any_element(),
            DevTab::Network => self.render_network(p).into_any_element(),
            DevTab::Performance => self.render_performance(p).into_any_element(),
        };
        Some(
            div()
                .flex()
                .flex_col()
                .flex_none()
                .h(px(self.devtools.height))
                .bg(p.panel)
                .child(handle)
                .child(header)
                .child(div().id("devtools-body").flex_1().min_h_0().overflow_y_scroll().child(body))
                .into_any_element(),
        )
    }

    fn empty_note(p: &Palette, text: &'static str) -> Div {
        div().flex().h(px(120.)).items_center().justify_center().text_color(p.dim).text_size(px(12.5)).child(text)
    }

    fn render_console(&self, p: &Palette) -> Div {
        if self.devtools.logs.is_empty() {
            return Self::empty_note(p, "Nothing logged yet. Send a request to see it here.");
        }
        div().flex().flex_col().py(px(6.)).font_family(MONO_FONT).text_size(px(12.)).children(self.devtools.logs.iter().rev().map(|entry| {
            let error = entry.level == LogLevel::Error;
            div()
                .flex()
                .gap(px(12.))
                .px(px(14.))
                .py(px(3.))
                .when(error, |this| this.bg(p.danger_bg))
                .child(div().flex_none().text_color(p.dim).child(entry.at.clone()))
                .child(div().flex_1().min_w_0().text_color(if error { p.danger_soft } else { p.soft }).child(entry.text.clone()))
        }))
    }

    fn render_network(&self, p: &Palette) -> Div {
        if self.devtools.network.is_empty() {
            return Self::empty_note(p, "No requests yet.");
        }
        let cell = |width: f32| div().w(px(width)).flex_none().overflow_hidden().whitespace_nowrap().text_ellipsis();
        let header = div()
            .flex()
            .gap(px(12.))
            .px(px(14.))
            .py(px(6.))
            .border_b_1()
            .border_color(p.line)
            .child(cell(70.).child(kicker(p, "TIME")))
            .child(cell(64.).child(kicker(p, "METHOD")))
            .child(div().flex_1().child(kicker(p, "URL")))
            .child(cell(90.).child(kicker(p, "STATUS")))
            .child(cell(80.).child(kicker(p, "DURATION")))
            .child(cell(80.).child(kicker(p, "SIZE")));
        div().flex().flex_col().child(header).children(self.devtools.network.iter().rev().map(|entry| {
            let (status, color, duration, size) = match &entry.outcome {
                NetOutcome::Pending => ("pending".to_string(), p.muted, "…".to_string(), "".to_string()),
                NetOutcome::Done { status, ms, size } => (status.to_string(), p.status(*status), format!("{ms} ms"), format!("{size} B")),
                NetOutcome::Failed(_) => ("failed".to_string(), p.danger, "".to_string(), "".to_string()),
                NetOutcome::Cancelled => ("cancelled".to_string(), p.dim, "".to_string(), "".to_string()),
            };
            div()
                .flex()
                .gap(px(12.))
                .px(px(14.))
                .py(px(5.))
                .border_b_1()
                .border_color(p.line)
                .font_family(MONO_FONT)
                .text_size(px(12.))
                .child(cell(70.).text_color(p.dim).child(entry.at.clone()))
                .child(cell(64.).font_weight(FontWeight::BOLD).text_color(p.method(&entry.method)).child(entry.method.clone()))
                .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().text_color(p.soft).child(entry.url.clone()))
                .child(cell(90.).text_color(color).child(status))
                .child(cell(80.).text_color(p.soft).child(duration))
                .child(cell(80.).text_color(p.soft).child(size))
        }))
    }

    fn render_performance(&self, p: &Palette) -> Div {
        let perf = self.devtools.perf;
        let card = |path: &'static str, title: &'static str, value: String, note: &'static str| {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(px(6.))
                .p(px(14.))
                .bg(p.field)
                .border_1()
                .border_color(p.line)
                .rounded(px(10.))
                .child(div().flex().items_center().gap(px(8.)).text_color(p.soft).child(icon(path, 14., p.soft)).child(title))
                .child(div().font_family(MONO_FONT).text_size(px(20.)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(value))
                .child(div().text_size(px(11.5)).text_color(p.dim).child(note))
        };
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .p(px(14.))
            .child(kicker(p, "MARS PROCESS"))
            .child(
                div()
                    .flex()
                    .gap(px(10.))
                    .child(card("ui/cpu.svg", "CPU usage", format!("{:.1}%", perf.cpu), "Share of one core"))
                    .child(card("ui/memory.svg", "Memory usage", memory(perf.memory), "Resident memory"))
                    .child(card("ui/clock.svg", "Uptime", uptime(self.devtools.uptime_seconds()), "Since Mars opened"))
                    .child(card("ui/hash.svg", "Process ID", self.devtools.pid.to_string(), "Main process")),
            )
    }

    pub fn render_search(&self, p: &Palette, input: &Entity<InputState>, selected: usize, cx: &mut Context<Self>) -> AnyElement {
        let hits = self.search_hits(&input.read(cx).value());
        let hover = p.hover;
        let list: Vec<AnyElement> = hits
            .iter()
            .enumerate()
            .map(|(index, hit)| {
                let active = index == selected;
                let id = hit.id;
                div()
                    .id(("search-hit", index))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .h(px(40.))
                    .px(px(12.))
                    .rounded(px(8.))
                    .cursor_pointer()
                    .map(|this| if active { this.bg(p.select) } else { this.hover(move |style| style.bg(hover)) })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.dialog = None;
                        this.reveal(id);
                        this.select(id, window, cx);
                    }))
                    .child(
                        div()
                            .w(px(38.))
                            .flex_none()
                            .font_family(MONO_FONT)
                            .text_size(px(10.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.method(&hit.method))
                            .child(method_label(&hit.method)),
                    )
                    .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().text_color(p.text).child(hit.name.clone()))
                    .child(div().flex_none().max_w(px(260.)).overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(12.)).text_color(p.dim).child(hit.path.clone()))
                    .into_any_element()
            })
            .collect();
        let empty = list.is_empty();
        div()
            .id("search-overlay")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .justify_center()
            .pt(px(110.))
            .bg(p.scrim)
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                this.dialog = None;
                cx.notify();
            }))
            .child(
                div()
                    .id("search-panel")
                    .w(px(620.))
                    .max_h(px(480.))
                    .flex()
                    .flex_col()
                    .bg(p.dialog)
                    .border_1()
                    .border_color(p.line2)
                    .rounded(px(12.))
                    .shadow(dialog_shadow())
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .px(px(14.))
                            .border_b_1()
                            .border_color(p.line)
                            .child(icon("ui/search.svg", 15., p.muted))
                            .child(div().flex_1().text_size(px(14.)).child(Input::new(input).appearance(false).h(px(48.)))),
                    )
                    .child(
                        div()
                            .id("search-list")
                            .flex()
                            .flex_col()
                            .p(px(6.))
                            .overflow_y_scroll()
                            .when(empty, |this| this.child(Self::empty_note(p, "No request matches.")))
                            .children(list),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(14.))
                            .px(px(14.))
                            .py(px(8.))
                            .border_t_1()
                            .border_color(p.line)
                            .text_size(px(11.5))
                            .text_color(p.dim)
                            .child("↑↓ to move")
                            .child("↵ to open")
                            .child("esc to close"),
                    ),
            )
            .into_any_element()
    }
}
