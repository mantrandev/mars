use crate::theme::{MENU_WIDTH, MONO_FONT, Palette, ThemeName, shadow_lg, shadow_md};
use crate::ui::app::{Dialog, EnvScope, MarsApp, Run, SearchHit, TabKey};
use crate::ui::shell::shortcut;
use crate::ui::widgets::{Tone, button, dot, empty_note, icon, icon_button, kbd, method_chip, title};
use gpui_kit::component::input::{Input, InputState, Textarea};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use std::rc::Rc;

pub enum PaletteItem {
    Request(SearchHit),
    Action { label: String, path: &'static str, keys: Option<String>, run: Run },
}

fn action(label: impl Into<String>, path: &'static str, keys: Option<String>, run: impl Fn(&mut MarsApp, &mut Window, &mut Context<MarsApp>) + 'static) -> PaletteItem {
    PaletteItem::Action { label: label.into(), path, keys, run: Rc::new(run) }
}

impl MarsApp {
    pub fn palette_items(&self, query: &str) -> Vec<PaletteItem> {
        let mut items: Vec<PaletteItem> = self.search_hits(query).into_iter().map(PaletteItem::Request).collect();
        let mut actions = vec![
            action("New request", "ui/plus.svg", Some(shortcut("N")), |this, window, cx| this.new_request_here(window, cx)),
            action("New collection", "ui/folder.svg", Some(shortcut("⇧N")), |this, window, cx| this.new_collection(window, cx)),
            action("Import…", "ui/download.svg", Some(shortcut("O")), |this, window, cx| this.open_import(window, cx)),
            action("Share with a nearby computer…", "ui/network.svg", None, |this, window, cx| this.open_nearby(window, cx)),
            action("Open API spec…", "ui/file.svg", Some(shortcut("⇧O")), |this, window, cx| this.open_spec_file(window, cx)),
            action("New mock server", "ui/server.svg", None, |this, window, cx| this.new_mock_server(window, cx)),
            action("Edit environments…", "ui/layers.svg", Some(shortcut("E")), |this, window, cx| this.open_environments(window, cx)),
            action("Toggle DevTools", "ui/terminal.svg", Some(shortcut("J")), |this, _, cx| this.toggle_devtools(cx)),
        ];
        let current_collection = self.current_collection_id();
        for environment in &self.environments {
            let id = environment.id;
            match environment.collection_id {
                None => actions.push(action(format!("Switch global environment: {}", environment.name), "ui/globe.svg", None, move |this, _, cx| this.select_environment(Some(id), cx))),
                Some(collection_id) if Some(collection_id) == current_collection => {
                    actions.push(action(format!("Switch environment: {}", environment.name), "ui/database.svg", None, move |this, _, cx| this.select_collection_environment(collection_id, Some(id), cx)))
                }
                Some(_) => {}
            }
        }
        for collection in &self.collections {
            let id = collection.id;
            actions.push(action(format!("Run collection: {}", collection.name), "ui/play.svg", None, move |this, window, cx| this.open_runner(id, window, cx)));
        }
        for server in &self.mocks.servers {
            let id = server.id;
            let verb = if self.mocks.running.contains_key(&id) { "Stop" } else { "Start" };
            actions.push(action(format!("{verb} mock server: {}", server.name), "ui/server.svg", None, move |this, _, cx| this.toggle_mock(id, cx)));
        }
        for name in ThemeName::ALL {
            actions.push(action(format!("Theme: {}", name.label()), if name == ThemeName::Daylight { "ui/sun.svg" } else { "ui/moon.svg" }, None, move |this, _, cx| this.set_theme(name, cx)));
        }
        let needle = query.trim().to_lowercase();
        items.extend(actions.into_iter().filter(|item| match item {
            PaletteItem::Action { label, .. } => needle.is_empty() || label.to_lowercase().contains(&needle),
            PaletteItem::Request(_) => true,
        }));
        items
    }

    pub fn render_menu(&mut self, p: &Palette, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let menu = self.menu.as_ref()?;
        let hover = p.hover;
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
                        .bg(p.overlay)
                        .border_1()
                        .border_color(p.border)
                        .rounded(px(8.))
                        .shadow(shadow_md(p))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .children(menu.entries.iter().enumerate().flat_map(|(index, entry)| {
                            let separator = (entry.danger || entry.separated).then(|| div().h(px(1.)).mx(px(4.)).my(px(4.)).bg(p.border_subtle).into_any_element());
                            let row = div()
                                .id(("menu-item", index))
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .h(px(30.))
                                .px(px(8.))
                                .rounded(px(5.))
                                .text_size(px(13.))
                                .text_color(if entry.danger { p.danger } else { p.text })
                                .cursor_pointer()
                                .whitespace_nowrap()
                                .hover(move |style| style.bg(hover))
                                .child(div().w(px(12.)).flex_none().when(entry.active, |this| this.child(icon("ui/check.svg", 12., p.accent_text))))
                                .child(entry.label.clone())
                                .on_click(cx.listener(move |this, _, window, cx| this.run_menu_entry(index, window, cx)))
                                .into_any_element();
                            separator.into_iter().chain(std::iter::once(row))
                        })),
                ),
        )
    }

    fn scope_tabs(&self, p: &Palette, id: &'static str, scope: EnvScope, cx: &mut Context<Self>, pick: impl Fn(&mut MarsApp, EnvScope, &mut Window, &mut Context<MarsApp>) + 'static) -> Div {
        let pick = Rc::new(pick);
        let tab = |value: EnvScope, path: &'static str, label: &'static str| {
            let selected = value == scope;
            let pick = pick.clone();
            div()
                .id((id, value as usize))
                .flex()
                .items_center()
                .gap(px(6.))
                .h(px(32.))
                .px(px(4.))
                .border_b_2()
                .border_color(if selected { p.accent } else { p.overlay.opacity(0.) })
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(if selected { p.text } else { p.text3 })
                .cursor_pointer()
                .child(icon(path, 13., if selected { p.text } else { p.text3 }))
                .child(label)
                .on_click(cx.listener(move |this, _, window, cx| pick(this, value, window, cx)))
        };
        div().flex().gap(px(16.)).child(tab(EnvScope::Collection, "ui/database.svg", "Collection")).child(tab(EnvScope::Global, "ui/globe.svg", "Global"))
    }

    pub fn render_env_picker(&mut self, p: &Palette, cx: &mut Context<Self>) -> Option<AnyElement> {
        let picker = self.env_picker.as_ref()?;
        let (position, scope, search) = (picker.position, picker.scope, picker.search.clone());
        let needle = search.read(cx).value().trim().to_lowercase();
        let has_collection = self.current_collection_id().is_some();
        let selected = match scope {
            EnvScope::Collection => self.collection_environment().map(|environment| environment.id),
            EnvScope::Global => self.global_environment().map(|environment| environment.id),
        };
        let environments: Vec<(i64, String)> = self
            .scoped_environments(scope)
            .into_iter()
            .filter(|environment| needle.is_empty() || environment.name.to_lowercase().contains(&needle))
            .map(|environment| (environment.id, environment.name))
            .collect();
        let hover = p.hover;
        let row = |key: u64, label: String, active: bool, muted: bool| {
            div()
                .id(("env-pick", key))
                .flex()
                .items_center()
                .h(px(30.))
                .px(px(10.))
                .rounded(px(6.))
                .text_size(px(13.))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .cursor_pointer()
                .map(|this| if active { this.bg(p.active).text_color(p.accent_text).font_weight(FontWeight::MEDIUM) } else { this.text_color(if muted { p.text2 } else { p.text }).hover(move |style| style.bg(hover)) })
                .child(label)
        };
        let list = if scope == EnvScope::Collection && !has_collection {
            empty_note(p, "Open a request to pick its collection environment").into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap(px(1.))
                .child(row(0, "No environment".into(), selected.is_none(), true).on_click(cx.listener(move |this, _, _, cx| this.pick_environment(scope, None, cx))))
                .children(environments.into_iter().map(|(id, name)| row(id as u64, name, selected == Some(id), false).on_click(cx.listener(move |this, _, _, cx| this.pick_environment(scope, Some(id), cx)))))
                .into_any_element()
        };
        Some(
            div()
                .id("env-picker-backdrop")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                    this.env_picker = None;
                    cx.notify();
                }))
                .child(
                    div()
                        .id("env-picker")
                        .absolute()
                        .left(position.x)
                        .top(position.y)
                        .w(px(260.))
                        .flex()
                        .flex_col()
                        .bg(p.overlay)
                        .border_1()
                        .border_color(p.border)
                        .rounded(px(10.))
                        .shadow(shadow_md(p))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(div().px(px(12.)).pt(px(6.)).child(self.scope_tabs(p, "env-picker-scope", scope, cx, |this, value, _, cx| this.set_picker_scope(value, cx))))
                        .child(
                            div()
                                .m(px(8.))
                                .h(px(32.))
                                .px(px(9.))
                                .flex()
                                .items_center()
                                .gap(px(7.))
                                .rounded(px(7.))
                                .border_1()
                                .border_color(p.border)
                                .text_size(px(13.))
                                .child(icon("ui/search.svg", 13., p.text3))
                                .child(Input::new(&search).appearance(false).h(px(30.))),
                        )
                        .child(div().id("env-picker-list").max_h(px(280.)).overflow_y_scroll().px(px(6.)).pb(px(6.)).child(list))
                        .child(
                            div()
                                .id("env-picker-configure")
                                .flex()
                                .items_center()
                                .justify_center()
                                .gap(px(7.))
                                .h(px(38.))
                                .border_t_1()
                                .border_color(p.border_subtle)
                                .text_size(px(13.))
                                .text_color(p.text2)
                                .cursor_pointer()
                                .hover(move |style| style.bg(hover))
                                .child(icon("ui/settings.svg", 13., p.text3))
                                .child("Configure")
                                .on_click(cx.listener(move |this, _, window, cx| this.open_environments_in(scope, window, cx))),
                        ),
                )
                .into_any_element(),
        )
    }

    pub fn dialog_frame(&self, p: &Palette, heading: &str, subtitle: Option<AnyElement>, width: f32, body: AnyElement, footer: AnyElement, cx: &mut Context<Self>) -> AnyElement {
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
                    .bg(p.overlay)
                    .border_1()
                    .border_color(p.border)
                    .rounded(px(14.))
                    .shadow(shadow_lg(p))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_start()
                            .justify_between()
                            .pt(px(18.))
                            .pb(px(12.))
                            .pl(px(20.))
                            .pr(px(14.))
                            .child(div().flex().flex_col().gap(px(4.)).child(title(p, heading.to_string())).children(subtitle))
                            .child(icon_button(p, "dialog-close", "ui/close.svg", 11., 26.).on_click(cx.listener(|this, _, _, cx| {
                                this.dialog = None;
                                cx.notify();
                            }))),
                    )
                    .child(div().id("dialog-body").flex_1().min_h_0().overflow_y_scroll().px(px(20.)).pb(px(16.)).flex().flex_col().gap(px(12.)).child(body))
                    .child(div().flex().flex_none().items_center().justify_end().gap(px(8.)).px(px(20.)).py(px(14.)).border_t_1().border_color(p.border_subtle).child(footer)),
            )
            .into_any_element()
    }

    pub fn cancel_button(&self, p: &Palette, label: &'static str, cx: &mut Context<Self>) -> Stateful<Div> {
        button(p, "dialog-cancel", label, Tone::Ghost, false).on_click(cx.listener(|this, _, _, cx| {
            this.dialog = None;
            cx.notify();
        }))
    }

    pub fn filled_input(p: &Palette, input: &Entity<InputState>) -> Div {
        div().h(px(34.)).px(px(10.)).flex().items_center().rounded(px(7.)).bg(p.hover).border_1().border_color(p.border_subtle).text_size(px(13.)).child(Input::new(input).appearance(false).h(px(32.)))
    }

    pub fn render_dialog(&mut self, p: &Palette, cx: &mut Context<Self>) -> Option<AnyElement> {
        let dialog = self.dialog.as_ref()?;
        if let Dialog::Search { input, selected, .. } = dialog {
            let (input, selected) = (input.clone(), *selected);
            return Some(self.render_search(p, &input, selected, cx));
        }
        Some(match dialog {
            Dialog::Prompt { title: heading, input, .. } => {
                let heading = heading.to_string();
                let can_save = !input.read(cx).value().trim().is_empty();
                let body = Self::filled_input(p, input).into_any_element();
                let footer = div()
                    .flex()
                    .gap(px(8.))
                    .child(self.cancel_button(p, "Cancel", cx))
                    .child(button(p, "prompt-save", "Save", Tone::Primary, !can_save).when(can_save, |this| this.on_click(cx.listener(|this, _, window, cx| this.submit_prompt(window, cx)))))
                    .into_any_element();
                self.dialog_frame(p, &heading, None, 420., body, footer, cx)
            }
            Dialog::Confirm { message, .. } => {
                let body = div().text_size(px(13.)).text_color(p.text2).child(message.clone()).into_any_element();
                let footer = div()
                    .flex()
                    .gap(px(8.))
                    .child(self.cancel_button(p, "Cancel", cx))
                    .child(button(p, "confirm-delete", "Delete", Tone::Danger, false).on_click(cx.listener(|this, _, window, cx| this.submit_confirm(window, cx))))
                    .into_any_element();
                self.dialog_frame(p, "Delete?", None, 420., body, footer, cx)
            }
            Dialog::Environments => self.render_environments(p, cx),
            Dialog::Search { .. } => return None,
            Dialog::Import => self.render_import(p, cx),
            Dialog::Nearby(_) => self.render_nearby(p, cx),
        })
    }

    fn render_environments(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let draft_id = self.env_draft_id;
        let scope = self.env_scope;
        let editable = scope == EnvScope::Global || self.current_collection_id().is_some();
        let active_ids: Vec<i64> = self.environment_id.into_iter().chain(self.collection_environments.values().copied()).collect();
        let environments = self.scoped_environments(scope);
        let hover = p.hover;
        let row = |id: ElementId, selected: bool| {
            div().id(id).flex().items_center().gap(px(8.)).h(px(30.)).px(px(10.)).rounded(px(6.)).cursor_pointer().map(|this| if selected { this.bg(p.active).text_color(p.text) } else { this.text_color(p.text2).hover(move |style| style.bg(hover)) })
        };
        let list = div()
            .id("env-list")
            .w(px(190.))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(2.))
            .overflow_y_scroll()
            .child(div().mb(px(8.)).child(self.scope_tabs(p, "env-dialog-scope", scope, cx, |this, value, window, cx| this.set_env_scope(value, window, cx))))
            .when(!editable, |this| this.child(empty_note(p, "Open a request first")))
            .children(environments.iter().map(|environment| {
                let picked = environment.clone();
                let selected = Some(environment.id) == draft_id;
                let is_active = active_ids.contains(&environment.id);
                row(("env", environment.id as u64).into(), selected)
                    .on_click(cx.listener(move |this, _, window, cx| this.load_env_draft(Some(picked.clone()), window, cx)))
                    .child(dot(if is_active { p.success } else { p.text_disabled }))
                    .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(13.)).child(environment.name.clone()))
                    .when(is_active, |this| this.child(div().px(px(6.)).rounded(px(4.)).bg(p.soft(p.success)).text_size(px(11.)).text_color(p.success).child("Active")))
            }))
            .when(editable, |this| this.child(
                row("env-new".into(), draft_id.is_none())
                    .on_click(cx.listener(|this, _, window, cx| this.load_env_draft(None, window, cx)))
                    .child(icon("ui/plus.svg", 12., p.text3))
                    .child(div().text_size(px(13.)).child("New environment")),
            ));
        let (enabled, total) = self.inputs.env_variables.read(cx).active_count(cx);
        let body = div()
            .flex()
            .gap(px(16.))
            .min_h(px(320.))
            .child(list)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(div().flex().flex_col().gap(px(6.)).child(div().text_size(px(12.)).font_weight(FontWeight::MEDIUM).text_color(p.text2).child("Name")).child(Self::filled_input(p, &self.inputs.env_name)))
                    .child(self.inputs.env_variables.clone())
                    .child(div().text_size(px(12.)).text_color(p.text3).child(format!("{enabled} of {total} variables enabled"))),
            )
            .into_any_element();
        let can_save = editable && !self.inputs.env_name.read(cx).value().trim().is_empty();
        let footer = div()
            .flex()
            .flex_1()
            .gap(px(8.))
            .when(draft_id.is_some(), |this| this.child(button(p, "env-delete", "Delete", Tone::Ghost, false).text_color(p.danger).on_click(cx.listener(|this, _, window, cx| this.delete_environment(window, cx)))))
            .child(div().flex_1())
            .child(self.cancel_button(p, "Close", cx))
            .child(button(p, "env-save", "Save", Tone::Primary, !can_save).when(can_save, |this| this.on_click(cx.listener(|this, _, window, cx| this.save_environment(window, cx)))))
            .into_any_element();
        let subtitle = div()
            .flex()
            .items_center()
            .gap(px(4.))
            .text_size(px(12.5))
            .text_color(p.text2)
            .child("Use a variable anywhere in a request as")
            .child(div().px(px(4.)).rounded(px(3.)).bg(p.var_bg).font_family(MONO_FONT).text_size(px(12.)).text_color(p.var_text).child("{{name}}"))
            .child(". Collection values win over global ones.")
            .into_any_element();
        self.dialog_frame(p, "Environments", Some(subtitle), 760., body, footer, cx)
    }

    fn render_import(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let has_curl = !self.inputs.curl.read(cx).value().trim().is_empty();
        let elevated_hover = p.elevated_hover;
        let card = |id: &'static str, path: &'static str, heading: &'static str, text: &'static str| {
            div()
                .id(id)
                .flex()
                .flex_col()
                .gap(px(4.))
                .flex_1()
                .min_w_0()
                .p(px(14.))
                .rounded(px(10.))
                .bg(p.elevated)
                .border_1()
                .border_color(p.border_subtle)
                .cursor_pointer()
                .hover(move |style| style.bg(elevated_hover))
                .child(div().size(px(30.)).mb(px(6.)).flex().items_center().justify_center().rounded(px(8.)).bg(p.hover).child(icon(path, 14., p.text2)))
                .child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(heading))
                .child(div().text_size(px(12.5)).text_color(p.text3).child(text))
        };
        let body = div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(
                div()
                    .flex()
                    .gap(px(10.))
                    .child(card("import-file", "ui/file.svg", "Export file", "Bruno ZIP or YAML, Postman v2.1, or a Mars export.").on_click(cx.listener(|this, _, window, cx| this.import_file(window, cx))))
                    .child(card("import-bruno", "ui/folder.svg", "Bruno folder", "A folder with bruno.json or opencollection.yml.").on_click(cx.listener(|this, _, window, cx| this.import_bruno(window, cx))))
                    .child(card("import-spec", "ui/layers.svg", "OpenAPI spec", "Browse it, then create a collection or a mock.").on_click(cx.listener(|this, _, window, cx| {
                        this.dialog = None;
                        this.open_spec_file(window, cx);
                    })))
                    .child(card("import-nearby", "ui/network.svg", "Nearby computer", "Receive a workspace from Mars on the same network.").on_click(cx.listener(|this, _, window, cx| this.open_nearby(window, cx)))),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(div().text_size(px(12.)).font_weight(FontWeight::MEDIUM).text_color(p.text2).child("cURL command"))
                    .child(div().p(px(6.)).rounded(px(8.)).bg(p.hover).border_1().border_color(p.border_subtle).font_family(MONO_FONT).text_size(px(12.)).child(Textarea::new(&self.inputs.curl).appearance(false))),
            )
            .into_any_element();
        let footer = div()
            .flex()
            .gap(px(8.))
            .child(self.cancel_button(p, "Close", cx))
            .child(button(p, "import-curl", "Add request", Tone::Primary, !has_curl).when(has_curl, |this| this.on_click(cx.listener(|this, _, window, cx| this.import_curl(window, cx)))))
            .into_any_element();
        let subtitle = div().text_size(px(12.5)).text_color(p.text2).child("Everything lands in the current workspace.").into_any_element();
        self.dialog_frame(p, "Import", Some(subtitle), 720., body, footer, cx)
    }

    pub fn render_search(&self, p: &Palette, input: &Entity<InputState>, selected: usize, cx: &mut Context<Self>) -> AnyElement {
        let query = input.read(cx).value().to_string();
        let items = self.palette_items(&query);
        let hover = p.hover;
        let request_count = items.iter().filter(|item| matches!(item, PaletteItem::Request(_))).count();
        let mut rows: Vec<AnyElement> = Vec::new();
        let heading = |text: String| div().flex_none().px(px(12.)).pt(px(8.)).pb(px(4.)).text_size(px(11.5)).font_weight(FontWeight::MEDIUM).text_color(p.text3).child(text).into_any_element();
        if request_count > 0 {
            rows.push(heading(format!("Requests · {request_count}")));
        }
        for (index, item) in items.iter().enumerate() {
            if index == request_count {
                rows.push(heading("Actions".into()));
            }
            let active = index == selected;
            let base = div()
                .id(("palette", index))
                .relative()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(10.))
                .h(px(38.))
                .px(px(10.))
                .rounded(px(7.))
                .cursor_pointer()
                .map(|this| if active { this.bg(p.selected) } else { this.hover(move |style| style.bg(hover)) })
                .when(active, |this| this.child(div().absolute().left(px(-6.)).top(px(9.)).w(px(2.)).h(px(20.)).rounded(px(1.)).bg(p.accent)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    if let Some(Dialog::Search { selected, .. }) = &mut this.dialog {
                        *selected = index;
                    }
                    this.open_search_hit(window, cx);
                }));
            rows.push(match item {
                PaletteItem::Request(hit) => base
                    .child(method_chip(p, &hit.method).w(px(60.)).justify_center())
                    .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(13.)).text_color(p.text).child(hit.name.clone()))
                    .child(div().flex_none().max_w(px(220.)).overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(12.)).text_color(p.text3).child(hit.path.clone()))
                    .when(active, |this| this.child(kbd(p, "↵")))
                    .into_any_element(),
                PaletteItem::Action { label, path, keys, .. } => base
                    .child(div().w(px(24.)).flex().justify_center().child(icon(path, 14., p.text3)))
                    .child(div().flex_1().text_size(px(13.)).text_color(p.text).child(label.clone()))
                    .when_some(keys.clone(), |this, keys| this.child(kbd(p, keys)))
                    .into_any_element(),
            });
        }
        let workspace = self.workspace().map(|workspace| workspace.name.clone()).unwrap_or_default();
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
                    .w(px(640.))
                    .max_h(px(520.))
                    .flex()
                    .flex_col()
                    .bg(p.overlay)
                    .border_1()
                    .border_color(p.border)
                    .rounded(px(12.))
                    .shadow(shadow_lg(p))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .px(px(16.))
                            .h(px(52.))
                            .border_b_1()
                            .border_color(p.border_subtle)
                            .child(icon("ui/search.svg", 16., p.text3))
                            .child(div().flex_1().text_size(px(15.)).child(Input::new(input).appearance(false).h(px(48.))))
                            .child(div().px(px(6.)).h(px(20.)).flex().items_center().rounded(px(4.)).bg(p.hover).text_size(px(11.)).text_color(p.text2).child(workspace))
                            .child(kbd(p, "Esc")),
                    )
                    .child(div().id("search-list").flex_1().min_h_0().flex().flex_col().px(px(6.)).pb(px(6.)).overflow_y_scroll().when(items.is_empty(), |this| this.child(empty_note(p, "Nothing matches."))).children(rows))
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(14.))
                            .px(px(14.))
                            .h(px(38.))
                            .border_t_1()
                            .border_color(p.border_subtle)
                            .text_size(px(12.))
                            .text_color(p.text3)
                            .child(div().flex().items_center().gap(px(6.)).child(kbd(p, "↑")).child(kbd(p, "↓")).child("Navigate"))
                            .child(div().flex().items_center().gap(px(6.)).child(kbd(p, "↵")).child("Open"))
                            .child(div().flex_1())
                            .child(div().flex().items_center().gap(px(6.)).child(kbd(p, "Esc")).child("Close")),
                    ),
            )
            .into_any_element()
    }

    pub fn open_palette_item(&mut self, index: usize, query: &str, window: &mut Window, cx: &mut Context<Self>) {
        let items = self.palette_items(query);
        let Some(item) = items.into_iter().nth(index) else {
            return;
        };
        self.dialog = None;
        match item {
            PaletteItem::Request(hit) => {
                self.reveal(hit.id);
                self.activate(TabKey::Request(hit.id), window, cx);
            }
            PaletteItem::Action { run, .. } => run(self, window, cx),
        }
        cx.notify();
    }
}
