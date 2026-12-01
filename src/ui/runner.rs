use crate::backend::model::{Item, ItemKind};
use crate::backend::script::TestResult;
use crate::theme::{MONO_FONT, Palette, TABLE_ROW};
use crate::ui::app::{MarsApp, ResponseState, TabKey};
use crate::ui::devtools::LogLevel;
use crate::ui::request_view::format_size;
use crate::ui::widgets::{Tone, button, dot, empty_note, icon, method_text, status_pill, title};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use std::time::Instant;

#[derive(Clone, Debug, PartialEq)]
pub enum RowState {
    Waiting,
    Running,
    Done { status: u16, ms: u64, size: usize, tests: Vec<TestResult> },
    Failed(String),
    Skipped,
}

#[derive(Clone, Debug)]
pub struct RunRow {
    pub id: i64,
    pub method: String,
    pub name: String,
    pub state: RowState,
}

impl RunRow {
    pub fn passed(&self) -> bool {
        match &self.state {
            RowState::Done { status, tests, .. } => *status < 400 && tests.iter().all(|test| test.passed),
            _ => false,
        }
    }
}

#[derive(Default)]
pub struct RunnerState {
    pub target: Option<i64>,
    pub rows: Vec<RunRow>,
    pub running: bool,
    pub generation: u64,
    pub started: Option<Instant>,
    pub finished_ms: Option<u64>,
}

pub fn requests_under(items: &[Item], collection: Option<i64>, folder: Option<i64>) -> Vec<Item> {
    fn walk(items: &[Item], collection: i64, parent: Option<i64>, out: &mut Vec<Item>) {
        for item in items.iter().filter(|item| item.collection_id == collection && item.parent_id == parent) {
            match item.kind {
                ItemKind::Request => out.push(item.clone()),
                ItemKind::Folder => walk(items, collection, Some(item.id), out),
            }
        }
    }
    let mut out = Vec::new();
    match (collection, folder) {
        (Some(collection), None) => walk(items, collection, None, &mut out),
        (_, Some(folder)) => {
            if let Some(root) = items.iter().find(|item| item.id == folder) {
                walk(items, root.collection_id, Some(folder), &mut out);
            }
        }
        _ => {}
    }
    out
}

impl MarsApp {
    pub fn runner_target_name(&self, target: i64) -> Option<String> {
        if target > 0 {
            self.collections.iter().find(|collection| collection.id == target).map(|collection| collection.name.clone())
        } else {
            self.items.iter().find(|item| item.id == -target).map(|item| item.name.clone())
        }
    }

    fn runner_items(&self, target: i64) -> Vec<Item> {
        if target > 0 { requests_under(&self.items, Some(target), None) } else { requests_under(&self.items, None, Some(-target)) }
    }

    pub fn open_runner(&mut self, target: i64, window: &mut Window, cx: &mut Context<Self>) {
        if self.runner.target != Some(target) && !self.runner.running {
            self.reset_runner(target);
        }
        self.activate(TabKey::Runner(target), window, cx);
    }

    fn reset_runner(&mut self, target: i64) {
        self.runner.target = Some(target);
        self.runner.rows = self
            .runner_items(target)
            .into_iter()
            .map(|item| RunRow {
                id: item.id,
                method: item.data.as_ref().map(|data| data.method.clone()).unwrap_or_else(|| "GET".into()),
                name: item.name.clone(),
                state: RowState::Waiting,
            })
            .collect();
        self.runner.started = None;
        self.runner.finished_ms = None;
    }

    pub fn runner_summary(&self) -> String {
        let rows = &self.runner.rows;
        let done = rows.iter().filter(|row| matches!(row.state, RowState::Done { .. } | RowState::Failed(_))).count();
        let passed = rows.iter().filter(|row| row.passed()).count();
        if done == 0 {
            return format!("{} requests ready to run", rows.len());
        }
        format!("{passed} passed · {} failed · {done} of {} run", done - passed, rows.len())
    }

    pub fn start_runner(&mut self, target: i64, cx: &mut Context<Self>) {
        if self.runner.running {
            return;
        }
        self.reset_runner(target);
        if self.runner.rows.is_empty() {
            return;
        }
        self.runner.running = true;
        self.runner.generation += 1;
        self.runner.started = Some(Instant::now());
        let generation = self.runner.generation;
        let queue: Vec<i64> = self.runner.rows.iter().map(|row| row.id).collect();
        self.devtools.log(LogLevel::Info, format!("runner: starting {} requests", queue.len()));
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            for (index, id) in queue.into_iter().enumerate() {
                let prepared = this.update(cx, |this, cx| {
                    if this.runner.generation != generation || !this.runner.running {
                        return None;
                    }
                    let data = this.items.iter().find(|item| item.id == id).and_then(|item| item.data.clone());
                    let Some(data) = data else {
                        if let Some(row) = this.runner.rows.get_mut(index) {
                            row.state = RowState::Skipped;
                        }
                        cx.notify();
                        return Some(None);
                    };
                    if let Some(row) = this.runner.rows.get_mut(index) {
                        row.state = RowState::Running;
                    }
                    cx.notify();
                    Some(Some((data, this.run_input(), this.client.clone(), this.tokens.clone())))
                });
                let Ok(Some(prepared)) = prepared else {
                    break;
                };
                let Some((data, input, client, cache)) = prepared else {
                    continue;
                };
                let output = cx.background_executor().spawn(async move { crate::backend::run::execute(&client, &data, input, &cache) }).await;
                let alive = this.update(cx, |this, cx| {
                    if this.runner.generation != generation {
                        return false;
                    }
                    this.apply_run_effects(&output, cx);
                    this.test_results.insert(id, output.tests.clone());
                    if let Some(sent) = output.sent.clone() {
                        this.sent.insert(id, sent);
                    }
                    if let Some(row) = this.runner.rows.get_mut(index) {
                        row.state = match &output.response {
                            Ok(response) => RowState::Done { status: response.status, ms: response.duration_ms, size: response.size, tests: output.tests.clone() },
                            Err(error) => RowState::Failed(error.clone()),
                        };
                    }
                    if let Ok(response) = output.response.clone() {
                        this.responses.insert(id, ResponseState::Done(response));
                    }
                    cx.notify();
                    true
                });
                if !matches!(alive, Ok(true)) {
                    break;
                }
            }
            let _ = this.update(cx, |this, cx| {
                if this.runner.generation == generation {
                    this.runner.running = false;
                    this.runner.finished_ms = this.runner.started.map(|started| started.elapsed().as_millis() as u64);
                    let summary = this.runner_summary();
                    this.devtools.log(LogLevel::Info, format!("runner: {summary}"));
                    this.notify_ok(format!("Run finished: {summary}"));
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub fn stop_runner(&mut self, cx: &mut Context<Self>) {
        if !self.runner.running {
            return;
        }
        self.runner.running = false;
        self.runner.generation += 1;
        for row in &mut self.runner.rows {
            if matches!(row.state, RowState::Waiting | RowState::Running) {
                row.state = RowState::Skipped;
            }
        }
        self.notify_ok("Run stopped");
        cx.notify();
    }

    pub fn render_runner(&mut self, target: i64, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        if self.runner.target != Some(target) && !self.runner.running {
            self.reset_runner(target);
        }
        let name = self.runner_target_name(target).unwrap_or_default();
        let running = self.runner.running;
        let rows = self.runner.rows.clone();
        let total = rows.len();
        let passed = rows.iter().filter(|row| row.passed()).count();
        let finished = rows.iter().filter(|row| matches!(row.state, RowState::Done { .. } | RowState::Failed(_))).count();
        let failed = finished - passed;
        let elapsed = if running { self.runner.started.map(|started| started.elapsed().as_millis() as u64) } else { self.runner.finished_ms };
        let tests_total: usize = rows.iter().map(|row| if let RowState::Done { tests, .. } = &row.state { tests.len() } else { 0 }).sum();
        let tests_passed: usize = rows.iter().map(|row| if let RowState::Done { tests, .. } = &row.state { tests.iter().filter(|test| test.passed).count() } else { 0 }).sum();
        let stat = |label: &'static str, value: String, color: Hsla| {
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .px(px(14.))
                .py(px(10.))
                .rounded(px(8.))
                .bg(p.hover)
                .min_w(px(110.))
                .child(div().text_size(px(12.)).text_color(p.text3).child(label))
                .child(div().font_family(MONO_FONT).text_size(px(18.)).font_weight(FontWeight::MEDIUM).text_color(color).child(value))
        };
        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.))
            .h(px(64.))
            .px(px(16.))
            .border_b_1()
            .border_color(p.border_subtle)
            .child(div().size(px(36.)).flex_none().flex().items_center().justify_center().rounded(px(8.)).bg(p.accent_soft).child(icon("ui/play.svg", 15., p.accent_text)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(div().flex().items_center().gap(px(10.)).child(title(p, format!("Run {name}"))).when(running, |this| this.child(status_pill(p, "Running", p.accent))))
                    .child(div().text_size(px(12.)).text_color(p.text3).child(format!("{total} requests · in order · scripts, tests and assertions run for each"))),
            )
            .child(div().flex_1())
            .child(if running {
                button(p, "runner-stop", "Stop", Tone::Secondary, false).on_click(cx.listener(|this, _, _, cx| this.stop_runner(cx)))
            } else {
                button(p, "runner-run", if finished > 0 { "Run again" } else { "Run" }, Tone::Primary, total == 0).when(total > 0, |this| this.on_click(cx.listener(move |this, _, _, cx| this.start_runner(target, cx))))
            });
        let stats = div()
            .flex()
            .gap(px(10.))
            .px(px(16.))
            .py(px(14.))
            .child(stat("Passed", passed.to_string(), p.success))
            .child(stat("Failed", failed.to_string(), if failed > 0 { p.danger } else { p.text }))
            .child(stat("Tests", format!("{tests_passed}/{tests_total}"), p.text))
            .child(stat("Duration", elapsed.map(|ms| format!("{:.1}s", ms as f64 / 1000.)).unwrap_or_else(|| "—".into()), p.text));
        let list: Vec<AnyElement> = rows
            .iter()
            .enumerate()
            .map(|(index, row)| {
                let id = row.id;
                let (mark, status, time, size, detail): (Hsla, String, String, String, Vec<TestResult>) = match &row.state {
                    RowState::Waiting => (p.text_disabled, "waiting".into(), String::new(), String::new(), Vec::new()),
                    RowState::Running => (p.accent, "running…".into(), String::new(), String::new(), Vec::new()),
                    RowState::Skipped => (p.text_disabled, "skipped".into(), String::new(), String::new(), Vec::new()),
                    RowState::Failed(error) => (p.danger, "failed".into(), String::new(), String::new(), vec![TestResult { name: "request".into(), passed: false, error: error.clone() }]),
                    RowState::Done { status, ms, size, tests } => (
                        if row.passed() { p.success } else { p.danger },
                        status.to_string(),
                        format!("{ms} ms"),
                        format_size(*size),
                        tests.clone(),
                    ),
                };
                let test_count = detail.iter().filter(|test| test.name != "request").count();
                let test_passed = detail.iter().filter(|test| test.passed).count();
                let failures: Vec<TestResult> = detail.iter().filter(|test| !test.passed).cloned().collect();
                let hover = p.hover;
                div()
                    .flex()
                    .flex_col()
                    .border_t_1()
                    .border_color(p.border_subtle)
                    .child(
                        div()
                            .id(("runner-row", index))
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .h(px(TABLE_ROW + 4.))
                            .px(px(16.))
                            .cursor_pointer()
                            .hover(move |style| style.bg(hover))
                            .on_click(cx.listener(move |this, _, window, cx| this.select(id, window, cx)))
                            .child(dot(mark))
                            .child(method_text(p, &row.method, 10.5).w(px(44.)))
                            .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(13.)).text_color(p.text).child(row.name.clone()))
                            .child(div().w(px(80.)).font_family(MONO_FONT).text_size(px(12.)).text_color(mark).child(status))
                            .child(div().w(px(70.)).font_family(MONO_FONT).text_size(px(12.)).text_color(p.text2).child(time))
                            .child(div().w(px(70.)).font_family(MONO_FONT).text_size(px(12.)).text_color(p.text2).child(size))
                            .child(div().w(px(64.)).font_family(MONO_FONT).text_size(px(12.)).text_color(if test_count > 0 && test_passed < test_count { p.danger } else { p.text2 }).child(if test_count > 0 { format!("{test_passed}/{test_count}") } else { String::new() })),
                    )
                    .children(failures.into_iter().map(|failure| {
                        div()
                            .flex()
                            .gap(px(8.))
                            .pl(px(72.))
                            .pr(px(16.))
                            .pb(px(6.))
                            .text_size(px(12.))
                            .child(div().text_color(p.danger).child("✕"))
                            .child(div().text_color(p.text).child(failure.name))
                            .child(div().flex_1().min_w_0().text_color(p.text3).child(failure.error))
                    }))
                    .into_any_element()
            })
            .collect();
        let columns = div()
            .flex()
            .items_center()
            .gap(px(12.))
            .h(px(28.))
            .px(px(16.))
            .text_size(px(12.))
            .text_color(p.text3)
            .child(div().w(px(7.)))
            .child(div().w(px(44.)).child("Method"))
            .child(div().flex_1().child("Request"))
            .child(div().w(px(80.)).child("Status"))
            .child(div().w(px(70.)).child("Time"))
            .child(div().w(px(70.)).child("Size"))
            .child(div().w(px(64.)).child("Tests"));
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(header)
            .child(stats)
            .child(columns)
            .child(div().id("runner-list").flex_1().min_h_0().overflow_y_scroll().when(rows.is_empty(), |this| this.child(empty_note(p, "There are no requests to run here."))).children(list))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::requests_under;
    use crate::backend::model::{Item, ItemKind};

    fn item(id: i64, parent: Option<i64>, kind: ItemKind) -> Item {
        Item { id, collection_id: 1, parent_id: parent, kind, name: id.to_string(), data: None }
    }

    #[test]
    fn walks_requests_in_tree_order() {
        let items = vec![item(1, None, ItemKind::Request), item(2, None, ItemKind::Folder), item(3, Some(2), ItemKind::Request), item(4, Some(2), ItemKind::Folder), item(5, Some(4), ItemKind::Request), item(6, None, ItemKind::Request)];
        let ids = |list: Vec<Item>| list.into_iter().map(|item| item.id).collect::<Vec<_>>();
        assert_eq!(ids(requests_under(&items, Some(1), None)), vec![1, 3, 5, 6]);
        assert_eq!(ids(requests_under(&items, None, Some(2))), vec![3, 5]);
    }
}
