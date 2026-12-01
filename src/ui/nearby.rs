use crate::backend::import::parse_json_file;
use crate::backend::nearby::{self, Host, HostEvent, Peer, Scanner};
use crate::theme::{MONO_FONT, Palette};
use crate::ui::app::{Dialog, MarsApp};
use crate::ui::widgets::{Tone, button, empty_note, icon, section_label};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use std::net::SocketAddr;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

pub struct Nearby {
    me: String,
    host: Option<(Host, Receiver<HostEvent>)>,
    sent: Vec<String>,
    locked: bool,
    scanner: Result<Scanner, String>,
    peers: Vec<Peer>,
    picked: Option<SocketAddr>,
    code: Entity<InputState>,
    receiving: bool,
    _poller: Task<()>,
    _subscription: Subscription,
}

impl MarsApp {
    pub fn open_nearby(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        let code = cx.new(|cx| InputState::new(window, cx).placeholder("6-digit code"));
        let subscription = cx.subscribe_in(&code, window, |this, _, event: &InputEvent, window, cx| match event {
            InputEvent::Change => cx.notify(),
            InputEvent::PressEnter { .. } => this.receive_nearby(window, cx),
            _ => {}
        });
        let poller = cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            loop {
                cx.background_executor().timer(Duration::from_millis(300)).await;
                if !matches!(this.update(cx, |this, cx| this.poll_nearby(cx)), Ok(true)) {
                    break;
                }
            }
        });
        self.dialog = Some(Dialog::Nearby(Nearby {
            me: nearby::device_name(),
            host: None,
            sent: Vec::new(),
            locked: false,
            scanner: nearby::scan(),
            peers: Vec::new(),
            picked: None,
            code,
            receiving: false,
            _poller: poller,
            _subscription: subscription,
        }));
        cx.notify();
    }

    fn poll_nearby(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(Dialog::Nearby(state)) = &mut self.dialog else {
            return false;
        };
        let own_port = state.host.as_ref().map(|(host, _)| host.port);
        let peers: Vec<Peer> = match &state.scanner {
            Ok(scanner) => scanner.peers().into_iter().filter(|peer| !(peer.name == state.me && Some(peer.address.port()) == own_port)).collect(),
            Err(_) => Vec::new(),
        };
        let mut changed = peers != state.peers;
        state.peers = peers;
        if state.picked.is_some_and(|picked| !state.peers.iter().any(|peer| peer.address == picked)) {
            state.picked = None;
            changed = true;
        }
        let mut notes = Vec::new();
        if let Some((_, events)) = &state.host {
            while let Ok(event) = events.try_recv() {
                match event {
                    HostEvent::Sent(from) => {
                        notes.push(format!("Shared the workspace with {from}"));
                        state.sent.push(from);
                    }
                    HostEvent::Locked => state.locked = true,
                }
                changed = true;
            }
        }
        for note in notes {
            self.notify_ok(note);
        }
        if changed {
            cx.notify();
        }
        true
    }

    pub fn share_nearby(&mut self, cx: &mut Context<Self>) {
        let Some((workspace, payload)) = self.export_content(None) else {
            return;
        };
        let Some(Dialog::Nearby(state)) = &mut self.dialog else {
            return;
        };
        state.host = None;
        state.sent.clear();
        state.locked = false;
        let (sender, events) = channel();
        let result = nearby::host(state.me.clone(), workspace, payload, sender).map(|host| state.host = Some((host, events)));
        self.report(result);
        cx.notify();
    }

    pub fn stop_sharing_nearby(&mut self, cx: &mut Context<Self>) {
        if let Some(Dialog::Nearby(state)) = &mut self.dialog {
            state.host = None;
            state.locked = false;
        }
        cx.notify();
    }

    pub fn receive_nearby(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Dialog::Nearby(state)) = &mut self.dialog else {
            return;
        };
        let code = state.code.read(cx).value().trim().to_string();
        let Some(address) = state.picked.filter(|_| !code.is_empty() && !state.receiving) else {
            return;
        };
        state.receiving = true;
        let client = self.client.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx.background_executor().spawn(async move { nearby::fetch(&client, address, &code) }).await;
            let _ = this.update_in(cx, |this, window, cx| {
                let Some(Dialog::Nearby(state)) = &mut this.dialog else {
                    return;
                };
                state.receiving = false;
                let outcome = result.and_then(|content| parse_json_file(&content)).and_then(|payload| this.import_payload(payload, window, cx));
                this.report(outcome);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub fn render_nearby(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let Some(Dialog::Nearby(state)) = &self.dialog else {
            return div().into_any_element();
        };
        let hover = p.hover;
        let can_receive = state.picked.is_some() && !state.receiving && !state.code.read(cx).value().trim().is_empty();
        let text = |value: String| div().text_size(px(12.5)).text_color(p.text3).child(value);

        let send = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(section_label(p, "Send"))
            .child(text("Share this workspace with Mars on another computer.".into()))
            .map(|this| match &state.host {
                Some(_) if state.locked => this
                    .child(div().text_size(px(12.5)).text_color(p.danger).child("Too many wrong codes. Sharing stopped."))
                    .child(button(p, "nearby-share", "Share again", Tone::Primary, false).on_click(cx.listener(|this, _, _, cx| this.share_nearby(cx)))),
                Some((host, _)) => this
                    .child(
                        div()
                            .py(px(14.))
                            .flex()
                            .justify_center()
                            .rounded(px(10.))
                            .bg(p.elevated)
                            .border_1()
                            .border_color(p.border_subtle)
                            .font_family(MONO_FONT)
                            .text_size(px(30.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child(format!("{} {}", &host.code[..3], &host.code[3..])),
                    )
                    .child(text(format!("Shown as \"{}\". Pick it on the other computer and type this code.", state.me)))
                    .when(!state.sent.is_empty(), |this| this.child(div().text_size(px(12.5)).text_color(p.success).child(format!("Sent to {}", state.sent.join(", ")))))
                    .child(button(p, "nearby-stop", "Stop sharing", Tone::Secondary, false).on_click(cx.listener(|this, _, _, cx| this.stop_sharing_nearby(cx)))),
                None => this.child(button(p, "nearby-share", "Start sharing", Tone::Primary, false).on_click(cx.listener(|this, _, _, cx| this.share_nearby(cx)))),
            });

        let peers = div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .min_h(px(120.))
            .map(|this| match &state.scanner {
                Err(error) => this.child(div().py(px(12.)).text_size(px(12.5)).text_color(p.danger).child(error.clone())),
                Ok(_) if state.peers.is_empty() => this.child(empty_note(p, "Looking for Mars on this network…")),
                Ok(_) => this.children(state.peers.iter().enumerate().map(|(index, peer)| {
                    let address = peer.address;
                    let selected = state.picked == Some(address);
                    div()
                        .id(("nearby-peer", index))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .h(px(34.))
                        .px(px(10.))
                        .rounded(px(6.))
                        .cursor_pointer()
                        .map(|this| if selected { this.bg(p.active).text_color(p.text) } else { this.text_color(p.text2).hover(move |style| style.bg(hover)) })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(Dialog::Nearby(state)) = &mut this.dialog {
                                state.picked = Some(address);
                            }
                            cx.notify();
                        }))
                        .child(icon("ui/network.svg", 13., p.text3))
                        .child(div().text_size(px(13.)).child(peer.name.clone()))
                        .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(12.)).text_color(p.text3).child(peer.workspace.clone()))
                        .child(div().font_family(MONO_FONT).text_size(px(11.5)).text_color(p.text3).child(address.ip().to_string()))
                })),
            });

        let receive = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(section_label(p, "Receive"))
            .child(peers)
            .child(Self::filled_input(p, &state.code))
            .child(
                button(p, "nearby-receive", if state.receiving { "Receiving…" } else { "Receive and import" }, Tone::Primary, !can_receive)
                    .when(can_receive, |this| this.on_click(cx.listener(|this, _, window, cx| this.receive_nearby(window, cx)))),
            );

        let body = div().flex().gap(px(20.)).child(send).child(div().w(px(1.)).bg(p.border_subtle)).child(receive).into_any_element();
        let footer = div().flex().gap(px(8.)).child(self.cancel_button(p, "Close", cx)).into_any_element();
        let subtitle = div().text_size(px(12.5)).text_color(p.text2).child("Both computers need Mars open on the same Wi-Fi or network.").into_any_element();
        self.dialog_frame(p, "Nearby", Some(subtitle), 720., body, footer, cx)
    }
}
