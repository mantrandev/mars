use crate::backend::db::{Entity as Kind, MockServerRow};
use crate::backend::mock::{self, MatchRule, MockConfig, MockHit, MockResponse, RuleTarget, RunningMock};
use crate::backend::model::KeyValue;
use crate::theme::{MONO_FONT, Palette, TABLE_ROW, TOOLBAR_HEIGHT};
use crate::ui::app::{MarsApp, MenuEntry, TabKey};
use crate::ui::kv_table::{KvChanged, KvTable};
use crate::ui::widgets::{Tone, button, count_badge, dot, empty_note, icon, icon_button, method_chip, method_text, section_label, status_pill, title};
use gpui_kit::component::input::{Editor, EditorState, Input, InputEvent, InputState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

const MOCK_METHODS: [&str; 8] = ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS", "ANY"];
const RULE_TAGS: [&str; 3] = ["Query", "Header", "Body contains"];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HitFilter {
    All,
    Matched,
    Unmatched,
}

pub struct MockInputs {
    pub path: Entity<InputState>,
    pub name: Entity<InputState>,
    pub status: Entity<InputState>,
    pub delay: Entity<InputState>,
    pub port: Entity<InputState>,
    pub body: Entity<EditorState>,
    pub headers: Entity<KvTable>,
    pub rules: Entity<KvTable>,
}

pub struct MockState {
    pub servers: Vec<MockServerRow>,
    pub running: HashMap<i64, RunningMock>,
    pub hits: Vec<MockHit>,
    pub filter: HitFilter,
    pub current: Option<i64>,
    pub route: Option<u64>,
    pub response: usize,
    pub inputs: MockInputs,
    sender: Sender<MockHit>,
    receiver: Receiver<MockHit>,
    poller: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

fn tag_of(target: RuleTarget) -> usize {
    match target {
        RuleTarget::Query => 0,
        RuleTarget::Header => 1,
        RuleTarget::Body => 2,
    }
}

fn target_of(tag: usize) -> RuleTarget {
    match tag {
        1 => RuleTarget::Header,
        2 => RuleTarget::Body,
        _ => RuleTarget::Query,
    }
}

pub fn reason(status: u16) -> &'static str {
    reqwest::StatusCode::from_u16(status).ok().and_then(|code| code.canonical_reason()).unwrap_or("")
}

impl MockState {
    pub fn new(window: &mut Window, cx: &mut Context<MarsApp>) -> Self {
        let input = |placeholder: &'static str, window: &mut Window, cx: &mut Context<MarsApp>| cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let inputs = MockInputs {
            path: input("/users/:id", window, cx),
            name: input("Response name", window, cx),
            status: input("200", window, cx),
            delay: input("0", window, cx),
            port: input("4010", window, cx),
            body: cx.new(|cx| EditorState::new(window, cx).language("json").line_number(true).soft_wrap(true)),
            headers: cx.new(|cx| KvTable::new("Header", "Header", window, cx)),
            rules: cx.new(|cx| KvTable::new("Key", "Key", window, cx).with_tags(RULE_TAGS.to_vec())),
        };
        let mut subscriptions = Vec::new();
        for state in [&inputs.path, &inputs.name, &inputs.status, &inputs.delay, &inputs.port] {
            subscriptions.push(cx.subscribe_in(state, window, |this: &mut MarsApp, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.write_mock(cx);
                }
            }));
        }
        subscriptions.push(cx.subscribe_in(&inputs.body, window, |this: &mut MarsApp, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) {
                this.write_mock(cx);
            }
        }));
        for table in [&inputs.headers, &inputs.rules] {
            subscriptions.push(cx.subscribe_in(table, window, |this: &mut MarsApp, _, _: &KvChanged, _, cx| this.write_mock(cx)));
        }
        let (sender, receiver) = channel();
        Self {
            servers: Vec::new(),
            running: HashMap::new(),
            hits: Vec::new(),
            filter: HitFilter::All,
            current: None,
            route: None,
            response: 0,
            inputs,
            sender,
            receiver,
            poller: None,
            _subscriptions: subscriptions,
        }
    }

    pub fn server(&self, id: i64) -> Option<&MockServerRow> {
        self.servers.iter().find(|server| server.id == id)
    }

    pub fn current_server(&self) -> Option<&MockServerRow> {
        self.current.and_then(|id| self.server(id))
    }

    fn current_server_mut(&mut self) -> Option<&mut MockServerRow> {
        let id = self.current?;
        self.servers.iter_mut().find(|server| server.id == id)
    }
}

impl MarsApp {
    pub fn load_mocks_and_specs(&mut self, cx: &mut Context<Self>) {
        let Some(workspace_id) = self.workspace_id else {
            return;
        };
        self.mocks.running.clear();
        if let Some(servers) = self.report(self.db.list_mock_servers(workspace_id)) {
            self.mocks.servers = servers;
        }
        if let Some(specs) = self.report(self.db.list_specs(workspace_id)) {
            self.specs.rows = specs;
        }
        self.specs.parsed.clear();
        cx.notify();
    }

    fn free_port(&self) -> u16 {
        let used: Vec<u16> = self.mocks.servers.iter().map(|server| server.config.port).collect();
        (4010..4100).find(|port| !used.contains(port) && std::net::TcpListener::bind(("127.0.0.1", *port)).is_ok()).unwrap_or(4010)
    }

    pub fn new_mock_server(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(workspace_id) = self.workspace_id else {
            return;
        };
        self.prompt("New mock server", "Local mock", window, cx, move |this, name, window, cx| {
            let mut config = MockConfig { port: this.free_port(), ..MockConfig::default() };
            config.add_route("GET", "/health");
            let created = this.db.create_mock_server(workspace_id, &name, &config)?;
            let id = created.id;
            this.mocks.servers.push(created);
            this.activate(TabKey::Mock(id), window, cx);
            Ok(())
        });
    }

    pub fn create_mock_from_spec(&mut self, spec_id: i64, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(workspace_id), Some(Ok(spec))) = (self.workspace_id, self.specs.parsed.get(&spec_id).cloned()) else {
            return;
        };
        let mut config = MockConfig { port: self.free_port(), ..MockConfig::default() };
        for endpoint in &spec.endpoints {
            let path = endpoint.path.replace('{', ":").replace('}', "");
            let id = config.add_route(&endpoint.method, &path);
            if let Some(route) = config.route_mut(id) {
                route.responses = endpoint
                    .responses
                    .iter()
                    .filter_map(|response| {
                        let status = response.status.parse::<u16>().ok()?;
                        Some(MockResponse {
                            name: if response.description.is_empty() { reason(status).to_string() } else { response.description.chars().take(40).collect() },
                            status,
                            body: response.example.clone().unwrap_or_default(),
                            ..MockResponse::default()
                        })
                    })
                    .collect();
                if route.responses.is_empty() {
                    route.responses.push(MockResponse::default());
                }
            }
        }
        let name = if spec.title.is_empty() { "Spec mock".to_string() } else { format!("{} mock", spec.title) };
        if let Some(created) = self.report(self.db.create_mock_server(workspace_id, &name, &config)) {
            let id = created.id;
            self.mocks.servers.push(created);
            self.notify_ok(format!("Created {name} with {} routes", config.routes.len()));
            self.activate(TabKey::Mock(id), window, cx);
        }
    }

    pub fn load_mock(&mut self, id: i64, window: &mut Window, cx: &mut Context<Self>) {
        self.mocks.current = Some(id);
        let first = self.mocks.server(id).and_then(|server| server.config.routes.first().map(|route| route.id));
        self.mocks.route = first;
        self.mocks.response = 0;
        let port = self.mocks.server(id).map(|server| server.config.port.to_string()).unwrap_or_default();
        self.mocks.inputs.port.update(cx, |state, cx| state.set_value(port, window, cx));
        self.fill_mock_inputs(window, cx);
    }

    fn fill_mock_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let route = self.mocks.current_server().and_then(|server| self.mocks.route.and_then(|route| server.config.routes.iter().find(|candidate| candidate.id == route)).cloned());
        let response = route.as_ref().and_then(|route| route.responses.get(self.mocks.response).cloned()).unwrap_or_default();
        let inputs = &self.mocks.inputs;
        let path = route.map(|route| route.path).unwrap_or_default();
        inputs.path.update(cx, |state, cx| state.set_value(path, window, cx));
        inputs.name.update(cx, |state, cx| state.set_value(response.name.clone(), window, cx));
        inputs.status.update(cx, |state, cx| state.set_value(response.status.to_string(), window, cx));
        inputs.delay.update(cx, |state, cx| state.set_value(response.delay_ms.to_string(), window, cx));
        inputs.body.update(cx, |state, cx| state.set_value(response.body.clone(), window, cx));
        let headers: Vec<KeyValue> = response.headers.iter().map(|(name, value)| KeyValue::on(name.clone(), value.clone())).collect();
        inputs.headers.update(cx, |table, cx| table.set_rows(&headers, window, cx));
        let rules: Vec<(usize, KeyValue)> = response.rules.iter().map(|rule| (tag_of(rule.target), KeyValue::on(rule.key.clone(), rule.value.clone()))).collect();
        inputs.rules.update(cx, |table, cx| table.set_tagged_rows(&rules, window, cx));
        cx.notify();
    }

    fn save_mock(&mut self, cx: &mut Context<Self>) {
        let Some(server) = self.mocks.current_server().cloned() else {
            return;
        };
        let result = self.db.save_mock_config(server.id, &server.config);
        self.report(result);
        if let Some(running) = self.mocks.running.get(&server.id) {
            running.update(server.config.clone());
        }
        cx.notify();
    }

    pub fn write_mock(&mut self, cx: &mut Context<Self>) {
        let (Some(route_id), index) = (self.mocks.route, self.mocks.response) else {
            return;
        };
        let inputs = &self.mocks.inputs;
        let path = inputs.path.read(cx).value().to_string();
        let name = inputs.name.read(cx).value().to_string();
        let status = inputs.status.read(cx).value().trim().parse::<u16>().ok().filter(|status| (100..1000).contains(status));
        let delay = inputs.delay.read(cx).value().trim().parse::<u64>().unwrap_or(0);
        let port = inputs.port.read(cx).value().trim().parse::<u16>().ok().filter(|port| *port > 0);
        let body = inputs.body.read(cx).value().to_string();
        let headers: Vec<(String, String)> = inputs.headers.read(cx).rows(cx).into_iter().filter(|row| row.is_active()).map(|row| (row.name, row.value)).collect();
        let rules: Vec<MatchRule> = inputs
            .rules
            .read(cx)
            .tagged_rows(cx)
            .into_iter()
            .filter(|(tag, row)| row.enabled && (*tag == 2 || !row.name.is_empty()))
            .map(|(tag, row)| MatchRule { target: target_of(tag), key: row.name, value: row.value })
            .collect();
        let Some(server) = self.mocks.current_server_mut() else {
            return;
        };
        if let Some(port) = port {
            server.config.port = port;
        }
        let Some(route) = server.config.route_mut(route_id) else {
            return;
        };
        route.path = mock::normalize_path(&path);
        if let Some(response) = route.responses.get_mut(index) {
            response.name = name;
            if let Some(status) = status {
                response.status = status;
            }
            response.delay_ms = delay;
            response.body = body;
            response.headers = headers;
            response.rules = rules;
        }
        self.save_mock(cx);
    }

    fn edit_route(&mut self, cx: &mut Context<Self>, edit: impl FnOnce(&mut MockConfig, u64)) {
        let Some(route) = self.mocks.route else {
            return;
        };
        if let Some(server) = self.mocks.current_server_mut() {
            edit(&mut server.config, route);
        }
        self.save_mock(cx);
    }

    pub fn add_mock_route(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(server) = self.mocks.current_server_mut() else {
            return;
        };
        let id = server.config.add_route("GET", "/new-route");
        self.mocks.route = Some(id);
        self.mocks.response = 0;
        self.save_mock(cx);
        self.fill_mock_inputs(window, cx);
    }

    pub fn select_mock_route(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        self.mocks.route = Some(id);
        self.mocks.response = 0;
        self.fill_mock_inputs(window, cx);
    }

    pub fn delete_mock_route(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(server) = self.mocks.current_server_mut() {
            server.config.routes.retain(|route| route.id != id);
            let first = server.config.routes.first().map(|route| route.id);
            if self.mocks.route == Some(id) {
                self.mocks.route = first;
                self.mocks.response = 0;
            }
        }
        self.save_mock(cx);
        self.fill_mock_inputs(window, cx);
    }

    pub fn set_mock_method(&mut self, method: &'static str, cx: &mut Context<Self>) {
        self.edit_route(cx, |config, route| {
            if let Some(route) = config.route_mut(route) {
                route.method = method.into();
            }
        });
    }

    pub fn add_mock_response(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut added = 0;
        self.edit_route(cx, |config, route| {
            if let Some(route) = config.route_mut(route) {
                route.responses.push(MockResponse {
                    name: "Not found".into(),
                    status: 404,
                    body: "{\n  \"error\": \"Not found\"\n}".into(),
                    rules: vec![MatchRule { target: RuleTarget::Query, key: "missing".into(), value: "1".into() }],
                    ..MockResponse::default()
                });
                added = route.responses.len() - 1;
            }
        });
        self.mocks.response = added;
        self.fill_mock_inputs(window, cx);
    }

    pub fn select_mock_response(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.mocks.response = index;
        self.fill_mock_inputs(window, cx);
    }

    pub fn delete_mock_response(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.edit_route(cx, |config, route| {
            if let Some(route) = config.route_mut(route)
                && route.responses.len() > 1
            {
                route.responses.remove(index);
                route.default_response = route.default_response.min(route.responses.len() - 1);
            }
        });
        self.mocks.response = 0;
        self.fill_mock_inputs(window, cx);
    }

    pub fn make_default_response(&mut self, index: usize, cx: &mut Context<Self>) {
        self.edit_route(cx, |config, route| {
            if let Some(route) = config.route_mut(route) {
                route.default_response = index;
            }
        });
    }

    pub fn toggle_mock(&mut self, id: i64, cx: &mut Context<Self>) {
        if self.mocks.running.remove(&id).is_some() {
            self.notify_ok("Mock server stopped");
            cx.notify();
            return;
        }
        let Some(server) = self.mocks.server(id).cloned() else {
            return;
        };
        let result = mock::start(id, server.config.clone(), self.mocks.sender.clone());
        if let Some(running) = self.report(result) {
            let url = running.url();
            self.mocks.running.insert(id, running);
            self.notify_ok(format!("{} is listening on {url}", server.name));
            self.ensure_hit_poller(cx);
        }
        cx.notify();
    }

    fn ensure_hit_poller(&mut self, cx: &mut Context<Self>) {
        if self.mocks.poller.is_some() {
            return;
        }
        self.mocks.poller = Some(cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            loop {
                cx.background_executor().timer(Duration::from_millis(250)).await;
                let alive = this.update(cx, |this, cx| {
                    let mut changed = false;
                    while let Ok(hit) = this.mocks.receiver.try_recv() {
                        let name = this.mocks.server(hit.server).map(|server| server.name.clone()).unwrap_or_default();
                        this.devtools.log(
                            crate::ui::devtools::LogLevel::Info,
                            format!("mock {name} {} {} {} → {} in {} ms", if hit.matched { "matched" } else { "missed" }, hit.method, hit.path, hit.status, hit.ms),
                        );
                        this.mocks.hits.push(hit);
                        changed = true;
                    }
                    if this.mocks.hits.len() > 500 {
                        let extra = this.mocks.hits.len() - 500;
                        this.mocks.hits.drain(..extra);
                    }
                    if changed {
                        cx.notify();
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        }));
    }

    pub fn try_mock_route(&mut self, cx: &mut Context<Self>) {
        let (Some(id), Some(route)) = (self.mocks.current, self.mocks.route) else {
            return;
        };
        if !self.mocks.running.contains_key(&id) {
            self.toggle_mock(id, cx);
        }
        let Some(running) = self.mocks.running.get(&id) else {
            return;
        };
        let Some(route) = self.mocks.server(id).and_then(|server| server.config.routes.iter().find(|candidate| candidate.id == route)).cloned() else {
            return;
        };
        let path: String = route.path.split('/').map(|part| if part.starts_with(':') || part.starts_with('{') { "1" } else if part == "*" { "any" } else { part }).collect::<Vec<_>>().join("/");
        let url = format!("{}{}", running.url(), path);
        let method = if route.method == "ANY" { "GET".to_string() } else { route.method.clone() };
        let client = self.client.clone();
        cx.background_executor()
            .spawn(async move {
                let _ = crate::backend::http::send(&client, crate::backend::model::HttpRequest { method, url, headers: vec![], body: None, timeout_ms: 5000 });
            })
            .detach();
    }

    pub fn delete_mock_server(&mut self, id: i64, cx: &mut Context<Self>) {
        let name = self.mocks.server(id).map(|server| server.name.clone()).unwrap_or_default();
        self.confirm(format!("Delete mock server \"{name}\" and all its routes?"), cx, move |this, window, cx| {
            this.mocks.running.remove(&id);
            this.db.delete(Kind::MockServer, id)?;
            this.mocks.servers.retain(|server| server.id != id);
            this.close_tab(TabKey::Mock(id), window, cx);
            Ok(())
        });
    }

    pub fn rename_mock_server(&mut self, id: i64, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.mocks.server(id).map(|server| server.name.clone()).unwrap_or_default();
        self.prompt("Rename mock server", &name, window, cx, move |this, name, _, cx| {
            this.db.rename(Kind::MockServer, id, &name)?;
            if let Some(server) = this.mocks.servers.iter_mut().find(|server| server.id == id) {
                server.name = name;
            }
            cx.notify();
            Ok(())
        });
    }

    pub fn mock_entries(&self, id: i64) -> Vec<MenuEntry> {
        let running = self.mocks.running.contains_key(&id);
        vec![
            MenuEntry::new(if running { "Stop" } else { "Start" }, move |this, _, cx| this.toggle_mock(id, cx)),
            MenuEntry::new("Rename", move |this, window, cx| this.rename_mock_server(id, window, cx)),
            MenuEntry::new("Delete", move |this, _, cx| this.delete_mock_server(id, cx)).danger(),
        ]
    }

    pub fn render_mock(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let Some(server) = self.mocks.current_server().cloned() else {
            return empty_note(p, "Mock server not found.").into_any_element();
        };
        let id = server.id;
        let running = self.mocks.running.get(&id);
        let url = running.map(RunningMock::url).unwrap_or_else(|| format!("http://localhost:{}", server.config.port));
        let response_count: usize = server.config.routes.iter().map(|route| route.responses.len()).sum();
        let hits = self.mocks.hits.iter().filter(|hit| hit.server == id).count();
        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.))
            .h(px(64.))
            .px(px(16.))
            .border_b_1()
            .border_color(p.border_subtle)
            .child(div().size(px(36.)).flex_none().flex().items_center().justify_center().rounded(px(8.)).bg(p.accent_soft).child(icon("ui/server.svg", 16., p.accent_text)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .child(div().flex().items_center().gap(px(10.)).child(title(p, server.name.clone())).child(if running.is_some() {
                        status_pill(p, "Running", p.success)
                    } else {
                        status_pill(p, "Stopped", p.text3)
                    }))
                    .child(div().text_size(px(12.)).text_color(p.text3).child(format!("{} routes · {response_count} responses · {hits} hits", server.config.routes.len()))),
            )
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .h(px(30.))
                    .pl(px(10.))
                    .pr(px(4.))
                    .rounded(px(6.))
                    .bg(p.hover)
                    .child(icon("ui/link.svg", 13., p.text3))
                    .child(div().font_family(MONO_FONT).text_size(px(12.)).text_color(p.text).child(url.clone()))
                    .child(icon_button(p, "copy-mock-url", "ui/copy.svg", 12., 24.).on_click(cx.listener(move |this, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(url.clone()));
                        this.notify_ok("Copied the mock URL");
                        cx.notify();
                    }))),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .h(px(30.))
                    .pl(px(10.))
                    .rounded(px(6.))
                    .bg(p.hover)
                    .text_size(px(12.))
                    .text_color(p.text3)
                    .child("Port")
                    .child(div().w(px(56.)).font_family(MONO_FONT).text_size(px(12.)).child(Input::new(&self.mocks.inputs.port).appearance(false).h(px(28.)))),
            )
            .child(
                button(p, "toggle-mock", if running.is_some() { "Stop" } else { "Start" }, if running.is_some() { Tone::Secondary } else { Tone::Primary }, false)
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle_mock(id, cx))),
            )
            .child(icon_button(p, "mock-more", "ui/ellipsis.svg", 14., 28.).on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                let entries = this.mock_entries(id);
                this.open_menu(event.position(), entries, window, cx);
            })));
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(header)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.render_mock_routes(p, &server, cx))
                    .child(self.render_mock_editor(p, &server, cx))
                    .child(self.render_mock_hits(p, id, cx)),
            )
            .into_any_element()
    }

    fn render_mock_routes(&self, p: &Palette, server: &MockServerRow, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let hover = p.hover;
        div()
            .w(px(270.))
            .flex_none()
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(p.border_subtle)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(px(TOOLBAR_HEIGHT))
                    .pl(px(14.))
                    .pr(px(6.))
                    .child(section_label(p, "Routes"))
                    .child(icon_button(p, "add-route", "ui/plus.svg", 12., 26.).on_click(cx.listener(|this, _, window, cx| this.add_mock_route(window, cx)))),
            )
            .child(
                div()
                    .id("mock-routes")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(6.))
                    .children(server.config.routes.iter().map(|route| {
                        let selected = self.mocks.route == Some(route.id);
                        let route_id = route.id;
                        div()
                            .id(("route", route.id))
                            .group("route-row")
                            .relative()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .h(px(32.))
                            .px(px(8.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .when(!route.enabled, |this| this.opacity(0.5))
                            .map(|this| if selected { this.bg(p.active) } else { this.hover(move |style| style.bg(hover)) })
                            .when(selected, |this| this.child(div().absolute().left(px(-6.)).top(px(7.)).w(px(2.)).h(px(18.)).rounded(px(1.)).bg(p.accent)))
                            .on_click(cx.listener(move |this, _, window, cx| this.select_mock_route(route_id, window, cx)))
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                                    let entries = vec![MenuEntry::new("Delete route", move |this, window, cx| this.delete_mock_route(route_id, window, cx)).danger()];
                                    this.open_menu(event.position, entries, window, cx);
                                }),
                            )
                            .child(method_text(p, &route.method, 10.5).w(px(40.)))
                            .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().font_family(MONO_FONT).text_size(px(12.)).text_color(if selected { p.text } else { p.text2 }).child(route.path.clone()))
                            .child(count_badge(p, route.responses.len()))
                    }))
                    .child(
                        div()
                            .id("add-route-row")
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .h(px(32.))
                            .px(px(8.))
                            .rounded(px(6.))
                            .text_size(px(12.5))
                            .text_color(p.text3)
                            .cursor_pointer()
                            .hover(move |style| style.bg(hover))
                            .child(icon("ui/plus.svg", 12., p.text3))
                            .child("Add route")
                            .on_click(cx.listener(|this, _, window, cx| this.add_mock_route(window, cx))),
                    ),
            )
    }

    fn render_mock_editor(&self, p: &Palette, server: &MockServerRow, cx: &mut Context<Self>) -> AnyElement {
        let Some(route) = self.mocks.route.and_then(|id| server.config.routes.iter().find(|route| route.id == id)).cloned() else {
            return div().flex_1().child(empty_note(p, "Add a route to start.")).into_any_element();
        };
        let current = self.mocks.response.min(route.responses.len().saturating_sub(1));
        let method = route.method.clone();
        let hover = p.hover;
        let field = |label: &'static str, child: AnyElement| div().flex().flex_col().gap(px(6.)).child(section_label(p, label)).child(child);
        let boxed = |child: AnyElement| div().h(px(30.)).px(px(10.)).flex().items_center().rounded(px(6.)).bg(p.hover).font_family(MONO_FONT).text_size(px(12.)).child(child);
        let status = route.responses.get(current).map(|response| response.status).unwrap_or(200);
        div()
            .id("mock-editor")
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(px(18.))
            .p(px(16.))
            .overflow_y_scroll()
            .border_r_1()
            .border_color(p.border_subtle)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .h(px(36.))
                    .pl(px(4.))
                    .pr(px(4.))
                    .rounded(px(8.))
                    .bg(p.hover)
                    .child(
                        div()
                            .id("mock-method")
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .cursor_pointer()
                            .child(method_chip(p, &method))
                            .child(icon("ui/chevron-down.svg", 11., p.text3))
                            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                                let current = method.clone();
                                let entries = MOCK_METHODS.iter().map(|choice| MenuEntry::new(*choice, move |this, _, cx| this.set_mock_method(choice, cx)).active(*choice == current)).collect();
                                this.open_menu(event.position(), entries, window, cx);
                            })),
                    )
                    .child(div().flex_1().font_family(MONO_FONT).text_size(px(13.)).child(Input::new(&self.mocks.inputs.path).appearance(false).h(px(32.))))
                    .child(button(p, "try-route", "Try it", Tone::Ghost, false).h(px(28.)).on_click(cx.listener(|this, _, _, cx| this.try_mock_route(cx)))),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(div().flex().gap(px(6.)).child(section_label(p, "Responses")).child(div().text_size(px(12.)).text_color(p.text3).child("· the first one whose rules all match wins, otherwise the default")))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(6.))
                            .children(route.responses.iter().enumerate().map(|(index, response)| {
                                let active = index == current;
                                let is_default = index == route.default_response;
                                div()
                                    .id(("mock-response", index))
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .h(px(28.))
                                    .px(px(10.))
                                    .rounded(px(6.))
                                    .cursor_pointer()
                                    .text_size(px(12.5))
                                    .map(|this| if active { this.bg(p.active).text_color(p.text) } else { this.text_color(p.text2).hover(move |style| style.bg(hover)) })
                                    .child(div().font_family(MONO_FONT).font_weight(FontWeight::SEMIBOLD).text_color(p.status(response.status)).child(response.status.to_string()))
                                    .child(response.name.clone())
                                    .when(is_default, |this| this.child(div().text_size(px(11.)).text_color(p.text3).child("default")))
                                    .on_click(cx.listener(move |this, _, window, cx| this.select_mock_response(index, window, cx)))
                                    .on_mouse_down(
                                        MouseButton::Right,
                                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                                            let entries = vec![
                                                MenuEntry::new("Make default", move |this, _, cx| this.make_default_response(index, cx)),
                                                MenuEntry::new("Delete response", move |this, window, cx| this.delete_mock_response(index, window, cx)).danger(),
                                            ];
                                            this.open_menu(event.position, entries, window, cx);
                                        }),
                                    )
                            }))
                            .child(
                                div()
                                    .id("add-response")
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .h(px(28.))
                                    .px(px(10.))
                                    .rounded(px(6.))
                                    .text_size(px(12.5))
                                    .text_color(p.text3)
                                    .cursor_pointer()
                                    .hover(move |style| style.bg(hover))
                                    .child(icon("ui/plus.svg", 11., p.text3))
                                    .child("Add response")
                                    .on_click(cx.listener(|this, _, window, cx| this.add_mock_response(window, cx))),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap(px(12.))
                    .child(field("Name", boxed(Input::new(&self.mocks.inputs.name).appearance(false).h(px(28.)).into_any_element()).font_family(crate::theme::UI_FONT).into_any_element()).flex_1())
                    .child(
                        field(
                            "Status",
                            boxed(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .w_full()
                                    .child(div().w(px(44.)).child(Input::new(&self.mocks.inputs.status).appearance(false).h(px(28.))))
                                    .child(div().text_color(p.text3).font_family(crate::theme::UI_FONT).child(reason(status)))
                                    .into_any_element(),
                            )
                            .into_any_element(),
                        )
                        .w(px(200.)),
                    )
                    .child(
                        field(
                            "Delay",
                            boxed(div().flex().items_center().w_full().child(div().flex_1().child(Input::new(&self.mocks.inputs.delay).appearance(false).h(px(28.)))).child(div().text_color(p.text3).child("ms")).into_any_element()).into_any_element(),
                        )
                        .w(px(110.)),
                    ),
            )
            .child(field("Matching rules", self.mocks.inputs.rules.clone().into_any_element()))
            .child(field("Headers", self.mocks.inputs.headers.clone().into_any_element()))
            .child(
                field(
                    "Body",
                    div()
                        .h(px(220.))
                        .py(px(6.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(p.border_subtle)
                        .font_family(MONO_FONT)
                        .text_size(px(12.))
                        .child(Editor::new(&self.mocks.inputs.body).appearance(false).h_full())
                        .into_any_element(),
                )
                .child(div().text_size(px(12.)).text_color(p.text3).child("Use {{params.id}} to echo a path parameter such as :id.")),
            )
            .into_any_element()
    }

    fn render_mock_hits(&self, p: &Palette, id: i64, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let filter = self.mocks.filter;
        let hits: Vec<&MockHit> = self
            .mocks
            .hits
            .iter()
            .rev()
            .filter(|hit| hit.server == id)
            .filter(|hit| match filter {
                HitFilter::All => true,
                HitFilter::Matched => hit.matched,
                HitFilter::Unmatched => !hit.matched,
            })
            .collect();
        let count = self.mocks.hits.iter().filter(|hit| hit.server == id).count();
        let filters = [(HitFilter::All, "All"), (HitFilter::Matched, "Matched"), (HitFilter::Unmatched, "Unmatched")];
        div()
            .w(px(356.))
            .flex_none()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .h(px(TOOLBAR_HEIGHT))
                    .pl(px(14.))
                    .pr(px(6.))
                    .child(section_label(p, "Hits"))
                    .child(count_badge(p, count))
                    .child(div().flex_1())
                    .child(
                        div().flex().p(px(2.)).rounded(px(7.)).bg(p.hover).children(filters.into_iter().map(|(value, label)| {
                            let on = value == filter;
                            div()
                                .id(label)
                                .px(px(8.))
                                .h(px(22.))
                                .flex()
                                .items_center()
                                .rounded(px(5.))
                                .text_size(px(12.))
                                .text_color(if on { p.text } else { p.text3 })
                                .when(on, |this| this.bg(p.elevated))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.mocks.filter = value;
                                    cx.notify();
                                }))
                                .child(label)
                        })),
                    )
                    .child(
                        icon_button(p, "clear-hits", "ui/trash.svg", 12., 26.)
                            .tooltip(|window, cx| Tooltip::new("Clear hits").build(window, cx))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.mocks.hits.retain(|hit| hit.server != id);
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .id("mock-hits")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .when(hits.is_empty(), |this| this.child(empty_note(p, if self.mocks.running.contains_key(&id) { "Waiting for requests…" } else { "Start the server to see requests here." })))
                    .children(hits.into_iter().map(|hit| {
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .min_h(px(TABLE_ROW + 12.))
                            .px(px(14.))
                            .border_b_1()
                            .border_color(p.border_subtle)
                            .child(div().flex_none().font_family(MONO_FONT).text_size(px(11.5)).text_color(p.text3).child(hit.at.clone()))
                            .child(method_text(p, &hit.method, 10.5).w(px(36.)))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_w_0()
                                    .child(div().overflow_hidden().whitespace_nowrap().text_ellipsis().font_family(MONO_FONT).text_size(px(12.)).text_color(p.text).child(hit.path.clone()))
                                    .child(div().text_size(px(11.)).text_color(p.text3).child(format!("{} · {} ms", hit.status, hit.ms))),
                            )
                            .child(if hit.matched { dot(p.success) } else { dot(p.danger) })
                    })),
            )
    }

    pub fn mock_sidebar_rows(&self, p: &Palette, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let hover = p.hover;
        self.mocks
            .servers
            .iter()
            .map(|server| {
                let id = server.id;
                let running = self.mocks.running.contains_key(&id);
                let selected = self.active_tab == Some(TabKey::Mock(id));
                div()
                    .id(("mock-server", id as u64))
                    .relative()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .h(px(28.))
                    .px(px(10.))
                    .mx(px(6.))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .map(|this| if selected { this.bg(p.active) } else { this.hover(move |style| style.bg(hover)) })
                    .on_click(cx.listener(move |this, _, window, cx| this.activate(TabKey::Mock(id), window, cx)))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                            let entries = this.mock_entries(id);
                            this.open_menu(event.position, entries, window, cx);
                        }),
                    )
                    .child(dot(if running { p.success } else { p.text_disabled }))
                    .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(13.)).text_color(if selected { p.text } else { p.text2 }).child(server.name.clone()))
                    .child(div().font_family(MONO_FONT).text_size(px(11.)).text_color(p.text3).child(format!(":{}", server.config.port)))
                    .into_any_element()
            })
            .collect()
    }
}
