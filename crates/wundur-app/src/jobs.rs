//! Work that carries on after its dialog closes, shown in the status bar while it goes: for
//! now a play link's build and upload. The Play link sheet starts one and closes; the job
//! lives here, on the app, so its progress and its result outlive the sheet. When it ends the
//! shell tells the person with a toast (see [`crate::toast`]) and, if the sheet is open again,
//! shows it there.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui_kit::*;
use wundur_core::play_link::{self as pl, Build, ShareRecord, ShareView, Step};

/// How often a running upload's progress is read for the bar.
const PROGRESS_EVERY: Duration = Duration::from_millis(250);

/// Where a play link's upload is.
#[derive(Clone, Debug)]
pub enum Stage {
    /// The project's build command is running.
    Building,
    Sending(Step),
    /// Built and listed; it waits for the person to look before it goes up (the first link,
    /// or a build with warnings).
    Ready(Build),
    /// It stopped; kept until the person opens the sheet (where the error shows).
    Failed { message: String, gone: bool },
}

/// A play link's build and upload, for one project.
pub struct Upload {
    /// The session's folder (where the build runs): what the sheet is opened for.
    pub root: PathBuf,
    /// The project's name, for the bar and the toasts.
    pub name: String,
    pub stage: Stage,
}

impl Upload {
    /// Still going (not waiting on the person, not failed).
    pub fn running(&self) -> bool {
        matches!(self.stage, Stage::Building | Stage::Sending(_))
    }

    /// What the bar says, and how far along it is (0 to 1) while it sends.
    pub fn label(&self) -> (String, Option<f32>) {
        let name = &self.name;
        match &self.stage {
            Stage::Building => (format!("{name}: building"), None),
            Stage::Sending(Step::Asking) => (format!("{name}: getting ready to upload"), Some(0.)),
            Stage::Sending(Step::Uploading { done, total }) => {
                let f = if *total == 0 { 1. } else { *done as f32 / *total as f32 };
                (format!("{name}: uploading {} of {}", crate::play_link_sheet::size(*done), crate::play_link_sheet::size(*total)), Some(f))
            }
            Stage::Sending(Step::Publishing) => (format!("{name}: publishing"), Some(1.)),
            Stage::Ready(_) => (format!("{name}: built, ready to upload"), None),
            Stage::Failed { .. } => (format!("{name}: upload failed"), None),
        }
    }
}

/// What happened to an upload, for the shell (a toast, or the open sheet).
pub enum JobEvent {
    Published { root: PathBuf, name: String, updated: bool, view: Box<ShareView> },
    Failed { root: PathBuf, name: String, message: String },
    /// Built; waits for a look before it goes up.
    Ready { root: PathBuf, name: String },
}

#[derive(Default)]
pub struct Jobs {
    pub uploads: Vec<Upload>,
}

impl EventEmitter<JobEvent> for Jobs {}

struct JobsGlobal(Entity<Jobs>);

impl Global for JobsGlobal {}

pub fn init(cx: &mut App) {
    let jobs = cx.new(|_| Jobs::default());
    cx.set_global(JobsGlobal(jobs));
}

/// The app's jobs (`None` before [`init`], as in some tests).
pub fn jobs(cx: &App) -> Option<Entity<Jobs>> {
    cx.try_global::<JobsGlobal>().map(|g| g.0.clone())
}

impl Jobs {
    pub fn upload(&self, root: &Path) -> Option<&Upload> {
        self.uploads.iter().find(|u| u.root == root)
    }

    /// Take a built upload waiting for a look (the sheet shows it to confirm).
    pub fn take_ready(&mut self, root: &Path, cx: &mut Context<Self>) -> Option<Build> {
        let ix = self.uploads.iter().position(|u| u.root == root && matches!(u.stage, Stage::Ready(_)))?;
        let Stage::Ready(build) = self.uploads.remove(ix).stage else { return None };
        cx.notify();
        Some(build)
    }

    /// Take a failed upload's error (`message`, and whether the link is gone): the sheet shows it.
    pub fn take_failed(&mut self, root: &Path, cx: &mut Context<Self>) -> Option<(String, bool)> {
        let ix = self.uploads.iter().position(|u| u.root == root && matches!(u.stage, Stage::Failed { .. }))?;
        let Stage::Failed { message, gone } = self.uploads.remove(ix).stage else { return None };
        cx.notify();
        Some((message, gone))
    }

    fn set(&mut self, root: &Path, stage: Stage, cx: &mut Context<Self>) {
        if let Some(u) = self.uploads.iter_mut().find(|u| u.root == root) {
            u.stage = stage;
            cx.notify();
        }
    }

    fn remove(&mut self, root: &Path, cx: &mut Context<Self>) {
        self.uploads.retain(|u| u.root != root);
        cx.notify();
    }

    /// Put `upload` in, in place of one that waited or failed; false when one is still
    /// going for the same project.
    fn begin(&mut self, upload: Upload, cx: &mut Context<Self>) -> bool {
        if self.uploads.iter().any(|u| u.root == upload.root && u.running()) {
            return false;
        }
        self.uploads.retain(|u| u.root != upload.root);
        self.uploads.push(upload);
        cx.notify();
        true
    }
}

/// What's needed to build and send a project's link.
pub struct Request {
    pub root: PathBuf,
    pub record_root: PathBuf,
    pub name: String,
    /// The link it updates (none: a new link, which waits for a look before it goes up).
    pub existing: Option<ShareRecord>,
    /// The build command (none: the folder goes up as it is).
    pub build: String,
    pub folder: PathBuf,
    pub title: String,
    pub threads: bool,
}

/// Build (when there's a command) and list the build; then send it, or (a new link, or one
/// with warnings) wait for the person to look. False when an upload for the project is
/// still going.
pub fn share(req: Request, cx: &mut App) -> bool {
    let Some(jobs) = jobs(cx) else { return false };
    let stage = if req.build.is_empty() { Stage::Sending(Step::Asking) } else { Stage::Building };
    let upload = Upload { root: req.root.clone(), name: req.name.clone(), stage };
    if !jobs.update(cx, |j, cx| j.begin(upload, cx)) {
        return false;
    }
    let (root, build, folder) = (req.root.clone(), req.build.clone(), req.folder.clone());
    let task = cx.background_spawn(async move {
        if !build.is_empty() {
            pl::run_build(&root, &build)?;
        }
        pl::scan(&folder)
    });
    cx.spawn(async move |cx| {
        let result = task.await;
        cx.update(|cx| match result {
            Err(message) => fail(&jobs, &req.root, &req.name, message, false, cx),
            Ok(b) if req.existing.is_none() || !b.warnings.is_empty() => {
                jobs.update(cx, |j, cx| {
                    j.set(&req.root, Stage::Ready(b), cx);
                    cx.emit(JobEvent::Ready { root: req.root.clone(), name: req.name.clone() });
                });
            }
            Ok(b) => {
                jobs.update(cx, |j, cx| j.remove(&req.root, cx));
                send(req, b, cx);
            }
        });
    })
    .detach();
    true
}

/// Upload `build` and publish it, its progress in the bar. False when an upload for the
/// project is still going.
pub fn send(req: Request, build: Build, cx: &mut App) -> bool {
    let Some(jobs) = jobs(cx) else { return false };
    let upload = Upload { root: req.root.clone(), name: req.name.clone(), stage: Stage::Sending(Step::Asking) };
    if !jobs.update(cx, |j, cx| j.begin(upload, cx)) {
        return false;
    }
    let step = Arc::new(Mutex::new(Step::Asking));
    let seen = step.clone();
    let record_root = req.record_root.clone();
    let existing = req.existing.as_ref().map(|r| r.id.clone());
    let (title, threads) = (req.title.clone(), req.threads);
    let task = cx.background_spawn(async move {
        let made = |r: ShareRecord| {
            let _ = pl::save_record(&record_root, &r);
        };
        let progress = move |s: Step| {
            if let Ok(mut now) = step.lock() {
                *now = s;
            }
        };
        pl::publish(existing.as_deref(), &title, &build, threads, &progress, &made).map_err(|e| (e.to_string(), pl::is_gone(e.code())))
    });
    // The bar follows the progress while it goes (only when what it says moves on).
    let watched = jobs.downgrade();
    let root = req.root.clone();
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(PROGRESS_EVERY).await;
            let now = seen.lock().map(|s| s.clone()).unwrap_or(Step::Asking);
            let going = watched
                .update(cx, |j, cx| match j.uploads.iter_mut().find(|u| u.root == root) {
                    Some(u) if matches!(u.stage, Stage::Sending(_)) => {
                        let before = u.label().0;
                        u.stage = Stage::Sending(now);
                        if u.label().0 != before {
                            cx.notify();
                        }
                        true
                    }
                    _ => false,
                })
                .unwrap_or(false);
            if !going {
                break;
            }
        }
    })
    .detach();
    cx.spawn(async move |cx| {
        let result = task.await;
        cx.update(|cx| match result {
            Ok(view) => {
                // A new link was kept as soon as it was made; it takes the API's address and
                // title now.
                if let Some(mut r) = pl::record(&req.record_root) {
                    r.url = view.url.clone();
                    r.title = view.title.clone();
                    let _ = pl::save_record(&req.record_root, &r);
                }
                jobs.update(cx, |j, cx| {
                    j.remove(&req.root, cx);
                    cx.emit(JobEvent::Published { root: req.root.clone(), name: req.name.clone(), updated: req.existing.is_some(), view: Box::new(view) });
                });
            }
            Err((message, gone)) => fail(&jobs, &req.root, &req.name, message, gone, cx),
        });
    })
    .detach();
    true
}

/// For the control channel: sample jobs in the bar (an upload of `root` under way, another
/// project's failed), to look at it.
pub fn look(root: PathBuf, name: String, cx: &mut App) {
    let Some(jobs) = jobs(cx) else { return };
    jobs.update(cx, |j, cx| {
        j.uploads = vec![
            Upload { root, name, stage: Stage::Sending(Step::Uploading { done: 12 * 1024 * 1024, total: 18 * 1024 * 1024 }) },
            Upload { root: "/tmp/other-game".into(), name: "Other game".into(), stage: Stage::Failed { message: "The connection dropped.".into(), gone: false } },
        ];
        cx.notify();
    });
}

fn fail(jobs: &Entity<Jobs>, root: &Path, name: &str, message: String, gone: bool, cx: &mut App) {
    jobs.update(cx, |j, cx| {
        j.set(root, Stage::Failed { message: message.clone(), gone }, cx);
        cx.emit(JobEvent::Failed { root: root.to_path_buf(), name: name.to_string(), message });
    });
}

#[cfg(test)]
mod tests {
    use super::{Path, Stage, Step, Upload, init, jobs};
    use gpui_kit::TestAppContext;
    use wundur_core::play_link::Build;

    fn upload(stage: Stage) -> Upload {
        Upload { root: "/p".into(), name: "Gummy Dash".into(), stage }
    }

    #[test]
    fn the_bar_says_how_far_an_upload_is() {
        let u = upload(Stage::Sending(Step::Uploading { done: 512 * 1024, total: 1024 * 1024 }));
        let (text, frac) = u.label();
        assert!(text.starts_with("Gummy Dash: uploading "), "{text}");
        assert_eq!(frac, Some(0.5));
        assert!(u.running());
        assert!(!upload(Stage::Failed { message: "no".into(), gone: false }).running());
        assert_eq!(upload(Stage::Ready(Build::default())).label().0, "Gummy Dash: built, ready to upload");
    }

    #[gpui_kit::test]
    fn a_second_upload_of_a_project_waits_for_the_first(cx: &mut TestAppContext) {
        cx.update(init);
        cx.update(|cx| {
            let jobs = jobs(cx).unwrap();
            assert!(jobs.update(cx, |j, cx| j.begin(upload(Stage::Building), cx)));
            assert!(!jobs.update(cx, |j, cx| j.begin(upload(Stage::Sending(Step::Asking)), cx)));
            // One that failed (or waits) gives way to a new one.
            jobs.update(cx, |j, cx| j.set(Path::new("/p"), Stage::Failed { message: "no".into(), gone: false }, cx));
            assert!(jobs.update(cx, |j, cx| j.begin(upload(Stage::Sending(Step::Asking)), cx)));
            assert_eq!(jobs.read(cx).uploads.len(), 1);
            assert!(jobs.update(cx, |j, cx| j.take_failed(Path::new("/p"), cx)).is_none());
        });
    }
}
