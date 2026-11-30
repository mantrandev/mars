use crate::backend::db::Entity as Kind;
use crate::backend::model::{AuthMode, BodyMode, Item, ItemKind, Named};
use crate::theme::{
    DISPLAY_FONT, HEADER_HEIGHT, MENU_WIDTH, MONO_FONT, Palette, ROW_HEIGHT, STATUS_HEIGHT, TAB_HEIGHT, ThemeName, UI_FONT, dialog_shadow,
    menu_shadow, method_label, palette,
};
use crate::ui::app::{Dialog, Drag, METHODS, MarsApp, MenuEntry, RequestTab, ResponseState, ResponseTab};
use crate::ui::assets::{large_logo, small_logo};
use crate::ui::widgets::{Tone, button, card, icon, icon_button, kicker, pill, select_box, select_text, tab, title};
use gpui_kit::component::input::{Editor, Input, Textarea};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

const STARS: [(f32, f32, f32, u32, f32, f32); 5] = [
    (1.2, 24., 36., 0xFFFFFF80, 260., 260.),
    (1.2, 150., 110., 0xFFFFFF52, 340., 340.),
    (1.6, 96., 190., 0xCDC3FF80, 420., 420.),
    (1.2, 210., 60., 0xFFFFFF47, 380., 300.),
    (1.6, 300., 250., 0xBED2F06B, 520., 480.),
];

fn format_size(bytes: usize) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1_048_576 {
        format!("{:.1} KB", bytes as f64 / 1024.)
    } else {
        format!("{:.2} MB", bytes as f64 / 1_048_576.)
    }
}

fn shortcut(key: &str) -> String {
    if cfg!(target_os = "macos") { format!("⌘ {key}") } else { format!("Ctrl {key}") }
}

fn starfield() -> impl IntoElement {
    canvas(
        |_, _, _| {},
        |bounds, _, window, _| {
            for (diameter, x0, y0, color, tile_w, tile_h) in STARS {
                let color: Hsla = rgba(color).into();
                let mut ty = bounds.origin.y;
                while ty < bounds.origin.y + bounds.size.height {
                    let mut tx = bounds.origin.x;
                    while tx < bounds.origin.x + bounds.size.width {
                        let origin = point(tx + px(x0 - diameter / 2.), ty + px(y0 - diameter / 2.));
                        window.paint_quad(fill(Bounds::new(origin, size(px(diameter), px(diameter))), color).corner_radii(px(diameter / 2.)));
                        tx += px(tile_w);
                    }
                    ty += px(tile_h);
                }
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

fn url_segments(text: &str) -> Vec<(String, Option<String>)> {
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

fn divider(p: &Palette) -> Div {
    div().h(px(1.)).mx(px(5.)).my(px(4.)).bg(p.line2)
}

fn mono_field(field: impl IntoElement) -> Div {
    div().font_family(MONO_FONT).text_size(px(12.5)).child(field)
}

impl MarsApp {
    fn render_topbar(&mut self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let workspace_name = self.workspace().map(|workspace| workspace.name.clone()).unwrap_or_default();
        let environment = self.environments.iter().find(|environment| Some(environment.id) == self.environment_id).map(|environment| environment.name.clone());
        let next_theme = self.theme.next();

        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .h(px(HEADER_HEIGHT))
            .px(px(14.))
            .bg(p.panel)
            .border_b_1()
            .border_color(p.line)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .mr(px(10.))
                    .child(img(small_logo(p)).size(px(24.)))
                    .child(div().font_family(DISPLAY_FONT).text_size(px(15.)).font_weight(FontWeight::BOLD).text_color(p.text).child("M A R S")),
            )
            .child(kicker(p, "WORKSPACE"))
            .child(
                select_box(p, "workspace-select", 30.)
                    .max_w(px(240.))
                    .child(select_text(workspace_name))
                    .child(icon("ui/chevron-down.svg", 12., p.dim))
                    .on_click(cx.listener(|this, event: &ClickEvent, window, cx| this.workspace_menu(point(event.position().x - px(60.), px(HEADER_HEIGHT - 6.)), window, cx))),
            )
            .child(div().flex_1())
            .child(kicker(p, "ENV"))
            .child(
                select_box(p, "environment-select", 30.)
                    .max_w(px(220.))
                    .child(div().size(px(7.)).flex_none().rounded_full().bg(if environment.is_some() { p.get } else { p.dim }))
                    .child(select_text(environment.unwrap_or_else(|| "No environment".into())))
                    .child(icon("ui/chevron-down.svg", 12., p.dim))
                    .on_click(cx.listener(|this, event: &ClickEvent, window, cx| this.environment_menu(point(event.position().x - px(60.), px(HEADER_HEIGHT - 6.)), window, cx))),
            )
            .child(button(p, "import", "Import", Tone::Outline, false).on_click(cx.listener(|this, _, window, cx| this.open_import(window, cx))))
            .child(button(p, "export", "Export", Tone::Outline, false).on_click(cx.listener(|this, _, _, cx| this.export(None, cx))))
            .child(
                icon_button(p, "theme-toggle", "ui/theme.svg", 14., 30.)
                    .border_1()
                    .border_color(p.line2)
                    .tooltip(move |window, cx| Tooltip::new(format!("Switch to {} theme", next_theme.label())).build(window, cx))
                    .on_click(cx.listener(move |this, _, _, cx| this.set_theme(next_theme, cx))),
            )
    }

    pub fn workspace_menu(&mut self, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let mut entries: Vec<MenuEntry> = self
            .workspaces
            .iter()
            .map(|workspace| {
                let id = workspace.id;
                MenuEntry::new(workspace.name.clone(), move |this, window, cx| this.switch_workspace(id, window, cx)).active(Some(id) == self.workspace_id)
            })
            .collect();
        entries.push(MenuEntry::new("New workspace…", |this, window, cx| this.new_workspace(window, cx)).separated());
        if let Some(workspace) = self.workspace().cloned() {
            entries.push(MenuEntry::new("Rename workspace…", move |this, window, cx| this.rename(Kind::Workspace, workspace.id, &workspace.name, window, cx)));
            if self.workspaces.len() > 1 {
                entries.push(MenuEntry::new("Delete workspace…", |this, _, cx| this.delete_workspace(cx)).danger());
            }
        }
        self.open_menu(position, entries, window, cx);
    }

    pub fn environment_menu(&mut self, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let mut entries = vec![MenuEntry::new("No environment", |this, _, cx| this.select_environment(None, cx)).active(self.environment_id.is_none())];
        entries.extend(self.environments.iter().map(|environment| {
            let id = environment.id;
            MenuEntry::new(environment.name.clone(), move |this, _, cx| this.select_environment(Some(id), cx)).active(Some(id) == self.environment_id)
        }));
        entries.push(MenuEntry::new("Edit environments…", |this, window, cx| this.open_environments(window, cx)).separated());
        self.open_menu(position, entries, window, cx);
    }

    fn collection_entries(&self, collection: &Named) -> Vec<MenuEntry> {
        let id = collection.id;
        let name = collection.name.clone();
        let named = collection.clone();
        let exported = collection.clone();
        vec![
            MenuEntry::new("New request", move |this, window, cx| this.new_item(id, None, ItemKind::Request, window, cx)),
            MenuEntry::new("New folder", move |this, window, cx| this.new_item(id, None, ItemKind::Folder, window, cx)),
            MenuEntry::new("Rename", move |this, window, cx| this.rename(Kind::Collection, id, &name, window, cx)),
            MenuEntry::new("Export", move |this, _, cx| this.export(Some(exported.clone()), cx)),
            MenuEntry::new("Delete", move |this, _, cx| this.delete_collection(&named, cx)).danger(),
        ]
    }

    fn item_entries(&self, item: &Item) -> Vec<MenuEntry> {
        let mut entries = Vec::new();
        let (collection_id, id) = (item.collection_id, item.id);
        if item.kind == ItemKind::Folder {
            entries.push(MenuEntry::new("New request", move |this, window, cx| this.new_item(collection_id, Some(id), ItemKind::Request, window, cx)));
            entries.push(MenuEntry::new("New folder", move |this, window, cx| this.new_item(collection_id, Some(id), ItemKind::Folder, window, cx)));
        } else {
            let copy = item.clone();
            entries.push(MenuEntry::new("Duplicate", move |this, window, cx| this.duplicate(&copy, window, cx)));
        }
        let name = item.name.clone();
        let doomed = item.clone();
        entries.push(MenuEntry::new("Rename", move |this, window, cx| this.rename(Kind::Item, id, &name, window, cx)));
        entries.push(MenuEntry::new("Delete", move |this, _, cx| this.delete_item(&doomed, cx)).danger());
        entries
    }

    fn tree_row(&self, p: &Palette, key: &str, depth: usize, selected: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let hover = p.hover;
        div()
            .id(SharedString::from(format!("row-{key}")))
            .flex()
            .items_center()
            .h(px(ROW_HEIGHT))
            .pr(px(6.))
            .pl(px(8. + depth as f32 * 14.))
            .gap(px(8.))
            .border_l_2()
            .map(|this| if selected { this.bg(p.select).border_color(p.accent) } else { this.border_color(transparent_black()).hover(move |style| style.bg(hover)) })
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                if this.menu.take().is_some() {
                    cx.notify();
                }
            }))
    }

    fn more_button(&self, p: &Palette, key: &str) -> Stateful<Div> {
        icon_button(p, SharedString::from(format!("more-{key}")), "ui/ellipsis.svg", 14., 26.)
    }

    fn render_items(&self, p: &Palette, collection_id: i64, parent_id: Option<i64>, depth: usize, rows: &mut Vec<AnyElement>, cx: &mut Context<Self>) {
        let children: Vec<Item> = self.items.iter().filter(|item| item.collection_id == collection_id && item.parent_id == parent_id).cloned().collect();
        for item in children {
            let key = format!("i{}", item.id);
            let selected = Some(item.id) == self.selected_id;
            let right_click = item.clone();
            let more_for = item.clone();
            let more = self.more_button(p, &key).on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                cx.stop_propagation();
                let entries = this.item_entries(&more_for);
                this.open_menu(event.position(), entries, window, cx);
            }));
            let name = div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_color(if selected { p.text } else { p.soft })
                .font_weight(if selected { FontWeight::MEDIUM } else { FontWeight::NORMAL })
                .child(item.name.clone());
            let row = self.tree_row(p, &key, depth, selected, cx).on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    let entries = this.item_entries(&right_click);
                    this.open_menu(event.position, entries, window, cx);
                }),
            );
            if item.kind == ItemKind::Folder {
                let closed = self.closed.contains(&key);
                let toggle_key = key.clone();
                rows.push(
                    row.on_click(cx.listener(move |this, _, _, cx| this.toggle_closed(toggle_key.clone(), cx)))
                        .child(icon(if closed { "ui/chevron-right.svg" } else { "ui/chevron-down.svg" }, 12., p.dim))
                        .child(name)
                        .child(more)
                        .into_any_element(),
                );
                if !closed {
                    self.render_items(p, collection_id, Some(item.id), depth + 1, rows, cx);
                }
            } else {
                let method = item.data.as_ref().map(|data| data.method.clone()).unwrap_or_else(|| "GET".into());
                let id = item.id;
                rows.push(
                    row.on_click(cx.listener(move |this, _, window, cx| this.select(id, window, cx)))
                        .child(
                            div()
                                .w(px(34.))
                                .flex_none()
                                .font_family(MONO_FONT)
                                .text_size(px(10.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.method(&method))
                                .child(method_label(&method)),
                        )
                        .child(name)
                        .child(more)
                        .into_any_element(),
                );
            }
        }
    }

    fn render_sidebar(&mut self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let mut rows: Vec<AnyElement> = Vec::new();
        for collection in self.collections.clone() {
            let key = format!("c{}", collection.id);
            let closed = self.closed.contains(&key);
            let toggle_key = key.clone();
            let right_click = collection.clone();
            let more_for = collection.clone();
            rows.push(
                self.tree_row(p, &key, 0, false, cx)
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle_closed(toggle_key.clone(), cx)))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                            let entries = this.collection_entries(&right_click);
                            this.open_menu(event.position, entries, window, cx);
                        }),
                    )
                    .child(icon(if closed { "ui/chevron-right.svg" } else { "ui/chevron-down.svg" }, 12., p.dim))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child(collection.name.clone()),
                    )
                    .child(self.more_button(p, &key).on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        let entries = this.collection_entries(&more_for);
                        this.open_menu(event.position(), entries, window, cx);
                    })))
                    .into_any_element(),
            );
            if !closed {
                self.render_items(p, collection.id, None, 1, &mut rows, cx);
            }
        }

        div()
            .w(px(self.sidebar_width))
            .flex_none()
            .flex()
            .flex_col()
            .bg(p.panel)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .h(px(40.))
                    .pl(px(14.))
                    .pr(px(8.))
                    .child(kicker(p, "COLLECTIONS"))
                    .child(
                        icon_button(p, "collection-new", "ui/plus.svg", 12., 28.)
                            .tooltip(|window, cx| Tooltip::new("New collection").build(window, cx))
                            .on_click(cx.listener(|this, _, window, cx| this.new_collection(window, cx))),
                    ),
            )
            .child(
                div()
                    .id("tree")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .pb(px(12.))
                    .when(self.collections.is_empty(), |this| this.child(div().px(px(14.)).text_color(p.muted).child("No collections yet. Create one or import.")))
                    .children(rows),
            )
    }

    fn mode_menu_body(&mut self, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.selected_data().map(|data| data.body.mode).unwrap_or_default();
        let entries = BodyMode::ALL
            .into_iter()
            .map(|mode| MenuEntry::new(mode.label(), move |this, window, cx| this.set_body_mode(mode, window, cx)).active(mode == current))
            .collect();
        self.open_menu(position, entries, window, cx);
    }

    fn mode_menu_auth(&mut self, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.selected_data().map(|data| data.auth.mode).unwrap_or_default();
        let entries = AuthMode::ALL
            .into_iter()
            .map(|mode| MenuEntry::new(mode.label(), move |this, window, cx| this.set_auth_mode(mode, window, cx)).active(mode == current))
            .collect();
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

    fn field_label(p: &Palette, text: &'static str, field: impl IntoElement) -> Div {
        div().flex().flex_col().gap(px(6.)).child(kicker(p, text)).child(field)
    }

    fn render_request_pane(&mut self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let data = self.selected_data().unwrap_or_default();
        let counts = |tab: RequestTab| match tab {
            RequestTab::Params => data.params.iter().filter(|row| row.is_active()).count(),
            RequestTab::Headers => data.headers.iter().filter(|row| row.is_active()).count(),
            RequestTab::Body => usize::from(data.body.mode != BodyMode::None),
            RequestTab::Auth => usize::from(data.auth.mode != AuthMode::None),
        };
        let content = match self.request_tab {
            RequestTab::Params => div().child(self.inputs.params.clone()).into_any_element(),
            RequestTab::Headers => div().child(self.render_runtime_headers(p)).child(kicker(p, "REQUEST HEADERS").mb(px(6.))).child(self.inputs.headers.clone()).into_any_element(),
            RequestTab::Body => div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .gap(px(10.))
                .child(
                    select_box(p, "body-mode", 32.)
                        .w(px(200.))
                        .justify_between()
                        .child(select_text(data.body.mode.label()))
                        .child(icon("ui/chevron-down.svg", 12., p.dim))
                        .on_click(cx.listener(|this, event: &ClickEvent, window, cx| this.mode_menu_body(event.position(), window, cx))),
                )
                .when(data.body.mode == BodyMode::Form, |this| this.child(self.inputs.form.clone()))
                .when(data.body.mode == BodyMode::None, |this| this.child(div().text_color(p.muted).child("This request has no body.")))
                .when(!matches!(data.body.mode, BodyMode::None | BodyMode::Form), |this| {
                    this.child(
                        div()
                            .flex_1()
                            .min_h(px(220.))
                            .p(px(4.))
                            .bg(p.field)
                            .border_1()
                            .border_color(p.line2)
                            .rounded(px(8.))
                            .font_family(MONO_FONT)
                            .text_size(px(12.5))
                            .child(Editor::new(&self.inputs.body).appearance(false).h_full()),
                    )
                })
                .into_any_element(),
            RequestTab::Auth => div()
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(
                    select_box(p, "auth-mode", 32.)
                        .w(px(200.))
                        .justify_between()
                        .child(select_text(data.auth.mode.label()))
                        .child(icon("ui/chevron-down.svg", 12., p.dim))
                        .on_click(cx.listener(|this, event: &ClickEvent, window, cx| this.mode_menu_auth(event.position(), window, cx))),
                )
                .when(data.auth.mode == AuthMode::None, |this| this.child(div().text_color(p.muted).child("No authorization header is added.")))
                .when(data.auth.mode == AuthMode::Bearer, |this| this.child(Self::field_label(p, "TOKEN", mono_field(Input::new(&self.inputs.token).h(px(32.))))))
                .when(data.auth.mode == AuthMode::Basic, |this| {
                    this.child(
                        div()
                            .flex()
                            .gap(px(10.))
                            .child(Self::field_label(p, "USERNAME", mono_field(Input::new(&self.inputs.username).h(px(32.)))).flex_1())
                            .child(Self::field_label(p, "PASSWORD", mono_field(Input::new(&self.inputs.password).h(px(32.)).mask_toggle())).flex_1()),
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
                div()
                    .flex()
                    .flex_none()
                    .gap(px(2.))
                    .h(px(TAB_HEIGHT))
                    .px(px(10.))
                    .border_b_1()
                    .border_color(p.line)
                    .children(RequestTab::ALL.into_iter().map(|request_tab| {
                        tab(p, request_tab.label(), request_tab.label(), counts(request_tab), request_tab == self.request_tab).on_click(cx.listener(move |this, _, _, cx| {
                            this.request_tab = request_tab;
                            cx.notify();
                        }))
                    })),
            )
            .child(div().id("request-body").flex().flex_col().flex_1().min_h_0().overflow_y_scroll().px(px(18.)).py(px(14.)).child(content))
    }

    fn render_response_pane(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let header = div().flex().flex_none().items_center().gap(px(14.)).h(px(TAB_HEIGHT)).pl(px(10.)).pr(px(14.)).border_b_1().border_color(p.line);
        let shell = div().flex().flex_col().min_w_0().h_full();
        match self.selected_id.and_then(|id| self.responses.get(&id)) {
            None => shell
                .child(header)
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .items_center()
                        .justify_center()
                        .gap(px(8.))
                        .text_color(p.muted)
                        .child("Send the request to see a response.")
                        .child(pill(shortcut("Enter"), p.line, p.soft)),
                )
                .into_any_element(),
            Some(ResponseState::Loading { started, .. }) => shell
                .child(header)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .items_center()
                        .justify_center()
                        .gap(px(12.))
                        .text_color(p.muted)
                        .child(
                            div()
                                .font_family(MONO_FONT)
                                .text_size(px(28.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text)
                                .child(format!("{:.1}s", started.elapsed().as_secs_f32())),
                        )
                        .child("Sending request…")
                        .child(button(p, "cancel-response", "Cancel request", Tone::Outline, false).on_click(cx.listener(|this, _, window, cx| {
                            this.cancel_send(window, cx);
                        }))),
                )
                .into_any_element(),
            Some(ResponseState::Failed(error)) => shell
                .child(header.pl(px(18.)).child(pill("Request failed", p.danger_bg, p.danger)))
                .child(
                    div()
                        .id("error")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .px(px(18.))
                        .py(px(14.))
                        .font_family(MONO_FONT)
                        .text_size(px(12.5))
                        .line_height(px(20.))
                        .text_color(p.danger_soft)
                        .child(error.clone()),
                )
                .into_any_element(),
            Some(ResponseState::Done(response)) => {
                let tone = p.status(response.status);
                let response_tab = self.response_tab;
                let editor = if response_tab == ResponseTab::Body { &self.inputs.response_body } else { &self.inputs.response_headers };
                let empty_body = response_tab == ResponseTab::Body && response.body.is_empty();
                shell
                    .child(
                        header
                            .child(
                                div()
                                    .flex()
                                    .gap(px(2.))
                                    .child(tab(p, "response-body", "Body", 0, response_tab == ResponseTab::Body).on_click(cx.listener(|this, _, _, cx| {
                                        this.response_tab = ResponseTab::Body;
                                        cx.notify();
                                    })))
                                    .child(tab(p, "response-headers", "Headers", response.headers.len(), response_tab == ResponseTab::Headers).on_click(cx.listener(
                                        |this, _, _, cx| {
                                            this.response_tab = ResponseTab::Headers;
                                            cx.notify();
                                        },
                                    ))),
                            )
                            .child(div().flex_1())
                            .child(pill(format!("{} {}", response.status, response.status_text), p.line, tone))
                            .child(div().font_family(MONO_FONT).text_size(px(12.)).text_color(p.soft).child(format!("{} ms", response.duration_ms)))
                            .child(div().font_family(MONO_FONT).text_size(px(12.)).text_color(p.soft).child(format_size(response.size)))
                            .child(
                                icon_button(p, "copy-response", "ui/copy.svg", 14., 26.)
                                    .tooltip(|window, cx| Tooltip::new("Copy response").build(window, cx))
                                    .on_click(cx.listener(|this, _, _, cx| this.copy_response(cx))),
                            )
                            .child(
                                icon_button(p, "save-response", "ui/download.svg", 14., 26.)
                                    .tooltip(|window, cx| Tooltip::new("Save response to a file").build(window, cx))
                                    .on_click(cx.listener(|this, _, _, cx| this.save_response(cx))),
                            )
                            .child(
                                icon_button(p, "clear-response", "ui/trash.svg", 14., 26.)
                                    .tooltip(|window, cx| Tooltip::new("Clear response").build(window, cx))
                                    .on_click(cx.listener(|this, _, window, cx| this.clear_response(window, cx))),
                            ),
                    )
                    .child(if empty_body {
                        div().flex().flex_1().items_center().justify_center().bg(p.well).text_color(p.muted).child("Empty body").into_any_element()
                    } else {
                        div()
                            .flex_1()
                            .min_h_0()
                            .py(px(6.))
                            .bg(p.well)
                            .font_family(MONO_FONT)
                            .text_size(px(12.5))
                            .child(Editor::new(editor).readonly(true).appearance(false).h_full())
                            .into_any_element()
                    })
                    .into_any_element()
            }
        }
    }

    fn render_request(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let item = self.selected().cloned().expect("selected request");
        let data = item.data.clone().unwrap_or_default();
        let sending = self.is_sending();
        let can_send = !sending && !data.url.trim().is_empty();
        let path = self.breadcrumb().join(" / ");
        let method = data.method.clone();
        let request_pane = self.render_request_pane(p, cx).into_any_element();
        let response_pane = self.render_response_pane(p, cx);
        let split_handle = self.drag_handle(p, "split-handle", Drag::Split, cx).into_any_element();
        let split = self.split;

        div()
            .flex()
            .flex_col()
            .size_full()
            .child(
                div()
                    .flex_none()
                    .px(px(18.))
                    .py(px(14.))
                    .border_b_1()
                    .border_color(p.line)
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(px(8.))
                            .mb(px(10.))
                            .when(!path.is_empty(), |this| this.child(div().text_size(px(12.)).text_color(p.dim).child(format!("{path} /"))))
                            .child(title(p, item.name.clone())),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex()
                                    .flex_1()
                                    .min_w_0()
                                    .items_center()
                                    .h(px(38.))
                                    .bg(p.field)
                                    .border_1()
                                    .border_color(p.line2)
                                    .rounded(px(8.))
                                    .child(
                                        div()
                                            .id("method")
                                            .flex()
                                            .flex_none()
                                            .items_center()
                                            .gap(px(6.))
                                            .h_full()
                                            .pl(px(12.))
                                            .pr(px(8.))
                                            .border_r_1()
                                            .border_color(p.line2)
                                            .font_family(MONO_FONT)
                                            .text_size(px(12.))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(p.method(&method))
                                            .cursor_pointer()
                                            .child(method.clone())
                                            .child(icon("ui/chevron-down.svg", 12., p.dim))
                                            .on_click(cx.listener(|this, event: &ClickEvent, window, cx| this.method_menu(event.position(), window, cx))),
                                    )
                                    .child(self.render_url_field(p, cx)),
                            )
                            .child(if sending {
                                button(p, "send", "Cancel", Tone::Outline, false)
                                    .h(px(38.))
                                    .min_w(px(96.))
                                    .px(px(20.))
                                    .rounded(px(8.))
                                    .text_size(px(13.))
                                    .tooltip(|window, cx| Tooltip::new("Cancel request (Esc)").build(window, cx))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.cancel_send(window, cx);
                                    }))
                            } else {
                                button(p, "send", "Send", Tone::Primary, !can_send)
                                    .h(px(38.))
                                    .min_w(px(96.))
                                    .px(px(20.))
                                    .rounded(px(8.))
                                    .text_size(px(13.))
                                    .tooltip(|window, cx| Tooltip::new(format!("Send request ({})", shortcut("Enter"))).build(window, cx))
                                    .when(can_send, |this| this.on_click(cx.listener(|this, _, window, cx| this.send(window, cx))))
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(div().h_full().min_w_0().w(relative(split)).flex_none().child(request_pane))
                    .child(split_handle)
                    .child(div().h_full().min_w_0().flex_1().child(response_pane)),
            )
            .into_any_element()
    }

    fn render_url_field(&self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let state = self.inputs.url.read(cx);
        let text = state.value().to_string();
        let offset = state.scroll_offset().x;
        self.url_offset.set(offset);
        let defined: std::collections::HashSet<String> = self
            .environments
            .iter()
            .find(|environment| Some(environment.id) == self.environment_id)
            .map(|environment| environment.variables.iter().filter(|variable| variable.is_active()).map(|variable| variable.name.clone()).collect())
            .unwrap_or_default();
        let segments: Vec<AnyElement> = url_segments(&text)
            .into_iter()
            .map(|(segment, variable)| {
                let color = match variable {
                    Some(name) if defined.contains(&name) || name.starts_with('$') => p.second,
                    Some(_) => p.danger,
                    None => p.text,
                };
                div().text_color(color).child(segment).into_any_element()
            })
            .collect();
        div()
            .relative()
            .flex_1()
            .min_w_0()
            .h(px(36.))
            .overflow_hidden()
            .font_family(MONO_FONT)
            .text_size(px(13.))
            .child(div().absolute().top_0().left(px(12.) + offset).h_full().flex().items_center().line_height(px(18.)).whitespace_nowrap().children(segments))
            .child(Input::new(&self.inputs.url).appearance(false).h(px(31.)).mt(px(5.)).px(px(12.)).py_0().font_family(MONO_FONT).text_size(px(13.)).line_height(px(18.)).text_color(transparent_black()))
    }

    fn drag_handle(&self, p: &Palette, id: &'static str, drag: Drag, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let active = self.drag == Some(drag);
        let accent = p.accent;
        div()
            .id(id)
            .w(px(5.))
            .ml(px(-2.))
            .mr(px(-2.))
            .h_full()
            .flex_none()
            .flex()
            .justify_center()
            .cursor_col_resize()
            .group("handle")
            .child(
                div()
                    .w(px(1.))
                    .h_full()
                    .bg(if active { accent.opacity(0.6) } else { p.line })
                    .group_hover("handle", move |style| style.bg(accent.opacity(0.45))),
            )
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
                this.drag = Some(drag);
                cx.stop_propagation();
                cx.notify();
            }))
    }

    fn render_blank(&self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .items_center()
            .justify_center()
            .gap(px(14.))
            .p(px(24.))
            .child(img(large_logo(p)).w(px(148.)).h(px(132.)))
            .child(div().font_family(DISPLAY_FONT).text_size(px(28.)).font_weight(FontWeight::BOLD).text_color(p.text).child("M A R S"))
            .child(div().text_color(p.muted).child("Select a request, or create a collection to start."))
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .mt(px(6.))
                    .child(button(p, "blank-new", "New collection", Tone::Primary, false).h(px(32.)).px(px(14.)).on_click(cx.listener(|this, _, window, cx| this.new_collection(window, cx))))
                    .child(button(p, "blank-import", "Import", Tone::Outline, false).h(px(32.)).px(px(14.)).on_click(cx.listener(|this, _, window, cx| this.open_import(window, cx)))),
            )
    }

    fn render_statusbar(&mut self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let collections = self.collections.len();
        let requests = self.request_count();
        let summary = format!(
            "{collections} {} · {requests} {}",
            if collections == 1 { "collection" } else { "collections" },
            if requests == 1 { "request" } else { "requests" }
        );
        let (text, error) = match &self.notice {
            Some((text, error)) => (text.clone(), *error),
            None => (summary, false),
        };
        div()
            .id("statusbar")
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.))
            .h(px(STATUS_HEIGHT))
            .px(px(14.))
            .bg(p.panel)
            .border_t_1()
            .border_color(p.line)
            .text_size(px(11.5))
            .text_color(if error { p.danger } else { p.dim })
            .when(self.notice.is_some(), |this| {
                this.cursor_pointer().on_click(cx.listener(|this, _, _, cx| {
                    this.notice = None;
                    cx.notify();
                }))
            })
            .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(text))
            .child(self.render_statusbar_actions(p, cx))
    }

    fn render_menu(&mut self, p: &Palette, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let menu = self.menu.as_ref()?;
        let hover = p.select;
        Some(
            div()
                .id("menu-backdrop")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                    this.menu = None;
                    cx.notify();
                }))
                .on_mouse_down(MouseButton::Right, cx.listener(|this, _, _, cx| {
                    this.menu = None;
                    cx.notify();
                }))
                .child(
                    div()
                        .id("menu")
                        .absolute()
                        .left(menu.position.x)
                        .top(menu.position.y)
                        .min_w(px(MENU_WIDTH))
                        .flex()
                        .flex_col()
                        .p(px(5.))
                        .bg(p.raised)
                        .border_1()
                        .border_color(p.line2)
                        .rounded(px(8.))
                        .shadow(menu_shadow())
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .children(menu.entries.iter().enumerate().flat_map(|(index, entry)| {
                            let separator = (entry.danger || entry.separated).then(|| divider(p).into_any_element());
                            let row = div()
                                .id(("menu-item", index))
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .h(px(30.))
                                .px(px(8.))
                                .rounded(px(5.))
                                .text_size(px(13.))
                                .text_color(if entry.danger { p.danger } else { p.text })
                                .cursor_pointer()
                                .whitespace_nowrap()
                                .hover(move |style| style.bg(hover))
                                .child(div().w(px(14.)).flex_none().when(entry.active, |this| this.child(icon("ui/check.svg", 12., p.text))))
                                .child(entry.label.clone())
                                .on_click(cx.listener(move |this, _, window, cx| this.run_menu_entry(index, window, cx)))
                                .into_any_element();
                            separator.into_iter().chain(std::iter::once(row))
                        })),
                ),
        )
    }

    fn dialog_frame(&self, p: &Palette, heading: &str, width: f32, body: AnyElement, footer: AnyElement, cx: &mut Context<Self>) -> AnyElement {
        div()
            .id("overlay")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .p(px(24.))
            .bg(p.scrim)
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                this.dialog = None;
                cx.notify();
            }))
            .child(
                div()
                    .id("dialog")
                    .w(px(width))
                    .max_w_full()
                    .max_h_full()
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
                            .flex_none()
                            .items_center()
                            .justify_between()
                            .h(px(46.))
                            .pl(px(18.))
                            .pr(px(10.))
                            .border_b_1()
                            .border_color(p.line)
                            .child(title(p, heading.to_string()))
                            .child(icon_button(p, "dialog-close", "ui/close.svg", 12., 28.).on_click(cx.listener(|this, _, _, cx| {
                                this.dialog = None;
                                cx.notify();
                            }))),
                    )
                    .child(div().id("dialog-body").flex_1().min_h_0().overflow_y_scroll().px(px(18.)).py(px(16.)).flex().flex_col().gap(px(12.)).child(body))
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_end()
                            .gap(px(8.))
                            .px(px(18.))
                            .py(px(12.))
                            .border_t_1()
                            .border_color(p.line)
                            .child(footer),
                    ),
            )
            .into_any_element()
    }

    fn cancel_button(&self, p: &Palette, label: &'static str, cx: &mut Context<Self>) -> Stateful<Div> {
        button(p, "dialog-cancel", label, Tone::Outline, false).on_click(cx.listener(|this, _, _, cx| {
            this.dialog = None;
            cx.notify();
        }))
    }

    fn render_dialog(&mut self, p: &Palette, cx: &mut Context<Self>) -> Option<AnyElement> {
        let dialog = self.dialog.as_ref()?;
        if let Dialog::Search { input, selected, .. } = dialog {
            let (input, selected) = (input.clone(), *selected);
            return Some(self.render_search(p, &input, selected, cx));
        }
        Some(match dialog {
            Dialog::Prompt { title: heading, input, .. } => {
                let heading = heading.to_string();
                let can_save = !input.read(cx).value().trim().is_empty();
                let body = div().text_size(px(13.)).child(Input::new(input).h(px(34.))).into_any_element();
                let footer = div()
                    .flex()
                    .gap(px(8.))
                    .child(self.cancel_button(p, "Cancel", cx))
                    .child(button(p, "prompt-save", "Save", Tone::Primary, !can_save).when(can_save, |this| this.on_click(cx.listener(|this, _, window, cx| this.submit_prompt(window, cx)))))
                    .into_any_element();
                self.dialog_frame(p, &heading, 420., body, footer, cx)
            }
            Dialog::Confirm { message, .. } => {
                let body = div().text_size(px(13.)).text_color(p.text).child(message.clone()).into_any_element();
                let footer = div()
                    .flex()
                    .gap(px(8.))
                    .child(self.cancel_button(p, "Cancel", cx))
                    .child(button(p, "confirm-delete", "Delete", Tone::Danger, false).on_click(cx.listener(|this, _, window, cx| this.submit_confirm(window, cx))))
                    .into_any_element();
                self.dialog_frame(p, "Confirm", 420., body, footer, cx)
            }
            Dialog::Environments => {
                let draft_id = self.env_draft_id;
                let hover = p.hover;
                let list = div()
                    .id("env-list")
                    .w(px(180.))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .overflow_y_scroll()
                    .children(self.environments.iter().map(|environment| {
                        let picked = environment.clone();
                        let active = Some(environment.id) == draft_id;
                        div()
                            .id(("env", environment.id as u64))
                            .flex()
                            .items_center()
                            .h(px(30.))
                            .px(px(10.))
                            .rounded(px(6.))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .cursor_pointer()
                            .map(|this| if active { this.bg(p.select).text_color(p.text) } else { this.text_color(p.soft).hover(move |style| style.bg(hover)) })
                            .on_click(cx.listener(move |this, _, window, cx| this.load_env_draft(Some(picked.clone()), window, cx)))
                            .child(environment.name.clone())
                    }))
                    .child(
                        div()
                            .id("env-new")
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .h(px(30.))
                            .px(px(10.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .map(|this| if draft_id.is_none() { this.bg(p.select).text_color(p.text) } else { this.text_color(p.muted).hover(move |style| style.bg(hover)) })
                            .on_click(cx.listener(|this, _, window, cx| this.load_env_draft(None, window, cx)))
                            .child(icon("ui/plus.svg", 12., p.muted))
                            .child("New"),
                    );
                let body = div()
                    .flex()
                    .gap(px(16.))
                    .min_h(px(300.))
                    .child(list)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(10.))
                            .child(div().font_weight(FontWeight::MEDIUM).child(Input::new(&self.inputs.env_name).h(px(34.))))
                            .child(div().text_size(px(12.5)).text_color(p.muted).child("Use a variable anywhere in a request as {{name}}."))
                            .child(self.inputs.env_variables.clone()),
                    )
                    .into_any_element();
                let can_save = !self.inputs.env_name.read(cx).value().trim().is_empty();
                let footer = div()
                    .flex()
                    .flex_1()
                    .gap(px(8.))
                    .when(draft_id.is_some(), |this| {
                        this.child(button(p, "env-delete", "Delete", Tone::Danger, false).on_click(cx.listener(|this, _, window, cx| this.delete_environment(window, cx))))
                    })
                    .child(div().flex_1())
                    .child(self.cancel_button(p, "Close", cx))
                    .child(button(p, "env-save", "Save", Tone::Primary, !can_save).when(can_save, |this| this.on_click(cx.listener(|this, _, window, cx| this.save_environment(window, cx)))))
                    .into_any_element();
                self.dialog_frame(p, "Environments", 760., body, footer, cx)
            }
            Dialog::Search { .. } => return None,
            Dialog::Import => {
                let has_curl = !self.inputs.curl.read(cx).value().trim().is_empty();
                let body = div()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex()
                            .gap(px(12.))
                            .child(
                                card(p)
                                    .flex_1()
                                    .min_w_0()
                                    .child(kicker(p, "FILE"))
                                    .child(title(p, "Export file"))
                                    .child(div().flex_1().text_size(px(12.5)).text_color(p.muted).child("A Bruno export (.zip or .yml), a Postman Collection v2.1, or a Mars export (.json)."))
                                    .child(button(p, "import-file", "Choose file", Tone::Outline, false).on_click(cx.listener(|this, _, window, cx| this.import_file(window, cx)))),
                            )
                            .child(
                                card(p)
                                    .flex_1()
                                    .min_w_0()
                                    .child(kicker(p, "FOLDER"))
                                    .child(title(p, "Bruno collection"))
                                    .child(div().flex_1().text_size(px(12.5)).text_color(p.muted).child("A folder with bruno.json or opencollection.yml. Reads .bru and .yml requests."))
                                    .child(button(p, "import-bruno", "Choose folder", Tone::Outline, false).on_click(cx.listener(|this, _, window, cx| this.import_bruno(window, cx)))),
                            ),
                    )
                    .child(
                        card(p)
                            .child(kicker(p, "CURL"))
                            .child(div().w_full().font_family(MONO_FONT).text_size(px(12.5)).child(Textarea::new(&self.inputs.curl)))
                            .child(
                                button(p, "import-curl", "Add request", Tone::Primary, !has_curl)
                                    .when(has_curl, |this| this.on_click(cx.listener(|this, _, window, cx| this.import_curl(window, cx)))),
                            ),
                    )
                    .into_any_element();
                let footer = self.cancel_button(p, "Close", cx).into_any_element();
                self.dialog_frame(p, "Import", 760., body, footer, cx)
            }
        })
    }
}

impl Render for MarsApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        if self.dialog.is_none() && !self.focus.contains_focused(window, cx) {
            window.focus(&self.focus, cx);
        }
        cx.on_next_frame(window, |this, _, cx| {
            if this.inputs.url.read(cx).scroll_offset().x != this.url_offset.get() {
                cx.notify();
            }
        });
        let main = if self.selected().is_some() {
            div().flex().flex_col().size_full().child(self.render_request_tabs(&p, cx)).child(div().flex_1().min_h_0().child(self.render_request(&p, cx))).into_any_element()
        } else {
            self.render_blank(&p, cx).into_any_element()
        };
        let devtools = self.render_devtools(&p, cx);
        let topbar = self.render_topbar(&p, cx);
        let sidebar = self.render_sidebar(&p, cx);
        let sidebar_handle = self.drag_handle(&p, "sidebar-handle", Drag::Sidebar, cx);
        let statusbar = self.render_statusbar(&p, cx);
        let menu = self.render_menu(&p, cx);
        let dialog = self.render_dialog(&p, cx);
        let dragging = self.drag.is_some();

        div()
            .id("mars")
            .key_context("Mars")
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .font_family(UI_FONT)
            .text_size(px(13.))
            .line_height(relative(1.4))
            .text_color(p.text)
            .bg(p.bg)
            .when(dragging, |this| this.cursor_col_resize())
            .on_action(cx.listener(|this, _: &crate::ui::actions::NewRequest, window, cx| this.new_request_here(window, cx)))
            .on_action(cx.listener(|this, _: &crate::ui::actions::NewCollection, window, cx| this.new_collection(window, cx)))
            .on_action(cx.listener(|this, _: &crate::ui::actions::ImportFile, window, cx| this.open_import(window, cx)))
            .on_action(cx.listener(|this, _: &crate::ui::actions::ExportWorkspace, _, cx| this.export(None, cx)))
            .on_action(cx.listener(|this, _: &crate::ui::actions::EditEnvironments, window, cx| this.open_environments(window, cx)))
            .on_action(cx.listener(|this, _: &crate::ui::actions::SendRequest, window, cx| this.send(window, cx)))
            .on_action(cx.listener(|this, _: &crate::ui::actions::SearchRequests, window, cx| this.open_search(window, cx)))
            .on_action(cx.listener(|this, _: &crate::ui::actions::ToggleDevTools, _, cx| this.toggle_devtools(cx)))
            .on_action(cx.listener(|this, _: &crate::ui::actions::CloseTab, window, cx| {
                if !this.close_current_tab(window, cx) {
                    window.remove_window();
                }
            }))
            .on_action(cx.listener(|this, _: &crate::ui::actions::NextTab, window, cx| this.cycle_tab(1, window, cx)))
            .on_action(cx.listener(|this, _: &crate::ui::actions::PreviousTab, window, cx| this.cycle_tab(-1, window, cx)))
            .on_action(cx.listener(|this, _: &crate::ui::actions::UseGalaxyTheme, _, cx| this.set_theme(ThemeName::Galaxy, cx)))
            .on_action(cx.listener(|this, _: &crate::ui::actions::UseGraphiteTheme, _, cx| this.set_theme(ThemeName::Graphite, cx)))
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, cx| {
                if this.drag.is_some() {
                    this.drag_to(event.position, window, cx);
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, cx| this.end_drag(cx)))
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                let key = event.keystroke.key.as_str();
                if matches!(this.dialog, Some(Dialog::Search { .. })) && (key == "down" || key == "up") {
                    this.move_search(if key == "down" { 1 } else { -1 }, cx);
                    cx.stop_propagation();
                } else if key == "escape" && (this.close_overlay(cx) || this.cancel_send(window, cx)) {
                    cx.stop_propagation();
                } else if key == "enter" && event.keystroke.modifiers.secondary(cx) && this.dialog.is_none() && this.selected().is_some() {
                    this.send(window, cx);
                    cx.stop_propagation();
                } else if key == "enter" && matches!(this.dialog, Some(Dialog::Confirm { .. })) {
                    this.submit_confirm(window, cx);
                    cx.stop_propagation();
                }
            }))
            .child(starfield())
            .child(topbar)
            .child(div().flex().flex_1().min_h_0().child(sidebar).child(sidebar_handle).child(div().flex().flex_col().flex_1().min_w_0().child(main)))
            .children(devtools)
            .child(statusbar)
            .children(menu)
            .children(dialog)
    }
}

#[cfg(test)]
mod tests {
    use super::url_segments;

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
}
