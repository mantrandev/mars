use crate::backend::db::{Db, Entity as Kind};
use crate::backend::files::read_collection_directory;
use crate::backend::http;
use crate::backend::import::{parse_bruno, parse_curl, parse_file, stringify_mars};
use crate::backend::model::{
    AuthMode, BodyMode, Environment, EnvironmentInput, HttpResponse, ImportPayload, Item, ItemKind, KeyValue, Named, RequestData,
};
use crate::backend::request::{DEFAULT_TIMEOUT_MS, build_http_request};
use crate::theme::{SIDEBAR_MAX, SIDEBAR_MIN, SIDEBAR_WIDTH, ThemeName};
use crate::ui::devtools::{DevTab, DevTools, LogLevel, NetOutcome};
use crate::ui::kv_table::{KvChanged, KvTable};
use gpui_kit::component::input::{EditorState, InputEvent, InputState, TextareaState};
use gpui_kit::*;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

pub const METHODS: [&str; 7] = ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"];
const SAVE_DELAY: Duration = Duration::from_millis(400);

pub type Run = Rc<dyn Fn(&mut MarsApp, &mut Window, &mut Context<MarsApp>)>;
pub type Attempt = Rc<dyn Fn(&mut MarsApp, &mut Window, &mut Context<MarsApp>) -> Result<(), String>>;
pub type Submit = Rc<dyn Fn(&mut MarsApp, String, &mut Window, &mut Context<MarsApp>) -> Result<(), String>>;

pub struct MenuEntry {
    pub label: SharedString,
    pub danger: bool,
    pub separated: bool,
    pub active: bool,
    pub run: Run,
}

impl MenuEntry {
    pub fn new(label: impl Into<SharedString>, run: impl Fn(&mut MarsApp, &mut Window, &mut Context<MarsApp>) + 'static) -> Self {
        Self { label: label.into(), danger: false, separated: false, active: false, run: Rc::new(run) }
    }

    pub fn separated(mut self) -> Self {
        self.separated = true;
        self
    }

    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }

    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TabKey {
    Request(i64),
    Mock(i64),
    Spec(i64),
    Runner(i64),
}

impl TabKey {
    pub fn encode(self) -> String {
        match self {
            TabKey::Request(id) => format!("r{id}"),
            TabKey::Mock(id) => format!("m{id}"),
            TabKey::Spec(id) => format!("s{id}"),
            TabKey::Runner(id) => format!("u{id}"),
        }
    }

    pub fn decode(value: &str) -> Option<Self> {
        let (kind, id) = value.split_at_checked(1)?;
        let id = id.parse().ok()?;
        match kind {
            "r" => Some(TabKey::Request(id)),
            "m" => Some(TabKey::Mock(id)),
            "s" => Some(TabKey::Spec(id)),
            "u" => Some(TabKey::Runner(id)),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Drag {
    Sidebar,
    Split,
    DevTools,
}

pub struct Menu {
    pub position: Point<Pixels>,
    pub entries: Vec<MenuEntry>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EnvScope {
    Collection,
    Global,
}

pub struct EnvPicker {
    pub position: Point<Pixels>,
    pub scope: EnvScope,
    pub search: Entity<InputState>,
    _subscription: Subscription,
}

pub enum Dialog {
    Prompt { title: SharedString, input: Entity<InputState>, submit: Submit, _subscription: Subscription },
    Confirm { message: SharedString, confirm: Attempt },
    Environments,
    Import,
    Nearby(crate::ui::nearby::Nearby),
    Search { input: Entity<InputState>, selected: usize, _subscription: Subscription },
}

pub struct SearchHit {
    pub id: i64,
    pub method: String,
    pub name: String,
    pub path: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RequestTab {
    Params,
    Body,
    Headers,
    Auth,
    Script,
    Assert,
    Tests,
    Docs,
}

impl RequestTab {
    pub const ALL: [RequestTab; 8] =
        [RequestTab::Params, RequestTab::Body, RequestTab::Headers, RequestTab::Auth, RequestTab::Script, RequestTab::Assert, RequestTab::Tests, RequestTab::Docs];

    pub fn label(self) -> &'static str {
        match self {
            RequestTab::Params => "Params",
            RequestTab::Body => "Body",
            RequestTab::Headers => "Headers",
            RequestTab::Auth => "Auth",
            RequestTab::Script => "Script",
            RequestTab::Assert => "Assert",
            RequestTab::Tests => "Tests",
            RequestTab::Docs => "Docs",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ResponseTab {
    Body,
    Headers,
    Cookies,
    Timeline,
    Tests,
}

pub enum ResponseState {
    Loading { token: u64, started: Instant },
    Done(HttpResponse),
    Failed(String),
}

pub struct Inputs {
    pub url: Entity<InputState>,
    pub params: Entity<KvTable>,
    pub headers: Entity<KvTable>,
    pub body: Entity<EditorState>,
    pub form: Entity<KvTable>,
    pub token: Entity<InputState>,
    pub username: Entity<InputState>,
    pub password: Entity<InputState>,
    pub response_body: Entity<EditorState>,
    pub response_headers: Entity<EditorState>,
    pub curl: Entity<TextareaState>,
    pub env_name: Entity<InputState>,
    pub env_variables: Entity<KvTable>,
    pub log_filter: Entity<InputState>,
    pub multipart: Entity<KvTable>,
    pub key_name: Entity<InputState>,
    pub key_value: Entity<InputState>,
    pub token_url: Entity<InputState>,
    pub client_id: Entity<InputState>,
    pub client_secret: Entity<InputState>,
    pub scope: Entity<InputState>,
    pub pre_request: Entity<EditorState>,
    pub post_response: Entity<EditorState>,
    pub tests: Entity<EditorState>,
    pub assertions: Entity<KvTable>,
    pub docs: Entity<EditorState>,
    pub terminal: Entity<InputState>,
}

pub struct MarsApp {
    pub db: Db,
    pub client: reqwest::blocking::Client,
    pub workspaces: Vec<Named>,
    pub workspace_id: Option<i64>,
    pub collections: Vec<Named>,
    pub items: Vec<Item>,
    pub environments: Vec<Environment>,
    pub environment_id: Option<i64>,
    pub collection_environments: HashMap<i64, i64>,
    pub env_scope: EnvScope,
    pub env_picker: Option<EnvPicker>,
    pub selected_id: Option<i64>,
    pub responses: HashMap<i64, ResponseState>,
    pub closed: HashSet<String>,
    pub dialog: Option<Dialog>,
    pub menu: Option<Menu>,
    pub notice: Option<(String, bool)>,
    pub request_tab: RequestTab,
    pub response_tab: ResponseTab,
    pub env_draft_id: Option<i64>,
    pub inputs: Inputs,
    pub focus: FocusHandle,
    pub theme: ThemeName,
    pub sidebar_width: f32,
    pub split: f32,
    pub drag: Option<Drag>,
    pub url_offset: std::cell::Cell<Pixels>,
    next_send: u64,
    pub open_tabs: Vec<TabKey>,
    pub active_tab: Option<TabKey>,
    pub mocks: crate::ui::mock::MockState,
    pub specs: crate::ui::spec::SpecState,
    pub runtime_open: bool,
    pub sent: HashMap<i64, crate::backend::model::HttpRequest>,
    pub test_results: HashMap<i64, Vec<crate::backend::script::TestResult>>,
    pub runtime_vars: HashMap<String, String>,
    pub tokens: crate::backend::run::TokenCache,
    pub runner: crate::ui::runner::RunnerState,
    pub terminal: Vec<crate::ui::devtools::TerminalEntry>,
    pub response_raw: bool,
    pub devtools: DevTools,
    perf_task: Option<Task<()>>,
    save_tasks: HashMap<i64, Task<()>>,
    _subscriptions: Vec<Subscription>,
}

pub fn data_path() -> PathBuf {
    let directory = dirs::data_dir().unwrap_or_else(std::env::temp_dir).join("dev.mantran.mars");
    let _ = std::fs::create_dir_all(&directory);
    directory.join("mars.db")
}

fn export_file_name(name: &str) -> String {
    let mut output = String::new();
    let mut gap = false;
    for char in name.chars() {
        if char.is_ascii_alphanumeric() || matches!(char, '_' | '.' | '-') {
            output.push(char.to_ascii_lowercase());
            gap = false;
        } else if !gap {
            output.push('-');
            gap = true;
        }
    }
    format!("{output}.mars.json")
}

fn pretty(body: &str) -> String {
    serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|value| serde_json::to_string_pretty(&value).ok())
        .unwrap_or_else(|| body.to_string())
}

impl MarsApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let db = Db::open(&data_path()).unwrap_or_else(|error| {
            eprintln!("mars: cannot open the database ({error}), using memory");
            Db::memory().expect("memory database")
        });
        let input = |placeholder: &'static str, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
        };
        let script_editor = |window: &mut Window, cx: &mut Context<Self>| cx.new(|cx| EditorState::new(window, cx).language("javascript").line_number(true).soft_wrap(true));
        let editor = |window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| EditorState::new(window, cx).language("json").line_number(false).soft_wrap(true))
        };
        let inputs = Inputs {
            url: input("https://api.example.com/users or {{host}}/users", window, cx),
            params: cx.new(|cx| KvTable::new("Parameter", "Name", window, cx)),
            headers: cx.new(|cx| KvTable::new("Header", "Name", window, cx).flush()),
            body: editor(window, cx),
            form: cx.new(|cx| KvTable::new("Field", "Name", window, cx)),
            token: input("token", window, cx),
            username: input("username", window, cx),
            password: cx.new(|cx| InputState::new(window, cx).placeholder("password").masked(true)),
            response_body: cx.new(|cx| EditorState::new(window, cx).language("json").line_number(true).soft_wrap(true)),
            response_headers: editor(window, cx),
            curl: cx.new(|cx| {
                TextareaState::new(window, cx)
                    .rows(5)
                    .placeholder("curl -X POST https://api.example.com/users -H 'Content-Type: application/json' -d '{...}'")
            }),
            env_name: input("environment name", window, cx),
            env_variables: cx.new(|cx| KvTable::new("Variable", "Variable", window, cx)),
            log_filter: input("Filter", window, cx),
            multipart: cx.new(|cx| KvTable::new("Field", "Name", window, cx)),
            key_name: input("X-API-Key", window, cx),
            key_value: input("value or {{apiKey}}", window, cx),
            token_url: input("https://auth.example.com/oauth/token", window, cx),
            client_id: input("client id", window, cx),
            client_secret: cx.new(|cx| InputState::new(window, cx).placeholder("client secret").masked(true)),
            scope: input("read write", window, cx),
            pre_request: script_editor(window, cx),
            post_response: script_editor(window, cx),
            tests: script_editor(window, cx),
            assertions: cx.new(|cx| KvTable::new("res.status", "Expression", window, cx)),
            docs: cx.new(|cx| EditorState::new(window, cx).language("markdown").line_number(false).soft_wrap(true)),
            terminal: input("Run a shell command, e.g. curl -I localhost:4010/users", window, cx),
        };

        let mut subscriptions = Vec::new();
        subscriptions.push(cx.subscribe_in(&inputs.url, window, |this, _, event: &InputEvent, window, cx| match event {
            InputEvent::Change => this.sync_from_inputs(window, cx),
            InputEvent::PressEnter { .. } => this.send(window, cx),
            _ => {}
        }));
        subscriptions.push(cx.observe(&inputs.url, |_, _, cx| cx.notify()));
        for state in [&inputs.token, &inputs.username, &inputs.password, &inputs.key_name, &inputs.key_value, &inputs.token_url, &inputs.client_id, &inputs.client_secret, &inputs.scope] {
            subscriptions.push(cx.subscribe_in(state, window, |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => this.sync_from_inputs(window, cx),
                InputEvent::PressEnter { secondary: true, .. } => this.send(window, cx),
                _ => {}
            }));
        }
        for editor in [&inputs.body, &inputs.pre_request, &inputs.post_response, &inputs.tests, &inputs.docs] {
            subscriptions.push(cx.subscribe_in(editor, window, |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change) {
                    this.sync_from_inputs(window, cx);
                }
            }));
        }
        subscriptions.push(cx.subscribe_in(&inputs.terminal, window, |this, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.run_terminal(window, cx);
            }
        }));
        for table in [&inputs.params, &inputs.headers, &inputs.form, &inputs.multipart, &inputs.assertions] {
            subscriptions.push(cx.subscribe_in(table, window, |this, _, _: &KvChanged, window, cx| this.sync_from_inputs(window, cx)));
        }

        let mocks = crate::ui::mock::MockState::new(window, cx);
        let specs = crate::ui::spec::SpecState::new(window, cx);
        let mut app = Self {
            db,
            client: http::client(),
            workspaces: Vec::new(),
            workspace_id: None,
            collections: Vec::new(),
            items: Vec::new(),
            environments: Vec::new(),
            environment_id: None,
            collection_environments: HashMap::new(),
            env_scope: EnvScope::Global,
            env_picker: None,
            selected_id: None,
            responses: HashMap::new(),
            closed: HashSet::new(),
            dialog: None,
            menu: None,
            notice: None,
            request_tab: RequestTab::Params,
            response_tab: ResponseTab::Body,
            env_draft_id: None,
            inputs,
            focus: cx.focus_handle(),
            theme: ThemeName::Ghostty,
            sidebar_width: SIDEBAR_WIDTH,
            split: 0.5,
            drag: None,
            url_offset: std::cell::Cell::new(Pixels::ZERO),
            next_send: 0,
            open_tabs: Vec::new(),
            active_tab: None,
            mocks,
            specs,
            runtime_open: false,
            sent: HashMap::new(),
            test_results: HashMap::new(),
            runtime_vars: HashMap::new(),
            tokens: crate::backend::run::TokenCache::default(),
            runner: crate::ui::runner::RunnerState::default(),
            terminal: Vec::new(),
            response_raw: false,
            devtools: DevTools::new(),
            perf_task: None,
            save_tasks: HashMap::new(),
            _subscriptions: subscriptions,
        };
        app.start(window, cx);
        app
    }

    fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.theme = self.db.setting("theme").and_then(|value| ThemeName::parse(&value)).unwrap_or(ThemeName::Ghostty);
        crate::theme::apply(self.theme, cx);
        if let Some(width) = self.db.setting("sidebar_width").and_then(|value| value.parse::<f32>().ok()) {
            self.sidebar_width = width.clamp(SIDEBAR_MIN, SIDEBAR_MAX);
        }
        if let Some(height) = self.db.setting("devtools_height").and_then(|value| value.parse::<f32>().ok()) {
            self.devtools.height = height.clamp(120., 900.);
        }
        if let Some(split) = self.db.setting("split").and_then(|value| value.parse::<f32>().ok()) {
            self.split = split.clamp(0.25, 0.75);
        }
        window.focus(&self.focus, cx);
        let Some(list) = self.report(self.db.list_workspaces()) else {
            return;
        };
        let saved = self.db.setting("workspace").and_then(|value| value.parse::<i64>().ok());
        let id = saved.filter(|id| list.iter().any(|workspace| workspace.id == *id)).or(list.first().map(|workspace| workspace.id));
        self.workspaces = list;
        if let Some(id) = id {
            self.switch_workspace(id, window, cx);
        }
    }

    pub fn set_theme(&mut self, theme: ThemeName, cx: &mut Context<Self>) {
        self.theme = theme;
        let _ = self.db.set_setting("theme", theme.key());
        crate::theme::apply(theme, cx);
        cx.notify();
    }

    pub fn drag_to(&mut self, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(drag) = self.drag else {
            return;
        };
        let x = f32::from(position.x);
        match drag {
            Drag::Sidebar => self.sidebar_width = x.clamp(SIDEBAR_MIN, SIDEBAR_MAX),
            Drag::DevTools => {
                let height = f32::from(window.viewport_size().height) - f32::from(position.y) - crate::theme::STATUS_HEIGHT;
                self.devtools.height = height.clamp(120., f32::from(window.viewport_size().height) * 0.7);
            }
            Drag::Split => {
                let width = f32::from(window.viewport_size().width) - self.sidebar_width;
                if width > 0. {
                    self.split = ((x - self.sidebar_width) / width).clamp(0.25, 0.75);
                }
            }
        }
        cx.notify();
    }

    pub fn end_drag(&mut self, cx: &mut Context<Self>) {
        match self.drag.take() {
            Some(Drag::Sidebar) => {
                let _ = self.db.set_setting("sidebar_width", &self.sidebar_width.to_string());
            }
            Some(Drag::Split) => {
                let _ = self.db.set_setting("split", &self.split.to_string());
            }
            Some(Drag::DevTools) => {
                let _ = self.db.set_setting("devtools_height", &self.devtools.height.to_string());
            }
            None => return,
        }
        cx.notify();
    }

    pub fn new_request_here(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let target = self.selected().map(|item| (item.collection_id, item.parent_id)).or(self.collections.first().map(|collection| (collection.id, None)));
        match target {
            Some((collection_id, parent_id)) => self.new_item(collection_id, parent_id, ItemKind::Request, window, cx),
            None => self.new_collection(window, cx),
        }
    }

    pub fn breadcrumb(&self) -> Vec<String> {
        let Some(item) = self.selected() else {
            return Vec::new();
        };
        let mut path = Vec::new();
        let mut parent = item.parent_id;
        while let Some(id) = parent {
            match self.items.iter().find(|candidate| candidate.id == id) {
                Some(folder) => {
                    path.push(folder.name.clone());
                    parent = folder.parent_id;
                }
                None => break,
            }
        }
        if let Some(collection) = self.collections.iter().find(|collection| collection.id == item.collection_id) {
            path.push(collection.name.clone());
        }
        path.reverse();
        path
    }

    pub fn report<T>(&mut self, result: Result<T, String>) -> Option<T> {
        match result {
            Ok(value) => Some(value),
            Err(error) => {
                self.devtools.log(LogLevel::Error, error.clone());
                self.notice = Some((error, true));
                None
            }
        }
    }

    pub fn notify_ok(&mut self, text: impl Into<String>) {
        let text = text.into();
        self.devtools.log(LogLevel::Info, text.clone());
        self.notice = Some((text, false));
    }

    pub fn workspace(&self) -> Option<&Named> {
        self.workspaces.iter().find(|workspace| Some(workspace.id) == self.workspace_id)
    }

    pub fn selected(&self) -> Option<&Item> {
        self.items.iter().find(|item| Some(item.id) == self.selected_id && item.kind == ItemKind::Request)
    }

    pub fn selected_data(&self) -> Option<RequestData> {
        self.selected().and_then(|item| item.data.clone())
    }

    pub fn request_count(&self) -> usize {
        self.items.iter().filter(|item| item.kind == ItemKind::Request).count()
    }

    pub fn switch_workspace(&mut self, id: i64, window: &mut Window, cx: &mut Context<Self>) {
        self.workspace_id = Some(id);
        let _ = self.db.set_setting("workspace", &id.to_string());
        self.selected_id = None;
        self.reload(window, cx);
        let saved = self.db.setting(&format!("environment.{id}")).and_then(|value| value.parse::<i64>().ok());
        self.environment_id = saved.filter(|saved| self.environments.iter().any(|environment| environment.id == *saved && environment.collection_id.is_none()));
        self.collection_environments = self
            .collections
            .iter()
            .filter_map(|collection| self.db.setting(&format!("environment.c{}", collection.id)).and_then(|value| value.parse::<i64>().ok()).map(|id| (collection.id, id)))
            .collect();
        self.load_mocks_and_specs(cx);
        self.open_tabs = self
            .db
            .setting(&format!("tabs.{id}"))
            .map(|value| value.split(',').filter_map(TabKey::decode).collect())
            .unwrap_or_default();
        self.prune_tabs();
        let active = self.db.setting(&format!("selected.{id}")).and_then(|value| TabKey::decode(&value)).filter(|tab| self.open_tabs.contains(tab));
        self.active_tab = None;
        self.selected_id = None;
        match active {
            Some(tab) => self.activate(tab, window, cx),
            None => self.load_editor(window, cx),
        }
                self.load_editor(window, cx);
        cx.notify();
    }

    pub fn reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.workspace_id else {
            return;
        };
        let loaded = (|| Ok::<_, String>((self.db.list_collections(id)?, self.db.list_items(id)?, self.db.list_environments(id)?)))();
        if let Some((collections, items, environments)) = self.report(loaded) {
            self.collections = collections;
            self.items = items;
            self.environments = environments;
        }
        self.prune_tabs();
        if self.active_tab.is_some_and(|tab| !self.open_tabs.contains(&tab)) {
            self.active_tab = None;
            self.selected_id = None;
            match self.open_tabs.last().copied() {
                Some(tab) => self.activate(tab, window, cx),
                None => self.load_editor(window, cx),
            }
        }
        cx.notify();
    }

    pub fn select_environment(&mut self, id: Option<i64>, cx: &mut Context<Self>) {
        self.environment_id = id;
        if let Some(workspace_id) = self.workspace_id {
            let _ = self.db.set_setting(&format!("environment.{workspace_id}"), &id.map(|id| id.to_string()).unwrap_or_default());
        }
        cx.notify();
    }

    pub fn select_collection_environment(&mut self, collection_id: i64, id: Option<i64>, cx: &mut Context<Self>) {
        match id {
            Some(id) => self.collection_environments.insert(collection_id, id),
            None => self.collection_environments.remove(&collection_id),
        };
        let _ = self.db.set_setting(&format!("environment.c{collection_id}"), &id.map(|id| id.to_string()).unwrap_or_default());
        cx.notify();
    }

    pub fn current_collection_id(&self) -> Option<i64> {
        match self.active_tab {
            Some(TabKey::Runner(id)) if id > 0 => Some(id),
            Some(TabKey::Runner(id)) => self.items.iter().find(|item| item.id == -id).map(|item| item.collection_id),
            _ => self.selected().map(|item| item.collection_id),
        }
    }

    pub fn global_environment(&self) -> Option<&Environment> {
        self.environments.iter().find(|environment| environment.collection_id.is_none() && Some(environment.id) == self.environment_id)
    }

    pub fn collection_environment(&self) -> Option<&Environment> {
        let collection_id = self.current_collection_id()?;
        let id = self.collection_environments.get(&collection_id)?;
        self.environments.iter().find(|environment| environment.id == *id && environment.collection_id == Some(collection_id))
    }

    pub fn active_environment(&self) -> Option<&Environment> {
        self.collection_environment().or(self.global_environment())
    }

    pub fn scoped_environments(&self, scope: EnvScope) -> Vec<Environment> {
        let collection_id = match scope {
            EnvScope::Collection => match self.current_collection_id() {
                Some(id) => Some(id),
                None => return Vec::new(),
            },
            EnvScope::Global => None,
        };
        self.environments.iter().filter(|environment| environment.collection_id == collection_id).cloned().collect()
    }

    pub fn open_env_picker(&mut self, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search environments…"));
        search.update(cx, |state, cx| state.focus(window, cx));
        let subscription = cx.subscribe_in(&search, window, |_, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let scope = if self.current_collection_id().is_some() { EnvScope::Collection } else { EnvScope::Global };
        self.env_picker = Some(EnvPicker { position, scope, search, _subscription: subscription });
        cx.notify();
    }

    pub fn set_picker_scope(&mut self, scope: EnvScope, cx: &mut Context<Self>) {
        if let Some(picker) = &mut self.env_picker {
            picker.scope = scope;
        }
        cx.notify();
    }

    pub fn pick_environment(&mut self, scope: EnvScope, id: Option<i64>, cx: &mut Context<Self>) {
        match scope {
            EnvScope::Global => self.select_environment(id, cx),
            EnvScope::Collection => {
                if let Some(collection_id) = self.current_collection_id() {
                    self.select_collection_environment(collection_id, id, cx);
                }
            }
        }
        self.env_picker = None;
        cx.notify();
    }

    fn prune_tabs(&mut self) {
        let requests: HashSet<i64> = self.items.iter().filter(|item| item.kind == ItemKind::Request).map(|item| item.id).collect();
        let mocks: HashSet<i64> = self.mocks.servers.iter().map(|server| server.id).collect();
        let specs: HashSet<i64> = self.specs.rows.iter().map(|spec| spec.id).collect();
        self.open_tabs.retain(|tab| match tab {
            TabKey::Request(id) => requests.contains(id),
            TabKey::Mock(id) => mocks.contains(id),
            TabKey::Spec(id) => specs.contains(id),
            TabKey::Runner(id) => if *id > 0 { self.collections.iter().any(|collection| collection.id == *id) } else { requests.contains(&-id) || self.items.iter().any(|item| item.id == -id) },
        });
        self.open_tabs.dedup();
    }

    pub fn select(&mut self, id: i64, window: &mut Window, cx: &mut Context<Self>) {
        self.activate(TabKey::Request(id), window, cx);
    }

    pub fn activate(&mut self, tab: TabKey, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_tab == Some(tab) {
            return;
        }
        if !self.open_tabs.contains(&tab) {
            self.open_tabs.push(tab);
        }
        self.active_tab = Some(tab);
        match tab {
            TabKey::Request(id) => {
                self.selected_id = Some(id);
                self.request_tab = RequestTab::Params;
                self.response_tab = ResponseTab::Body;
                self.load_editor(window, cx);
            }
            TabKey::Mock(id) => {
                self.selected_id = None;
                self.load_mock(id, window, cx);
            }
            TabKey::Spec(id) => {
                self.selected_id = None;
                self.load_spec(id, window, cx);
            }
            TabKey::Runner(_) => {
                self.selected_id = None;
            }
        }
        self.save_tabs();
        cx.notify();
    }

    pub fn load_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let data = self.selected_data().unwrap_or_default();
        let inputs = &self.inputs;
        inputs.url.update(cx, |state, cx| state.set_value(data.url.clone(), window, cx));
        inputs.params.update(cx, |table, cx| table.set_rows(&data.params, window, cx));
        inputs.headers.update(cx, |table, cx| table.set_rows(&data.headers, window, cx));
        inputs.body.update(cx, |state, cx| state.set_value(data.body.text.clone(), window, cx));
        inputs.form.update(cx, |table, cx| table.set_rows(&data.body.form, window, cx));
        inputs.token.update(cx, |state, cx| state.set_value(data.auth.token.clone(), window, cx));
        inputs.username.update(cx, |state, cx| state.set_value(data.auth.username.clone(), window, cx));
        inputs.password.update(cx, |state, cx| state.set_value(data.auth.password.clone(), window, cx));
        inputs.multipart.update(cx, |table, cx| table.set_rows(&data.body.multipart, window, cx));
        inputs.key_name.update(cx, |state, cx| state.set_value(data.auth.key_name.clone(), window, cx));
        inputs.key_value.update(cx, |state, cx| state.set_value(data.auth.key_value.clone(), window, cx));
        inputs.token_url.update(cx, |state, cx| state.set_value(data.auth.token_url.clone(), window, cx));
        inputs.client_id.update(cx, |state, cx| state.set_value(data.auth.client_id.clone(), window, cx));
        inputs.client_secret.update(cx, |state, cx| state.set_value(data.auth.client_secret.clone(), window, cx));
        inputs.scope.update(cx, |state, cx| state.set_value(data.auth.scope.clone(), window, cx));
        inputs.pre_request.update(cx, |state, cx| state.set_value(data.scripts.pre_request.clone(), window, cx));
        inputs.post_response.update(cx, |state, cx| state.set_value(data.scripts.post_response.clone(), window, cx));
        inputs.tests.update(cx, |state, cx| state.set_value(data.scripts.tests.clone(), window, cx));
        inputs.assertions.update(cx, |table, cx| table.set_rows(&data.assertions, window, cx));
        inputs.docs.update(cx, |state, cx| state.set_value(data.docs.clone(), window, cx));
        self.load_response(window, cx);
    }

    pub fn load_response(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (body, headers) = match self.selected_id.and_then(|id| self.responses.get(&id)) {
            Some(ResponseState::Done(response)) => (
                if self.response_raw { response.body.clone() } else { pretty(&response.body) },
                response.headers.iter().map(|(name, value)| format!("{name}: {value}")).collect::<Vec<_>>().join("\n"),
            ),
            Some(ResponseState::Failed(error)) => (error.clone(), String::new()),
            _ => (String::new(), String::new()),
        };
        self.inputs.response_body.update(cx, |state, cx| state.set_value(body, window, cx));
        self.inputs.response_headers.update(cx, |state, cx| state.set_value(headers, window, cx));
    }

    fn sync_from_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut data) = self.selected_data() else {
            return;
        };
        let inputs = &self.inputs;
        data.url = inputs.url.read(cx).value().to_string();
        data.params = inputs.params.read(cx).rows(cx);
        data.headers = inputs.headers.read(cx).rows(cx);
        data.body.text = inputs.body.read(cx).value().to_string();
        data.body.form = inputs.form.read(cx).rows(cx);
        data.auth.token = inputs.token.read(cx).value().to_string();
        data.auth.username = inputs.username.read(cx).value().to_string();
        data.auth.password = inputs.password.read(cx).value().to_string();
        data.body.multipart = inputs.multipart.read(cx).rows(cx);
        data.auth.key_name = inputs.key_name.read(cx).value().to_string();
        data.auth.key_value = inputs.key_value.read(cx).value().to_string();
        data.auth.token_url = inputs.token_url.read(cx).value().to_string();
        data.auth.client_id = inputs.client_id.read(cx).value().to_string();
        data.auth.client_secret = inputs.client_secret.read(cx).value().to_string();
        data.auth.scope = inputs.scope.read(cx).value().to_string();
        data.scripts.pre_request = inputs.pre_request.read(cx).value().to_string();
        data.scripts.post_response = inputs.post_response.read(cx).value().to_string();
        data.scripts.tests = inputs.tests.read(cx).value().to_string();
        data.assertions = inputs.assertions.read(cx).rows(cx);
        data.docs = inputs.docs.read(cx).value().to_string();
        self.change_request(data, window, cx);
    }

    pub fn change_request(&mut self, data: RequestData, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.selected_id else {
            return;
        };
        let Some(item) = self.items.iter_mut().find(|item| item.id == id) else {
            return;
        };
        if item.data.as_ref() == Some(&data) {
            return;
        }
        item.data = Some(data.clone());
        let task = cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            cx.background_executor().timer(SAVE_DELAY).await;
            let _ = this.update(cx, |this, cx| {
                this.save_tasks.remove(&id);
                let result = this.db.update_item(id, &data);
                this.report(result);
                cx.notify();
            });
        });
        self.save_tasks.insert(id, task);
        cx.notify();
    }

    pub fn edit_request(&mut self, window: &mut Window, cx: &mut Context<Self>, edit: impl FnOnce(&mut RequestData)) {
        if let Some(mut data) = self.selected_data() {
            edit(&mut data);
            self.change_request(data, window, cx);
        }
    }

    pub fn set_method(&mut self, method: &str, window: &mut Window, cx: &mut Context<Self>) {
        let method = method.to_string();
        self.edit_request(window, cx, |data| data.method = method);
    }

    pub fn set_body_mode(&mut self, mode: BodyMode, window: &mut Window, cx: &mut Context<Self>) {
        self.edit_request(window, cx, |data| data.body.mode = mode);
    }

    pub fn set_auth_mode(&mut self, mode: AuthMode, window: &mut Window, cx: &mut Context<Self>) {
        self.edit_request(window, cx, |data| data.auth.mode = mode);
    }

    pub fn set_response_raw(&mut self, raw: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.response_raw = raw;
        self.load_response(window, cx);
        cx.notify();
    }

    pub fn copy_response(&mut self, cx: &mut Context<Self>) {
        let Some(ResponseState::Done(response)) = self.selected_id.and_then(|id| self.responses.get(&id)) else {
            return;
        };
        let text = match self.response_tab {
            ResponseTab::Body => if self.response_raw { response.body.clone() } else { pretty(&response.body) },
            ResponseTab::Tests => self.test_results.get(&self.selected_id.unwrap_or_default()).map(|tests| tests.iter().map(|test| format!("{} {}{}", if test.passed { "✓" } else { "✕" }, test.name, if test.error.is_empty() { String::new() } else { format!(" — {}", test.error) })).collect::<Vec<_>>().join("\n")).unwrap_or_default(),
            ResponseTab::Headers | ResponseTab::Cookies | ResponseTab::Timeline => response.headers.iter().map(|(name, value)| format!("{name}: {value}")).collect::<Vec<_>>().join("\n"),
        };
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.notify_ok("Copied to the clipboard");
        cx.notify();
    }

    pub fn is_sending(&self) -> bool {
        self.selected_id.is_some_and(|id| matches!(self.responses.get(&id), Some(ResponseState::Loading { .. })))
    }

    pub fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.selected() else {
            return;
        };
        let id = item.id;
        let Some(data) = item.data.clone() else {
            return;
        };
        if data.url.trim().is_empty() || self.is_sending() {
            return;
        }
        let input = self.run_input();
        let preview = build_http_request(&data, &input.environment, DEFAULT_TIMEOUT_MS);
        let client = self.client.clone();
        let cache = self.tokens.clone();
        self.next_send += 1;
        let token = self.next_send;
        self.responses.insert(id, ResponseState::Loading { token, started: Instant::now() });
        self.devtools.start_request(token, &preview.method, &preview.url);
        self.load_response(window, cx);
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            loop {
                cx.background_executor().timer(Duration::from_millis(100)).await;
                let still = this.update(cx, |this, cx| {
                    let loading = matches!(this.responses.get(&id), Some(ResponseState::Loading { token: current, .. }) if *current == token);
                    if loading {
                        cx.notify();
                    }
                    loading
                });
                if !matches!(still, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
        cx.spawn_in(window, async move |this, cx| {
            let output = cx.background_executor().spawn(async move { crate::backend::run::execute(&client, &data, input, &cache) }).await;
            let _ = this.update_in(cx, |this, window, cx| {
                if !matches!(this.responses.get(&id), Some(ResponseState::Loading { token: current, .. }) if *current == token) {
                    return;
                }
                let result = output.response.clone();
                this.devtools.finish_request(
                    token,
                    match &result {
                        Ok(response) => NetOutcome::Done { status: response.status, ms: response.duration_ms, size: response.size },
                        Err(error) => NetOutcome::Failed(error.clone()),
                    },
                );
                if let Some(sent) = output.sent.clone() {
                    this.sent.insert(id, sent);
                }
                this.test_results.insert(id, output.tests.clone());
                this.apply_run_effects(&output, cx);
                this.responses.insert(
                    id,
                    match result {
                        Ok(response) => ResponseState::Done(response),
                        Err(error) => ResponseState::Failed(error),
                    },
                );
                if this.selected_id == Some(id) {
                    this.load_response(window, cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub fn run_input(&self) -> crate::backend::run::RunInput {
        crate::backend::run::RunInput {
            environment: self.environment_variables(),
            environment_name: self.active_environment().map(|environment| environment.name.clone()).unwrap_or_default(),
            runtime: self.runtime_vars.clone(),
        }
    }

    pub fn apply_run_effects(&mut self, output: &crate::backend::run::RunOutput, cx: &mut Context<Self>) {
        for log in &output.logs {
            let level = if log.level == "error" { LogLevel::Error } else { LogLevel::Info };
            self.devtools.log(level, format!("script {}: {}", log.level, log.text));
        }
        for test in &output.tests {
            let level = if test.passed { LogLevel::Info } else { LogLevel::Error };
            self.devtools.log(level, format!("{} {}{}", if test.passed { "✓" } else { "✕" }, test.name, if test.error.is_empty() { String::new() } else { format!(" — {}", test.error) }));
        }
        self.runtime_vars = output.runtime.clone();
        if output.environment_changes.is_empty() {
            return;
        }
        let (Some(workspace_id), Some(environment_id)) = (self.workspace_id, self.active_environment().map(|environment| environment.id)) else {
            self.devtools.log(LogLevel::Error, "bru.setEnvVar was called but no environment is selected");
            return;
        };
        let Some(environment) = self.environments.iter_mut().find(|environment| environment.id == environment_id) else {
            return;
        };
        for (name, value) in &output.environment_changes {
            match environment.variables.iter_mut().find(|variable| &variable.name == name) {
                Some(variable) => {
                    variable.value = value.clone();
                    variable.enabled = true;
                }
                None => environment.variables.push(KeyValue::on(name.clone(), value.clone())),
            }
        }
        let (collection_id, name, variables) = (environment.collection_id, environment.name.clone(), environment.variables.clone());
        let result = self.db.save_environment(Some(environment_id), workspace_id, collection_id, &name, &variables);
        self.report(result);
        cx.notify();
    }

    pub fn cancel_send(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(id) = self.selected_id.filter(|id| matches!(self.responses.get(id), Some(ResponseState::Loading { .. }))) else {
            return false;
        };
        if let Some(ResponseState::Loading { token, .. }) = self.responses.remove(&id) {
            self.devtools.finish_request(token, NetOutcome::Cancelled);
        }
        self.load_response(window, cx);
        self.notify_ok("Request cancelled");
        cx.notify();
        true
    }

    pub fn save_tabs(&self) {
        if let Some(workspace_id) = self.workspace_id {
            let tabs = self.open_tabs.iter().map(|tab| tab.encode()).collect::<Vec<_>>().join(",");
            let _ = self.db.set_setting(&format!("tabs.{workspace_id}"), &tabs);
            let _ = self.db.set_setting(&format!("selected.{workspace_id}"), &self.active_tab.map(TabKey::encode).unwrap_or_default());
        }
    }

    pub fn close_tab(&mut self, tab: TabKey, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.open_tabs.iter().position(|open| *open == tab) else {
            return;
        };
        self.open_tabs.remove(index);
        if self.active_tab == Some(tab) {
            self.active_tab = None;
            self.selected_id = None;
            match self.open_tabs.get(index).or(self.open_tabs.get(index.saturating_sub(1))).copied() {
                Some(next) => self.activate(next, window, cx),
                None => self.load_editor(window, cx),
            }
        }
        self.save_tabs();
        cx.notify();
    }

    pub fn close_current_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match self.active_tab {
            Some(tab) => {
                self.close_tab(tab, window, cx);
                true
            }
            None => false,
        }
    }

    pub fn close_other_tabs(&mut self, keep: TabKey, window: &mut Window, cx: &mut Context<Self>) {
        self.open_tabs.retain(|tab| *tab == keep);
        self.activate(keep, window, cx);
        self.save_tabs();
        cx.notify();
    }

    pub fn cycle_tab(&mut self, step: isize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(current) = self.active_tab.and_then(|active| self.open_tabs.iter().position(|tab| *tab == active)) else {
            return;
        };
        let count = self.open_tabs.len() as isize;
        let next = self.open_tabs[((current as isize + step).rem_euclid(count)) as usize];
        self.activate(next, window, cx);
    }

    pub fn environment_variables(&self) -> Vec<KeyValue> {
        let scoped = self.collection_environment().map(|environment| environment.variables.clone()).unwrap_or_default();
        let mut variables: Vec<KeyValue> = self
            .global_environment()
            .map(|environment| environment.variables.iter().filter(|variable| !scoped.iter().any(|own| own.is_active() && own.name == variable.name)).cloned().collect())
            .unwrap_or_default();
        variables.extend(scoped);
        variables
    }

    pub fn item_name(&self, id: i64) -> Option<(String, String)> {
        self.items
            .iter()
            .find(|item| item.id == id)
            .map(|item| (item.data.as_ref().map(|data| data.method.clone()).unwrap_or_else(|| "GET".into()), item.name.clone()))
    }

    pub fn toggle_devtools(&mut self, cx: &mut Context<Self>) {
        self.devtools.open = !self.devtools.open;
        self.sync_perf_task(cx);
        cx.notify();
    }

    pub fn set_dev_tab(&mut self, tab: DevTab, cx: &mut Context<Self>) {
        self.devtools.tab = tab;
        self.sync_perf_task(cx);
        cx.notify();
    }

    pub fn clear_dev_tab(&mut self, cx: &mut Context<Self>) {
        match self.devtools.tab {
            DevTab::Console => self.devtools.logs.clear(),
            DevTab::Network => self.devtools.network.clear(),
            DevTab::Performance => {}
            DevTab::Terminal => self.terminal.retain(|entry| entry.running),
        }
        cx.notify();
    }

    fn sync_perf_task(&mut self, cx: &mut Context<Self>) {
        let wanted = self.devtools.open && self.devtools.tab == DevTab::Performance;
        if !wanted {
            self.perf_task = None;
            return;
        }
        if self.perf_task.is_some() {
            return;
        }
        self.devtools.refresh_perf();
        self.perf_task = Some(cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                if this
                    .update(cx, |this, cx| {
                        this.devtools.refresh_perf();
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        }));
    }

    pub fn clear_response(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.selected_id
            && !matches!(self.responses.get(&id), Some(ResponseState::Loading { .. }))
        {
            self.responses.remove(&id);
            self.load_response(window, cx);
            cx.notify();
        }
    }

    pub fn save_response(&mut self, cx: &mut Context<Self>) {
        let Some(ResponseState::Done(response)) = self.selected_id.and_then(|id| self.responses.get(&id)) else {
            return;
        };
        let is_json = serde_json::from_str::<serde_json::Value>(&response.body).is_ok();
        let content = if is_json { pretty(&response.body) } else { response.body.clone() };
        let name = format!("{}.{}", self.selected().map(|item| export_file_name(&item.name).replace(".mars.json", "")).unwrap_or_else(|| "response".into()), if is_json { "json" } else { "txt" });
        let directory = dirs::download_dir().or_else(dirs::home_dir).unwrap_or_default();
        let receiver = cx.prompt_for_new_path(&directory, Some(&name));
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let Ok(Ok(Some(path))) = receiver.await else {
                return;
            };
            let result = std::fs::write(&path, content).map_err(|error| error.to_string());
            let _ = this.update(cx, |this, cx| {
                if this.report(result).is_some() {
                    this.notify_ok(format!("Saved response to {}", path.display()));
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn open_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Search requests, run actions"));
        input.update(cx, |state, cx| state.focus(window, cx));
        let subscription = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| match event {
            InputEvent::Change => {
                if let Some(Dialog::Search { selected, .. }) = &mut this.dialog {
                    *selected = 0;
                }
                cx.notify();
            }
            InputEvent::PressEnter { .. } => this.open_search_hit(window, cx),
            _ => {}
        });
        self.dialog = Some(Dialog::Search { input, selected: 0, _subscription: subscription });
        cx.notify();
    }

    pub fn search_hits(&self, query: &str) -> Vec<SearchHit> {
        let query = query.trim().to_lowercase();
        let mut hits: Vec<(usize, SearchHit)> = self
            .items
            .iter()
            .filter(|item| item.kind == ItemKind::Request)
            .filter_map(|item| {
                let url = item.data.as_ref().map(|data| data.url.clone()).unwrap_or_default();
                let name = item.name.to_lowercase();
                let rank = if query.is_empty() {
                    2
                } else if name.starts_with(&query) {
                    0
                } else if name.contains(&query) {
                    1
                } else if url.to_lowercase().contains(&query) {
                    2
                } else {
                    return None;
                };
                Some((
                    rank,
                    SearchHit {
                        id: item.id,
                        method: item.data.as_ref().map(|data| data.method.clone()).unwrap_or_else(|| "GET".into()),
                        name: item.name.clone(),
                        path: self.path_of(item),
                    },
                ))
            })
            .collect();
        hits.sort_by_key(|(rank, _)| *rank);
        hits.into_iter().take(50).map(|(_, hit)| hit).collect()
    }

    fn path_of(&self, item: &Item) -> String {
        let mut path = Vec::new();
        let mut parent = item.parent_id;
        while let Some(id) = parent {
            match self.items.iter().find(|candidate| candidate.id == id) {
                Some(folder) => {
                    path.push(folder.name.clone());
                    parent = folder.parent_id;
                }
                None => break,
            }
        }
        if let Some(collection) = self.collections.iter().find(|collection| collection.id == item.collection_id) {
            path.push(collection.name.clone());
        }
        path.reverse();
        path.join(" / ")
    }

    pub fn move_search(&mut self, step: isize, cx: &mut Context<Self>) {
        let Some(Dialog::Search { input, selected, .. }) = &self.dialog else {
            return;
        };
        let count = self.palette_items(&input.read(cx).value()).len();
        if count == 0 {
            return;
        }
        let next = ((*selected as isize + step).rem_euclid(count as isize)) as usize;
        if let Some(Dialog::Search { selected, .. }) = &mut self.dialog {
            *selected = next;
        }
        cx.notify();
    }

    pub fn open_search_hit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Dialog::Search { input, selected, .. }) = &self.dialog else {
            return;
        };
        let (query, index) = (input.read(cx).value().to_string(), *selected);
        self.open_palette_item(index, &query, window, cx);
    }

    pub fn reveal(&mut self, id: i64) {
        let Some(item) = self.items.iter().find(|item| item.id == id) else {
            return;
        };
        self.closed.remove(&format!("c{}", item.collection_id));
        let mut parent = item.parent_id;
        while let Some(folder) = parent {
            self.closed.remove(&format!("i{folder}"));
            parent = self.items.iter().find(|candidate| candidate.id == folder).and_then(|candidate| candidate.parent_id);
        }
    }

    pub fn open_menu(&mut self, position: Point<Pixels>, entries: Vec<MenuEntry>, window: &mut Window, cx: &mut Context<Self>) {
        let viewport = window.viewport_size();
        let separators = entries.iter().filter(|entry| entry.danger || entry.separated).count() as f32;
        let height = px(entries.len() as f32 * 30. + separators * 9. + 12.);
        let x = position.x.min(viewport.width - px(crate::theme::MENU_WIDTH + 10.)).max(px(4.));
        let y = if position.y + height > viewport.height { (position.y - height).max(px(4.)) } else { position.y };
        self.menu = Some(Menu { position: point(x, y), entries });
        cx.notify();
    }

    pub fn run_menu_entry(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(run) = self.menu.take().and_then(|menu| menu.entries.get(index).map(|entry| entry.run.clone())) {
            run(self, window, cx);
        }
        cx.notify();
    }

    pub fn close_overlay(&mut self, cx: &mut Context<Self>) -> bool {
        if self.menu.take().is_some() || self.env_picker.take().is_some() || self.dialog.take().is_some() {
            cx.notify();
            return true;
        }
        false
    }

    pub fn prompt(
        &mut self,
        title: &str,
        initial: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
        submit: impl Fn(&mut MarsApp, String, &mut Window, &mut Context<MarsApp>) -> Result<(), String> + 'static,
    ) {
        let initial = initial.to_string();
        let input = cx.new(|cx| InputState::new(window, cx).default_value(initial));
        input.update(cx, |state, cx| {
            state.focus(window, cx);
            state.select_all(window, cx);
        });
        let subscription = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.submit_prompt(window, cx);
            }
        });
        self.menu = None;
        self.dialog = Some(Dialog::Prompt { title: title.to_string().into(), input, submit: Rc::new(submit), _subscription: subscription });
        cx.notify();
    }

    pub fn submit_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Dialog::Prompt { input, submit, .. }) = &self.dialog else {
            return;
        };
        let value = input.read(cx).value().trim().to_string();
        if value.is_empty() {
            return;
        }
        let submit = submit.clone();
        let result = submit(self, value, window, cx);
        if self.report(result).is_some() {
            self.dialog = None;
        }
        cx.notify();
    }

    pub fn confirm(&mut self, message: String, cx: &mut Context<Self>, action: impl Fn(&mut MarsApp, &mut Window, &mut Context<MarsApp>) -> Result<(), String> + 'static) {
        self.menu = None;
        self.dialog = Some(Dialog::Confirm { message: message.into(), confirm: Rc::new(action) });
        cx.notify();
    }

    pub fn submit_confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Dialog::Confirm { confirm, .. }) = &self.dialog else {
            return;
        };
        let confirm = confirm.clone();
        let result = confirm(self, window, cx);
        if self.report(result).is_some() {
            self.dialog = None;
        }
        cx.notify();
    }

    pub fn new_workspace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.prompt("New workspace", "New workspace", window, cx, |this, name, window, cx| {
            let created = this.db.create_workspace(&name)?;
            this.workspaces = this.db.list_workspaces()?;
            this.switch_workspace(created.id, window, cx);
            Ok(())
        });
    }

    pub fn rename(&mut self, entity: Kind, id: i64, current: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.prompt("Rename", current, window, cx, move |this, name, window, cx| {
            this.db.rename(entity, id, &name)?;
            if entity == Kind::Workspace {
                this.workspaces = this.db.list_workspaces()?;
            } else {
                this.reload(window, cx);
            }
            Ok(())
        });
    }

    pub fn delete_workspace(&mut self, cx: &mut Context<Self>) {
        let Some(workspace) = self.workspace().cloned() else {
            return;
        };
        self.confirm(format!("Delete workspace \"{}\" with all its collections and environments?", workspace.name), cx, move |this, window, cx| {
            this.db.delete(Kind::Workspace, workspace.id)?;
            this.workspaces = this.db.list_workspaces()?;
            if let Some(first) = this.workspaces.first().map(|workspace| workspace.id) {
                this.switch_workspace(first, window, cx);
            }
            Ok(())
        });
    }

    pub fn new_collection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(workspace_id) = self.workspace_id else {
            return;
        };
        self.prompt("New collection", "New collection", window, cx, move |this, name, window, cx| {
            this.db.create_collection(workspace_id, &name)?;
            this.reload(window, cx);
            Ok(())
        });
    }

    pub fn new_item(&mut self, collection_id: i64, parent_id: Option<i64>, kind: ItemKind, window: &mut Window, cx: &mut Context<Self>) {
        let title = if kind == ItemKind::Folder { "New folder" } else { "New request" };
        self.prompt(title, title, window, cx, move |this, name, window, cx| {
            let data = (kind == ItemKind::Request).then(RequestData::default);
            let created = this.db.create_item(collection_id, parent_id, kind, &name, data.as_ref())?;
            this.reload(window, cx);
            if kind == ItemKind::Request {
                this.select(created.id, window, cx);
            }
            Ok(())
        });
    }

    pub fn duplicate(&mut self, item: &Item, window: &mut Window, cx: &mut Context<Self>) {
        let result = self.db.create_item(item.collection_id, item.parent_id, item.kind, &format!("{} copy", item.name), item.data.as_ref());
        if self.report(result).is_some() {
            self.reload(window, cx);
        }
    }

    pub fn delete_collection(&mut self, collection: &Named, cx: &mut Context<Self>) {
        let id = collection.id;
        self.confirm(format!("Delete collection \"{}\" and everything in it?", collection.name), cx, move |this, window, cx| {
            this.db.delete(Kind::Collection, id)?;
            this.reload(window, cx);
            Ok(())
        });
    }

    pub fn delete_item(&mut self, item: &Item, cx: &mut Context<Self>) {
        let id = item.id;
        let message = if item.kind == ItemKind::Folder {
            format!("Delete folder \"{}\" and everything in it?", item.name)
        } else {
            format!("Delete request \"{}\"?", item.name)
        };
        self.confirm(message, cx, move |this, window, cx| {
            this.db.delete(Kind::Item, id)?;
            this.reload(window, cx);
            Ok(())
        });
    }

    pub fn toggle_closed(&mut self, key: String, cx: &mut Context<Self>) {
        if !self.closed.remove(&key) {
            self.closed.insert(key);
        }
        cx.notify();
    }

    pub fn open_environments(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let scope = if self.current_collection_id().is_some() { EnvScope::Collection } else { EnvScope::Global };
        self.open_environments_in(scope, window, cx);
    }

    pub fn open_environments_in(&mut self, scope: EnvScope, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        self.env_picker = None;
        self.set_env_scope(scope, window, cx);
        self.dialog = Some(Dialog::Environments);
        cx.notify();
    }

    pub fn set_env_scope(&mut self, scope: EnvScope, window: &mut Window, cx: &mut Context<Self>) {
        self.env_scope = scope;
        let first = self.scoped_environments(scope).into_iter().next();
        self.load_env_draft(first, window, cx);
    }

    pub fn load_env_draft(&mut self, environment: Option<Environment>, window: &mut Window, cx: &mut Context<Self>) {
        let (id, name, variables) = match environment {
            Some(environment) => (Some(environment.id), environment.name, environment.variables),
            None => (None, "New environment".to_string(), Vec::new()),
        };
        self.env_draft_id = id;
        self.inputs.env_name.update(cx, |state, cx| state.set_value(name, window, cx));
        self.inputs.env_variables.update(cx, |table, cx| table.set_rows(&variables, window, cx));
        cx.notify();
    }

    pub fn save_environment(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(workspace_id) = self.workspace_id else {
            return;
        };
        let name = self.inputs.env_name.read(cx).value().trim().to_string();
        if name.is_empty() {
            return;
        }
        let collection_id = match self.env_scope {
            EnvScope::Collection => match self.current_collection_id() {
                Some(id) => Some(id),
                None => return,
            },
            EnvScope::Global => None,
        };
        let variables: Vec<KeyValue> = self.inputs.env_variables.read(cx).rows(cx).into_iter().filter(|variable| !variable.name.is_empty()).collect();
        let result = self.db.save_environment(self.env_draft_id, workspace_id, collection_id, &name, &variables).and_then(|saved| Ok((saved, self.db.list_environments(workspace_id)?)));
        if let Some((saved, environments)) = self.report(result) {
            self.environments = environments;
            self.load_env_draft(Some(saved), window, cx);
            self.notify_ok("Environment saved");
        }
        cx.notify();
    }

    pub fn delete_environment(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(id), Some(workspace_id)) = (self.env_draft_id, self.workspace_id) else {
            return;
        };
        let result = self.db.delete(Kind::Environment, id).and_then(|_| self.db.list_environments(workspace_id));
        if let Some(environments) = self.report(result) {
            self.environments = environments;
            if self.environment_id == Some(id) {
                self.select_environment(None, cx);
            }
            let owners: Vec<i64> = self.collection_environments.iter().filter(|(_, selected)| **selected == id).map(|(collection_id, _)| *collection_id).collect();
            for collection_id in owners {
                self.select_collection_environment(collection_id, None, cx);
            }
            let first = self.scoped_environments(self.env_scope).into_iter().next();
            self.load_env_draft(first, window, cx);
        }
        cx.notify();
    }

    pub fn open_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        self.inputs.curl.update(cx, |state, cx| state.set_value("", window, cx));
        self.dialog = Some(Dialog::Import);
        cx.notify();
    }

    pub fn import_payload(&mut self, payload: ImportPayload, window: &mut Window, cx: &mut Context<Self>) -> Result<(), String> {
        let workspace_id = self.workspace_id.ok_or("No workspace")?;
        self.db.import(workspace_id, &payload.collections, &payload.environments)?;
        self.reload(window, cx);
        self.dialog = None;
        let names = payload.collections.iter().map(|collection| collection.name.as_str()).collect::<Vec<_>>().join(", ");
        self.notify_ok(format!("Imported {names}"));
        Ok(())
    }

    pub fn pick_path(&mut self, directories: bool, window: &mut Window, cx: &mut Context<Self>, then: impl FnOnce(&mut MarsApp, PathBuf, &mut Window, &mut Context<MarsApp>) -> Result<(), String> + 'static) {
        let receiver = cx.prompt_for_paths(PathPromptOptions { files: !directories, directories, multiple: false, prompt: None });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = receiver.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let _ = this.update_in(cx, |this, window, cx| {
                let result = then(this, path, window, cx);
                this.report(result);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn import_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pick_path(false, window, cx, |this, path, window, cx| {
            let bytes = std::fs::read(&path).map_err(|error| error.to_string())?;
            let payload = parse_file(&path, &bytes)?;
            this.import_payload(payload, window, cx)
        });
    }

    pub fn import_bruno(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pick_path(true, window, cx, |this, path, window, cx| {
            let files = read_collection_directory(&path)?;
            let directory_name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_else(|| "Bruno collection".into());
            let payload = parse_bruno(&files, &directory_name)?;
            this.import_payload(payload, window, cx)
        });
    }

    pub fn import_curl(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let command = self.inputs.curl.read(cx).value().to_string();
        let result = (|| -> Result<(), String> {
            let workspace_id = self.workspace_id.ok_or("No workspace")?;
            let node = parse_curl(&command)?;
            let collection_id = match self.selected().map(|item| item.collection_id).or(self.collections.first().map(|collection| collection.id)) {
                Some(id) => id,
                None => self.db.create_collection(workspace_id, "Imported")?.id,
            };
            let created = self.db.create_item(collection_id, None, ItemKind::Request, &node.name, node.request.as_ref())?;
            self.reload(window, cx);
            self.select(created.id, window, cx);
            self.dialog = None;
            Ok(())
        })();
        self.report(result);
        cx.notify();
    }

    pub fn export_content(&mut self, collection: Option<&Named>) -> Option<(String, String)> {
        let workspace = self.workspace().cloned()?;
        let trees = self.report(self.db.export(workspace.id, collection.map(|collection| collection.id)))?;
        let environments: Vec<EnvironmentInput> = if collection.is_some() {
            Vec::new()
        } else {
            self.environments.iter().filter(|environment| environment.collection_id.is_none()).map(|environment| EnvironmentInput { name: environment.name.clone(), variables: environment.variables.clone() }).collect()
        };
        let name = collection.map(|collection| collection.name.clone()).unwrap_or(workspace.name);
        Some((name, stringify_mars(&trees, &environments)))
    }

    pub fn export(&mut self, collection: Option<Named>, cx: &mut Context<Self>) {
        let Some((name, content)) = self.export_content(collection.as_ref()) else {
            return;
        };
        let name = export_file_name(&name);
        let directory = dirs::download_dir().or_else(dirs::home_dir).unwrap_or_default();
        let receiver = cx.prompt_for_new_path(&directory, Some(&name));
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let Ok(Ok(Some(path))) = receiver.await else {
                return;
            };
            let result = std::fs::write(&path, content).map_err(|error| error.to_string());
            let _ = this.update(cx, |this, cx| {
                if this.report(result).is_some() {
                    this.notify_ok(format!("Exported to {}", path.display()));
                }
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::{export_file_name, pretty};

    #[test]
    fn export_names_are_file_safe() {
        assert_eq!(export_file_name("My Workspace"), "my-workspace.mars.json");
        assert_eq!(export_file_name("Users API v2.1"), "users-api-v2.1.mars.json");
        assert_eq!(export_file_name("a  /  b"), "a-b.mars.json");
    }

    #[test]
    fn pretty_prints_json_and_keeps_other_text() {
        assert_eq!(pretty("{\"a\":1}"), "{\n  \"a\": 1\n}");
        assert_eq!(pretty("plain"), "plain");
    }
}
