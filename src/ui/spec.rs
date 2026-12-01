use crate::backend::db::{Entity as Kind, SpecRow};
use crate::backend::model::ItemKind;
use crate::backend::openapi::{ApiSpec, Endpoint, parse_spec};
use crate::theme::{MONO_FONT, Palette, TABLE_ROW};
use crate::ui::app::{MarsApp, MenuEntry, TabKey};
use crate::ui::kv_table::{frame, header_cell};
use crate::ui::widgets::{Tone, button, count_badge, empty_note, icon, method_chip, method_text, section_label, status_pill, title};
use gpui_kit::component::input::{Editor, EditorState, Input, InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub struct SpecState {
    pub rows: Vec<SpecRow>,
    pub parsed: HashMap<i64, Result<ApiSpec, String>>,
    pub current: Option<i64>,
    pub endpoint: usize,
    pub response: usize,
    pub filter: Entity<InputState>,
    pub example: Entity<EditorState>,
    _subscriptions: Vec<Subscription>,
}

impl SpecState {
    pub fn new(window: &mut Window, cx: &mut Context<MarsApp>) -> Self {
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder("Filter endpoints"));
        let example = cx.new(|cx| EditorState::new(window, cx).language("json").line_number(true).soft_wrap(true));
        let subscription = cx.subscribe_in(&filter, window, |_: &mut MarsApp, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        Self { rows: Vec::new(), parsed: HashMap::new(), current: None, endpoint: 0, response: 0, filter, example, _subscriptions: vec![subscription] }
    }

    pub fn row(&self, id: i64) -> Option<&SpecRow> {
        self.rows.iter().find(|row| row.id == id)
    }

    pub fn current_spec(&self) -> Option<&ApiSpec> {
        self.current.and_then(|id| self.parsed.get(&id)).and_then(|parsed| parsed.as_ref().ok())
    }

    pub fn endpoint_count(&self, id: i64) -> Option<usize> {
        self.parsed.get(&id).and_then(|parsed| parsed.as_ref().ok()).map(|spec| spec.endpoints.len())
    }
}

fn read_spec(path: &str) -> Result<ApiSpec, String> {
    let content = std::fs::read_to_string(path).map_err(|error| format!("Cannot read {path}: {error}"))?;
    parse_spec(&content)
}

impl MarsApp {
    pub fn open_spec_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Open API spec".into()) });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = receiver.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let _ = this.update_in(cx, |this, window, cx| this.add_spec(&path, window, cx));
        })
        .detach();
    }

    fn add_spec(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let Some(workspace_id) = self.workspace_id else {
            return;
        };
        let path_text = path.display().to_string();
        let parsed = read_spec(&path_text);
        if let Err(error) = &parsed {
            self.report::<()>(Err(error.clone()));
            cx.notify();
            return;
        }
        let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_else(|| "spec".into());
        if let Some(row) = self.report(self.db.add_spec(workspace_id, &name, &path_text)) {
            let id = row.id;
            self.specs.rows.push(row);
            self.specs.parsed.insert(id, parsed);
            self.activate(TabKey::Spec(id), window, cx);
        }
    }

    pub fn load_spec(&mut self, id: i64, window: &mut Window, cx: &mut Context<Self>) {
        self.specs.current = Some(id);
        if !self.specs.parsed.contains_key(&id)
            && let Some(row) = self.specs.row(id).cloned()
        {
            self.specs.parsed.insert(id, read_spec(&row.path));
        }
        self.specs.endpoint = 0;
        self.specs.response = 0;
        self.specs.filter.update(cx, |state, cx| state.set_value("", window, cx));
        self.fill_spec_example(window, cx);
    }

    pub fn reload_spec(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.specs.current else {
            return;
        };
        if let Some(row) = self.specs.row(id).cloned() {
            let parsed = read_spec(&row.path);
            match &parsed {
                Ok(spec) => self.notify_ok(format!("Reloaded {} ({} endpoints)", row.name, spec.endpoints.len())),
                Err(error) => {
                    self.report::<()>(Err(error.clone()));
                }
            }
            self.specs.parsed.insert(id, parsed);
        }
        self.fill_spec_example(window, cx);
    }

    pub fn remove_spec(&mut self, id: i64, window: &mut Window, cx: &mut Context<Self>) {
        if self.report(self.db.delete(Kind::ApiSpec, id)).is_some() {
            self.specs.rows.retain(|row| row.id != id);
            self.specs.parsed.remove(&id);
            self.close_tab(TabKey::Spec(id), window, cx);
        }
    }

    fn visible_endpoints(&self, cx: &App) -> Vec<(usize, Endpoint)> {
        let Some(spec) = self.specs.current_spec() else {
            return Vec::new();
        };
        let query = self.specs.filter.read(cx).value().trim().to_lowercase();
        spec.endpoints
            .iter()
            .enumerate()
            .filter(|(_, endpoint)| {
                query.is_empty()
                    || endpoint.path.to_lowercase().contains(&query)
                    || endpoint.summary.to_lowercase().contains(&query)
                    || endpoint.method.to_lowercase() == query
                    || endpoint.tag.to_lowercase().contains(&query)
            })
            .map(|(index, endpoint)| (index, endpoint.clone()))
            .collect()
    }

    pub fn select_endpoint(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.specs.endpoint = index;
        self.specs.response = 0;
        self.fill_spec_example(window, cx);
    }

    pub fn select_spec_response(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.specs.response = index;
        self.fill_spec_example(window, cx);
    }

    fn fill_spec_example(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let example = self
            .specs
            .current_spec()
            .and_then(|spec| spec.endpoints.get(self.specs.endpoint))
            .and_then(|endpoint| endpoint.responses.get(self.specs.response))
            .and_then(|response| response.example.clone())
            .unwrap_or_default();
        self.specs.example.update(cx, |state, cx| state.set_value(example, window, cx));
        cx.notify();
    }

    pub fn create_collection_from_spec(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(workspace_id), Some(spec)) = (self.workspace_id, self.specs.current_spec().cloned()) else {
            return;
        };
        let payload = spec.to_payload();
        let result = self.db.import(workspace_id, &payload.collections, &payload.environments);
        if self.report(result).is_some() {
            self.reload(window, cx);
            self.notify_ok(format!("Created collection {} with {} requests", payload.collections[0].name, spec.endpoints.len()));
        }
    }

    pub fn open_endpoint_as_request(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(workspace_id), Some(spec)) = (self.workspace_id, self.specs.current_spec().cloned()) else {
            return;
        };
        let Some(endpoint) = spec.endpoints.get(self.specs.endpoint).cloned() else {
            return;
        };
        let name = if spec.title.is_empty() { "API".to_string() } else { spec.title.clone() };
        let collection = match self.collections.iter().find(|collection| collection.name == name) {
            Some(collection) => collection.id,
            None => match self.report(self.db.create_collection(workspace_id, &name)) {
                Some(created) => created.id,
                None => return,
            },
        };
        let request = endpoint.to_request();
        if let Some(created) = self.report(self.db.create_item(collection, None, ItemKind::Request, &endpoint.display_name(), Some(&request))) {
            self.reload(window, cx);
            self.reveal(created.id);
            self.select(created.id, window, cx);
        }
    }

    pub fn spec_entries(&self, id: i64) -> Vec<MenuEntry> {
        vec![
            MenuEntry::new("Reveal in Finder", move |this, _, cx| {
                if let Some(row) = this.specs.row(id) {
                    cx.reveal_path(&PathBuf::from(&row.path));
                }
            }),
            MenuEntry::new("Remove from workspace", move |this, window, cx| this.remove_spec(id, window, cx)).danger(),
        ]
    }

    pub fn spec_sidebar_rows(&self, p: &Palette, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let hover = p.hover;
        self.specs
            .rows
            .iter()
            .map(|row| {
                let id = row.id;
                let selected = self.active_tab == Some(TabKey::Spec(id));
                div()
                    .id(("spec-row", id as u64))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .h(px(28.))
                    .px(px(10.))
                    .mx(px(6.))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .map(|this| if selected { this.bg(p.active) } else { this.hover(move |style| style.bg(hover)) })
                    .on_click(cx.listener(move |this, _, window, cx| this.activate(TabKey::Spec(id), window, cx)))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                            let entries = this.spec_entries(id);
                            this.open_menu(event.position, entries, window, cx);
                        }),
                    )
                    .child(icon("ui/file.svg", 13., p.text3))
                    .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(13.)).text_color(if selected { p.text } else { p.text2 }).child(row.name.clone()))
                    .when_some(self.specs.endpoint_count(id), |this, count| this.child(div().font_family(MONO_FONT).text_size(px(11.)).text_color(p.text3).child(count.to_string())))
                    .into_any_element()
            })
            .collect()
    }

    pub fn render_spec(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let Some(id) = self.specs.current else {
            return empty_note(p, "No spec open.").into_any_element();
        };
        let row = self.specs.row(id).cloned();
        let parsed = self.specs.parsed.get(&id).cloned();
        let path = row.as_ref().map(|row| row.path.clone()).unwrap_or_default();
        let home = dirs::home_dir().map(|home| home.display().to_string()).unwrap_or_default();
        let short_path = if !home.is_empty() && path.starts_with(&home) { format!("~{}", &path[home.len()..]) } else { path.clone() };
        let spec = match parsed {
            Some(Ok(spec)) => spec,
            Some(Err(error)) => {
                return div()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .p(px(20.))
                    .child(title(p, row.map(|row| row.name).unwrap_or_default()))
                    .child(status_pill(p, "Cannot read this spec", p.danger))
                    .child(div().font_family(MONO_FONT).text_size(px(12.)).text_color(p.text2).child(error))
                    .child(button(p, "reload-spec", "Reload", Tone::Secondary, false).on_click(cx.listener(|this, _, window, cx| this.reload_spec(window, cx))))
                    .into_any_element();
            }
            None => return empty_note(p, "Loading…").into_any_element(),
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
            .child(div().size(px(36.)).flex_none().flex().items_center().justify_center().rounded(px(8.)).bg(p.accent_soft).child(icon("ui/file.svg", 16., p.accent_text)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(title(p, if spec.title.is_empty() { "Untitled API".to_string() } else { spec.title.clone() }))
                            .when(!spec.version.is_empty(), |this| this.child(div().px(px(6.)).rounded(px(4.)).bg(p.hover).font_family(MONO_FONT).text_size(px(11.)).text_color(p.text2).child(format!("v{}", spec.version)))),
                    )
                    .child(div().text_size(px(12.)).text_color(p.text3).overflow_hidden().whitespace_nowrap().text_ellipsis().child(format!("{short_path} · {} endpoints · {} tags", spec.endpoints.len(), spec.tags().len()))),
            )
            .child(div().flex_1())
            .child(button(p, "reload-spec", "Reload", Tone::Ghost, false).on_click(cx.listener(|this, _, window, cx| this.reload_spec(window, cx))))
            .child(button(p, "mock-from-spec", "Create mock server", Tone::Secondary, false).on_click(cx.listener(move |this, _, window, cx| this.create_mock_from_spec(id, window, cx))))
            .child(button(p, "collection-from-spec", "Create collection from spec", Tone::Primary, false).on_click(cx.listener(|this, _, window, cx| this.create_collection_from_spec(window, cx))));
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(header)
            .child(div().flex().flex_1().min_h_0().child(self.render_endpoint_list(p, &spec, cx)).child(self.render_endpoint_detail(p, &spec, cx)))
            .into_any_element()
    }

    fn render_endpoint_list(&self, p: &Palette, spec: &ApiSpec, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let visible = self.visible_endpoints(cx);
        let hover = p.hover;
        let mut rows: Vec<AnyElement> = Vec::new();
        for tag in spec.tags() {
            let group: Vec<&(usize, Endpoint)> = visible.iter().filter(|(_, endpoint)| endpoint.tag == tag).collect();
            if group.is_empty() {
                continue;
            }
            rows.push(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(px(30.))
                    .px(px(10.))
                    .mt(px(4.))
                    .child(div().text_size(px(12.)).font_weight(FontWeight::MEDIUM).text_color(p.text2).child(tag.clone()))
                    .child(count_badge(p, group.len()))
                    .into_any_element(),
            );
            for (index, endpoint) in group {
                let index = *index;
                let selected = index == self.specs.endpoint;
                rows.push(
                    div()
                        .id(("endpoint", index))
                        .relative()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .h(px(32.))
                        .px(px(10.))
                        .rounded(px(6.))
                        .cursor_pointer()
                        .map(|this| if selected { this.bg(p.active) } else { this.hover(move |style| style.bg(hover)) })
                        .on_click(cx.listener(move |this, _, window, cx| this.select_endpoint(index, window, cx)))
                        .child(method_text(p, &endpoint.method, 10.5).w(px(44.)))
                        .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().font_family(MONO_FONT).text_size(px(12.)).text_color(if selected { p.text } else { p.text2 }).child(endpoint.path.clone()))
                        .child(div().flex_none().max_w(px(120.)).overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(11.5)).text_color(p.text3).child(endpoint.summary.clone()))
                        .into_any_element(),
                );
            }
        }
        div()
            .w(px(380.))
            .flex_none()
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(p.border_subtle)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .mx(px(10.))
                    .mt(px(10.))
                    .mb(px(4.))
                    .h(px(30.))
                    .px(px(10.))
                    .rounded(px(6.))
                    .bg(p.hover)
                    .child(icon("ui/search.svg", 13., p.text3))
                    .child(div().flex_1().text_size(px(13.)).child(Input::new(&self.specs.filter).appearance(false).h(px(28.)))),
            )
            .child(div().id("endpoints").flex_1().min_h_0().overflow_y_scroll().px(px(8.)).pb(px(10.)).when(rows.is_empty(), |this| this.child(empty_note(p, "No endpoint matches."))).children(rows))
    }

    fn render_endpoint_detail(&self, p: &Palette, spec: &ApiSpec, cx: &mut Context<Self>) -> AnyElement {
        let Some(endpoint) = spec.endpoints.get(self.specs.endpoint).cloned() else {
            return div().flex_1().child(empty_note(p, "This spec has no endpoints.")).into_any_element();
        };
        let hover = p.hover;
        let params = endpoint.params.clone();
        let params_table = frame(p)
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(px(28.))
                    .child(header_cell(p, "Name").w(relative(0.26)))
                    .child(header_cell(p, "In").w(px(80.)))
                    .child(header_cell(p, "Type").w(px(110.)))
                    .child(header_cell(p, "Description").flex_1()),
            )
            .children(params.into_iter().map(|param| {
                div()
                    .flex()
                    .items_center()
                    .min_h(px(TABLE_ROW))
                    .border_t_1()
                    .border_color(p.border_subtle)
                    .child(
                        div()
                            .w(relative(0.26))
                            .px(px(10.))
                            .flex()
                            .gap(px(4.))
                            .font_family(MONO_FONT)
                            .text_size(px(12.))
                            .text_color(p.text)
                            .child(param.name)
                            .when(param.required, |this| this.child(div().text_color(p.danger).child("*"))),
                    )
                    .child(div().w(px(80.)).px(px(10.)).child(div().px(px(5.)).rounded(px(4.)).bg(p.hover).text_size(px(11.)).text_color(p.text2).child(param.location)))
                    .child(div().w(px(110.)).px(px(10.)).font_family(MONO_FONT).text_size(px(12.)).text_color(p.var_text).child(param.kind))
                    .child(div().flex_1().px(px(10.)).py(px(6.)).text_size(px(12.5)).text_color(p.text2).child(param.description))
            }));
        let current = self.specs.response.min(endpoint.responses.len().saturating_sub(1));
        let has_example = endpoint.responses.get(current).is_some_and(|response| response.example.is_some());
        div()
            .id("endpoint-detail")
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(px(18.))
            .p(px(18.))
            .overflow_y_scroll()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(method_chip(p, &endpoint.method))
                    .child(div().flex_1().min_w_0().font_family(MONO_FONT).text_size(px(15.)).text_color(p.text).child(endpoint.path.clone()))
                    .child(button(p, "open-endpoint", "Open as request", Tone::Secondary, false).on_click(cx.listener(|this, _, window, cx| this.open_endpoint_as_request(window, cx)))),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .when(!endpoint.summary.is_empty(), |this| this.child(title(p, endpoint.summary.clone())))
                    .when(!endpoint.description.is_empty(), |this| this.child(div().text_size(px(13.)).text_color(p.text2).child(endpoint.description.clone()))),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(div().flex().items_center().gap(px(6.)).child(section_label(p, "Parameters")).child(count_badge(p, endpoint.params.len())))
                    .child(if endpoint.params.is_empty() { empty_note(p, "No parameters.").into_any_element() } else { params_table.into_any_element() }),
            )
            .child(
                div().flex().flex_col().gap(px(8.)).child(section_label(p, "Request body")).child(match &endpoint.body_example {
                    Some(example) => div()
                        .p(px(12.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(p.border_subtle)
                        .font_family(MONO_FONT)
                        .text_size(px(12.))
                        .text_color(p.text2)
                        .child(example.clone())
                        .into_any_element(),
                    None => div().text_size(px(12.5)).text_color(p.text3).child("This operation takes no request body.").into_any_element(),
                }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(section_label(p, "Responses"))
                    .child(div().flex().flex_wrap().gap(px(6.)).children(endpoint.responses.iter().enumerate().map(|(index, response)| {
                        let active = index == current;
                        let color = response.status.parse::<u16>().map(|status| p.status(status)).unwrap_or(p.text2);
                        div()
                            .id(("spec-response", index))
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .h(px(28.))
                            .px(px(10.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .text_size(px(12.5))
                            .map(|this| if active { this.bg(p.active).text_color(p.text) } else { this.text_color(p.text2).hover(move |style| style.bg(hover)) })
                            .child(div().font_family(MONO_FONT).font_weight(FontWeight::SEMIBOLD).text_color(color).child(response.status.clone()))
                            .child(response.description.chars().take(48).collect::<String>())
                            .on_click(cx.listener(move |this, _, window, cx| this.select_spec_response(index, window, cx)))
                    })))
                    .child(if has_example {
                        div()
                            .h(px(260.))
                            .py(px(6.))
                            .rounded(px(8.))
                            .border_1()
                            .border_color(p.border_subtle)
                            .font_family(MONO_FONT)
                            .text_size(px(12.))
                            .child(Editor::new(&self.specs.example).readonly(true).appearance(false).h_full())
                            .into_any_element()
                    } else {
                        div().text_size(px(12.5)).text_color(p.text3).child("No example for this response.").into_any_element()
                    }),
            )
            .into_any_element()
    }
}
