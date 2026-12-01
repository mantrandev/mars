use crate::backend::db::Entity as Kind;
use crate::backend::model::{Item, ItemKind, Named};
use crate::theme::{MONO_FONT, PANEL_GAP, PANEL_MARGIN, Palette, ROW_HEIGHT, STATUS_HEIGHT, TABBAR_HEIGHT, TITLEBAR_HEIGHT, TRAFFIC_LIGHTS_INSET, ThemeName, UI_FONT, palette};
use crate::ui::app::{Dialog, Drag, MarsApp, MenuEntry, TabKey};
use crate::ui::assets::{large_logo, small_logo};
use crate::ui::widgets::{dot, icon, icon_button, kbd, method_text};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

pub fn shortcut(keys: &str) -> String {
    if cfg!(target_os = "macos") { format!("⌘{keys}") } else { format!("Ctrl+{keys}") }
}

fn section_header(p: &Palette, id: &'static str, label: &'static str, count: Option<usize>, open: bool) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(6.))
        .h(px(32.))
        .pl(px(14.))
        .pr(px(6.))
        .cursor_pointer()
        .child(icon(if open { "ui/chevron-down.svg" } else { "ui/chevron-right.svg" }, 11., p.text3))
        .child(div().text_size(px(12.5)).font_weight(FontWeight::MEDIUM).text_color(p.text2).child(label))
        .when_some(count, |this, count| this.child(div().text_size(px(12.)).text_color(p.text3).child(count.to_string())))
        .child(div().flex_1())
}

impl MarsApp {
    fn render_titlebar(&mut self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let workspace_name = self.workspace().map(|workspace| workspace.name.clone()).unwrap_or_default();
        let initial = workspace_name.chars().next().map(|char| char.to_uppercase().to_string()).unwrap_or_else(|| "W".into());
        let environment = self.environments.iter().find(|environment| Some(environment.id) == self.environment_id).map(|environment| environment.name.clone());
        let next_theme = self.theme.next();
        let hover = p.hover;
        div()
            .id("titlebar")
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .h(px(TITLEBAR_HEIGHT))
            .pl(px(if cfg!(target_os = "macos") { TRAFFIC_LIGHTS_INSET } else { 14. }))
            .pr(px(10.))
            .on_mouse_down(MouseButton::Left, |event, window, _| {
                if event.click_count >= 2 {
                    window.titlebar_double_click();
                } else {
                    window.start_window_move();
                }
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(img(small_logo(p)).size(px(20.)))
                    .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child("Mars")),
            )
            .child(div().w(px(1.)).h(px(16.)).bg(p.border))
            .child(
                div()
                    .id("workspace-switch")
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .h(px(28.))
                    .px(px(6.))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .size(px(18.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(5.))
                            .bg(linear_gradient(135., linear_color_stop(p.var_text, 0.), linear_color_stop(p.accent, 1.)))
                            .text_size(px(10.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(gpui_kit::white())
                            .child(initial),
                    )
                    .child(div().max_w(px(200.)).overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(13.)).font_weight(FontWeight::MEDIUM).text_color(p.text).child(workspace_name))
                    .child(icon("ui/chevrons.svg", 12., p.text3))
                    .on_click(cx.listener(|this, event: &ClickEvent, window, cx| this.workspace_menu(point(event.position().x - px(40.), px(TITLEBAR_HEIGHT - 4.)), window, cx))),
            )
            .child(div().flex_1())
            .child(
                div()
                    .id("search-field")
                    .absolute()
                    .left(relative(0.5))
                    .ml(px(-180.))
                    .top(px(8.))
                    .w(px(360.))
                    .h(px(28.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(10.))
                    .rounded(px(7.))
                    .bg(p.hover)
                    .border_1()
                    .border_color(p.border_subtle)
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(icon("ui/search.svg", 13., p.text3))
                    .child(div().flex_1().text_size(px(12.5)).text_color(p.text3).child("Search requests, run actions"))
                    .child(kbd(p, shortcut("K")))
                    .on_click(cx.listener(|this, _, window, cx| this.open_search(window, cx))),
            )
            .child(
                div()
                    .id("environment-switch")
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .h(px(28.))
                    .px(px(10.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(p.border)
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(dot(if environment.is_some() { p.success } else { p.text_disabled }))
                    .child(div().max_w(px(160.)).overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(12.5)).font_weight(FontWeight::MEDIUM).text_color(p.text).child(environment.unwrap_or_else(|| "No environment".into())))
                    .child(icon("ui/chevron-down.svg", 11., p.text3))
                    .on_click(cx.listener(|this, event: &ClickEvent, window, cx| this.environment_menu(point(event.position().x - px(120.), px(TITLEBAR_HEIGHT - 4.)), window, cx))),
            )
            .child(div().w(px(1.)).h(px(16.)).bg(p.border).mx(px(2.)))
            .child(self.titlebar_action(p, "import", "ui/download.svg", "Import", cx).on_click(cx.listener(|this, _, window, cx| this.open_import(window, cx))))
            .child(self.titlebar_action(p, "export", "ui/upload.svg", "Export", cx).on_click(cx.listener(|this, _, _, cx| this.export(None, cx))))
            .child(
                icon_button(p, "theme-toggle", if p.dark { "ui/sun.svg" } else { "ui/moon.svg" }, 14., 28.)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .tooltip(move |window, cx| Tooltip::new(format!("Theme: switch to {}", next_theme.label())).build(window, cx))
                    .on_click(cx.listener(|this, event: &ClickEvent, window, cx| this.theme_menu(point(event.position().x - px(180.), px(TITLEBAR_HEIGHT - 4.)), window, cx))),
            )
    }

    fn titlebar_action(&self, p: &Palette, id: &'static str, path: &'static str, label: &'static str, _cx: &mut Context<Self>) -> Stateful<Div> {
        let (hover, text) = (p.hover, p.text);
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(px(6.))
            .h(px(28.))
            .px(px(8.))
            .rounded(px(6.))
            .text_size(px(12.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(p.text2)
            .cursor_pointer()
            .hover(move |style| style.bg(hover).text_color(text))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(icon(path, 13., p.text3))
            .child(label)
    }

    pub fn theme_menu(&mut self, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.theme;
        let entries = ThemeName::ALL.into_iter().map(|name| MenuEntry::new(name.label(), move |this, _, cx| this.set_theme(name, cx)).active(name == current)).collect();
        self.open_menu(position, entries, window, cx);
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

    pub fn collection_entries(&self, collection: &Named) -> Vec<MenuEntry> {
        let id = collection.id;
        let name = collection.name.clone();
        let named = collection.clone();
        let exported = collection.clone();
        vec![
            MenuEntry::new("New request", move |this, window, cx| this.new_item(id, None, ItemKind::Request, window, cx)),
            MenuEntry::new("New folder", move |this, window, cx| this.new_item(id, None, ItemKind::Folder, window, cx)),
            MenuEntry::new("Run collection", move |this, window, cx| this.open_runner(id, window, cx)),
            MenuEntry::new("Rename", move |this, window, cx| this.rename(Kind::Collection, id, &name, window, cx)),
            MenuEntry::new("Export", move |this, _, cx| this.export(Some(exported.clone()), cx)),
            MenuEntry::new("Delete", move |this, _, cx| this.delete_collection(&named, cx)).danger(),
        ]
    }

    pub fn item_entries(&self, item: &Item) -> Vec<MenuEntry> {
        let mut entries = Vec::new();
        let (collection_id, id) = (item.collection_id, item.id);
        if item.kind == ItemKind::Folder {
            entries.push(MenuEntry::new("New request", move |this, window, cx| this.new_item(collection_id, Some(id), ItemKind::Request, window, cx)));
            entries.push(MenuEntry::new("New folder", move |this, window, cx| this.new_item(collection_id, Some(id), ItemKind::Folder, window, cx)));
            entries.push(MenuEntry::new("Run folder", move |this, window, cx| this.open_runner(-id, window, cx)));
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
            .group("tree-row")
            .relative()
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(ROW_HEIGHT))
            .mx(px(6.))
            .pr(px(4.))
            .pl(px(8. + depth as f32 * 14.))
            .rounded(px(6.))
            .cursor_pointer()
            .map(|this| if selected { this.bg(p.active) } else { this.hover(move |style| style.bg(hover)) })
            .when(selected, |this| this.child(div().absolute().left(px(-6.)).top(px(6.)).w(px(2.)).h(px(16.)).rounded(px(1.)).bg(p.accent)))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                if this.menu.take().is_some() {
                    cx.notify();
                }
            }))
    }

    fn more_button(&self, p: &Palette, key: &str) -> Stateful<Div> {
        icon_button(p, SharedString::from(format!("more-{key}")), "ui/ellipsis.svg", 13., 22.).invisible().group_hover("tree-row", |style| style.visible())
    }

    fn render_items(&self, p: &Palette, collection_id: i64, parent_id: Option<i64>, depth: usize, rows: &mut Vec<AnyElement>, cx: &mut Context<Self>) {
        let children: Vec<Item> = self.items.iter().filter(|item| item.collection_id == collection_id && item.parent_id == parent_id).cloned().collect();
        for item in children {
            let key = format!("i{}", item.id);
            let selected = self.active_tab == Some(TabKey::Request(item.id));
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
                .text_size(px(13.))
                .text_color(if selected { p.text } else { p.text2 })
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
                        .child(icon(if closed { "ui/chevron-right.svg" } else { "ui/chevron-down.svg" }, 11., p.text3))
                        .child(icon("ui/folder.svg", 13., p.text3))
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
                        .child(method_text(p, &method, 10.).w(px(36.)))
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
                    .child(icon(if closed { "ui/chevron-right.svg" } else { "ui/chevron-down.svg" }, 11., p.text3))
                    .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(collection.name.clone()))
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
        let specs_open = !self.closed.contains("specs");
        let mocks_open = !self.closed.contains("mocks");
        let spec_rows = if specs_open { self.spec_sidebar_rows(p, cx) } else { Vec::new() };
        let mock_rows = if mocks_open { self.mock_sidebar_rows(p, cx) } else { Vec::new() };
        let hover = p.hover;
        let hint = |text: &'static str| div().mx(px(14.)).mb(px(6.)).text_size(px(12.)).text_color(p.text3).child(text);
        div()
            .w(px(self.sidebar_width))
            .flex_none()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(6.))
                    .h(px(TABBAR_HEIGHT))
                    .pl(px(14.))
                    .pr(px(6.))
                    .child(div().text_size(px(12.5)).font_weight(FontWeight::MEDIUM).text_color(p.text2).child("Collections"))
                    .when(!self.collections.is_empty(), |this| this.child(div().text_size(px(12.)).text_color(p.text3).child(self.collections.len().to_string())))
                    .child(div().flex_1())
                    .child(
                        icon_button(p, "collection-new", "ui/plus.svg", 12., 26.)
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
                    .pb(px(8.))
                    .when(self.collections.is_empty(), |this| {
                        this.child(
                            div()
                                .mx(px(14.))
                                .p(px(12.))
                                .rounded(px(8.))
                                .border_1()
                                .border_color(p.border_subtle)
                                .text_size(px(12.5))
                                .text_color(p.text3)
                                .child("No collections yet. Create one or import from Bruno, Postman or cURL."),
                        )
                    })
                    .children(rows),
            )
            .child(
                div()
                    .flex_none()
                    .border_t_1()
                    .border_color(p.border_subtle)
                    .mx(px(14.))
                    .child(div().mx(px(-14.)).child(
                        section_header(p, "specs-header", "API Specs", (!self.specs.rows.is_empty()).then_some(self.specs.rows.len()), specs_open)
                            .hover(move |style| style.bg(hover))
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_closed("specs".into(), cx)))
                            .child(
                                icon_button(p, "spec-open", "ui/plus.svg", 12., 22.)
                                    .tooltip(|window, cx| Tooltip::new("Open API spec").build(window, cx))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        cx.stop_propagation();
                                        this.open_spec_file(window, cx);
                                    })),
                            ),
                    )),
            )
            .when(specs_open, |this| {
                this.child(
                    div()
                        .id("spec-list")
                        .flex_none()
                        .max_h(px(160.))
                        .overflow_y_scroll()
                        .pb(px(6.))
                        .when(self.specs.rows.is_empty(), |this| this.child(hint("Open an OpenAPI 3 file to browse it.")))
                        .children(spec_rows),
                )
            })
            .child(
                div().flex_none().border_t_1().border_color(p.border_subtle).mx(px(14.)).child(div().mx(px(-14.)).child(
                    section_header(p, "mocks-header", "Mock Servers", (!self.mocks.servers.is_empty()).then_some(self.mocks.servers.len()), mocks_open)
                        .hover(move |style| style.bg(hover))
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_closed("mocks".into(), cx)))
                        .child(
                            icon_button(p, "mock-new", "ui/plus.svg", 12., 22.)
                                .tooltip(|window, cx| Tooltip::new("New mock server").build(window, cx))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    cx.stop_propagation();
                                    this.new_mock_server(window, cx);
                                })),
                        ),
                )),
            )
            .when(mocks_open, |this| {
                this.child(
                    div()
                        .id("mock-list")
                        .flex_none()
                        .max_h(px(160.))
                        .overflow_y_scroll()
                        .pb(px(8.))
                        .when(self.mocks.servers.is_empty(), |this| this.child(hint("Serve fake responses on localhost.")))
                        .children(mock_rows),
                )
            })
    }

    fn tab_label(&self, tab: TabKey) -> Option<(Option<String>, String, &'static str)> {
        match tab {
            TabKey::Request(id) => self.item_name(id).map(|(method, name)| (Some(method), name, "")),
            TabKey::Mock(id) => self.mocks.server(id).map(|server| (None, server.name.clone(), "ui/server.svg")),
            TabKey::Spec(id) => self.specs.row(id).map(|row| (None, row.name.clone(), "ui/file.svg")),
            TabKey::Runner(id) => self.runner_target_name(id).map(|name| (None, format!("Run · {name}"), "ui/play.svg")),
        }
    }

    fn render_tabbar(&self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let hover = p.hover;
        let tabs: Vec<AnyElement> = self
            .open_tabs
            .iter()
            .enumerate()
            .filter_map(|(index, tab)| self.tab_label(*tab).map(|label| (index, *tab, label)))
            .map(|(index, tab, (method, name, path))| {
                let active = self.active_tab == Some(tab);
                let sending = matches!(tab, TabKey::Request(id) if matches!(self.responses.get(&id), Some(crate::ui::app::ResponseState::Loading { .. })));
                div()
                    .id(("tab", index))
                    .group("tab")
                    .flex()
                    .flex_shrink(1.)
                    .min_w(px(96.))
                    .items_center()
                    .gap(px(7.))
                    .h(px(30.))
                    .max_w(px(200.))
                    .pl(px(10.))
                    .pr(px(4.))
                    .rounded(px(7.))
                    .cursor_pointer()
                    .map(|this| if active { this.bg(p.panel).border_1().border_color(p.border_subtle) } else { this.hover(move |style| style.bg(hover)) })
                    .on_click(cx.listener(move |this, _, window, cx| this.activate(tab, window, cx)))
                    .on_mouse_down(MouseButton::Middle, cx.listener(move |this, _, window, cx| this.close_tab(tab, window, cx)))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                            let entries = vec![
                                MenuEntry::new("Close tab", move |this, window, cx| this.close_tab(tab, window, cx)),
                                MenuEntry::new("Close other tabs", move |this, window, cx| this.close_other_tabs(tab, window, cx)),
                            ];
                            this.open_menu(event.position, entries, window, cx);
                        }),
                    )
                    .map(|this| match &method {
                        Some(method) => this.child(method_text(p, method, 10.)),
                        None => this.child(icon(path, 12., p.text3)),
                    })
                    .child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(12.5))
                            .font_weight(if active { FontWeight::MEDIUM } else { FontWeight::NORMAL })
                            .text_color(if active { p.text } else { p.text3 })
                            .child(name),
                    )
                    .child(
                        div()
                            .id(("close-tab", index))
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(px(18.))
                            .rounded(px(4.))
                            .when(!active && !sending, |this| this.invisible().group_hover("tab", |style| style.visible()))
                            .hover(move |style| style.bg(hover))
                            .child(if sending { dot(p.accent).into_any_element() } else { icon("ui/close.svg", 9., p.text3).into_any_element() })
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.close_tab(tab, window, cx);
                            })),
                    )
                    .into_any_element()
            })
            .collect();
        let crumbs: Vec<String> = match self.active_tab {
            Some(TabKey::Request(_)) => self.breadcrumb(),
            Some(TabKey::Mock(id)) => vec!["Mock Servers".into(), self.mocks.server(id).map(|server| server.name.clone()).unwrap_or_default()],
            Some(TabKey::Spec(id)) => vec!["API Specs".into(), self.specs.row(id).map(|row| row.name.clone()).unwrap_or_default()],
            Some(TabKey::Runner(id)) => vec!["Runner".into(), self.runner_target_name(id).unwrap_or_default()],
            None => Vec::new(),
        };
        let crumb_count = crumbs.len();
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(2.))
            .h(px(TABBAR_HEIGHT))
            .pr(px(PANEL_MARGIN + 6.))
            .child(div().id("tabs").flex().flex_shrink(1.).items_center().gap(px(2.)).min_w_0().overflow_x_scroll().children(tabs))
            .child(
                icon_button(p, "new-tab", "ui/plus.svg", 12., 26.)
                    .ml(px(4.))
                    .tooltip(|window, cx| Tooltip::new(format!("New request ({})", shortcut("N"))).build(window, cx))
                    .on_click(cx.listener(|this, _, window, cx| this.new_request_here(window, cx))),
            )
            .child(div().flex_1().min_w(px(12.)))
            .child(div().flex().flex_shrink(1.).min_w_0().max_w(px(280.)).overflow_hidden().whitespace_nowrap().items_center().gap(px(6.)).text_size(px(12.)).children(crumbs.into_iter().enumerate().flat_map(|(index, crumb)| {
                let last = index + 1 == crumb_count;
                let separator = (index > 0).then(|| icon("ui/chevron-right.svg", 10., p.text_disabled).into_any_element());
                separator.into_iter().chain(std::iter::once(div().text_color(if last { p.text2 } else { p.text3 }).child(crumb).into_any_element()))
            })))
    }

    fn render_empty(&self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let elevated_hover = p.elevated_hover;
        let card = |id: &'static str, path: &'static str, title: &'static str, text: &'static str, keys: String, accent: bool| {
            div()
                .id(id)
                .flex()
                .flex_col()
                .gap(px(4.))
                .w(px(220.))
                .p(px(14.))
                .rounded(px(10.))
                .border_1()
                .border_color(p.border_subtle)
                .bg(p.elevated)
                .cursor_pointer()
                .hover(move |style| style.bg(elevated_hover))
                .child(div().size(px(32.)).mb(px(8.)).flex().items_center().justify_center().rounded(px(8.)).bg(if accent { p.accent_soft } else { p.hover }).child(icon(path, 14., if accent { p.accent_text } else { p.text2 })))
                .child(div().flex().items_center().justify_between().child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(title)).child(kbd(p, keys)))
                .child(div().text_size(px(12.5)).text_color(p.text3).child(text))
        };
        div()
            .flex()
            .flex_col()
            .size_full()
            .items_center()
            .justify_center()
            .gap(px(10.))
            .child(
                div()
                    .size(px(88.))
                    .mb(px(8.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(22.))
                    .bg(p.elevated)
                    .border_1()
                    .border_color(p.border_subtle)
                    .shadow(crate::theme::shadow(p.accent_glow.opacity(0.7), 0., 60.))
                    .child(img(large_logo(p)).size(px(56.))),
            )
            .child(div().text_size(px(26.)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child("Ready for launch"))
            .child(div().text_size(px(13.)).text_color(p.text2).child("Mars keeps every request in one file on this machine. No account, no cloud."))
            .child(
                div()
                    .flex()
                    .gap(px(12.))
                    .mt(px(18.))
                    .child(card("empty-new", "ui/plus.svg", "New request", "Start from a blank GET.", shortcut("N"), true).on_click(cx.listener(|this, _, window, cx| this.new_request_here(window, cx))))
                    .child(card("empty-import", "ui/download.svg", "Import", "Bruno, Postman, Mars JSON or cURL.", shortcut("O"), false).on_click(cx.listener(|this, _, window, cx| this.open_import(window, cx))))
                    .child(card("empty-spec", "ui/file.svg", "Open API spec", "Browse an OpenAPI 3 file.", shortcut("⇧O"), false).on_click(cx.listener(|this, _, window, cx| this.open_spec_file(window, cx)))),
            )
            .child(div().flex().items_center().gap(px(8.)).mt(px(18.)).text_size(px(12.5)).text_color(p.text3).child("Or paste a cURL command anywhere in the window").child(kbd(p, shortcut("V"))))
    }

    fn render_statusbar(&mut self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let collections = self.collections.len();
        let requests = self.request_count();
        let summary = match self.active_tab {
            Some(TabKey::Mock(id)) => {
                let hits = self.mocks.hits.iter().filter(|hit| hit.server == id).count();
                match (self.mocks.server(id), self.mocks.running.get(&id)) {
                    (Some(server), Some(running)) => format!("{} · listening on :{} · {hits} hits", server.name, running.port),
                    (Some(server), None) => format!("{} · stopped", server.name),
                    _ => String::new(),
                }
            }
            Some(TabKey::Spec(id)) => self.specs.row(id).map(|row| format!("{} · {}", row.name, row.path)).unwrap_or_default(),
            Some(TabKey::Runner(_)) => self.runner_summary(),
            _ => format!(
                "{collections} {} · {requests} {}",
                if collections == 1 { "collection" } else { "collections" },
                if requests == 1 { "request" } else { "requests" }
            ),
        };
        let (text, error) = match &self.notice {
            Some((text, error)) => (text.clone(), *error),
            None => (summary, false),
        };
        let (hover, text_color) = (p.hover, p.text);
        let status_button = |id: &'static str, path: &'static str, label: &'static str, keys: Option<String>, active: bool| {
            div()
                .id(id)
                .flex()
                .items_center()
                .gap(px(6.))
                .h(px(22.))
                .px(px(6.))
                .rounded(px(5.))
                .cursor_pointer()
                .text_color(if active { p.text } else { p.text3 })
                .when(active, |this| this.bg(p.hover))
                .hover(move |style| style.bg(hover).text_color(text_color))
                .child(icon(path, 12., if active { p.text } else { p.text3 }))
                .child(label)
                .when_some(keys, |this, keys| this.child(kbd(p, keys)))
        };
        div()
            .id("statusbar")
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .h(px(STATUS_HEIGHT))
            .pl(px(14.))
            .pr(px(PANEL_MARGIN + 4.))
            .text_size(px(12.))
            .text_color(if error { p.danger } else { p.text3 })
            .child(
                div()
                    .id("status-text")
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .when(self.notice.is_some(), |this| {
                        this.cursor_pointer().on_click(cx.listener(|this, _, _, cx| {
                            this.notice = None;
                            cx.notify();
                        }))
                    })
                    .child(text),
            )
            .child(status_button("status-search", "ui/search.svg", "Search", Some(shortcut("K")), false).on_click(cx.listener(|this, _, window, cx| this.open_search(window, cx))))
            .child(status_button("status-devtools", "ui/terminal.svg", "DevTools", Some(shortcut("J")), self.devtools.open).on_click(cx.listener(|this, _, _, cx| this.toggle_devtools(cx))))
            .child(div().pl(px(6.)).font_family(MONO_FONT).text_size(px(11.5)).text_color(p.text3).child(concat!("v", env!("CARGO_PKG_VERSION"))))
    }

    fn drag_handle(&self, p: &Palette, id: &'static str, drag: Drag, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let active = self.drag == Some(drag);
        let accent = p.accent;
        let vertical = drag == Drag::DevTools;
        div()
            .id(id)
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .map(|this| if vertical { this.h(px(PANEL_GAP)).w_full().cursor_row_resize() } else { this.w(px(5.)).h_full().cursor_col_resize() })
            .group("handle")
            .child(
                div()
                    .map(|this| if vertical { this.h(px(2.)).w(px(36.)).rounded(px(1.)) } else { this.w(px(1.)).h_full() })
                    .bg(if active { accent.opacity(0.6) } else { gpui_kit::transparent_black() })
                    .group_hover("handle", move |style| style.bg(accent.opacity(0.45))),
            )
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
                this.drag = Some(drag);
                cx.stop_propagation();
                cx.notify();
            }))
    }

    fn panel(&self, p: &Palette) -> Div {
        div().flex().flex_col().min_h_0().overflow_hidden().bg(p.panel).rounded(px(10.)).border_1().border_color(p.border_subtle).shadow(crate::theme::shadow(p.shadow.opacity(0.4), 1., 2.))
    }

    pub fn paste_curl_from_clipboard(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            return false;
        };
        if !text.trim_start().starts_with("curl") {
            return false;
        }
        self.inputs.curl.update(cx, |state, cx| state.set_value(text.clone(), window, cx));
        self.import_curl(window, cx);
        true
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
        let content = match self.active_tab {
            Some(TabKey::Request(_)) if self.selected().is_some() => self.render_request(&p, cx),
            Some(TabKey::Mock(_)) => self.render_mock(&p, cx),
            Some(TabKey::Spec(_)) => self.render_spec(&p, cx),
            Some(TabKey::Runner(id)) => self.render_runner(id, &p, cx),
            _ => self.render_empty(&p, cx).into_any_element(),
        };
        let titlebar = self.render_titlebar(&p, cx);
        let sidebar = self.render_sidebar(&p, cx);
        let sidebar_handle = self.drag_handle(&p, "sidebar-handle", Drag::Sidebar, cx);
        let tabbar = self.render_tabbar(&p, cx);
        let devtools = self.render_devtools(&p, cx);
        let devtools_handle = self.devtools.open.then(|| self.drag_handle(&p, "devtools-handle", Drag::DevTools, cx).into_any_element());
        let statusbar = self.render_statusbar(&p, cx);
        let menu = self.render_menu(&p, cx);
        let dialog = self.render_dialog(&p, cx);
        let dragging = self.drag;
        let main_panel = self.panel(&p).flex_1().child(content);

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
            .bg(p.window)
            .map(|this| match dragging {
                Some(Drag::DevTools) => this.cursor_row_resize(),
                Some(_) => this.cursor_col_resize(),
                None => this,
            })
            .on_action(cx.listener(|this, _: &crate::ui::actions::NewRequest, window, cx| this.new_request_here(window, cx)))
            .on_action(cx.listener(|this, _: &crate::ui::actions::NewCollection, window, cx| this.new_collection(window, cx)))
            .on_action(cx.listener(|this, _: &crate::ui::actions::ImportFile, window, cx| this.open_import(window, cx)))
            .on_action(cx.listener(|this, _: &crate::ui::actions::OpenApiSpec, window, cx| this.open_spec_file(window, cx)))
            .on_action(cx.listener(|this, _: &crate::ui::actions::NewMockServer, window, cx| this.new_mock_server(window, cx)))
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
            .on_action(cx.listener(|this, _: &crate::ui::actions::UseGhosttyTheme, _, cx| this.set_theme(ThemeName::Ghostty, cx)))
            .on_action(cx.listener(|this, _: &crate::ui::actions::UseNormalTheme, _, cx| this.set_theme(ThemeName::Normal, cx)))
            .on_action(cx.listener(|this, _: &crate::ui::actions::UseGalaxyTheme, _, cx| this.set_theme(ThemeName::Galaxy, cx)))
            .on_action(cx.listener(|this, _: &crate::ui::actions::UseDaylightTheme, _, cx| this.set_theme(ThemeName::Daylight, cx)))
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, cx| {
                if this.drag.is_some() {
                    this.drag_to(event.position, window, cx);
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, cx| this.end_drag(cx)))
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                let key = event.keystroke.key.as_str();
                let secondary = event.keystroke.modifiers.secondary(cx);
                if matches!(this.dialog, Some(Dialog::Search { .. })) && (key == "down" || key == "up") {
                    this.move_search(if key == "down" { 1 } else { -1 }, cx);
                    cx.stop_propagation();
                } else if key == "escape" && (this.close_overlay(cx) || this.cancel_send(window, cx)) {
                    cx.stop_propagation();
                } else if key == "enter" && secondary && this.dialog.is_none() && this.selected().is_some() {
                    this.send(window, cx);
                    cx.stop_propagation();
                } else if key == "enter" && matches!(this.dialog, Some(Dialog::Confirm { .. })) {
                    this.submit_confirm(window, cx);
                    cx.stop_propagation();
                } else if key == "v" && secondary && this.dialog.is_none() && this.focus.is_focused(window) && this.paste_curl_from_clipboard(window, cx) {
                    cx.stop_propagation();
                }
            }))
            .child(div().absolute().top_0().left_0().right_0().h(px(180.)).bg(linear_gradient(180., linear_color_stop(p.glow, 0.), linear_color_stop(p.glow.opacity(0.), 1.))))
            .child(titlebar)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(sidebar)
                    .child(sidebar_handle)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(tabbar)
                            .child(div().flex().flex_col().flex_1().min_h_0().mr(px(PANEL_MARGIN)).child(main_panel).children(devtools_handle).children(devtools.map(|devtools| self.panel(&p).flex_none().h(px(self.devtools.height)).child(devtools)))),
                    ),
            )
            .child(statusbar)
            .children(menu)
            .children(dialog)
    }
}
