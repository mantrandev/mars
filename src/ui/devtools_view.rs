use crate::theme::{MONO_FONT, Palette, SUBTAB_HEIGHT, TABLE_ROW};
use crate::ui::app::MarsApp;
use crate::ui::devtools::{DevTab, LogLevel, MAX_ENTRIES, NetOutcome, TerminalEntry, memory, run_shell, uptime};
use crate::ui::request_view::format_size;
use crate::ui::widgets::{count_badge, empty_note, icon, icon_button, method_text};
use gpui_kit::component::input::Input;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

impl MarsApp {
    pub fn render_devtools(&self, p: &Palette, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.devtools.open {
            return None;
        }
        let tab = self.devtools.tab;
        let text = p.text;
        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(2.))
            .h(px(SUBTAB_HEIGHT))
            .pl(px(6.))
            .pr(px(8.))
            .border_b_1()
            .border_color(p.border_subtle)
            .children(DevTab::ALL.into_iter().map(|candidate| {
                let active = candidate == tab;
                let count = match candidate {
                    DevTab::Console => self.devtools.logs.len(),
                    DevTab::Network => self.devtools.network.len(),
                    DevTab::Performance => 0,
                    DevTab::Terminal => self.terminal.len(),
                };
                div()
                    .id(candidate.label())
                    .relative()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .h(px(SUBTAB_HEIGHT))
                    .px(px(10.))
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if active { p.text } else { p.text3 })
                    .cursor_pointer()
                    .when(!active, |this| this.hover(move |style| style.text_color(text)))
                    .child(icon(candidate.icon(), 13., if active { p.text } else { p.text3 }))
                    .child(candidate.label())
                    .when(count > 0, |this| this.child(count_badge(p, count)))
                    .when(active, |this| this.child(div().absolute().bottom_0().left(px(10.)).right(px(10.)).h(px(2.)).rounded_t(px(2.)).bg(p.accent)))
                    .on_click(cx.listener(move |this, _, _, cx| this.set_dev_tab(candidate, cx)))
            }))
            .child(div().flex_1())
            .when(tab == DevTab::Terminal, |this| {
                this.child(icon_button(p, "terminal-clear", "ui/trash.svg", 12., 26.).tooltip(|window, cx| Tooltip::new("Clear").build(window, cx)).on_click(cx.listener(|this, _, _, cx| this.clear_dev_tab(cx))))
            })
            .when(tab == DevTab::Console || tab == DevTab::Network, |this| {
                this.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .w(px(200.))
                        .h(px(26.))
                        .px(px(8.))
                        .rounded(px(6.))
                        .bg(p.hover)
                        .child(icon("ui/filter.svg", 12., p.text3))
                        .child(div().flex_1().text_size(px(12.)).child(Input::new(&self.inputs.log_filter).appearance(false).h(px(24.)))),
                )
                .child(icon_button(p, "devtools-clear", "ui/trash.svg", 12., 26.).tooltip(|window, cx| Tooltip::new("Clear").build(window, cx)).on_click(cx.listener(|this, _, _, cx| this.clear_dev_tab(cx))))
            })
            .child(icon_button(p, "devtools-close", "ui/close.svg", 10., 26.).tooltip(|window, cx| Tooltip::new("Close DevTools").build(window, cx)).on_click(cx.listener(|this, _, _, cx| this.toggle_devtools(cx))));
        let filter = self.inputs.log_filter.read(cx).value().trim().to_lowercase();
        let body = match tab {
            DevTab::Console => self.render_console(p, &filter).into_any_element(),
            DevTab::Network => self.render_network(p, &filter).into_any_element(),
            DevTab::Performance => self.render_performance(p).into_any_element(),
            DevTab::Terminal => self.render_terminal(p).into_any_element(),
        };
        let prompt = (tab == DevTab::Terminal).then(|| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(8.))
                .h(px(34.))
                .px(px(14.))
                .border_t_1()
                .border_color(p.border_subtle)
                .font_family(MONO_FONT)
                .child(div().text_size(px(12.)).text_color(p.accent_text).child("$"))
                .child(div().flex_1().text_size(px(12.)).child(Input::new(&self.inputs.terminal).appearance(false).h(px(30.))))
        });
        Some(div().flex().flex_col().size_full().child(header).child(div().id("devtools-body").flex_1().min_h_0().overflow_y_scroll().child(body)).children(prompt).into_any_element())
    }

    fn render_console(&self, p: &Palette, filter: &str) -> Div {
        let logs: Vec<_> = self.devtools.logs.iter().filter(|entry| filter.is_empty() || entry.text.to_lowercase().contains(filter)).collect();
        if logs.is_empty() {
            return empty_note(p, "Nothing logged yet. Send a request to see it here.");
        }
        div().flex().flex_col().py(px(6.)).font_family(MONO_FONT).text_size(px(12.)).children(logs.into_iter().rev().map(|entry| {
            let error = entry.level == LogLevel::Error;
            let warn = entry.text.starts_with("■");
            let (label, color) = if error {
                ("ERR", p.danger)
            } else if warn {
                ("WARN", p.warning)
            } else if entry.text.starts_with('←') || entry.text.starts_with('→') {
                ("INFO", p.info)
            } else {
                ("LOG", p.text3)
            };
            div()
                .flex()
                .gap(px(12.))
                .px(px(14.))
                .py(px(3.))
                .when(error, |this| this.bg(p.soft(p.danger)))
                .when(warn, |this| this.bg(p.soft(p.warning)))
                .child(div().flex_none().text_color(p.text3).child(entry.at.clone()))
                .child(div().w(px(36.)).flex_none().text_size(px(10.5)).font_weight(FontWeight::SEMIBOLD).text_color(color).child(label))
                .child(div().flex_1().min_w_0().text_color(if error { p.danger } else { p.text }).child(entry.text.clone()))
        }))
    }

    fn render_network(&self, p: &Palette, filter: &str) -> Div {
        let entries: Vec<_> = self.devtools.network.iter().filter(|entry| filter.is_empty() || entry.url.to_lowercase().contains(filter) || entry.method.to_lowercase() == filter).collect();
        if entries.is_empty() {
            return empty_note(p, "No requests yet.");
        }
        let cell = |width: f32| div().w(px(width)).flex_none().overflow_hidden().whitespace_nowrap().text_ellipsis();
        let heading = |text: &'static str| div().text_size(px(12.)).font_weight(FontWeight::MEDIUM).text_color(p.text3).child(text);
        let header = div()
            .flex()
            .items_center()
            .gap(px(12.))
            .h(px(28.))
            .px(px(14.))
            .child(cell(70.).child(heading("Time")))
            .child(cell(60.).child(heading("Method")))
            .child(div().flex_1().child(heading("URL")))
            .child(cell(90.).child(heading("Status")))
            .child(cell(80.).child(heading("Duration")))
            .child(cell(80.).child(heading("Size")));
        div().flex().flex_col().child(header).children(entries.into_iter().rev().map(|entry| {
            let (status, color, duration, size) = match &entry.outcome {
                NetOutcome::Pending => ("pending".to_string(), p.text3, "…".to_string(), String::new()),
                NetOutcome::Done { status, ms, size } => (status.to_string(), p.status(*status), format!("{ms} ms"), format_size(*size)),
                NetOutcome::Failed(_) => ("failed".to_string(), p.danger, String::new(), String::new()),
                NetOutcome::Cancelled => ("cancelled".to_string(), p.text3, String::new(), String::new()),
            };
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .h(px(TABLE_ROW))
                .px(px(14.))
                .border_t_1()
                .border_color(p.border_subtle)
                .font_family(MONO_FONT)
                .text_size(px(12.))
                .child(cell(70.).text_color(p.text3).child(entry.at.clone()))
                .child(cell(60.).child(method_text(p, &entry.method, 11.)))
                .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().text_color(p.text).child(entry.url.clone()))
                .child(cell(90.).text_color(color).child(status))
                .child(cell(80.).text_color(p.text2).child(duration))
                .child(cell(80.).text_color(p.text2).child(size))
        }))
    }

    pub fn run_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let command = self.inputs.terminal.read(cx).value().trim().to_string();
        if command.is_empty() {
            return;
        }
        if command == "clear" {
            self.terminal.retain(|entry| entry.running);
            self.inputs.terminal.update(cx, |state, cx| state.set_value("", window, cx));
            cx.notify();
            return;
        }
        self.inputs.terminal.update(cx, |state, cx| state.set_value("", window, cx));
        self.terminal.push(TerminalEntry { command: command.clone(), output: String::new(), code: None, running: true });
        if self.terminal.len() > MAX_ENTRIES {
            self.terminal.remove(0);
        }
        let index = self.terminal.len() - 1;
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let task = command.clone();
            let (output, code) = cx.background_executor().spawn(async move { run_shell(&task) }).await;
            let _ = this.update(cx, |this, cx| {
                if let Some(entry) = this.terminal.get_mut(index).filter(|entry| entry.running && entry.command == command) {
                    entry.output = output;
                    entry.code = code;
                    entry.running = false;
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn render_terminal(&self, p: &Palette) -> Div {
        if self.terminal.is_empty() {
            return empty_note(p, "Run shell commands without leaving Mars. Try curl against a mock server.");
        }
        div().flex().flex_col().py(px(8.)).font_family(MONO_FONT).text_size(px(12.)).children(self.terminal.iter().map(|entry| {
            let failed = entry.code.is_some_and(|code| code != 0) || (!entry.running && entry.code.is_none());
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .px(px(14.))
                .py(px(4.))
                .child(
                    div()
                        .flex()
                        .gap(px(8.))
                        .child(div().text_color(if failed { p.danger } else { p.accent_text }).child("$"))
                        .child(div().flex_1().min_w_0().text_color(p.text).child(entry.command.clone()))
                        .child(div().text_color(p.text3).child(match (entry.running, entry.code) {
                            (true, _) => "running…".to_string(),
                            (false, Some(code)) => format!("exit {code}"),
                            (false, None) => "killed".to_string(),
                        })),
                )
                .when(!entry.output.is_empty(), |this| this.child(div().pl(px(16.)).text_color(if failed { p.danger } else { p.text2 }).child(entry.output.clone())))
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
                .rounded(px(10.))
                .bg(p.hover)
                .child(div().flex().items_center().gap(px(8.)).text_size(px(12.5)).text_color(p.text2).child(icon(path, 13., p.text3)).child(title))
                .child(div().font_family(MONO_FONT).text_size(px(22.)).font_weight(FontWeight::MEDIUM).text_color(p.text).child(value))
                .child(div().text_size(px(11.5)).text_color(p.text3).child(note))
        };
        div()
            .flex()
            .gap(px(10.))
            .p(px(14.))
            .child(card("ui/cpu.svg", "CPU usage", format!("{:.1}%", perf.cpu), "Share of one core"))
            .child(card("ui/memory.svg", "Memory usage", memory(perf.memory), "Resident memory"))
            .child(card("ui/clock.svg", "Uptime", uptime(self.devtools.uptime_seconds()), "Since Mars opened"))
            .child(card("ui/hash.svg", "Process ID", self.devtools.pid.to_string(), "Main process"))
    }
}
