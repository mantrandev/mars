use crate::theme::{MONO_FONT, Palette, SUBTAB_HEIGHT, TABLE_ROW};
use crate::ui::app::MarsApp;
use crate::ui::devtools::{DevTab, LogLevel, NetOutcome, memory, uptime};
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
            .when(tab != DevTab::Performance, |this| {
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
        };
        Some(div().flex().flex_col().size_full().child(header).child(div().id("devtools-body").flex_1().min_h_0().overflow_y_scroll().child(body)).into_any_element())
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
