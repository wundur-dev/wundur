//! Questions on the side (`/btw`, see [`wundur_core::aside`]): the message box's switch for
//! sending one, and the card over the box with the answers, follow-ups and "Add to message".
//! Shown only for an agent that takes them.

use super::*;
use gpui_kit::component::Disableable;
use gpui_kit::component::checkbox::Checkbox;
use wundur_core::aside;

/// The side question parts of the message box.
pub(super) struct AsideBox {
    /// The message being written goes as a side question.
    pub on: bool,
    /// The card's own box, for a follow-up.
    follow: Entity<TextareaState>,
    scroll: ScrollHandle,
    _sub: Subscription,
}

impl AsideBox {
    pub(super) fn new(window: &mut Window, cx: &mut Context<ChatPanel>) -> Self {
        let follow = cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, 4).placeholder("Ask a follow-up").submit_on_enter(true));
        let sub = cx.subscribe_in(&follow, window, |p, _, ev: &InputEvent, window, cx| {
            if let InputEvent::PressEnter { shift: false, .. } = ev {
                p.ask_follow_up(window, cx);
            }
        });
        Self { on: false, follow, scroll: ScrollHandle::new(), _sub: sub }
    }
}

impl ChatPanel {
    fn takes_asides(&self, cx: &App) -> bool {
        self.agent.is_none() && self.session.read(cx).takes_asides()
    }

    /// The message box's text as its draft is kept: a side question with its `/btw`, so it is
    /// still one after a restart.
    pub(super) fn draft_text(&self, cx: &App) -> String {
        let text = self.input.read(cx).value().to_string();
        if self.aside.on && !text.trim().is_empty() { format!("/{} {text}", aside::COMMAND) } else { text }
    }

    /// A `/btw ` typed (or picked from the `/` list) at the start of the message turns the
    /// switch on and leaves the box, so there is one place that says what the message is.
    /// `whole`: the message is being sent, so a `/btw` alone counts.
    pub(super) fn take_btw(&mut self, whole: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.takes_asides(cx) {
            return;
        }
        let Some(len) = aside::command_len(&self.input.read(cx).value(), whole) else { return };
        self.input.update(cx, |s, cx| {
            let end = s.selected_range().end.saturating_sub(len);
            s.set_selected_range(0..len, cx);
            s.replace("", window, cx);
            s.set_selected_range(end..end, cx);
        });
        self.aside.on = true;
        cx.notify();
    }

    fn set_aside(&mut self, on: bool, cx: &mut Context<Self>) {
        self.aside.on = on;
        self.keep_draft_soon(cx);
        cx.notify();
    }

    /// Backspace at the very start of the box: a side question is an ordinary message again.
    /// True when the key was used.
    pub(super) fn aside_backspace(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.aside.on || self.input.read(cx).selected_range() != (0..0) {
            return false;
        }
        self.set_aside(false, cx);
        true
    }

    /// `/btw` sent to an agent that takes no side questions (and has no command of that name
    /// itself): said, rather than sent as a message it would act on. True when it was that.
    pub(super) fn refuse_btw(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.takes_asides(cx)
            || aside::command_len(&self.input.read(cx).value(), true).is_none()
            || self.slash_choices.as_ref().is_some_and(|c| c.iter().any(|c| c.name == aside::COMMAND))
        {
            return false;
        }
        let name = self.session.read(cx).backend.name();
        self.say(format!("Side questions don't work with {name} yet. Remove /btw to send this as a message."), window, cx);
        true
    }

    fn say(&self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        gpui_kit::component::WindowExt::push_notification(window, SharedString::from(text), cx);
    }

    /// Send what the message box holds as a side question. What can't go now stays in the box.
    pub(super) fn send_aside(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.placed_images(cx).is_empty() {
            self.say("Side questions can't take images yet. Remove them, or untick btw to send a message.".into(), window, cx);
            return;
        }
        let typed = self.input.read(cx).value().to_string();
        let text = wundur_core::paste::without_markers(&paste::expand(&typed, &self.pastes, true));
        if text.trim().is_empty() {
            return;
        }
        if let Err(why) = self.session.update(cx, |s, cx| s.ask_aside(&text, cx)) {
            self.say(why, window, cx);
            return;
        }
        self.aside.on = false;
        self.empty_box(window, cx);
        self.aside.scroll.scroll_to_bottom();
    }

    fn ask_follow_up(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.aside.follow.read(cx).value().to_string();
        if text.trim().is_empty() {
            return;
        }
        if let Err(why) = self.session.update(cx, |s, cx| s.ask_aside(&text, cx)) {
            self.say(why, window, cx);
            return;
        }
        self.aside.follow.update(cx, |s, cx| s.set_value("", window, cx));
        self.aside.scroll.scroll_to_bottom();
        cx.notify();
    }

    fn dismiss_aside(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.aside.follow.update(cx, |s, cx| s.set_value("", window, cx));
        self.session.update(cx, |s, cx| s.dismiss_aside(cx));
        self.focus_input(window, cx);
        cx.notify();
    }

    /// The answers into the message box, as one token, for the person to write what to do
    /// about them: the agent's main thread has not seen them.
    fn aside_to_message(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(text) = self.session.read(cx).aside.as_text() else { return };
        self.aside.on = false;
        self.paste_as(text, "Side answer", window, cx);
        self.dismiss_aside(window, cx);
    }

    /// Tests: `on`, `off`, `follow <text>`, `add`, `dismiss`; then how things stand.
    pub fn test_aside(&mut self, arg: &str, window: &mut Window, cx: &mut Context<Self>) -> String {
        match arg.split_once(' ').unwrap_or((arg, "")) {
            ("on", _) => self.set_aside(true, cx),
            ("off", _) => self.set_aside(false, cx),
            ("follow", text) => {
                let text = text.to_string();
                self.aside.follow.update(cx, |s, cx| s.set_value(text, window, cx));
                self.ask_follow_up(window, cx);
            }
            ("add", _) => self.aside_to_message(window, cx),
            ("dismiss", _) => self.dismiss_aside(window, cx),
            _ => {}
        }
        format!("on={} box={:?} {:?}", self.aside.on, self.input.read(cx).value(), self.session.read(cx).aside.exchanges())
    }

    /// The switch by the send button: there while the agent works and something is written, or
    /// once it is on.
    pub(super) fn render_aside_switch(&self, busy: bool, has_text: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.takes_asides(cx) || !(self.aside.on || (busy && has_text)) {
            return None;
        }
        let name = self.session.read(cx).backend.name();
        let tip = format!("Ask on the side: {name} answers from what it knows and keeps working");
        Some(
            div()
                .id("aside-switch")
                .mr_1()
                .child(Checkbox::new("aside-on").small().label(aside::COMMAND).checked(self.aside.on).on_click(cx.listener(|p, on: &bool, window, cx| {
                    p.set_aside(*on, cx);
                    p.focus_input(window, cx);
                })))
                .tooltip(move |w, cx| gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(w, cx))
                .into_any_element(),
        )
    }

    /// Send, while the message is a side question: said on the button.
    pub(super) fn render_ask_aside(&self, has_text: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        (self.aside.on && self.takes_asides(cx)).then(|| {
            Button::new("ask-aside")
                .small()
                .primary()
                .label("Ask on the side")
                .disabled(!has_text)
                .tooltip("Ask on the side (Enter)")
                .on_click(cx.listener(|p, _, window, cx| p.send_composed(window, cx)))
                .into_any_element()
        })
    }

    /// The side questions and their answers, over the message box.
    pub(super) fn render_aside(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let session = self.session.read(cx);
        if self.agent.is_some() || session.aside.is_empty() {
            return None;
        }
        let exchanges = session.aside.exchanges().to_vec();
        let pending = session.aside.pending().is_some();
        let answered = !session.aside.answered().is_empty();
        let theme = cx.theme();
        let (border, muted, fg, bg, red) = (theme.border, theme.muted_foreground, theme.foreground, theme.popover, theme.red);
        let mut said = div().id("aside-said").max_h(px(320.)).overflow_y_scroll().track_scroll(&self.aside.scroll).px_3().pb_2().flex().flex_col().gap_3();
        for e in exchanges {
            let answer = match e.answer {
                None => div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_sm()
                    .text_color(muted)
                    .child(self.small_spinner("aside", muted))
                    .child("Thinking…")
                    .into_any_element(),
                Some(Ok(text)) => self.markdown(SharedString::from(format!("{}-answer", e.id)), &text, cx),
                Some(Err(why)) => div().text_sm().text_color(red).child(why).into_any_element(),
            };
            said = said.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(fg).child(e.question))
                    .child(answer),
            );
        }
        let card = div()
            .w_full()
            .mb_2()
            .rounded(px(14.))
            .border_1()
            .border_color(border)
            .bg(bg)
            .shadow_md()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .pl_3()
                    .pr_1()
                    .py_1()
                    .child(div().flex_1().text_xs().text_color(muted).child("On the side · not part of the chat"))
                    .when(answered, |d| {
                        d.child(
                            Button::new("aside-add")
                                .xsmall()
                                .ghost()
                                .label("Add to message")
                                .tooltip("Put this in the message box, to send to the chat")
                                .on_click(cx.listener(|p, _, window, cx| p.aside_to_message(window, cx))),
                        )
                    })
                    .child(
                        Button::new("aside-close")
                            .xsmall()
                            .ghost()
                            .icon(gpui_kit::assets::IconName::Close)
                            .tooltip("Dismiss")
                            .on_click(cx.listener(|p, _, window, cx| p.dismiss_aside(window, cx))),
                    ),
            )
            .child(said)
            // Its answer first: a follow-up is asked of what came before it.
            .when(!pending, |d| d.child(div().on_action(cx.listener(|_, _: &Enter, _, _| {})).px_1().border_t_1().border_color(border).child(Textarea::new(&self.aside.follow).appearance(false).text_sm())));
        Some(div().w_full().max_w(px(COLUMN)).child(card).into_any_element())
    }
}
