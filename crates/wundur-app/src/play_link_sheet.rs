//! The Play link sheet, from the title bar's Share button: the project's web build (its build
//! command, its folder, whether it uses threads) and its one link: Share or Update link, the
//! address with Copy and Open, its state and players, Extend and Turn off. Nothing goes up
//! until a click here. See [`wundur_core::play_link`].

use std::path::PathBuf;
use std::time::{Duration, Instant};

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme, Disableable as _, IconName, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::*;
use wundur_core::play_link::{self as pl, Build, Candidate, PlayLink, ShareRecord, ShareView, Step};

use crate::jobs::{JobEvent, Stage};

/// The sheet asks to be closed.
pub struct CloseSheet;

/// What the Share button is doing.
enum Phase {
    Idle,
    Building,
    /// The build is listed; the first Share (or one with warnings) waits for a second click.
    Confirm(Build),
    Sending(Step),
}

pub struct PlayLinkSheet {
    /// Focused while the sheet is open, so Esc reaches it.
    focus: FocusHandle,
    /// When the link's numbers were last read from the API.
    refreshed_at: Option<Instant>,
    /// The stats view (by day) shows in place of the rest.
    show_stats: bool,
    /// The link's activity by UTC hour, once read.
    stats: Option<pl::Stats>,
    stats_loading: bool,
    stats_error: Option<String>,
    /// Reads the numbers again every [`REFRESH_EVERY`] while the sheet is open.
    _poll: Option<Task<()>>,
    /// The session's folder (where the build runs and `project.json` is).
    root: PathBuf,
    /// The project's name, for the status bar and the toasts.
    name: String,
    /// Where the link is kept (the main checkout), once known.
    record_root: Option<PathBuf>,
    setting: PlayLink,
    /// What detection found, while the setting isn't saved yet.
    note: Option<String>,
    /// The folders in the project that look like web builds, newest first: the folder list.
    candidates: Vec<Candidate>,
    detecting: bool,
    build_input: Entity<InputState>,
    title_input: Entity<InputState>,
    record: Option<ShareRecord>,
    /// The link as the API last showed it.
    view: Option<ShareView>,
    /// The link is kept here but isn't on the signed-in account (or was deleted).
    missing: bool,
    loading: bool,
    phase: Phase,
    error: Option<String>,
    /// The error means the link is gone: offer a new one.
    error_gone: bool,
    signed_out: bool,
    confirm_off: bool,
    busy_other: Option<&'static str>,
    copied: bool,
    _subs: Vec<Subscription>,
}

impl EventEmitter<CloseSheet> for PlayLinkSheet {}

impl PlayLinkSheet {
    /// For the project in `root`, called `name` (the first link's title).
    pub fn new(root: PathBuf, name: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let build_input = cx.new(|cx| InputState::new(window, cx).placeholder("None: the folder is uploaded as it is"));
        let title: String = name.chars().take(60).collect();
        let title_input = cx.new(|cx| InputState::new(window, cx).default_value(title));
        let sub = cx.subscribe_in(&build_input, window, |s, input, ev: &InputEvent, _, cx| {
            if let InputEvent::Change = ev {
                s.setting.build = input.read(cx).value().trim().to_string();
            }
        });
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let mut subs = vec![sub];
        // The upload goes on in the background: the sheet shows it while open.
        if let Some(jobs) = crate::jobs::jobs(cx) {
            subs.push(cx.observe(&jobs, |s, _, cx| s.sync_job(cx)));
            subs.push(cx.subscribe(&jobs, |s, _, ev: &JobEvent, cx| {
                if let JobEvent::Published { root, view, .. } = ev
                    && *root == s.root
                {
                    if let Some(r) = &s.record_root {
                        s.record = pl::record(r);
                    }
                    s.missing = false;
                    s.view = Some((**view).clone());
                    cx.notify();
                }
            }));
        }
        let mut sheet = Self {
            focus,
            refreshed_at: None,
            show_stats: false,
            stats: None,
            stats_loading: false,
            stats_error: None,
            _poll: None,
            root,
            name: name.clone(),
            record_root: None,
            setting: PlayLink::default(),
            note: None,
            candidates: Vec::new(),
            detecting: true,
            build_input,
            title_input,
            record: None,
            view: None,
            missing: false,
            loading: false,
            phase: Phase::Idle,
            error: None,
            error_gone: false,
            signed_out: false,
            confirm_off: false,
            busy_other: None,
            copied: false,
            _subs: subs,
        };
        sheet.load(window, cx);
        sheet.sync_job(cx);
        // The numbers move while friends play: read them again now and then, while the sheet
        // is open (the task ends with it).
        sheet._poll = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(REFRESH_EVERY).await;
                let open = this
                    .update(cx, |s, cx| {
                        if !s.working() {
                            s.refresh(true, cx);
                            if s.show_stats {
                                s.load_stats(true, cx);
                            }
                        }
                        // "Updated 2 minutes ago" moves on too.
                        cx.notify();
                    })
                    .is_ok();
                if !open {
                    break;
                }
            }
        }));
        sheet
    }

    /// The project's folder the sheet is for.
    pub fn root(&self) -> &std::path::Path {
        &self.root
    }

    /// Read the setting (or detect one) and the link, off the UI thread; then ask the API how
    /// the link is.
    fn load(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let root = self.root.clone();
        let task = cx.background_spawn(async move {
            let saved = pl::setting(&root);
            let detected = if saved.is_none() { Some(pl::detect(&root)) } else { None };
            let record_root = pl::record_root(&root);
            let record = pl::record(&record_root);
            let found = pl::candidates(&root);
            (saved, detected, record_root, record, found)
        });
        cx.spawn_in(window, async move |this, cx| {
            let (saved, detected, record_root, record, found) = task.await;
            let _ = this.update_in(cx, |s, window, cx| {
                s.detecting = false;
                s.candidates = found;
                match (saved, detected) {
                    (Some(saved), _) => s.setting = saved,
                    (None, Some(d)) => {
                        s.setting = d.setting.unwrap_or_default();
                        s.note = Some(d.note);
                    }
                    (None, None) => {}
                }
                let build = s.setting.build.clone();
                s.build_input.update(cx, |i, cx| i.set_value(build, window, cx));
                s.record_root = Some(record_root);
                s.record = record;
                cx.notify();
                s.refresh(false, cx);
            });
        })
        .detach();
    }

    /// Ask the API how the link is now. `quiet` (the timer's): a failure doesn't show, the
    /// numbers stay as they were.
    fn refresh(&mut self, quiet: bool, cx: &mut Context<Self>) {
        let Some(id) = self.record.as_ref().map(|r| r.id.clone()) else { return };
        if self.loading {
            return;
        }
        self.loading = true;
        cx.notify();
        let task = cx.background_spawn(async move { pl::list() });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |s, cx| {
                s.loading = false;
                match result {
                    Ok(shares) => {
                        s.signed_out = false;
                        match shares.into_iter().find(|v| v.id == id) {
                            Some(v) if v.gone() => s.forget(Some(format!("This project's link was {}. Share again to make a new one.", gone_word(&v.status)))),
                            Some(v) => {
                                s.missing = false;
                                s.view = Some(v);
                            }
                            None => s.missing = true,
                        }
                        s.refreshed_at = Some(Instant::now());
                    }
                    Err(wundur_core::account::Error::SignedOut) => s.signed_out = true,
                    Err(_) if quiet => {}
                    Err(e) => s.error = Some(pl::message(&e)),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Read the link's stats by hour. `quiet` (the timer's): a failure keeps what's shown.
    fn load_stats(&mut self, quiet: bool, cx: &mut Context<Self>) {
        let Some(id) = self.record.as_ref().map(|r| r.id.clone()) else { return };
        if self.stats_loading {
            return;
        }
        self.stats_loading = true;
        cx.notify();
        let task = cx.background_spawn(async move { pl::stats(&id) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |s, cx| {
                s.stats_loading = false;
                match result {
                    Ok(stats) => {
                        s.stats = Some(stats);
                        s.stats_error = None;
                    }
                    Err(_) if quiet => {}
                    Err(e) => s.stats_error = Some(pl::message(&e)),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// For the control channel: the stats view with [`Self::look`]'s sample numbers.
    pub fn show_stats_look(&mut self, cx: &mut Context<Self>) {
        self.show_stats = true;
        cx.notify();
    }

    fn open_stats(&mut self, cx: &mut Context<Self>) {
        self.show_stats = true;
        self.load_stats(false, cx);
        cx.notify();
    }

    /// The stats view: the chart and table by day, with refresh.
    fn render_stats(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (muted, red) = (theme.muted_foreground, theme.red);
        let today = chrono::Local::now().date_naive();
        let content = match (&self.stats, &self.stats_error) {
            (_, Some(e)) => div().text_xs().text_color(red).child(e.clone()).into_any_element(),
            (Some(stats), None) => {
                let (days, late) = crate::play_link_stats::days(stats, &chrono::Local, today);
                crate::play_link_stats::render(&days, late, cx)
            }
            (None, None) => div().text_xs().text_color(muted).child("Reading the stats…").into_any_element(),
        };
        div()
            .id("play-stats")
            .max_h(px(520.))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_xs()
                    .text_color(muted)
                    .child(div().flex_1().min_w_0().truncate().child(self.view.as_ref().map(|v| v.url.clone()).unwrap_or_default()))
                    .child(if self.stats_loading { "Updating…".to_string() } else { "Refreshes every 30 seconds".to_string() })
                    .child(
                        Button::new("play-stats-refresh")
                            .xsmall()
                            .ghost()
                            .icon(IconName::RotateCw)
                            .tooltip("Refresh")
                            .disabled(self.stats_loading)
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.load_stats(false, cx);
                                s.refresh(false, cx);
                            })),
                    ),
            )
            .child(content)
            .into_any_element()
    }

    /// Forget the link (gone): the next Share makes a new one.
    fn forget(&mut self, note: Option<String>) {
        if let Some(root) = &self.record_root {
            pl::forget_record(root);
        }
        self.record = None;
        self.view = None;
        self.missing = false;
        self.error_gone = false;
        self.error = note;
    }

    fn save_setting(&mut self, cx: &mut Context<Self>) {
        self.setting.build = self.build_input.read(cx).value().trim().to_string();
        match pl::save_setting(&self.root, &self.setting) {
            Ok(()) => self.note = None,
            Err(e) => self.error = Some(e),
        }
    }

    /// Use the build in `output` (from the folder list).
    fn pick(&mut self, output: String, cx: &mut Context<Self>) {
        self.setting.output = output;
        self.error = None;
        self.save_setting(cx);
        cx.notify();
    }

    /// When the chosen folder's build was made.
    fn chosen_built(&self) -> Option<std::time::SystemTime> {
        if let Some(c) = self.candidates.iter().find(|c| c.output == self.setting.output) {
            return Some(c.built);
        }
        let folder = self.setting.output_in(&self.root)?;
        std::fs::metadata(folder.join("index.html")).and_then(|m| m.modified()).ok()
    }

    /// A build newer than the chosen one, elsewhere in the project.
    fn newer(&self) -> Option<&Candidate> {
        let newest = self.candidates.first()?;
        if newest.output == self.setting.output {
            return None;
        }
        match self.chosen_built() {
            Some(t) if newest.built <= t => None,
            _ => Some(newest),
        }
    }

    fn choose_folder(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some("Choose".into()) });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = picked.await else { return };
            let Some(folder) = paths.into_iter().next() else { return };
            let _ = this.update(cx, |s, cx| {
                s.setting.output = match folder.strip_prefix(&s.root) {
                    Ok(rel) if rel.as_os_str().is_empty() => ".".into(),
                    Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
                    Err(_) => folder.to_string_lossy().to_string(),
                };
                s.error = None;
                s.save_setting(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Share or Update link: the build and upload go to the background (see [`crate::jobs`]).
    /// An update closes the sheet at once, its progress in the status bar; a new link (or a
    /// build with warnings) comes back here to confirm first.
    pub fn share(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.phase, Phase::Idle) {
            return;
        }
        self.save_setting(cx);
        let Some(folder) = self.setting.output_in(&self.root) else {
            self.error = Some("Choose the folder the web build goes in first.".into());
            cx.notify();
            return;
        };
        let Some(req) = self.request(folder, cx) else { return };
        self.error = None;
        self.error_gone = false;
        self.confirm_off = false;
        let updating = req.existing.is_some();
        if !crate::jobs::share(req, cx) {
            self.error = Some("This project's link is already being updated.".into());
            cx.notify();
            return;
        }
        if updating {
            cx.emit(CloseSheet);
        } else {
            self.sync_job(cx);
        }
    }

    /// What the background job needs to build and send this project's link.
    fn request(&self, folder: PathBuf, cx: &App) -> Option<crate::jobs::Request> {
        let record_root = self.record_root.clone()?;
        let title = self.title_input.read(cx).value().trim().to_string();
        let title = if title.is_empty() { "My game".to_string() } else { title.chars().take(60).collect() };
        Some(crate::jobs::Request {
            root: self.root.clone(),
            record_root,
            name: self.name.clone(),
            existing: self.record.clone(),
            build: self.setting.build.clone(),
            folder,
            title,
            threads: self.setting.threads,
        })
    }

    /// Upload `build` and publish it, in the background: the sheet closes, the status bar shows
    /// the progress, and a toast says when it's done.
    fn send(&mut self, build: Build, cx: &mut Context<Self>) {
        let Some(req) = self.request(build.folder.clone(), cx) else { return };
        if crate::jobs::send(req, build, cx) {
            cx.emit(CloseSheet);
        } else {
            self.error = Some("This project's link is already being updated.".into());
            cx.notify();
        }
    }

    /// Show this project's background upload as it is: building or sending; a build waiting
    /// for a look (taken into the confirm step); an upload that failed (its error shows here).
    fn sync_job(&mut self, cx: &mut Context<Self>) {
        let Some(jobs) = crate::jobs::jobs(cx) else { return };
        let stage = jobs.read(cx).upload(&self.root).map(|u| u.stage.clone());
        let root = self.root.clone();
        match stage {
            Some(Stage::Building) => self.phase = Phase::Building,
            Some(Stage::Sending(step)) => self.phase = Phase::Sending(step),
            Some(Stage::Ready(_)) => {
                if let Some(b) = jobs.update(cx, |j, cx| j.take_ready(&root, cx)) {
                    self.phase = Phase::Confirm(b);
                }
            }
            Some(Stage::Failed { .. }) => {
                if let Some((message, gone)) = jobs.update(cx, |j, cx| j.take_failed(&root, cx)) {
                    self.phase = Phase::Idle;
                    self.error = Some(message);
                    self.error_gone = gone;
                }
            }
            None => {
                if matches!(self.phase, Phase::Building | Phase::Sending(_)) {
                    self.phase = Phase::Idle;
                }
            }
        }
        cx.notify();
    }

    fn extend(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.record.as_ref().map(|r| r.id.clone()) else { return };
        self.busy_other = Some("Extending…");
        self.error = None;
        cx.notify();
        let task = cx.background_spawn(async move { pl::extend(&id) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |s, cx| {
                s.busy_other = None;
                match result {
                    Ok(v) => s.view = Some(v),
                    Err(e) => {
                        s.error_gone = pl::is_gone(e.code());
                        s.error = Some(pl::message(&e));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn turn_off(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.record.as_ref().map(|r| r.id.clone()) else { return };
        self.busy_other = Some("Turning off…");
        self.confirm_off = false;
        self.error = None;
        cx.notify();
        let task = cx.background_spawn(async move { pl::revoke(&id) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |s, cx| {
                s.busy_other = None;
                match result {
                    Ok(()) => s.forget(Some("The link is off. Share again to make a new one.".into())),
                    Err(e) if pl::is_gone(e.code()) => s.forget(None),
                    Err(e) => s.error = Some(pl::message(&e)),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// For the control channel: show a live link with sample numbers, without the network, to
    /// look at it.
    pub fn look(&mut self, cx: &mut Context<Self>) {
        let record = self.record.get_or_insert_with(|| ShareRecord { id: "k7x2m9ab".into(), url: "https://gummy-dash-k7x2m9ab.wundur.games".into(), title: "Gummy Dash".into() });
        let in_days = |d: i64| (chrono::Utc::now() + chrono::Duration::days(d)).to_rfc3339();
        self.view = Some(ShareView {
            id: record.id.clone(),
            title: record.title.clone(),
            url: record.url.clone(),
            status: "live".into(),
            version: 3,
            expires_at: Some(in_days(5)),
            revivable_until: Some(in_days(19)),
            players_today: 3,
            plays_total: 12,
            views_today: 9,
            views_total: 40,
            avg_play_seconds: Some(312.),
            rating: Some(pl::Rating { average: Some(4.3), count: 7 }),
            ..Default::default()
        });
        self.missing = false;
        self.signed_out = false;
        self.loading = false;
        self.refreshed_at = Some(Instant::now());
        // A week of activity, by UTC hour, ending now.
        let now = chrono::Utc::now();
        let hours = (0..7)
            .flat_map(|d| [2, 9, 15, 20].into_iter().map(move |h| (d, h)))
            .filter_map(|(d, h)| {
                let t = now - chrono::Duration::days(6 - d) - chrono::Duration::hours(h);
                let n = ((d * 7 + h * 3) % 6) as u64;
                (n > 0).then(|| pl::HourStats { hour: t.format("%Y-%m-%dT%H").to_string(), views: n + 1, players: n / 2, play_seconds: n * 150, plays_timed: n / 2, rating_sum: if n > 3 { 4 } else { 0 }, ratings: u64::from(n > 3) })
            })
            .collect::<Vec<_>>();
        let mut hours = hours;
        hours.sort_by(|a, b| a.hour.cmp(&b.hour));
        self.stats = Some(pl::Stats { since: Some((now - chrono::Duration::days(6)).format("%Y-%m-%dT00").to_string()), hours });
        cx.notify();
    }

    fn working(&self) -> bool {
        !matches!(self.phase, Phase::Idle | Phase::Confirm(_)) || self.busy_other.is_some()
    }

    // ----- drawing -----

    fn render_setting(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (fg, muted) = (theme.foreground, theme.muted_foreground);
        let busy = self.working();
        let folder = if self.setting.output.is_empty() {
            "No web build yet".to_string()
        } else if self.setting.output == "." {
            "The project's folder".to_string()
        } else {
            format!("{}/", self.setting.output.trim_end_matches('/'))
        };
        div()
            .flex()
            .flex_col()
            .gap_3()
            .children(self.note.clone().map(|n| div().text_xs().text_color(muted).child(n)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_xs().text_color(fg).child("Build command"))
                    .child(Input::new(&self.build_input).small().disabled(busy)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_xs().text_color(fg).child("Web build folder (with index.html at its top)"))
                    .child(self.render_folder_picker(folder, busy, cx))
                    .children(self.newer().map(|c| {
                        let output = c.output.clone();
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().flex_1().min_w_0().text_xs().text_color(muted).child(format!("Newer build: {}/ ({}, built {})", c.output, c.kind.label(), ago(c.built))))
                            .child(Button::new("play-use-newer").xsmall().label("Use it").disabled(busy).on_click(cx.listener(move |s, _, _, cx| s.pick(output.clone(), cx))))
                    })),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(div().text_xs().text_color(fg).child("Build uses threads"))
                            .child(div().text_xs().text_color(muted).child(
                                "Needed for Godot with Thread Support or Unity multithreading. Blocks things the game loads from other sites.",
                            )),
                    )
                    .child(Switch::new("play-threads").checked(self.setting.threads).disabled(busy).on_click(cx.listener(|s, on: &bool, _, cx| {
                        s.setting.threads = *on;
                        s.save_setting(cx);
                        cx.notify();
                    }))),
            )
            .into_any_element()
    }

    /// The chosen folder, and the list of builds in the project (newest first) to pick from,
    /// with Choose another folder… for one the list doesn't have.
    fn render_folder_picker(&self, folder: String, busy: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (fg, muted) = (theme.foreground, theme.muted_foreground);
        let when = (!self.setting.output.is_empty()).then(|| self.chosen_built()).flatten().map(|t| format!("built {}", ago(t)));
        let shown = div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap_2()
            .child(div().min_w_0().truncate().text_xs().text_color(if self.setting.output.is_empty() { muted } else { fg }).font_family(crate::fonts::code(cx)).child(folder))
            .children(when.map(|w| div().flex_none().text_xs().text_color(muted).child(w)));
        if self.candidates.is_empty() {
            return div()
                .flex()
                .items_center()
                .gap_2()
                .child(shown)
                .child(Button::new("play-folder").small().ghost().label("Choose…").disabled(busy).on_click(cx.listener(|s, _, _, cx| s.choose_folder(cx))))
                .into_any_element();
        }
        let me = cx.entity().downgrade();
        let list = self.candidates.clone();
        let chosen = self.setting.output.clone();
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(shown)
            .child(
                Button::new("play-folder")
                    .small()
                    .ghost()
                    .label(format!("{} found", count(list.len() as u64, "build")))
                    .dropdown_caret(true)
                    .disabled(busy)
                    .dropdown_menu(move |mut menu, _, _| {
                        for c in &list {
                            let me = me.clone();
                            let output = c.output.clone();
                            let label = format!("{}/   {} · built {}", c.output, c.kind.label(), ago(c.built));
                            menu = menu.item(PopupMenuItem::new(label).checked(c.output == chosen).on_click(move |_, _, cx| {
                                let _ = me.update(cx, |s, cx| s.pick(output.clone(), cx));
                            }));
                        }
                        let me = me.clone();
                        menu.separator().item(PopupMenuItem::new("Choose another folder…").on_click(move |_, _, cx| {
                            let _ = me.update(cx, |s, cx| s.choose_folder(cx));
                        }))
                    }),
            )
            .into_any_element()
    }

    fn render_link(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let record = self.record.as_ref()?;
        let theme = cx.theme();
        let (fg, muted, border, green, yellow, red) = (theme.foreground, theme.muted_foreground, theme.border, theme.green, theme.yellow, theme.red);
        let url = self.view.as_ref().map_or(record.url.clone(), |v| v.url.clone());
        let busy = self.working();
        let (u1, u2) = (url.clone(), url.clone());
        let mut lines: Vec<AnyElement> = Vec::new();
        if let Some(v) = &self.view {
            let (label, color) = match v.status.as_str() {
                "live" => ("Live", green),
                "hidden" => ("Under review", yellow),
                "expired" => ("Expired", red),
                "uploading" => ("Not published yet", muted),
                other => (other, muted),
            };
            let when = match v.status.as_str() {
                "expired" => match (&v.expires_at, revivable(v)) {
                    (Some(e), true) => format!("Ended {}. You can extend it until {}.", day(e), v.revivable_until.as_deref().map(day).unwrap_or_default()),
                    (Some(e), false) => format!("Ended {}.", day(e)),
                    _ => String::new(),
                },
                "hidden" => "Players reported it; it's hidden while we look.".into(),
                _ => v.expires_at.as_deref().map(|e| format!("Ends {} unless people keep playing.", until(e))).unwrap_or_default(),
            };
            lines.push(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_xs()
                    .child(div().size(px(7.)).rounded_full().bg(color))
                    .child(div().text_color(fg).font_weight(FontWeight::SEMIBOLD).child(label.to_string()))
                    .child(div().text_color(muted).child(when))
                    .into_any_element(),
            );
            let rating = v.rating.as_ref().and_then(|r| r.average.map(|a| (a, r.count)));
            let tiles = [
                ("Views", v.views_today.to_string(), format!("{} in all", v.views_total)),
                ("Players", v.players_today.to_string(), format!("{} in all", count(v.plays_total, "play"))),
                ("Avg. play", v.avg_play_seconds.map_or_else(|| "–".to_string(), duration), "per play".to_string()),
                (
                    "Rating",
                    rating.map_or_else(|| "–".to_string(), |(a, _)| format!("★ {a:.1}")),
                    rating.map_or_else(|| "no ratings yet".to_string(), |(_, n)| count(n, "rating")),
                ),
            ];
            let today = ["today", "today", "", ""];
            lines.push(
                div()
                    .flex()
                    .gap_2()
                    .children(tiles.into_iter().zip(today).map(|((label, big, small), when)| {
                        div()
                            .flex_1()
                            .min_w_0()
                            .px_2()
                            .py_1p5()
                            .rounded_md()
                            .bg(border.opacity(0.35))
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(div().text_xs().text_color(muted).child(if when.is_empty() { label.to_string() } else { format!("{label} {when}") }))
                            .child(div().text_base().font_weight(FontWeight::SEMIBOLD).text_color(if label == "Rating" && rating.is_some() { yellow } else { fg }).child(big))
                            .child(div().text_xs().text_color(muted).truncate().child(small))
                    }))
                    .into_any_element(),
            );
            let updated = if self.loading {
                "Updating…".to_string()
            } else {
                self.refreshed_at.map(|t| format!("Updated {}", ago(std::time::SystemTime::now() - t.elapsed()))).unwrap_or_default()
            };
            lines.push(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_xs()
                    .text_color(muted)
                    .child(div().flex_1().min_w_0().truncate().child(format!(
                        "Version {}{} · ratings are only shown to you",
                        v.version,
                        if v.isolated { " · served for a threaded build" } else { "" }
                    )))
                    .child(div().flex_none().child(updated))
                    .child(
                        Button::new("play-refresh")
                            .xsmall()
                            .ghost()
                            .icon(IconName::RotateCw)
                            .tooltip("Refresh (the numbers also refresh every 30 seconds)")
                            .disabled(self.loading)
                            .on_click(cx.listener(|s, _, _, cx| s.refresh(false, cx))),
                    )
                    .into_any_element(),
            );
        } else if self.missing {
            lines.push(div().text_xs().text_color(muted).child("This link isn't on the account you're signed in with (or it was deleted).").into_any_element());
        } else if self.loading {
            lines.push(div().text_xs().text_color(muted).child("Checking the link…").into_any_element());
        }
        let can_extend = self.view.as_ref().is_some_and(|v| v.warning.as_deref() == Some("expires_soon") || (v.status == "expired" && revivable(v)));
        Some(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .p_3()
                .rounded_md()
                .border_1()
                .border_color(border)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().flex_1().min_w_0().truncate().text_sm().text_color(fg).font_family(crate::fonts::code(cx)).child(url))
                        .child(
                            Button::new("play-copy")
                                .xsmall()
                                .ghost()
                                .icon(if self.copied { IconName::Check } else { IconName::Copy })
                                .label(if self.copied { "Copied" } else { "Copy" })
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(u1.clone()));
                                    s.copied = true;
                                    cx.notify();
                                })),
                        )
                        .child(Button::new("play-open").xsmall().ghost().icon(gpui_kit::assets::IconName::ExternalLink).label("Open").on_click(move |_, _, cx| cx.open_url(&u2))),
                )
                .children(lines)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .when(can_extend, |d| {
                            d.child(Button::new("play-extend").small().label("Extend 7 days").disabled(busy).on_click(cx.listener(|s, _, _, cx| s.extend(cx))))
                        })
                        .when(self.missing, |d| {
                            d.child(Button::new("play-new").small().label("Make a new link").disabled(busy).on_click(cx.listener(|s, _, _, cx| {
                                s.forget(None);
                                cx.notify();
                            })))
                        })
                        .when(self.view.is_some() && !self.confirm_off, |d| {
                            d.child(Button::new("play-all-stats").small().ghost().icon(gpui_kit::assets::IconName::ChartColumn).label("Stats by day").on_click(cx.listener(|s, _, _, cx| s.open_stats(cx))))
                        })
                        .child(div().flex_1())
                        .when(!self.missing && !self.confirm_off, |d| {
                            d.child(Button::new("play-off").small().ghost().label("Turn off link").disabled(busy).on_click(cx.listener(|s, _, _, cx| {
                                s.confirm_off = true;
                                cx.notify();
                            })))
                        })
                        .when(self.confirm_off, |d| {
                            d.child(div().text_xs().text_color(muted).child("The link stops at once and its files are deleted."))
                                .child(Button::new("play-off-cancel").small().ghost().label("Keep it").on_click(cx.listener(|s, _, _, cx| {
                                    s.confirm_off = false;
                                    cx.notify();
                                })))
                                .child(Button::new("play-off-yes").small().danger().label("Turn off").on_click(cx.listener(|s, _, _, cx| s.turn_off(cx))))
                        }),
                )
                .into_any_element(),
        )
    }

    fn render_phase(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = cx.theme();
        let (fg, muted, border, accent, yellow) = (theme.foreground, theme.muted_foreground, theme.border, theme.accent_foreground, theme.yellow);
        match &self.phase {
            Phase::Idle => None,
            Phase::Building => Some(div().text_xs().text_color(muted).child(format!("Building: {}. You can close this: it goes on in the background.", self.setting.build)).into_any_element()),
            Phase::Sending(step) => {
                let (text, frac) = match step {
                    Step::Asking => ("Getting ready…".to_string(), 0.),
                    Step::Uploading { done, total } => {
                        let f = if *total == 0 { 1. } else { *done as f32 / *total as f32 };
                        (format!("Uploading {} of {}", size(*done), size(*total)), f)
                    }
                    Step::Publishing => ("Publishing…".to_string(), 1.),
                };
                Some(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().text_xs().text_color(muted).child(format!("{text} · You can close this; the status bar shows it.")))
                        .child(div().h(px(4.)).w_full().rounded_full().bg(border).child(div().h_full().rounded_full().bg(accent).w(relative(frac.clamp(0., 1.)))))
                        .into_any_element(),
                )
            }
            Phase::Confirm(b) => {
                let first = self.record.is_none();
                Some(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .p_3()
                        .rounded_md()
                        .border_1()
                        .border_color(border)
                        .child(div().text_xs().text_color(fg).child(format!(
                            "{} from {}: {}, {}.",
                            if first { "Ready to share" } else { "Ready to update" },
                            crate::project_wizard::tilde(&b.folder),
                            count(b.files.len() as u64, "file"),
                            size(b.bytes)
                        )))
                        .when(first, |d| {
                            d.child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(div().text_xs().text_color(fg).child("Title (the link's name comes from it)"))
                                    .child(Input::new(&self.title_input).small()),
                            )
                            .child(div().text_xs().text_color(muted).child("Anyone with the link can play. It isn't listed anywhere, and it lasts 7 days, longer while people play."))
                        })
                        .children(b.warnings.iter().map(|w| div().text_xs().text_color(yellow).child(w.clone())))
                        .into_any_element(),
                )
            }
        }
    }
}

impl Render for PlayLinkSheet {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (fg, muted, border, bg, red) = (theme.foreground, theme.muted_foreground, theme.border, theme.background, theme.red);
        let busy = self.working();
        let has_link = self.record.is_some();
        let confirming = matches!(self.phase, Phase::Confirm(_));
        let main_label = match (&self.phase, self.busy_other) {
            (_, Some(b)) => b,
            (Phase::Building, _) => "Building…",
            (Phase::Sending(_), _) => if has_link { "Updating…" } else { "Sharing…" },
            (Phase::Confirm(_), _) => if has_link { "Upload and update" } else { "Upload and share" },
            (Phase::Idle, _) => if has_link { "Update link" } else { "Share" },
        };
        let body: AnyElement = if self.show_stats {
            self.render_stats(cx)
        } else if self.detecting {
            div().text_xs().text_color(muted).child("Looking for the web build…").into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .children(self.render_link(cx))
                .child(self.render_setting(cx))
                .children(self.render_phase(cx))
                .when(self.signed_out, |d| {
                    d.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().flex_1().text_xs().text_color(muted).child("Sign in to share a play link."))
                            .child(Button::new("play-sign-in").small().label("Sign in").on_click(|_, _, cx| crate::settings_account::show_sign_in(cx))),
                    )
                })
                .children(self.error.clone().map(|e| {
                    div()
                        .flex()
                        .items_start()
                        .gap_2()
                        .child(div().flex_1().text_xs().text_color(red).whitespace_normal().child(e))
                        .when(self.error_gone, |d| {
                            d.child(Button::new("play-new-after").small().label("Make a new link").on_click(cx.listener(|s, _, _, cx| {
                                s.forget(None);
                                cx.notify();
                            })))
                        })
                }))
                .into_any_element()
        };
        div()
            .id("play-link-sheet")
            .track_focus(&self.focus)
            .absolute()
            .inset_0()
            .flex()
            .justify_center()
            .items_start()
            .pt(px(70.))
            .bg(gpui_kit::black().opacity(0.25))
            .occlude()
            .capture_key_down(cx.listener(|s, ev: &KeyDownEvent, _, cx| {
                if ev.keystroke.key == "escape" && s.busy_other.is_none() {
                    if s.show_stats {
                        s.show_stats = false;
                        cx.notify();
                    } else if let Phase::Confirm(_) = s.phase {
                        s.phase = Phase::Idle;
                        cx.notify();
                    } else {
                        cx.emit(CloseSheet);
                    }
                    cx.stop_propagation();
                }
            }))
            .child(
                div()
                    .w(px(if self.show_stats { 640. } else { 540. }))
                    .p_4()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .rounded_lg()
                    .border_1()
                    .border_color(border)
                    .bg(bg)
                    .shadow_lg()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().text_base().font_weight(FontWeight::SEMIBOLD).text_color(fg).child("Play link"))
                            .child(div().flex_1())
                            .child(
                                Button::new("play-close")
                                    .xsmall()
                                    .ghost()
                                    .icon(IconName::Close)
                                    .tooltip("Close (Esc)")
                                    .on_click(cx.listener(|_, _, _, cx| cx.emit(CloseSheet))),
                            ),
                    )
                    .child(div().text_xs().text_color(muted).child("A link to your game's web build for friends and testers. It only changes when you click Share or Update link."))
                    .child(body)
                    .child(
                        div()
                            .pt_1()
                            .flex()
                            .items_center()
                            .gap_2()
                            .when(self.show_stats, |d| {
                                d.child(Button::new("play-stats-back").small().ghost().icon(IconName::ArrowLeft).label("Back").on_click(cx.listener(|s, _, _, cx| {
                                    s.show_stats = false;
                                    cx.notify();
                                })))
                            })
                            .child(div().flex_1())
                            .when(confirming, |d| {
                                d.child(Button::new("play-back").small().ghost().label("Cancel").on_click(cx.listener(|s, _, _, cx| {
                                    s.phase = Phase::Idle;
                                    cx.notify();
                                })))
                            })
                            .when(!confirming, |d| d.child(Button::new("play-done").small().ghost().label("Close").disabled(self.busy_other.is_some()).on_click(cx.listener(|_, _, _, cx| cx.emit(CloseSheet)))))
                            .when(!self.show_stats, |d| d.child(
                                Button::new("play-share")
                                    .small()
                                    .primary()
                                    .icon(gpui_kit::assets::IconName::Share2)
                                    .label(main_label)
                                    .disabled(busy || self.detecting || self.setting.output.is_empty())
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        if let Phase::Confirm(_) = s.phase {
                                            if let Phase::Confirm(b) = std::mem::replace(&mut s.phase, Phase::Idle) {
                                                s.send(b, cx);
                                            }
                                        } else {
                                            s.share(cx);
                                        }
                                    })),
                            )),
                    ),
            )
    }
}

/// How often an open sheet reads the link's numbers again.
const REFRESH_EVERY: Duration = Duration::from_secs(30);

/// An expired link can still be extended (within its grace).
fn revivable(v: &ShareView) -> bool {
    v.revivable_until.as_deref().and_then(parse).is_some_and(|t| t > chrono::Utc::now())
}

fn parse(s: &str) -> Option<chrono::DateTime<chrono::Utc>> {
    chrono::DateTime::parse_from_rfc3339(s).ok().map(|t| t.with_timezone(&chrono::Utc))
}

/// A date shortly: "Nov 28".
fn day(s: &str) -> String {
    parse(s).map(|t| t.with_timezone(&chrono::Local).format("%b %-d").to_string()).unwrap_or_else(|| s.to_string())
}

/// When something ends, from now: "in 5 days (Nov 28)", "today", "tomorrow".
fn until(s: &str) -> String {
    let Some(t) = parse(s) else { return s.to_string() };
    let days = (t.with_timezone(&chrono::Local).date_naive() - chrono::Local::now().date_naive()).num_days();
    match days {
        ..=0 => "today".into(),
        1 => "tomorrow".into(),
        n => format!("in {n} days ({})", day(s)),
    }
}

/// How long ago `t` was: "just now", "5 minutes ago", "2 hours ago", "3 days ago".
fn ago(t: std::time::SystemTime) -> String {
    let secs = t.elapsed().map(|d| d.as_secs()).unwrap_or(0);
    let (n, unit) = match secs {
        0..60 => return "just now".into(),
        60..3600 => (secs / 60, "minute"),
        3600..86_400 => (secs / 3600, "hour"),
        _ => (secs / 86_400, "day"),
    };
    format!("{} ago", count(n, unit))
}

/// A play's length: "45s", "5m 12s", "1h 3m".
pub(crate) fn duration(secs: f64) -> String {
    let s = secs.max(0.).round() as u64;
    match s {
        0..60 => format!("{s}s"),
        60..3600 => format!("{}m {}s", s / 60, s % 60),
        _ => format!("{}h {}m", s / 3600, (s % 3600) / 60),
    }
}

fn count(n: u64, word: &str) -> String {
    if n == 1 { format!("1 {word}") } else { format!("{n} {word}s") }
}

pub(crate) fn size(bytes: u64) -> String {
    let b = bytes as f64;
    if b >= 1_000_000. {
        format!("{:.1} MB", b / 1_000_000.)
    } else if b >= 1_000. {
        format!("{:.0} KB", b / 1_000.)
    } else {
        format!("{bytes} bytes")
    }
}

fn gone_word(status: &str) -> &'static str {
    match status {
        "removed" => "taken down",
        "deleted" => "deleted after it expired",
        _ => "turned off",
    }
}

#[cfg(test)]
mod tests {
    // Not `super::*`: gpui's own `test` attribute would take the place of the standard one.
    use super::{ago, count, duration, revivable, size, until};
    use wundur_core::play_link::ShareView;

    #[test]
    fn counts_and_sizes_read_well() {
        assert_eq!(count(1, "player"), "1 player");
        assert_eq!(count(3, "play"), "3 plays");
        assert_eq!(size(18_234_567), "18.2 MB");
        assert_eq!(size(4_200), "4 KB");
        assert_eq!(size(12), "12 bytes");
        assert_eq!((duration(45.2), duration(312.), duration(3780.)), ("45s".to_string(), "5m 12s".to_string(), "1h 3m".to_string()));
        let now = std::time::SystemTime::now();
        assert_eq!(ago(now), "just now");
        assert_eq!(ago(now - std::time::Duration::from_secs(5 * 60 + 3)), "5 minutes ago");
        assert_eq!(ago(now - std::time::Duration::from_secs(3600)), "1 hour ago");
        assert_eq!(ago(now - std::time::Duration::from_secs(3 * 86_400)), "3 days ago");
    }

    #[test]
    fn ends_are_said_from_today() {
        let soon = (chrono::Utc::now() + chrono::Duration::days(5)).to_rfc3339();
        assert!(until(&soon).starts_with("in 5 days ("), "{}", until(&soon));
        let past = (chrono::Utc::now() - chrono::Duration::days(1)).to_rfc3339();
        assert_eq!(until(&past), "today");
        let v = ShareView { status: "expired".into(), revivable_until: Some(soon), ..Default::default() };
        assert!(revivable(&v));
        let v = ShareView { status: "expired".into(), revivable_until: Some(past), ..Default::default() };
        assert!(!revivable(&v));
    }
}
