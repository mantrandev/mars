use crate::backend::db::Entity as Kind;
use crate::backend::model::{AuthMode, BodyMode, Item, ItemKind, Named};
use crate::theme::{BORDER, FONT_SIZE, GRID_STEP, MENU_WIDTH, PALETTE, SIDEBAR_WIDTH, SMALL, alpha, color, hard_shadow, hsla, method_color, mono_font, status_color};
use crate::ui::app::{Dialog, METHODS, MarsApp, MenuEntry, RequestTab, ResponseState, ResponseTab};
use crate::ui::widgets::{Tone, button, card, flag, kicker, select_box, tab};
use gpui_kit::component::input::{Editor, Input, Textarea};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

fn format_size(bytes: usize) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1_048_576 {
        format!("{:.1} KB", bytes as f64 / 1024.)
    } else {
        format!("{:.2} MB", bytes as f64 / 1_048_576.)
    }
}

fn grid_paper() -> impl IntoElement {
    canvas(
        |_, _, _| {},
        |bounds, _, window, _| {
            let line = hsla(PALETTE.grid);
            let step = px(GRID_STEP);
            let mut x = bounds.origin.x;
            while x < bounds.origin.x + bounds.size.width {
                window.paint_quad(fill(Bounds::new(point(x, bounds.origin.y), size(px(0.5), bounds.size.height)), line));
                x += step;
            }
            let mut y = bounds.origin.y;
            while y < bounds.origin.y + bounds.size.height {
                window.paint_quad(fill(Bounds::new(point(bounds.origin.x, y), size(bounds.size.width, px(0.5))), line));
                y += step;
            }
        },
    )
    .absolute()
    .size_full()
}

impl MarsApp {
    fn render_topbar(&mut self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let workspace_name = self.workspace().map(|workspace| workspace.name.clone()).unwrap_or_default();
        let environment_name = self
            .environments
            .iter()
            .find(|environment| Some(environment.id) == self.environment_id)
            .map(|environment| environment.name.clone())
            .unwrap_or_else(|| "No environment".into());
        let has_workspace = self.workspace_id.is_some();
        let can_delete = has_workspace && self.workspaces.len() > 1;

        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(12.))
            .py(px(8.))
            .bg(color(PALETTE.white))
            .border_b(px(BORDER))
            .border_color(color(PALETTE.ink))
            .child(div().mr(px(10.)).font_weight(FontWeight::BOLD).text_color(color(PALETTE.rust)).child("M A R S"))
            .child(kicker("WORKSPACE"))
            .child(select_box("workspace-select", workspace_name, px(200.)).on_click(cx.listener(|this, event: &ClickEvent, window, cx| {
                let entries = this
                    .workspaces
                    .iter()
                    .map(|workspace| {
                        let id = workspace.id;
                        MenuEntry::new(workspace.name.clone(), move |this, window, cx| this.switch_workspace(id, window, cx)).active(Some(id) == this.workspace_id)
                    })
                    .collect();
                this.open_menu(event.position(), entries, window, cx);
            })))
            .child(button("workspace-new", "＋", Tone::Normal, false).on_click(cx.listener(|this, _, window, cx| this.new_workspace(window, cx))))
            .child(button("workspace-rename", "Rename", Tone::Normal, !has_workspace).when(has_workspace, |this| {
                this.on_click(cx.listener(|this, _, window, cx| {
                    if let Some(workspace) = this.workspace().cloned() {
                        this.rename(Kind::Workspace, workspace.id, &workspace.name, window, cx);
                    }
                }))
            }))
            .child(
                button("workspace-delete", "Delete", Tone::Normal, !can_delete)
                    .when(can_delete, |this| this.on_click(cx.listener(|this, _, _, cx| this.delete_workspace(cx)))),
            )
            .child(div().flex_1())
            .child(kicker("ENV"))
            .child(select_box("environment-select", environment_name, px(180.)).on_click(cx.listener(|this, event: &ClickEvent, window, cx| {
                let mut entries = vec![MenuEntry::new("No environment", |this, _, cx| this.select_environment(None, cx)).active(this.environment_id.is_none())];
                entries.extend(this.environments.iter().map(|environment| {
                    let id = environment.id;
                    MenuEntry::new(environment.name.clone(), move |this, _, cx| this.select_environment(Some(id), cx)).active(Some(id) == this.environment_id)
                }));
                this.open_menu(event.position(), entries, window, cx);
            })))
            .child(button("environment-edit", "Edit", Tone::Normal, false).on_click(cx.listener(|this, _, window, cx| this.open_environments(window, cx))))
            .child(button("import", "Import", Tone::Normal, false).on_click(cx.listener(|this, _, window, cx| this.open_import(window, cx))))
            .child(button("export", "Export", Tone::Normal, false).on_click(cx.listener(|this, _, _, cx| this.export(None, cx))))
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

    fn tree_row(&self, key: String, depth: usize, cx: &mut Context<Self>) -> Stateful<Div> {
        div()
            .id(SharedString::from(key))
            .group("row")
            .flex()
            .items_center()
            .gap(px(6.))
            .pl(px(10. + depth as f32 * 14.))
            .pr(px(6.))
            .py(px(4.))
            .border_l(px(3.))
            .border_color(alpha(0x00000000))
            .cursor_pointer()
            .hover(|style| style.bg(color(PALETTE.mut_bg)))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                if this.menu.take().is_some() {
                    cx.notify();
                }
            }))
    }

    fn more_button(id: SharedString) -> Stateful<Div> {
        div()
            .id(id)
            .px(px(4.))
            .text_color(color(PALETTE.ink_soft))
            .invisible()
            .group_hover("row", |style| style.visible())
            .hover(|style| style.text_color(color(PALETTE.rust)))
            .child("⋯")
    }

    fn render_items(&self, collection_id: i64, parent_id: Option<i64>, depth: usize, rows: &mut Vec<AnyElement>, cx: &mut Context<Self>) {
        let children: Vec<Item> = self.items.iter().filter(|item| item.collection_id == collection_id && item.parent_id == parent_id).cloned().collect();
        for item in children {
            let key = format!("i{}", item.id);
            let entries_for = item.clone();
            let menu_for = item.clone();
            let name = div().flex_1().overflow_hidden().whitespace_nowrap().text_ellipsis().child(item.name.clone());
            let more = Self::more_button(format!("more-{key}").into()).on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                cx.stop_propagation();
                let entries = this.item_entries(&menu_for);
                this.open_menu(event.position(), entries, window, cx);
            }));
            let row = self.tree_row(key.clone(), depth, cx).on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    let entries = this.item_entries(&entries_for);
                    this.open_menu(event.position, entries, window, cx);
                }),
            );
            if item.kind == ItemKind::Folder {
                let closed = self.closed.contains(&key);
                let toggle_key = key.clone();
                rows.push(
                    row.on_click(cx.listener(move |this, _, _, cx| this.toggle_closed(toggle_key.clone(), cx)))
                        .child(div().w(px(10.)).text_color(color(PALETTE.ink_soft)).child(if closed { "▸" } else { "▾" }))
                        .child(name)
                        .child(more)
                        .into_any_element(),
                );
                if !closed {
                    self.render_items(collection_id, Some(item.id), depth + 1, rows, cx);
                }
            } else {
                let method = item.data.as_ref().map(|data| data.method.clone()).unwrap_or_else(|| "GET".into());
                let selected = Some(item.id) == self.selected_id;
                let id = item.id;
                rows.push(
                    row.when(selected, |this| this.bg(color(PALETTE.rust_soft)).border_color(color(PALETTE.rust)))
                        .on_click(cx.listener(move |this, _, window, cx| this.select(id, window, cx)))
                        .child(
                            div()
                                .w(px(34.))
                                .flex_none()
                                .text_size(px(9.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(color(method_color(&method)))
                                .child(method.chars().take(4).collect::<String>()),
                        )
                        .child(name)
                        .child(more)
                        .into_any_element(),
                );
            }
        }
    }

    fn render_sidebar(&mut self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let mut rows: Vec<AnyElement> = Vec::new();
        for collection in self.collections.clone() {
            let key = format!("c{}", collection.id);
            let closed = self.closed.contains(&key);
            let toggle_key = key.clone();
            let right_click = collection.clone();
            let more_for = collection.clone();
            rows.push(
                self.tree_row(key.clone(), 0, cx)
                    .font_weight(FontWeight::BOLD)
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle_closed(toggle_key.clone(), cx)))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                            let entries = this.collection_entries(&right_click);
                            this.open_menu(event.position, entries, window, cx);
                        }),
                    )
                    .child(div().w(px(10.)).text_color(color(PALETTE.ink_soft)).child(if closed { "▸" } else { "▾" }))
                    .child(div().flex_1().overflow_hidden().whitespace_nowrap().text_ellipsis().child(collection.name.clone()))
                    .child(Self::more_button(format!("more-{key}").into()).on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        let entries = this.collection_entries(&more_for);
                        this.open_menu(event.position(), entries, window, cx);
                    })))
                    .into_any_element(),
            );
            if !closed {
                self.render_items(collection.id, None, 1, &mut rows, cx);
            }
        }

        div()
            .w(px(SIDEBAR_WIDTH))
            .flex_none()
            .flex()
            .flex_col()
            .bg(color(PALETTE.panel))
            .border_r(px(BORDER))
            .border_color(color(PALETTE.ink))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(10.))
                    .py(px(8.))
                    .border_b(px(BORDER))
                    .border_color(color(PALETTE.grid))
                    .child(kicker("COLLECTIONS"))
                    .child(button("collection-new", "＋", Tone::Ghost, false).on_click(cx.listener(|this, _, window, cx| this.new_collection(window, cx)))),
            )
            .child(
                div()
                    .id("tree")
                    .flex_1()
                    .overflow_y_scroll()
                    .py(px(4.))
                    .when(self.collections.is_empty(), |this| {
                        this.child(div().p(px(12.)).text_color(color(PALETTE.ink_soft)).child("No collections yet. Create one or import."))
                    })
                    .children(rows),
            )
    }

    fn mode_select(&self, id: &'static str, label: &'static str) -> Stateful<Div> {
        select_box(id, label, px(200.))
    }

    fn render_editor(&mut self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let item = self.selected().cloned().expect("selected request");
        let data = item.data.clone().unwrap_or_default();
        let sending = self.is_sending();
        let can_send = !sending && !data.url.trim().is_empty();
        let counts = |tab: RequestTab| match tab {
            RequestTab::Params => data.params.iter().filter(|row| row.is_active()).count(),
            RequestTab::Headers => data.headers.iter().filter(|row| row.is_active()).count(),
            RequestTab::Body => usize::from(data.body.mode != BodyMode::None),
            RequestTab::Auth => usize::from(data.auth.mode != AuthMode::None),
        };

        let method = data.method.clone();
        let tab_body = match self.request_tab {
            RequestTab::Params => div().child(self.inputs.params.clone()).into_any_element(),
            RequestTab::Headers => div().child(self.inputs.headers.clone()).into_any_element(),
            RequestTab::Body => div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .flex_1()
                .min_h_0()
                .child(self.mode_select("body-mode", data.body.mode.label()).on_click(cx.listener(|this, event: &ClickEvent, window, cx| {
                    let current = this.selected_data().map(|data| data.body.mode).unwrap_or_default();
                    let entries = BodyMode::ALL
                        .into_iter()
                        .map(|mode| MenuEntry::new(mode.label(), move |this, window, cx| this.set_body_mode(mode, window, cx)).active(mode == current))
                        .collect();
                    this.open_menu(event.position(), entries, window, cx);
                })))
                .when(data.body.mode == BodyMode::Form, |this| this.child(self.inputs.form.clone()))
                .when(!matches!(data.body.mode, BodyMode::None | BodyMode::Form), |this| {
                    this.child(div().flex_1().min_h(px(120.)).child(Editor::new(&self.inputs.body).h_full()))
                })
                .into_any_element(),
            RequestTab::Auth => div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(self.mode_select("auth-mode", data.auth.mode.label()).on_click(cx.listener(|this, event: &ClickEvent, window, cx| {
                    let current = this.selected_data().map(|data| data.auth.mode).unwrap_or_default();
                    let entries = AuthMode::ALL
                        .into_iter()
                        .map(|mode| MenuEntry::new(mode.label(), move |this, window, cx| this.set_auth_mode(mode, window, cx)).active(mode == current))
                        .collect();
                    this.open_menu(event.position(), entries, window, cx);
                })))
                .when(data.auth.mode == AuthMode::Bearer, |this| this.child(Input::new(&self.inputs.token)))
                .when(data.auth.mode == AuthMode::Basic, |this| {
                    this.child(
                        div()
                            .flex()
                            .gap(px(8.))
                            .child(div().flex_1().child(Input::new(&self.inputs.username)))
                            .child(div().flex_1().child(Input::new(&self.inputs.password).mask_toggle())),
                    )
                })
                .into_any_element(),
        };

        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(12.))
            .h(relative(0.46))
            .min_h(px(220.))
            .bg(alpha(0xEDF0F4B3))
            .border_b(px(BORDER))
            .border_color(color(PALETTE.ink))
            .child(kicker(item.name.clone()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .id("method")
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .px(px(8.))
                            .py(px(5.))
                            .bg(color(PALETTE.white))
                            .border(px(BORDER))
                            .border_r(px(0.))
                            .border_color(color(PALETTE.ink))
                            .font_weight(FontWeight::BOLD)
                            .text_color(color(method_color(&method)))
                            .cursor_pointer()
                            .child(method.clone())
                            .child(div().text_color(color(PALETTE.ink_soft)).child("▾"))
                            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                                let current = this.selected_data().map(|data| data.method).unwrap_or_default();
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
                                this.open_menu(event.position(), entries, window, cx);
                            })),
                    )
                    .child(div().flex_1().child(Input::new(&self.inputs.url)))
                    .child(
                        div().ml(px(8.)).min_w(px(84.)).child(
                            button("send", if sending { "Sending…" } else { "Send" }, Tone::Primary, !can_send)
                                .when(can_send, |this| this.on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))),
                        ),
                    ),
            )
            .child(div().flex().gap(px(6.)).children(RequestTab::ALL.into_iter().map(|request_tab| {
                tab(request_tab.label(), request_tab.label(), counts(request_tab), request_tab == self.request_tab).on_click(cx.listener(move |this, _, _, cx| {
                    this.request_tab = request_tab;
                    cx.notify();
                }))
            })))
            .child(div().id("tab-body").flex().flex_col().flex_1().min_h_0().overflow_y_scroll().child(tab_body))
    }

    fn render_response(&mut self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let shell = div().flex().flex_col().flex_1().min_h_0().gap(px(8.)).p(px(12.));
        let empty = |text: AnyElement| shell_center(text);
        match self.selected_id.and_then(|id| self.responses.get(&id)) {
            None => empty(
                div()
                    .flex()
                    .gap(px(8.))
                    .child("Send the request to see a response.")
                    .child(div().font_weight(FontWeight::BOLD).text_color(color(PALETTE.ink)).child(if cfg!(target_os = "macos") { "⌘ Enter" } else { "Ctrl Enter" }))
                    .into_any_element(),
            )
            .into_any_element(),
            Some(ResponseState::Loading) => empty(div().child("Sending…").into_any_element()).into_any_element(),
            Some(ResponseState::Failed(_)) => shell
                .child(flag("Request failed", true))
                .child(output_frame().child(Editor::new(&self.inputs.response_body).readonly(true).appearance(false).h_full()))
                .into_any_element(),
            Some(ResponseState::Done(response)) => {
                let tone = status_color(response.status);
                let header_count = response.headers.len();
                let response_tab = self.response_tab;
                let editor = if response_tab == ResponseTab::Body { &self.inputs.response_body } else { &self.inputs.response_headers };
                let empty_body = response_tab == ResponseTab::Body && response.body.is_empty();
                shell
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(14.))
                            .text_size(px(SMALL))
                            .text_color(color(PALETTE.ink_soft))
                            .child(
                                div()
                                    .px(px(8.))
                                    .py(px(3.))
                                    .bg(color(PALETTE.white))
                                    .border(px(BORDER))
                                    .border_color(color(tone))
                                    .text_color(color(tone))
                                    .font_weight(FontWeight::BOLD)
                                    .child(format!("{} {}", response.status, response.status_text)),
                            )
                            .child(meta("TIME", format!("{} ms", response.duration_ms)))
                            .child(meta("SIZE", format_size(response.size)))
                            .child(div().flex_1())
                            .child(tab("response-body", "Body", 0, response_tab == ResponseTab::Body).on_click(cx.listener(|this, _, _, cx| {
                                this.response_tab = ResponseTab::Body;
                                cx.notify();
                            })))
                            .child(tab("response-headers", "Headers", header_count, response_tab == ResponseTab::Headers).on_click(cx.listener(|this, _, _, cx| {
                                this.response_tab = ResponseTab::Headers;
                                cx.notify();
                            }))),
                    )
                    .child(if empty_body {
                        output_frame().p(px(10.)).text_color(color(PALETTE.ink_soft)).child("Empty body").into_any_element()
                    } else {
                        output_frame().child(Editor::new(editor).readonly(true).appearance(false).h_full()).into_any_element()
                    })
                    .into_any_element()
            }
        }
    }

    fn render_blank(&self) -> impl IntoElement + use<> {
        div()
            .m_auto()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(10.))
            .child(div().text_size(px(34.)).font_weight(FontWeight::BOLD).text_color(color(PALETTE.rust)).child("M A R S"))
            .child(div().text_color(color(PALETTE.ink_soft)).child("Select a request, or create a collection to start."))
    }

    fn render_statusbar(&mut self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (text, hot) = match &self.notice {
            Some((text, error)) => (text.clone(), *error),
            None => (format!("{} collections · {} requests", self.collections.len(), self.request_count()), false),
        };
        div()
            .id("statusbar")
            .px(px(12.))
            .py(px(5.))
            .text_size(px(10.5))
            .whitespace_nowrap()
            .overflow_hidden()
            .text_ellipsis()
            .border_t(px(BORDER))
            .border_color(color(PALETTE.ink))
            .map(|this| if hot { this.bg(color(PALETTE.rust)).text_color(color(PALETTE.white)).cursor_pointer() } else { this.bg(color(PALETTE.white)).text_color(color(PALETTE.ink_soft)) })
            .on_click(cx.listener(|this, _, _, cx| {
                this.notice = None;
                cx.notify();
            }))
            .child(text)
    }

    fn render_menu(&mut self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let menu = self.menu.as_ref()?;
        Some(
            div()
                .id("menu-backdrop")
                .absolute()
                .inset_0()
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
                        .w(px(MENU_WIDTH))
                        .py(px(2.))
                        .bg(color(PALETTE.white))
                        .border(px(BORDER))
                        .border_color(color(PALETTE.ink))
                        .shadow(hard_shadow(4.))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .children(menu.entries.iter().enumerate().map(|(index, entry)| {
                            div()
                                .id(("menu-item", index))
                                .px(px(10.))
                                .py(px(6.))
                                .cursor_pointer()
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .text_ellipsis()
                                .map(|this| {
                                    if entry.active {
                                        this.bg(color(PALETTE.ink)).text_color(color(PALETTE.white))
                                    } else {
                                        this.text_color(color(if entry.danger { PALETTE.rust } else { PALETTE.ink })).hover(|style| style.bg(color(PALETTE.mut_bg)))
                                    }
                                })
                                .on_click(cx.listener(move |this, _, window, cx| this.run_menu_entry(index, window, cx)))
                                .child(entry.label.clone())
                        })),
                ),
        )
    }

    fn modal(&self, title: &str, wide: bool, body: AnyElement, footer: Option<AnyElement>, cx: &mut Context<Self>) -> AnyElement {
        div()
            .id("overlay")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(alpha(PALETTE.overlay))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                this.dialog = None;
                cx.notify();
            }))
            .child(
                div()
                    .id("modal")
                    .w(px(if wide { 720. } else { 380. }))
                    .max_h(relative(0.86))
                    .flex()
                    .flex_col()
                    .bg(color(PALETTE.paper))
                    .border(px(1.5))
                    .border_color(color(PALETTE.ink))
                    .shadow(hard_shadow(6.))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px(px(12.))
                            .py(px(8.))
                            .bg(color(PALETTE.white))
                            .border_b(px(BORDER))
                            .border_color(color(PALETTE.ink))
                            .font_weight(FontWeight::BOLD)
                            .child(title.to_uppercase())
                            .child(button("modal-close", "×", Tone::Ghost, false).on_click(cx.listener(|this, _, _, cx| {
                                this.dialog = None;
                                cx.notify();
                            }))),
                    )
                    .child(div().id("modal-body").p(px(14.)).flex().flex_col().gap(px(10.)).overflow_y_scroll().child(body))
                    .when_some(footer, |this, footer| {
                        this.child(
                            div()
                                .flex()
                                .items_center()
                                .justify_end()
                                .gap(px(8.))
                                .px(px(12.))
                                .py(px(10.))
                                .border_t(px(BORDER))
                                .border_color(color(PALETTE.grid))
                                .child(footer),
                        )
                    }),
            )
            .into_any_element()
    }

    fn render_dialog(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let dialog = self.dialog.as_ref()?;
        Some(match dialog {
            Dialog::Prompt { title, input, .. } => {
                let title = title.to_string();
                let body = Input::new(input).into_any_element();
                let footer = div()
                    .flex()
                    .gap(px(8.))
                    .child(button("prompt-cancel", "Cancel", Tone::Normal, false).on_click(cx.listener(|this, _, _, cx| {
                        this.dialog = None;
                        cx.notify();
                    })))
                    .child(button("prompt-save", "Save", Tone::Primary, false).on_click(cx.listener(|this, _, window, cx| this.submit_prompt(window, cx))))
                    .into_any_element();
                self.modal(&title, false, body, Some(footer), cx)
            }
            Dialog::Confirm { message, .. } => {
                let body = div().text_color(color(PALETTE.ink_soft)).child(message.clone()).into_any_element();
                let footer = div()
                    .flex()
                    .gap(px(8.))
                    .child(button("confirm-cancel", "Cancel", Tone::Normal, false).on_click(cx.listener(|this, _, _, cx| {
                        this.dialog = None;
                        cx.notify();
                    })))
                    .child(button("confirm-delete", "Delete", Tone::Danger, false).on_click(cx.listener(|this, _, window, cx| this.submit_confirm(window, cx))))
                    .into_any_element();
                self.modal("Confirm", false, body, Some(footer), cx)
            }
            Dialog::Environments => {
                let draft_id = self.env_draft_id;
                let list = div()
                    .id("env-list")
                    .w(px(180.))
                    .flex_none()
                    .bg(color(PALETTE.white))
                    .border(px(BORDER))
                    .border_color(color(PALETTE.ink))
                    .overflow_y_scroll()
                    .children(self.environments.iter().map(|environment| {
                        let picked = environment.clone();
                        let active = Some(environment.id) == draft_id;
                        div()
                            .id(("env", environment.id as u64))
                            .px(px(10.))
                            .py(px(7.))
                            .cursor_pointer()
                            .map(|this| if active { this.bg(color(PALETTE.ink)).text_color(color(PALETTE.white)) } else { this.hover(|style| style.bg(color(PALETTE.mut_bg))) })
                            .on_click(cx.listener(move |this, _, window, cx| this.load_env_draft(Some(picked.clone()), window, cx)))
                            .child(environment.name.clone())
                    }))
                    .child(
                        div()
                            .id("env-new")
                            .px(px(10.))
                            .py(px(7.))
                            .cursor_pointer()
                            .map(|this| if draft_id.is_none() { this.bg(color(PALETTE.ink)).text_color(color(PALETTE.white)) } else { this.hover(|style| style.bg(color(PALETTE.mut_bg))) })
                            .on_click(cx.listener(|this, _, window, cx| this.load_env_draft(None, window, cx)))
                            .child("＋ New"),
                    );
                let body = div()
                    .flex()
                    .gap(px(12.))
                    .min_h(px(280.))
                    .child(list)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .child(Input::new(&self.inputs.env_name))
                            .child(div().text_color(color(PALETTE.ink_soft)).child("Use a variable anywhere in a request as {{name}}."))
                            .child(self.inputs.env_variables.clone()),
                    )
                    .into_any_element();
                let can_save = !self.inputs.env_name.read(cx).value().trim().is_empty();
                let footer = div()
                    .flex()
                    .flex_1()
                    .gap(px(8.))
                    .when(draft_id.is_some(), |this| {
                        this.child(button("env-delete", "Delete", Tone::Danger, false).on_click(cx.listener(|this, _, window, cx| this.delete_environment(window, cx))))
                    })
                    .child(div().flex_1())
                    .child(button("env-close", "Close", Tone::Normal, false).on_click(cx.listener(|this, _, _, cx| {
                        this.dialog = None;
                        cx.notify();
                    })))
                    .child(
                        button("env-save", "Save", Tone::Primary, !can_save)
                            .when(can_save, |this| this.on_click(cx.listener(|this, _, window, cx| this.save_environment(window, cx)))),
                    )
                    .into_any_element();
                self.modal("Environments", true, body, Some(footer), cx)
            }
            Dialog::Import => {
                let has_curl = !self.inputs.curl.read(cx).value().trim().is_empty();
                let body = div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex()
                            .gap(px(10.))
                            .child(
                                card()
                                    .flex_1()
                                    .min_w_0()
                                    .child(kicker("FILE"))
                                    .child(div().font_weight(FontWeight::BOLD).text_size(px(13.5)).child("Export file"))
                                    .child(div().text_color(color(PALETTE.ink_soft)).child("A Bruno export (.zip or .yml), a Postman Collection v2.1, or a Mars export (.json)."))
                                    .child(button("import-file", "Choose file", Tone::Normal, false).on_click(cx.listener(|this, _, window, cx| this.import_file(window, cx)))),
                            )
                            .child(
                                card()
                                    .flex_1()
                                    .min_w_0()
                                    .child(kicker("FOLDER"))
                                    .child(div().font_weight(FontWeight::BOLD).text_size(px(13.5)).child("Bruno collection"))
                                    .child(div().text_color(color(PALETTE.ink_soft)).child("A folder with bruno.json or opencollection.yml. Reads .bru and .yml requests."))
                                    .child(button("import-bruno", "Choose folder", Tone::Normal, false).on_click(cx.listener(|this, _, window, cx| this.import_bruno(window, cx)))),
                            ),
                    )
                    .child(
                        card()
                            .child(kicker("CURL"))
                            .child(div().w_full().child(Textarea::new(&self.inputs.curl)))
                            .child(
                                button("import-curl", "Add request", Tone::Primary, !has_curl)
                                    .when(has_curl, |this| this.on_click(cx.listener(|this, _, window, cx| this.import_curl(window, cx)))),
                            ),
                    )
                    .into_any_element();
                let footer = button("import-close", "Close", Tone::Normal, false)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.dialog = None;
                        cx.notify();
                    }))
                    .into_any_element();
                self.modal("Import", true, body, Some(footer), cx)
            }
        })
    }
}

fn shell_center(content: AnyElement) -> Div {
    div().flex().flex_1().min_h_0().items_center().justify_center().p(px(12.)).text_color(color(PALETTE.ink_soft)).child(content)
}

fn output_frame() -> Div {
    div().flex_1().min_h_0().bg(color(PALETTE.white)).border(px(BORDER)).border_color(color(PALETTE.ink))
}

fn meta(label: &'static str, value: String) -> Div {
    div().flex().gap(px(4.)).child(div().font_weight(FontWeight::BOLD).text_color(color(PALETTE.ink)).child(label)).child(value)
}

impl Render for MarsApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let main = if self.selected().is_some() {
            div().flex().flex_col().size_full().child(self.render_editor(cx)).child(self.render_response(cx)).into_any_element()
        } else {
            div().flex().size_full().child(self.render_blank()).into_any_element()
        };
        let menu = self.render_menu(cx);
        let dialog = self.render_dialog(cx);

        div()
            .id("mars")
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .font_family(mono_font())
            .text_size(px(FONT_SIZE))
            .line_height(px(FONT_SIZE * 1.5))
            .text_color(color(PALETTE.ink))
            .bg(color(PALETTE.paper))
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                let key = event.keystroke.key.as_str();
                if key == "escape" && this.close_overlay(cx) {
                    cx.stop_propagation();
                } else if key == "enter" && event.keystroke.modifiers.secondary(cx) && this.dialog.is_none() && this.selected().is_some() {
                    this.send(window, cx);
                    cx.stop_propagation();
                }
            }))
            .child(self.render_topbar(cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.render_sidebar(cx))
                    .child(div().relative().flex_1().min_w_0().flex().flex_col().child(grid_paper()).child(main)),
            )
            .child(self.render_statusbar(cx))
            .children(menu)
            .children(dialog)
    }
}
