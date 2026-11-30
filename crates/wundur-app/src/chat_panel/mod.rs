//! The chat panel: the conversation rendered natively from the agent's events. Assistant text as markdown,
//! tool calls as collapsible cards, file edits as diffs, permission prompts with Allow and
//! Deny, and a one-line status in the header. Every file reference is a link.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::component::input::{Enter, Escape, IndentInline, MoveDown, MoveUp, InlineToken, TextDecoration, TextDecorationCollection, TextareaMode, InlineTokenContext, Input, InputContent, InputEvent, InputState, Textarea, TextareaState};

use crate::agent_session::{Fill, Spend};
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::menu::DropdownMenu;
use gpui_kit::component::text::TextView;
use gpui_kit::component::{ActiveTheme, Icon, IconName, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::*;
use wundur_core::conversation::{
    AgentStatus, Item, PermissionPrompt, SubAgent, ToolCall,
};
use wundur_core::agent::{Issue, ModelOption};
use wundur_core::diff::{FileDiff, LineKind};
use wundur_core::links::{self, FileIndex};
use wundur_core::compose::{self, ListBreak};
use wundur_core::paste;
use wundur_core::summary;
use wundur_core::conversation::{one_line, to_markdown};

mod agents;
mod asset_card;
mod choice_card;
pub(crate) use make_card::play as play_sound;
mod hosted_card;
mod make_card;
mod manifest_card;
pub use make_card::MakeKind;
mod composer;
mod items;
mod tools;
mod rows;
mod find;
mod latest;
mod undo;

use crate::actions::CopyConversation;
use crate::agent_session::AgentSession;

pub enum ChatPanelEvent {
    OpenFile(PathBuf, Option<u32>),
    /// Open the file as a diff of what the session changed in it.
    OpenDiff(PathBuf),
    /// The session's tab was closed.
    Closed,
    /// Its tab became the shown one.
    Activated,
    /// Watch a subagent (by its tool call id) in its own docked panel.
    OpenAgent(String),
    /// Show a web page in the Web panel.
    OpenWeb(String),
    /// Run a shell command in a terminal tab of the session's folder.
    RunCommand(String),
    /// Show the Changes panel.
    ShowChanges,
    /// Carry on in a new session from a summary of this one.
    FreshStart,
    /// Show a game asset in its tab (its folder).
    OpenAsset(PathBuf),
}

pub struct ChatPanel {
    pub session: Entity<AgentSession>,
    /// The session's number (saved with the layout).
    pub number: usize,
    /// The session's number in the window's list, once known: what's typed in the message box
    /// is kept under it (see `wundur_core::drafts`), and the pending save of it.
    draft: Option<usize>,
    draft_save: Option<Task<()>>,
    /// The waiting message being changed (its id) and the box it's changed in.
    waiting_edit: Option<(u64, Entity<TextareaState>, Subscription)>,
    /// Set when this panel watches one subagent (its tool call id): it shows that subagent's
    /// items instead of the conversation, with no message box.
    pub agent: Option<String>,
    focus: FocusHandle,
    input: Entity<TextareaState>,
    /// The conversation as a virtual list: only the items on screen (and a margin) are built
    /// and laid out; it follows the end while the view is at the bottom.
    list: ListState,
    /// How many items the list knows of.
    list_len: usize,
    /// The list's rows (an item each, a long reply several: see `rows`), how many items they
    /// were made from, and each long reply's pieces.
    rows: Vec<rows::Row>,
    synced_items: usize,
    pieces: rows::PieceCache,
    /// Earlier parts being read (by their start in the session file).
    loading: HashSet<u64>,
    /// Images to send with the next message.
    attachments: Vec<PathBuf>,
    /// Long pastes in the message box, shown there as tokens (`[Pasted text #1 · …]`, see
    /// [`wundur_core::paste`]); paste `n` is `pastes[n - 1]`.
    pastes: Vec<String>,
    /// "Other model…": a field for a model name in place of the model button.
    model_input: Option<(Entity<InputState>, Subscription)>,
    /// The model list box (see `sync_model_select`).
    model_select: Option<composer::ModelSelect>,
    /// What a message starting with `/` can name (skills, commands, the agent's own), read
    /// when the first `/` is typed.
    slash_choices: Option<Rc<Vec<wundur_core::slash::Choice>>>,
    /// The highlighted one in the `/` list, and the query it was for.
    slash_ix: usize,
    slash_query: String,
    /// Escape closed the list for this query.
    slash_closed: bool,
    /// The theme the message box's Markdown was coloured for (dark or not).
    /// The theme (dark or not) and the Settings switch the Markdown marks were made for.
    marked_as: Option<(bool, bool)>,
    /// The message box's Markdown styles (made the first time there is something to mark).
    md_marks: Option<TextDecorationCollection<TextareaMode>>,
    /// A syntax highlighter per language named on a code fence in the message box.
    md_highlighters: HashMap<String, gpui_kit::component::highlighter::SyntaxHighlighter>,
    /// The message box's spelling checker (made the first time there is something to check).
    spelling: Option<crate::spelling::Spelling>,
    /// Its marks under misspelled words.
    spell_marks: Option<gpui_kit::base::input::RangeDecorationCollection<TextareaMode>>,
    /// Speaking a message (see `composer::toggle_voice`).
    voice: composer::Voice,
    /// The next check, a moment after the last change.
    spell_check: Option<Task<()>>,
    /// The word left unchecked by the last check as being typed, and the length of the text
    /// then: checked when the cursor leaves it.
    spell_held: Option<(std::ops::Range<usize>, usize)>,
    /// The Settings switch as last seen (turning it on or off checks again).
    spelled_as: Option<bool>,
    /// Choices made on an open question card, by request: the labels picked for each question.
    picks: HashMap<String, Vec<Vec<String>>>,
    /// The question shown on each open question card (they come one at a time).
    q_step: HashMap<String, usize>,
    /// The known failure whose fixes are being offered.
    fixing: Option<Issue>,
    /// Kinds of failure fixed from this panel (their notices say so).
    fixed: std::collections::HashSet<String>,
    /// Tool cards the user opened (or closed, for diffs which start open).
    toggled: HashSet<String>,
    /// The asset cards' note fields, by asset folder; the new-asset form; the asset store's
    /// revision last drawn (see `asset_card`).
    asset_notes: HashMap<PathBuf, Entity<InputState>>,
    new_asset: Option<asset_card::NewAssetForm>,
    /// The new-asset form for a person signed in to a Wundur account (the hosted flow).
    hosted_form: Option<hosted_card::HostedForm>,
    /// Each hosted asset card's "Refine" box, by the asset's folder.
    refine_notes: HashMap<PathBuf, Entity<gpui_kit::component::input::TextareaState>>,
    /// The asset cards told which chat they're in (see `claim_assets`).
    claimed_assets: HashSet<PathBuf>,
    /// Hosted cards whose Asset brief is open (it starts folded to one line).
    open_briefs: std::collections::HashSet<PathBuf>,
    makes: HashMap<u64, make_card::MakeCard>,
    /// The cards drawn from manifests, by their record's folder, and the ones told which chat
    /// they're in (see `manifest_card`).
    cards: HashMap<PathBuf, manifest_card::CardHost>,
    claimed_cards: HashSet<PathBuf>,
    /// The agent's `ask_to_choose` cards: the files selected and the note box, by question.
    choice_picks: HashMap<u64, Vec<usize>>,
    choice_notes: HashMap<u64, Entity<InputState>>,
    /// Stills of the 3D models they show (`None` while drawing, or when it failed).
    model_stills: HashMap<PathBuf, Option<PathBuf>>,
    /// Cards the agent presented (`present_card`), waiting for the person.
    presented: HashMap<choice_card::Shown, choice_card::Presented>,
    asset_revision: u64,
    pub index: Arc<FileIndex>,
    last_revision: u64,
    /// Turns the spinners and the clocks while something runs, a few steps a second; slower,
    /// and drawing nothing, while the chat is not on screen.
    ticker: Option<Task<()>>,
    on_screen: crate::on_screen::OnScreen,
    /// When the agent became busy with the current turn (for the time on the thinking line).
    busy_since: Option<std::time::Instant>,
    /// The playful word the working line says while this turn thinks, picked as it starts.
    thinking_word: &'static str,
    /// The step the working line's spinner is at, moved on by the ticker: kept apart from the
    /// panel so a step redraws the line, not the chat (see `render_working_line`).
    pulse: Entity<Pulse>,
    /// Where the working line goes, as last laid out (window coordinates).
    working_slot: Rc<std::cell::Cell<Option<Bounds<Pixels>>>>,
    /// The working line's spinner, the system's own where there is one.
    native_spinner: crate::native_spinner::NativeSpinner,
    /// The one a hosted asset card shows while its model is being made (its own, so the
    /// working line's stays where it is).
    card_spinner: crate::native_spinner::NativeSpinner,
    /// The small ones in asset cards (a folded card being made, a version on its way), by
    /// where each is: several can show at once.
    small_spinners: std::cell::RefCell<HashMap<String, crate::native_spinner::NativeSpinner>>,
    /// The panel itself, for what the workspace draws for it (the working line's box).
    me: WeakEntity<ChatPanel>,
    /// Find in the conversation, while its bar shows; the item of the match gone to (marked);
    /// a match waiting for its part to be read in (where the part starts, its item, the offset).
    find: Option<find::FindBar>,
    found: Option<usize>,
    /// While a row draws with the find bar open: the marks for its text (see `find_marks`).
    marking: Option<gpui_kit::base::text::FindMarks>,
    pending_find: Option<(u64, usize, usize)>,
    /// Go to latest, over the conversation while it is scrolled up (see `latest`).
    latest: latest::Latest,
    _subs: Vec<Subscription>,
}

/// How far beyond the visible area the list builds items, so scrolling shows them at once.
const OVERDRAW: f32 = 600.;
/// Items at the end measured again on every change (text streaming in, a result arriving).
const TAIL: usize = 4;
/// The space between the pieces of a reply in pieces: a paragraph's.
const PIECE_GAP: f32 = 12.;

impl EventEmitter<ChatPanelEvent> for ChatPanel {}

/// How often the chat redraws while something runs: the spinners' step and the clocks.
/// Ten a second reads as motion; continuous animation would redraw every frame.
const TICK: std::time::Duration = std::time::Duration::from_millis(100);
/// The ticker's pace while the chat is not shown: enough to notice the work has ended.
const UNSEEN_TICK: std::time::Duration = std::time::Duration::from_secs(1);
const TICKS_PER_SECOND: u32 = 10;
/// The pause in typing after which the message box's spelling is checked.
const SPELL_PAUSE: std::time::Duration = std::time::Duration::from_millis(150);

/// The working line spinner's step.
pub struct Pulse(u32);
/// Steps in a spinner's turn (one turn a little over a second at the tick above).
const SPINNER_STEPS: u32 = 12;

impl ChatPanel {
    pub fn new(
        session: Entity<AgentSession>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // Signed out: the card shows as the chat opens, before anything is sent.
        session.update(cx, |s, cx| s.check_sign_in(cx));
        let placeholder = format!(
            "Message {} (Enter sends, Shift+Enter new line)",
            session.read(cx).backend.name()
        );
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 10)
                .placeholder(placeholder)
                .submit_on_enter(true)
        });
        let s1 = cx.subscribe_in(
            &input,
            window,
            |panel, _, ev: &InputEvent, window, cx| {
                match ev {
                    InputEvent::PressEnter { shift: false, .. } => panel.send_composed(window, cx),
                    // Any edit clears the box's styles: mark the Markdown again, and check
                    // the spelling once typing pauses.
                    InputEvent::Change => {
                        panel.mark_markdown(cx);
                        panel.check_spelling_soon(SPELL_PAUSE, window, cx);
                        panel.keep_draft_soon(cx);
                    }
                    // Leaving the box: the word being typed is done.
                    InputEvent::Blur => panel.check_spelling_soon(std::time::Duration::ZERO, window, cx),
                    _ => {}
                }
            },
        );
        // The cursor left the word held back as being typed: it is checked now.
        let s3 = cx.observe_in(&input, window, |panel, input, window, cx| {
            if let Some((held, len)) = &panel.spell_held {
                let input = input.read(cx);
                let cursor = input.selected_range().start;
                // A change to the text is not a move: that check comes after the pause.
                if input.value().len() == *len && (cursor < held.start || cursor > held.end) {
                    panel.spell_held = None;
                    panel.check_spelling_soon(std::time::Duration::ZERO, window, cx);
                }
            }
        });
        let s2 = cx.observe(&session, |panel, session, cx| {
            match (session.read(cx).chat.busy, panel.busy_since) {
                (true, None) => {
                    panel.busy_since = Some(std::time::Instant::now());
                    panel.thinking_word = items::pick_thinking_word();
                }
                (false, Some(_)) => panel.busy_since = None,
                _ => {}
            }
            let rev = session.read(cx).chat.revision;
            if rev != panel.last_revision {
                panel.last_revision = rev;
                panel.sync_rows(cx);
                let running = clocks_running(&session.read(cx).chat);
                if running && panel.ticker.is_none() {
                    panel.ticker = Some(cx.spawn(
                        async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                            let mut wait = TICK;
                            let mut ticks: u32 = 0;
                            let native = crate::native_spinner::NativeSpinner::available();
                            loop {
                                cx.background_executor().timer(wait).await;
                                let alive = this.update(cx, |p, cx| {
                                    let session = p.session.read(cx);
                                    let still = clocks_running(&session.chat);
                                    // Drawn only where the clocks show: on screen.
                                    let shown = p.on_screen.now();
                                    if shown {
                                        ticks = ticks.wrapping_add(1);
                                        // The working line turns on every tick, drawn apart from
                                        // the chat (where the system turns its own spinner, it
                                        // needs no tick); the chat's own clocks (running calls,
                                        // agents) move once a second.
                                        if !native && p.working_label(cx).is_some() {
                                            p.pulse.update(cx, |pulse, cx| {
                                                pulse.0 = pulse.0.wrapping_add(1);
                                                cx.notify();
                                            });
                                        }
                                        if native || ticks.is_multiple_of(TICKS_PER_SECOND) {
                                            cx.notify();
                                        }
                                    }
                                    if !still {
                                        p.ticker = None;
                                    }
                                    (still, shown)
                                });
                                match alive {
                                    Ok((true, shown)) => wait = if shown && !native { TICK } else { UNSEEN_TICK },
                                    _ => break,
                                }
                            }
                        },
                    ));
                }
            }
            // The view (Chat or Terminal) may have changed too.
            cx.notify();
        });
        let panel = Self {
            session,
            number: 0,
            draft: None,
            draft_save: None,
            waiting_edit: None,
            agent: None,
            focus: cx.focus_handle(),
            input,
            list: {
                let list = ListState::new(0, ListAlignment::Top, px(OVERDRAW));
                list.set_follow_mode(FollowMode::Tail);
                list
            },
            list_len: 0,
            rows: Vec::new(),
            synced_items: 0,
            pieces: Default::default(),
            loading: HashSet::new(),
            attachments: Vec::new(),
            pastes: Vec::new(),
            model_input: None,
            model_select: None,
            slash_choices: None,
            slash_ix: 0,
            slash_query: String::new(),
            slash_closed: false,
            marked_as: None,
            md_marks: None,
            md_highlighters: HashMap::new(),
            spelling: None,
            spell_marks: None,
            voice: composer::Voice::default(),
            spell_check: None,
            spell_held: None,
            spelled_as: None,
            picks: HashMap::new(),
            q_step: HashMap::new(),
            fixing: None,
            fixed: Default::default(),
            toggled: HashSet::new(),
            asset_notes: HashMap::new(),
            new_asset: None,
            hosted_form: None,
            refine_notes: HashMap::new(),
            claimed_assets: HashSet::new(),
            open_briefs: Default::default(),
            makes: HashMap::new(),
            cards: HashMap::new(),
            claimed_cards: HashSet::new(),
            choice_picks: HashMap::new(),
            choice_notes: HashMap::new(),
            model_stills: HashMap::new(),
            presented: HashMap::new(),
            asset_revision: 0,
            index: Arc::new(FileIndex::default()),
            last_revision: 0,
            busy_since: None,
            thinking_word: items::pick_thinking_word(),
            pulse: cx.new(|_| Pulse(0)),
            working_slot: Default::default(),
            native_spinner: Default::default(),
            card_spinner: Default::default(),
            small_spinners: Default::default(),
            me: cx.entity().downgrade(),
            find: None,
            found: None,
            marking: None,
            pending_find: None,
            latest: Default::default(),
            ticker: None,
            on_screen: Default::default(),
            _subs: vec![s1, s2, s3],
        };
        Self::watch_scrolling(&panel.list, &panel.latest, panel.me.clone());
        panel
    }

    /// A panel that watches one subagent of the session.
    /// Keep this chat's message box under session `number` from now on, and put back what was
    /// typed there before a quit or restart (when the box is still empty).
    pub fn keep_drafts(&mut self, number: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.draft = Some(number);
        if self.agent.is_none()
            && self.input.read(cx).value().is_empty()
            && let Some(text) = wundur_core::drafts::get(number)
        {
            self.input.update(cx, |s, cx| s.set_value(text, window, cx));
        }
    }

    /// Save the message box's text as the draft once typing pauses.
    fn keep_draft_soon(&mut self, cx: &mut Context<Self>) {
        let Some(number) = self.draft else { return };
        self.draft_save = Some(cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            cx.background_executor().timer(std::time::Duration::from_millis(400)).await;
            let _ = this.update(cx, |p, cx| {
                let text = p.input.read(cx).value().to_string();
                wundur_core::drafts::set(number, &text);
                p.draft_save = None;
            });
        }));
    }

    pub fn new_for_agent(session: Entity<AgentSession>, tool_use_id: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut panel = Self::new(session, window, cx);
        panel.agent = Some(tool_use_id);
        panel
    }

    /// The items shown: the conversation, or the watched subagent's.
    fn item_count(&self, cx: &App) -> usize {
        let chat = &self.session.read(cx).chat;
        match &self.agent {
            Some(id) => chat.agent(id).map_or(0, |a| a.items.len()),
            None => chat.items.len(),
        }
    }

    fn item_at(&self, ix: usize, cx: &App) -> Option<Item> {
        let chat = &self.session.read(cx).chat;
        match &self.agent {
            Some(id) => chat.agent(id)?.items.get(ix).cloned(),
            None => chat.items.get(ix).cloned(),
        }
    }

    /// A spinner at the panel's step: turned by the ticker, a few steps a second, rather
    /// than animated every frame (an animation redraws the whole chat on every frame).
    /// Inside the chat: still, beside a clock that moves each second. Turning it would lay the
    /// whole chat out on every step; the working line at the foot turns (see `spinner_at`).
    fn spinner(&self, color: Hsla) -> Icon {
        Icon::new(IconName::LoaderCircle).text_color(color)
    }

    /// Tests: scroll by `dy` pixels (down is positive). Every item is reachable already.
    pub fn test_command(&mut self, cmd: &str, dy: f32, cx: &mut Context<Self>) {
        match cmd {
            "scroll" => self.list.scroll_by(px(dy)),
            "top" => self.list.scroll_to(ListOffset { item_ix: 0, offset_in_item: px(0.) }),
            _ => {}
        }
        cx.notify();
    }

    /// The rows for the items shown now: a watched subagent's an item each, the conversation's
    /// with its long replies in pieces.
    fn make_rows(&mut self, cx: &App) -> (Vec<rows::Row>, usize) {
        let session = self.session.clone();
        let chat = &session.read(cx).chat;
        match &self.agent {
            Some(id) => {
                let n = chat.agent(id).map_or(0, |a| a.items.len());
                ((0..n).map(rows::Row::whole).collect(), n)
            }
            None => (rows::rows(&chat.items, &mut self.pieces), chat.items.len()),
        }
    }

    /// Tell the list what changed: rows at the end (new items, a reply's new pieces), and the
    /// last few items' rows measured again in place (they may have grown: their heights stay as
    /// hints and the scroll position stays). A shorter conversation (reloaded) starts over.
    fn sync_rows(&mut self, cx: &App) {
        let (new, items) = self.make_rows(cx);
        if items < self.synced_items {
            self.pieces.clear();
            let (new, _) = self.make_rows(cx);
            self.list.reset(new.len());
            self.list_len = new.len();
            self.rows = new;
            self.synced_items = items;
            return;
        }
        let old_len = self.rows.len();
        let from_item = self.synced_items.saturating_sub(TAIL);
        let from = self.rows.iter().position(|r| r.item >= from_item).unwrap_or(old_len);
        let new_len = new.len();
        if from < old_len.min(new_len) {
            self.list.remeasure_items(from..old_len.min(new_len));
        }
        if new_len > old_len {
            self.list.splice(old_len..old_len, new_len - old_len);
        } else if new_len < old_len {
            self.list.splice(new_len.max(from)..old_len, 0);
        }
        // The list holds a row for every row, whatever was missed before: short of them, the
        // newest never show and each new one brings an old one into view instead.
        if self.list.item_count() != new_len {
            self.list.reset(new_len);
        }
        self.list_len = new_len;
        self.rows = new;
        self.synced_items = items;
        // Scrolled up and the conversation changed: something new may be past what shows, so
        // Go to latest says New messages (until the newest row is in view again).
        if !self.list.is_following_tail() {
            self.latest.news.set(true);
        }
    }

    /// An earlier part came into view: read it off the UI thread, then put its items in its
    /// place, keeping the view where it was (on the part's last item).
    fn load_earlier(&mut self, from: u64, to: u64, cx: &mut Context<Self>) {
        // One part at a time: placeholders are one line each, so at the very top several are
        // in view together, but only the one the person reaches should be read.
        if !self.loading.is_empty() {
            return;
        }
        // Not readable (yet): nothing is marked as being read, so the next look tries again.
        let Some(load) = self.session.read(cx).earlier_loader() else { return };
        self.loading.insert(from);
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let started = std::time::Instant::now();
            let items = cx.background_spawn(async move { load(from, to) }).await;
            let _ = this.update(cx, |p, cx| {
                p.loading.remove(&from);
                let Ok(items) = items else { return };
                if crate::perf::enabled() {
                    eprintln!("wundur: earlier part ({} items) read in {:.0} ms", items.len(), started.elapsed().as_secs_f64() * 1000.0);
                }
                p.put_earlier(from, items, cx);
            });
        })
        .detach();
    }

    /// Put an earlier part's items in place of its placeholder, and tell the list.
    fn put_earlier(&mut self, from: u64, items: Vec<Item>, cx: &mut Context<Self>) {
        // What came while the part was read (a turn going on) is told to the list first, so
        // what changes below is only the part's.
        self.sync_rows(cx);
        let at = self.session.read(cx).chat.items.iter().position(|i| matches!(i, Item::Earlier { from: f, .. } if *f == from));
        let Some(ix) = at else { return };
        let n = items.len();
        let rev = self.session.update(cx, |s, _| {
            s.chat.items.splice(ix..ix + 1, items);
            s.attach_summaries();
            s.chat.revision += 1;
            s.chat.revision
        });
        let top = self.list.logical_scroll_top();
        // Its row, and the rows of what replaced it (the items after it moved down: the
        // pieces kept by index are made again).
        let at = self.rows.iter().position(|r| r.item == ix).unwrap_or(ix);
        let old_len = self.rows.len();
        self.pieces.clear();
        let (rows, items) = self.make_rows(cx);
        let part = rows.iter().filter(|r| r.item >= ix && r.item < ix + n).count();
        // Every row that is new goes in at the part's place: the part's, and the summaries and
        // cards put back with it (anywhere in the chat). Counted as the part's alone, the list
        // was left short of the rows and never showed the newest.
        self.list.splice(at..at + 1, (rows.len() + 1).saturating_sub(old_len));
        self.list_len = rows.len();
        self.rows = rows;
        self.synced_items = items;
        // Reached by scrolling up: carry on from its newest item. Jumped to the very top:
        // stay at its start.
        if top.item_ix == at && at > 0 && part > 0 {
            self.list.scroll_to(ListOffset { item_ix: at + part - 1, offset_in_item: px(0.) });
        }
        self.last_revision = rev;
        self.earlier_read_in(from, ix, cx);
        cx.notify();
    }

    /// The whole conversation (or the watched subagent's) on the clipboard as Markdown. Parts
    /// not read yet are read first, off the UI thread, for the copy only: the chat stays as it is.
    pub fn copy_conversation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        let name = session.backend.name();
        let items = match &self.agent {
            Some(id) => session.chat.agent(id).map(|a| a.items.clone()).unwrap_or_default(),
            None => session.chat.items.clone(),
        };
        let parts: Vec<_> = items
            .iter()
            .enumerate()
            .filter_map(|(ix, i)| match i {
                Item::Earlier { from, to, .. } => session.earlier_loader().map(|load| (ix, *from, *to, load)),
                _ => None,
            })
            .collect();
        cx.spawn_in(window, async move |_, cx| {
            let read = cx
                .background_spawn(async move {
                    parts.into_iter().map(|(ix, from, to, load)| (ix, load(from, to))).collect::<Vec<_>>()
                })
                .await;
            let mut items = items;
            // From the end, so the places before stay put. A part that could not be read stays a
            // placeholder line.
            for (ix, part) in read.into_iter().rev() {
                if let Ok(part) = part {
                    items.splice(ix..ix + 1, part);
                }
            }
            let text = to_markdown(&items, name);
            let _ = cx.update(|window, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                gpui_kit::component::WindowExt::push_notification(window, "Conversation copied as Markdown", cx);
            });
        })
        .detach();
    }

    /// One item of the conversation, for the list.
    fn render_entry(&mut self, row: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(r) = self.rows.get(row).cloned() else { return div().into_any_element() };
        let ix = r.item;
        let item = self.item_at(ix, cx);
        let Some(item) = item else { return div().into_any_element() };
        self.marking = self.find_marks(&r, cx);
        let el = self.render_row(&r, row, item, cx);
        self.marking = None;
        el
    }

    fn render_row(&mut self, r: &rows::Row, row: usize, item: Item, cx: &mut Context<Self>) -> AnyElement {
        let ix = r.item;
        let last = row + 1 == self.list_len;
        // A piece of a long reply: its text from the reply, close under the piece before.
        if r.is_piece()
            && let Item::Assistant { text, streaming } = &item
        {
            let top = if r.part == 0 { self.space_above(ix, cx) } else { px(PIECE_GAP) };
            let piece = self.render_reply_piece(ix, r, text, *streaming, cx);
            let el = self.column(piece, last, top);
            return self.mark_found(ix, el, cx);
        }
        let top = self.space_above(ix, cx);
        // The end-of-turn card, turned off in Settings: nothing, taking no room (but the last
        // entry keeps the gap at the bottom).
        if (matches!(item, Item::TurnChanges(_)) && !crate::prefs(cx).turn_card)
            || (matches!(item, Item::Summary { .. }) && !crate::summaries_on(cx))
        {
            return div().when(last, |d| d.pb_4()).into_any_element();
        }
        if let Item::Earlier { from, to, .. } = item {
            // In view (or about to be): read it.
            self.load_earlier(from, to, cx);
        }
        // In a run of tool calls: the first entry is the group's header, the others show
        // only while it is open (closed, they take no room, but the last keeps the bottom gap).
        let mut member = false;
        let mut group = None;
        if let Some((run, key)) = self.tool_group(ix, cx) {
            let open = self.toggled.contains(&key);
            if ix == run.start {
                group = Some(self.render_tool_group(run, key, open, cx));
            }
            if !open {
                return match group {
                    Some(header) => self.column(header, last, top),
                    None => div().when(last, |d| d.pb_4()).into_any_element(),
                };
            }
            member = true;
        }
        let parts = self.render_items(std::slice::from_ref(&item), &format!("main{ix}"), cx);
        let body = div()
            .w_full()
            .flex()
            .flex_col()
            .gap_2()
            .when(member, |d| d.pl_4())
            .children(parts);
        let el = match group {
            Some(header) => self.column(div().w_full().flex().flex_col().gap_2().child(header).child(body).into_any_element(), last, top),
            None => self.column(body.into_any_element(), last, top),
        };
        self.mark_found(ix, el, cx)
    }

    /// The match gone to, marked: its message on a faint accent ground.
    fn mark_found(&self, ix: usize, el: AnyElement, cx: &App) -> AnyElement {
        if self.find.is_none() || self.found != Some(ix) {
            return el;
        }
        div().w_full().bg(cx.theme().ring.opacity(0.10)).child(el).into_any_element()
    }

    /// The space above entry `ix`. A new turn (the person's message, or the images that lead
    /// it) stands apart from the turn before by three times the space between the items of a
    /// turn: space rather than a rule, since the bubble on the right already marks the start
    /// and a line across the page would cut the conversation into boxes. A finished reply
    /// keeps room under it for its Copy button; that room counts toward the space.
    fn space_above(&self, ix: usize, cx: &App) -> Pixels {
        let chat = &self.session.read(cx).chat;
        let items: &[Item] = match &self.agent {
            Some(id) => chat.agent(id).map(|a| a.items.as_slice()).unwrap_or_default(),
            None => &chat.items,
        };
        let prev = ix.checked_sub(1).and_then(|p| items.get(p));
        let turn_start = ix > 0
            && match items.get(ix) {
                Some(Item::Images(_)) => true,
                Some(Item::User(_)) => !matches!(prev, Some(Item::Images(_))),
                _ => false,
            };
        let want = if turn_start { TURN_GAP } else { ITEM_GAP };
        let kept = match prev {
            Some(Item::Assistant { streaming: false, .. }) => items::HOVER_ROW,
            _ => 0.,
        };
        px((want - kept).max(0.))
    }

    /// An entry in the centred column of comfortable width, the page behind it.
    fn column(&self, content: AnyElement, last: bool, top: Pixels) -> AnyElement {
        div()
            .w_full()
            .flex()
            .justify_center()
            .px_4()
            .pt(top)
            .when(last, |d| d.pb_4())
            .child(div().w_full().max_w(px(COLUMN)).flex().flex_col().gap_2().child(content))
            .into_any_element()
    }

    /// The run of tool calls item `ix` is in (see [`wundur_core::conversation::tool_run`]),
    /// and the key its open state is kept under.
    fn tool_group(&self, ix: usize, cx: &App) -> Option<(std::ops::Range<usize>, String)> {
        let chat = &self.session.read(cx).chat;
        let items = match &self.agent {
            Some(id) => &chat.agent(id)?.items,
            None => &chat.items,
        };
        // A subagent's card and a call with a fix to offer stay on their own.
        let run = wundur_core::conversation::tool_run(items, ix, |t| chat.agent(&t.id).is_none() && t.issue.is_none())?;
        let Some(Item::Tool(first)) = items.get(run.start) else { return None };
        let key = format!("group:{}", first.id);
        Some((run, key))
    }

    /// Scroll to the reply that holds `text` (the latest one, in the list shown).
    pub(super) fn reveal_text(&mut self, text: &str, cx: &mut Context<Self>) {
        let chat = &self.session.read(cx).chat;
        let items = match &self.agent {
            Some(id) => chat.agent(id).map(|a| a.items.as_slice()).unwrap_or_default(),
            None => chat.items.as_slice(),
        };
        let found = items.iter().rposition(|i| matches!(i, Item::Assistant { text: t, .. } if t.contains(text)));
        if let Some(ix) = found {
            // The piece holding it, in a reply in pieces.
            let reply = match &items[ix] {
                Item::Assistant { text: t, .. } => t.clone(),
                _ => String::new(),
            };
            let at = reply.find(text).unwrap_or(0);
            let row = self
                .rows
                .iter()
                .position(|r| r.item == ix && (!r.is_piece() || r.range.contains(&at)))
                .or_else(|| self.rows.iter().position(|r| r.item == ix))
                .unwrap_or(ix);
            self.list.scroll_to(ListOffset { item_ix: row, offset_in_item: px(0.) });
            cx.notify();
        }
    }

    /// Tests: the message box's text and its kept pastes' starts.
    pub fn test_composer(&self, cx: &App) -> String {
        let pastes: Vec<String> = self.pastes.iter().map(|p| p.chars().take(80).collect::<String>().replace('\n', " / ")).collect();
        format!("box: {:?} | pastes: {:?}", self.input.read(cx).value().to_string(), pastes)
    }

    /// A web page sent from the web panel: its text into the message box as a token named for
    /// the page (sent with the message, as a long paste is), the box focused to write about it.
    pub fn take_page(&mut self, title: &str, url: &str, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let name = if title.trim().is_empty() { url } else { title.trim() };
        let block = format!("[Web page: {name}]\n[{url}]\n\n{}", text.trim());
        let label = composer::paste_name(&block);
        self.paste_as(block, &label, window, cx);
        self.focus_input(window, cx);
    }

    /// A command from a terminal, with its output and how it ended: into the message box as a
    /// pill named `label`, to send with what the person writes.
    pub fn take_terminal(&mut self, text: &str, label: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.paste_as(text.to_string(), &format!("Terminal: {label}"), window, cx);
        self.focus_input(window, cx);
    }

    /// A handoff from an earlier session (see `wundur_core::handoff`): into the message box as
    /// text to read and change before sending, the box focused.
    pub fn take_handoff(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let text = text.to_string();
        self.input.update(cx, |s, cx| s.set_value(text, window, cx));
        self.focus_input(window, cx);
        cx.notify();
    }

    pub fn focus_input(&self, window: &mut Window, cx: &mut App) {
        self.input.update(cx, |s, cx| s.focus(window, cx));
    }

    fn open(&self, path: PathBuf, line: Option<u32>, cx: &mut Context<Self>) {
        cx.emit(ChatPanelEvent::OpenFile(path, line));
    }

    fn render_header(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (muted, hover) = (theme.muted_foreground, theme.secondary_hover);
        let session = self.session.read(cx);
        let permission_prompts = session.backend.capabilities().permission_prompts;
        let chat = &session.chat;
        // The agent's own status word, unless the working line by Send already says it.
        let status = chat.status.clone().filter(|_| self.working_label(cx).is_none());
        // Cost when billed per use (or the setting says so), else how full the context is.
        let setting = cx.global::<crate::AppSettings>().0.borrow().cost_display.clone();
        let current = session.spend(cx);
        let showing_context = matches!(current, Some(Spend::Context { .. }));
        let (spend, spend_tip) = match current {
            Some(Spend::Cost { total, turn, estimated }) => {
                // "~": worked out from token counts and published prices.
                let est = if estimated { "~" } else { "" };
                let turn = turn.map(|c| format!("turn {est}${c:.4} · ")).unwrap_or_default();
                let tokens = chat.last_turn_tokens.map(|(i, o)| format!(" · {}k in / {o} out", i / 1000)).unwrap_or_default();
                (
                    Some(format!("{turn}total {est}${total:.4}{tokens}")),
                    if estimated { "Estimated from token counts and published per-token prices" } else { "As the agent reported it" },
                )
            }
            // How much of the model's context the conversation fills: "180k of 1M context".
            Some(Spend::Context { tokens, window, fill, .. }) => (
                Some(format!("{} of {} context", short_tokens(tokens), short_tokens(window))),
                match fill {
                    Fill::Room => "The conversation as of the last request, against the model's context window",
                    Fill::Filling => "The conversation as of the last request, against the model's context window: filling up",
                    Fill::Nearly => "The conversation as of the last request, against the model's context window: the agent compacts it soon",
                },
            ),
            None => (None, ""),
        };
        // Amber, then red, on the way to where the agent compacts by itself.
        let used = session.context_use();
        let fill = used.map(|u| u.fill()).unwrap_or(Fill::Room);
        let spend_color = match fill {
            Fill::Filling if showing_context => theme.warning,
            Fill::Nearly if showing_context => theme.danger,
            _ => muted,
        };
        let compact = session.backend.compact_command().is_some();
        let offer_compact = compact && fill != Fill::Room;
        let spend_tip = format!(
            "{spend_tip}. Cost shows: {}. Click to change.",
            match setting.as_str() {
                "always" => "always",
                "never" => "never (context instead)",
                _ => "auto (only when billed per use)",
            }
        );
        let weak = cx.entity().downgrade();
        let weak_session = self.session.downgrade();
        // Where its agent may write, for the menu: kept to the folder (and the folders allowed
        // too), or anywhere; nothing when it cannot be kept (Settings, this system, SSH).
        let writes = session.can_confine(cx).then(|| {
            let project = crate::agent_session::project_name(&session.cwd, cx).map(|name| (name, crate::agent_session::project_writable(&session.cwd, cx)));
            (session.writes_anywhere, session.writable.clone(), project)
        });
        let sign_in = session.backend.sign_in().map(|_| format!("Sign in to {}…", session.backend.name()));
        // Sessions it may message (or be messaged by) without asking: a click asks again.
        let allowed = crate::messaging::allowed_with(&self.session, cx);
        // As tall as a tool panel's title bar, a hairline under it.
        div()
            .h(px(crate::dock_skin::HEADER_HEIGHT))
            .flex_none()
            .px(px(10.))
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(13.))
            .text_color(muted)
            .bg(cx.theme().background)
            .border_b_1()
            .border_color(cx.theme().border)
            .child(Icon::new(IconName::Bot).small())
            // The model, its effort and the permission mode: here rather than in the message
            // box, so the box's row keeps its things in place.
            .child(self.render_model_control(window, cx))
            .children(self.render_effort_control(cx).map(|e| div().flex_none().child(e)))
            .children(permission_prompts.then(|| div().flex_none().child(self.render_mode_button(cx))))
            .child(div().flex_1().min_w_0().truncate().children(status))
            .when_some(spend, |d, spend| {
                d.child(
                    div()
                        .id("spend")
                        .flex_none()
                        .px_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .hover(|d| d.bg(hover))
                        .text_color(spend_color)
                        .child(spend)
                        .tooltip(move |w, cx| gpui_kit::component::tooltip::Tooltip::new(spend_tip.clone()).build(w, cx))
                        .on_click(|_, window, cx| {
                            // Auto, then always, then never.
                            let settings = cx.global::<crate::AppSettings>().0.clone();
                            let next = match settings.borrow().cost_display.as_str() {
                                "always" => "never",
                                "never" => "auto",
                                _ => "always",
                            };
                            settings.borrow_mut().cost_display = next.into();
                            let _ = settings.borrow().save();
                            window.refresh();
                        }),
                )
            })
            // Once the context fills up, compacting is a click away (agents that can be asked).
            .when(offer_compact, |d| {
                let session = self.session.downgrade();
                d.child(
                    div()
                        .id("compact")
                        .flex_none()
                        .px_2()
                        .rounded_full()
                        .border_1()
                        .border_color(spend_color)
                        .text_color(spend_color)
                        .text_size(px(12.))
                        .cursor_pointer()
                        .hover(|d| d.bg(hover))
                        .child("Compact")
                        .tooltip(|w, cx| {
                            gpui_kit::component::tooltip::Tooltip::new(
                                "Summarise the conversation so far to free up context (sends /compact; waits for the turn to end)",
                            )
                            .build(w, cx)
                        })
                        .on_click(move |_, _, cx| {
                            let _ = session.update(cx, |s, cx| s.compact(cx));
                        }),
                )
            })
            // Create: the ways to make something in this chat (it lands here as a card).
            .child({
                let weak = cx.entity().downgrade();
                Button::new("chat-create")
                    .icon(Icon::new(gpui_kit::assets::IconName::Sparkles))
                    .xsmall()
                    .ghost()
                    .tab_stop(false)
                    .tooltip("Create something in this chat with your Wundur account")
                    .dropdown_menu(move |mut menu, _, cx| {
                        use gpui_kit::component::menu::PopupMenuItem;
                        // Everything here is made on the account: signed out, the way in.
                        if !crate::hosted_store::signed_in() {
                            return menu.item(PopupMenuItem::new("Sign in to create…").icon(gpui_kit::assets::IconName::CircleUser).on_click(|_, _, cx| crate::settings_account::show_sign_in(cx)));
                        }
                        let on = |f: fn(&mut ChatPanel, &mut Context<ChatPanel>)| {
                            let weak = weak.clone();
                            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                                let _ = weak.update(cx, f);
                            }
                        };
                        // The cards built into the app, each unless the service offers a
                        // workflow of the same id (its manifest's card takes its place); then
                        // the service's other workflows, in its order.
                        let offered = crate::card_store::offered(cx);
                        let from_service = |menu: gpui_kit::component::menu::PopupMenu, l: wundur_core::cards::remote::Listed| {
                            let (weak, id) = (weak.clone(), l.id.clone());
                            let icon = wundur_cards::style::icon(&l.icon).unwrap_or(gpui_kit::assets::IconName::Sparkles);
                            menu.item(PopupMenuItem::new(l.label.clone()).icon(icon).on_click(move |_, _, cx| {
                                let _ = weak.update(cx, |p, cx| p.start_card(&id, cx));
                            }))
                        };
                        for entry in manifest_card::create_menu(offered) {
                            menu = match entry {
                                manifest_card::Entry::Service(l) => from_service(menu, l),
                                manifest_card::Entry::BuiltIn("asset-3d") => menu.item(PopupMenuItem::new("3D asset…").icon(gpui_kit::assets::IconName::Box).on_click(on(|p, cx| p.start_asset_form(cx)))),
                                manifest_card::Entry::BuiltIn("image") => menu.item(PopupMenuItem::new("Image…").icon(gpui_kit::assets::IconName::Image).on_click(on(|p, cx| p.start_make(MakeKind::Image, cx)))),
                                manifest_card::Entry::BuiltIn(_) => menu.item(PopupMenuItem::new("Sound effect…").icon(gpui_kit::assets::IconName::AudioLines).on_click(on(|p, cx| p.start_make(MakeKind::Sound, cx)))),
                            };
                        }
                        menu
                    })
            })
            .child(
                Button::new("chat-find")
                    .icon(IconName::Search)
                    .xsmall()
                    .ghost()
                    .tab_stop(false)
                    .tooltip("Find in conversation (Cmd+F)")
                    .on_click(cx.listener(|p, _, window, cx| {
                        if p.find.is_some() {
                            p.close_find(window, cx)
                        } else {
                            p.open_find(window, cx)
                        }
                    })),
            )
            .child(
                Button::new("chat-options")
                    .icon(IconName::Ellipsis)
                    .xsmall()
                    .ghost()
                    .tab_stop(false)
                    .dropdown_menu(move |menu, _, _| {
                        let (weak, panel) = (weak.clone(), weak.clone());
                        let session = weak_session.clone();
                        menu.item(
                            gpui_kit::component::menu::PopupMenuItem::new("Copy conversation (Cmd+Alt+C)").on_click(
                                move |_, window, cx| {
                                    let _ = weak.update(cx, |p, cx| p.copy_conversation(window, cx));
                                },
                            ),
                        )
                        .when(compact, |menu| {
                            let session = session.clone();
                            menu.item(gpui_kit::component::menu::PopupMenuItem::new("Compact the context").on_click(
                                move |_, _, cx| {
                                    let _ = session.update(cx, |s, cx| s.compact(cx));
                                },
                            ))
                        })
                        .item({
                            let panel = panel.clone();
                            gpui_kit::component::menu::PopupMenuItem::new("Start fresh from a summary").on_click(move |_, _, cx| {
                                let _ = panel.update(cx, |_, cx| cx.emit(ChatPanelEvent::FreshStart));
                            })
                        })
                        .when_some(sign_in.clone(), |menu, label| {
                            let (panel, session) = (panel.clone(), session.clone());
                            menu.item(gpui_kit::component::menu::PopupMenuItem::new(label).on_click(move |_, _, cx| {
                                let line = session.update(cx, |s, cx| s.start_sign_in(cx)).ok().flatten();
                                if let Some(line) = line {
                                    let _ = panel.update(cx, |_, cx| cx.emit(ChatPanelEvent::RunCommand(line)));
                                }
                            }))
                        })
                        .when_some(writes.clone(), |menu, (anywhere, writable, project)| write_items(menu, session.clone(), anywhere, writable, project))
                        .when(!allowed.is_empty(), |menu| {
                            allowed.iter().fold(menu.separator(), |menu, (me, other, name)| {
                                let (me, other) = (*me, *other);
                                menu.item(gpui_kit::component::menu::PopupMenuItem::new(format!("Ask before messages with {name}")).on_click(
                                    move |_, _, cx| crate::messaging::forget_always(me, other, cx),
                                ))
                            })
                        })
                    }),
            )
            .into_any_element()
    }
}

impl Focusable for ChatPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for ChatPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.ensure_agent_cards(window, cx);
        self.ensure_asset_fields(window, cx);
        crate::perf::count(crate::perf::Count::Chat);
        // Laid out again below, if the working line shows.
        self.working_slot.set(None);
        if let Some(id) = self.agent.clone() {
            return self.render_agent_view(&id, cx);
        }
        // Light and dark changed, or the marks were turned on or off: they follow.
        if self.marked_as != Some((cx.theme().is_dark(), crate::prefs(cx).markdown_marks)) {
            self.mark_markdown(cx);
        }
        if self.spelled_as != Some(crate::prefs(cx).spell_check) {
            self.spelled_as = Some(crate::prefs(cx).spell_check);
            self.check_spelling_soon(std::time::Duration::ZERO, window, cx);
        }
        // Before the header: the model box there is sized to the name it shows.
        self.sync_model_select(window, cx);
        let started = std::time::Instant::now();
        if crate::perf::enabled() {
            // Build, layout and paint: from here to the frame being on screen.
            window.on_next_frame(move |_, _| crate::perf::record("chat frame (render to frame)", started.elapsed()));
        }
        let theme = cx.theme();
        let (fg, muted, red, user_bg, _border) = (
            theme.foreground,
            theme.muted_foreground,
            theme.red,
            theme.secondary,
            theme.border,
        );
        let backend_name = self.session.read(cx).backend.name();
        if self.item_count(cx) != self.synced_items {
            self.sync_rows(cx);
        }
        let empty = self.list_len == 0;
        let loading = self.session.read(cx).loading_chat;
        let _ = (fg, red, user_bg);
        crate::perf::record("chat build (elements)", started.elapsed());
        crate::perf::switch_shown(window);
        let font = crate::fonts::chat(cx);
        div()
            .size_full()
            .flex()
            .flex_col()
            .font_weight(crate::fonts::weight(&font))
            .font_family(font)
            .bg(cx.theme().background)
            .key_context("Chat")
            .track_focus(&self.focus)
            .on_action(cx.listener(|p, _: &CopyConversation, window, cx| p.copy_conversation(window, cx)))
            // Find: its own key, and the message box's (Cmd+F there asks the box to search, and a
            // box that does not passes it on).
            .on_action(cx.listener(|p, _: &crate::actions::FindInChat, window, cx| p.open_find(window, cx)))
            .on_action(cx.listener(|p, _: &gpui_kit::component::input::Search, window, cx| p.open_find(window, cx)))
            .child(self.render_header(window, cx))
            .children(self.render_find(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .when(loading, |d| d.child(crate::shell::loading_skeleton(cx)))
                    .when(empty && !loading, |d| d.p_2().child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(format!("{backend_name} runs in this folder. Ask for something; tool calls, diffs and permission prompts show here.")),
                    ))
                    .when(!empty, |d| d.child(
                        list(self.list.clone(), cx.processor(|this, ix, _window, cx| this.render_entry(ix, cx)))
                            .size_full(),
                    ))
                    // Floating over the bottom of the conversation: showing it resizes nothing.
                    .relative()
                    .children(self.render_latest(cx)),
            )
            .child({
                let slash = self.render_slash(cx);
                self.render_composer(slash, window, cx)
            })
            .children(self.render_fix(cx))
            // Marks the chat as on screen while a frame shows it (see `on_screen`).
            .child({
                let on_screen = self.on_screen.clone();
                canvas(|_, _, _| {}, move |_, _, window, _| on_screen.mark(window)).absolute().size_0()
            })
            .relative()
    }
}

/// A token count as said briefly: 950, 18k, 1.2M, 1M.
fn short_tokens(n: u64) -> String {
    match n {
        n if n >= 1_000_000 => {
            let m = n as f64 / 1_000_000.0;
            if (m - m.round()).abs() < 0.05 { format!("{:.0}M", m) } else { format!("{m:.1}M") }
        }
        n if n >= 1_000 => format!("{}k", (n + 500) / 1_000),
        n => n.to_string(),
    }
}

/// The column's widest.
const COLUMN: f32 = 760.;

/// The space between the items of one turn, and above the person's message that starts the
/// next: three times as much, so turns read as paragraphs of the conversation.
const ITEM_GAP: f32 = 12.;
const TURN_GAP: f32 = 36.;

/// Something live runs: a subagent, a tool call, or a turn's summary being made.
fn clocks_running(chat: &wundur_core::conversation::Conversation) -> bool {
    chat.busy
        || chat.running_agents().next().is_some()
        || chat.running_tools().next().is_some()
        // A turn's summary being made shows a spinner too.
        || chat.items.iter().rev().any(|i| matches!(i, Item::Summary { state: summary::State::Pending, .. }))
}

/// `42s`, `3m 05s`, `2h 05m 09s`, `1d 3h 05m 09s`.
fn format_elapsed(d: std::time::Duration) -> String {
    let s = d.as_secs();
    let (days, h, m, sec) = (s / 86_400, s / 3600 % 24, s / 60 % 60, s % 60);
    match (days, h, m) {
        (0, 0, 0) => format!("{sec}s"),
        (0, 0, _) => format!("{m}m {sec:02}s"),
        (0, _, _) => format!("{h}h {m:02}m {sec:02}s"),
        _ => format!("{days}d {h}h {m:02}m {sec:02}s"),
    }
}

#[cfg(test)]
mod elapsed_tests {
    use super::format_elapsed;
    use std::time::Duration;

    #[test]
    fn reads_from_seconds_to_days() {
        let t = |s| format_elapsed(Duration::from_secs(s));
        assert_eq!(t(42), "42s");
        assert_eq!(t(185), "3m 05s");
        assert_eq!(t(2 * 3600 + 5 * 60 + 9), "2h 05m 09s");
        assert_eq!(t(86_400 + 3 * 3600 + 5 * 60 + 9), "1d 3h 05m 09s");
    }
}

#[cfg(test)]
mod context_label_tests {
    #[::core::prelude::v1::test]
    fn token_counts_read_briefly() {
        assert_eq!(super::short_tokens(950), "950");
        assert_eq!(super::short_tokens(18_400), "18k");
        assert_eq!(super::short_tokens(1_000_000), "1M");
        assert_eq!(super::short_tokens(1_250_000), "1.2M");
        assert_eq!(super::short_tokens(200_000), "200k");
    }
}

/// A spinner at step `phase` of its turn.
fn spinner_at(phase: u32, color: Hsla) -> Icon {
    let turn = (phase % SPINNER_STEPS) as f32 / SPINNER_STEPS as f32;
    Icon::new(IconName::LoaderCircle).text_color(color).transform(Transformation::rotate(percentage(turn)))
}

/// The ⋯ menu's write items: writes anywhere or kept to the folder, the folders allowed too
/// (each a click to stop), the project's (for every session in it), and one more to allow
/// (picked), for this session or the whole project.
fn write_items(
    menu: gpui_kit::component::menu::PopupMenu,
    session: WeakEntity<AgentSession>,
    anywhere: bool,
    writable: Vec<PathBuf>,
    project: Option<(String, Vec<PathBuf>)>,
) -> gpui_kit::component::menu::PopupMenu {
    use gpui_kit::component::menu::PopupMenuItem;
    let toggle = session.clone();
    let mut menu = menu.separator().item(PopupMenuItem::new("Allow writes outside this folder").checked(anywhere).on_click(move |_, _, cx| {
        let _ = toggle.update(cx, |s, cx| s.set_writes_anywhere(!anywhere, cx));
    }));
    if anywhere {
        return menu;
    }
    for folder in writable {
        let (s2, f2) = (session.clone(), folder.clone());
        let name = folder.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| folder.display().to_string());
        menu = menu.item(PopupMenuItem::new(format!("Writes allowed in {name}")).checked(true).on_click(move |_, _, cx| {
            let _ = s2.update(cx, |s, cx| s.set_writable(f2.clone(), false, cx));
        }));
    }
    let short = |f: &PathBuf| f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| f.display().to_string());
    if let Some((name, folders)) = &project {
        for folder in folders {
            let (s2, f2) = (session.clone(), folder.clone());
            menu = menu.item(PopupMenuItem::new(format!("Writes allowed in {} (project {name})", short(folder))).checked(true).on_click(move |_, _, cx| {
                let _ = s2.update(cx, |s, cx| s.set_project_writable(f2.clone(), false, cx));
            }));
        }
        let s3 = session.clone();
        menu = menu.item(PopupMenuItem::new(format!("Allow writes in a folder for all of {name}…")).on_click(move |_, _, cx| {
            let picked = cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some("Allow".into()) });
            let session = s3.clone();
            cx.spawn(async move |cx: &mut AsyncApp| {
                let Ok(Ok(Some(paths))) = picked.await else { return };
                let Some(folder) = paths.into_iter().next() else { return };
                let _ = session.update(cx, |s, cx| s.set_project_writable(folder, true, cx));
            })
            .detach();
        }));
    }
    menu.item(PopupMenuItem::new("Allow writes in a folder…").on_click(move |_, _, cx| {
        let picked = cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some("Allow".into()) });
        let session = session.clone();
        cx.spawn(async move |cx: &mut AsyncApp| {
            let Ok(Ok(Some(paths))) = picked.await else { return };
            let Some(folder) = paths.into_iter().next() else { return };
            let _ = session.update(cx, |s, cx| s.set_writable(folder, true, cx));
        })
        .detach();
    }))
}

#[cfg(test)]
mod list_tests {
    use super::{AgentSession, ChatPanel, Item};
    use gpui_kit::{AppContext, TestAppContext};
    use std::path::PathBuf;
    use std::sync::Arc;

    fn said(text: &str) -> Item {
        Item::Assistant { text: text.into(), streaming: false }
    }

    /// An earlier part read in while the turn went on (the restored, long session): the list
    /// holds a row for every row after, so the newest show.
    #[gpui_kit::test]
    fn an_earlier_part_read_in_leaves_the_list_a_row_for_every_row(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        cx.update(|cx| {
            cx.set_global(crate::AppSettings(std::rc::Rc::new(std::cell::RefCell::new(wundur_core::settings::Settings::load(None)))));
            cx.set_global(crate::backends::Backends(crate::backends::registry()));
        });
        let mut panel = None;
        cx.update(|cx| {
            let backend = crate::backends::backend(None, cx);
            gpui_kit::open_window(Default::default(), cx, |window, cx| {
                let session = cx.new(|_| AgentSession::new(Arc::new(wundur_core::host::LocalHost), backend, PathBuf::from("/")));
                session.update(cx, |s, _| {
                    s.chat.items = vec![Item::Earlier { from: 0, to: 10, messages: 2 }, Item::User("now".into()), said("Working on it.")];
                });
                let p = cx.new(|cx| ChatPanel::new(session, window, cx));
                panel = Some(p.clone());
                p
            })
            .unwrap();
        });
        let panel = panel.unwrap();
        cx.update(|cx| {
            panel.update(cx, |p, cx| {
                p.sync_rows(cx);
                assert_eq!(p.list.item_count(), 3);
                // The turn goes on while the part is read.
                p.session.update(cx, |s, _| {
                    s.chat.items.push(said("Done."));
                    s.chat.items.push(Item::User("and then?".into()));
                });
                p.put_earlier(0, vec![Item::User("before".into()), said("Earlier reply.")], cx);
                assert_eq!(p.rows.len(), 6);
                assert_eq!(p.list.item_count(), p.rows.len(), "the list is short of the rows: the newest don't show");
            });
        });
    }
}
