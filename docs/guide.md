# The Wundur guide

How Wundur works in detail, and how to build it and change it. For what it is and where to get it,
see the [README](../README.md).

## Run it

Needs Rust 1.99 (pinned in `rust-toolchain.toml`) and Claude Code (`claude`) on the PATH.
Keep the build output in one place every checkout shares, by default on the internal disk; to
put it on a roomier drive, set `CARGO_TARGET_DIR` in `~/.zshenv` (APFS, not exFAT: cargo needs
hard links). The scripts and the commands here use it when it's set:

```sh
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/Library/Caches/workbench-target}"
cargo run -p wundur-app --release -- /path/to/project      # the browser at that folder
cargo run -p wundur-app --release -- --new /path/to/project # a session there at once
cargo test --workspace
```

The window opens on the **session browser** at the folder given (or the current folder, like
`code .`; started from the Finder, the last folder). Remote: `--ssh host:/path/on/host`.

### The `wundur` command

`scripts/wundur` opens the browser at the current folder, or hands the request to the
window that is already open (one window for everything; the first one listens on a socket in
`$TMPDIR`). Install it once, after a release build:

```sh
CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/Library/Caches/workbench-target}" cargo build -p wundur-app --release
ln -s "$PWD/scripts/wundur" "$HOME/.local/bin/wundur"   # any folder on your PATH
```

Then `wundur`, `wundur ~/code/app`, `wundur --new .` or `wundur --ssh dev:/srv/app`.
It starts the copy `scripts/restart` keeps (below), or the build itself when there is none yet;
`WUNDUR_BIN` points it at another binary.

### Restarting onto a new build

`scripts/restart` builds the release binary, quits the running Wundur and starts the new
build in the same folder with the same arguments; the open sessions come back. It can run
from a terminal inside Wundur (the quit-and-start half is detached, so it outlives the app),
which is what the Run button on a `! ./scripts/restart` block in the chat does. `--no-build`
restarts without building; debug test copies are left running. Wundur is asked to quit
(`wundur --quit`), not stopped, so the quit question below applies.

The app runs from a copy of the build in `~/.local/share/wundur/release` (about 200 MB, made by
`scripts/keep-copy` at each restart), not from the build cache. macOS kills a program when the
disk its file is on goes away, so a build cache on an external drive would take the app down
each time the drive disconnects. `scripts/test-keep-copy` checks it.

### Closing with work in it

Closing asks first only when something would be lost, like any Mac app. A file with unsaved
changes asks Save, Don't Save or Cancel when its tab closes (Cmd+W, its ×, a middle click) or
when Wundur quits (Save All for several). Closing a session (Cmd+Shift+W, its menu) that is
mid-turn, or whose terminals run a command, asks Close or Cancel.

Quitting (Cmd+Q, the menu, the window's close button, or a restart) while a session is mid-turn
asks, with how many sessions are working and how many terminals are running a command: **Yes** quits and has each
working session told to carry on when Wundur starts again (it is sent a short message saying
so, once); **No** just quits; **Cancel** keeps Wundur open. With only terminal commands
running it asks whether to quit anyway.

## Layout and keys

    +-----------+----------------------------------------------------------------+
    | + New     | [grip] Files          ...  | [Claude Code][greet.py][zsh]       |
    | ● session | (file tree)                |  (the chat)                         |
    |   folder  |                            |                                     |
    | ○ session | [Files][Skills]            |                                     |
    |   ...     | [grip] Agent               |                                     |
    |           | (subagents)                |                                     |
    |           | [Agent]                    |                                     |
    +-----------+----------------------------+-------------------------------------+

- **Sessions are the top level**, listed down the left. Each is a whole workspace: a folder
  (local or over SSH), one agent conversation with its subagents, its own terminals, open
  files, skills and dock layout. A row shows a dot (blue working, amber needs permission,
  white unseen, hollow idle), the name (double-click to rename), folder and branch, a worktree
  badge, the last thing that happened and the cost so far. Drag rows to reorder; Cmd+Shift+B
  folds the list to a rail of dots and initials (names in tooltips).
- **New session** (Cmd+N, "+ New session"): the browser. Folders on the left (this folder,
  recent ones, then the folders here; type to filter, Up/Down to move, Cmd+Down to go into a
  folder, Cmd+Up for the parent), each with a green dot when an agent runs there and a count
  of its sessions. The selected folder's sessions on the right: running ones first ("running
  in another terminal since 10:42", Fork here, Take over when it stops), then recent ones
  (Continue); plus "Start a new session here" (Enter) and "New session in a git worktree"
  (Cmd+Enter). A session already open in the window just shows. Folder discovery runs off the
  UI thread and only for the rows on screen. Any folder opens from the system picker (the
  folder button beside the path, File > Open Folder…, Cmd+O), a path typed or pasted in the
  filter (`/…` or `~/…`, then Enter), or a folder dropped in from the Finder. Paths show as
  `~/…`.
- **Sessions come back.** The open sessions (folder, agent, conversation, number) and the
  shown one are saved whenever they change, so a restart or a crash loses nothing. On the
  next start they open again in their order, each dormant: the conversation shows at once
  from its file and the agent starts only when needed (a message).
  Closing a session takes it off the list; quitting does not.
- **Rename a folder** (File > Rename Folder…, or a session's context menu): its sessions
  close, the folder is renamed, Claude Code's project folder under `~/.claude/projects`
  (sessions and memory) moves with it, and the same sessions open again in the new place.
- **One view, the chat.** A Claude Code session runs `claude` headless, behind the window,
  over its structured stream (see "How Claude runs"); its own terminal interface is never
  run here. Permission prompts show in Chat with Allow and Deny. A terminal tab is a shell,
  where `claude` can be run by hand for what only its interface does (`/login`, say).
- **Cost or context.** On a subscription plan the session shows how full its context is
  ("22% of context", from the last turn's tokens against the model's window); billed per use
  (an API key or token in the environment, a cloud provider, or an `apiKeyHelper` in Claude
  Code's settings; no credential is read) it shows the cost. Click it to switch Auto, Always
  (cost) or Never (context).
- **Session ids**: the first 8 characters next to each session in the list and the browser;
  the whole id in the tooltip, a click copies it.
- **New terminals** (Cmd+T, or the button in the titlebar) open as a tab next to the agent's tab.
- **Web pages** (File > Open Web Page…): a tab among the files and terminals showing a page in
  the system web view (WKWebView, the Safari engine; no bundled browser). Back, Forward,
  Reload, the address (Enter loads; `3000` or `localhost:3000` is `http://localhost:3000`, a
  name without a scheme gets `https://`) and Open in the browser. Cmd+L goes to the address;
  a click on the page gives it the keys (Cmd+C, V, X, A, Z work in it). The page is a native
  view over the window: it follows its tab and hides when the tab is not shown, but gpui's
  menus, tooltips and notifications cannot draw over it (the folder rename dialog and the
  peeking session list hide it meanwhile). Right-click > Inspect Element opens Web Inspector.
  WebKit runs pages in its own processes; the About window counts them under Web pages.
  An http or https link in the chat, a Markdown preview or a terminal (Cmd+click) opens here;
  Cmd+click in the chat or a preview hands it to the default browser instead.
- **A session open elsewhere is never continued here as it is.** It counts as open when a
  `claude` process names it on its command line (`--resume`, `-r`, `--session-id`; found
  wherever that process runs), when a `claude` without one works in the folder (its folder
  from `proc_pidinfo`, else `lsof`), or when its file changed in the last 10 seconds. Such a
  session offers only Fork here and (with a process) Take over when it stops, and a plain
  Continue is checked again at the moment of opening and refused if it has become live.
- **Long sessions**: the file is read as a stream, never whole. Chat builds only the context
  after the last compaction; each earlier stretch is a line that is read when it is scrolled
  to, under a "Context compacted here" divider whose summary opens on a click. Tool results
  in a history keep their first 16 KB. A 150 MB scratch session with five compactions opens
  in about 0.15 s.
- **Chat** reads like the chat apps people know: a centred column (760 px at most), the
  person's messages as rounded bubbles on the right, Claude's replies as plain text across
  the column, code blocks with their language and a copy button, Copy under each message on
  hover. The composer floats at the bottom of the column: the text, images to send as
  thumbnails (paste, drop, or the paperclip; click one to see it full size, x to remove), the
  model, the permission mode and a send button that turns into stop while Claude works.
  The reply streams as it is written. The thinking line shows how long the turn has run. Copy conversation
  (Cmd+Opt+C, the chat's ... menu, File menu) copies the whole thread as Markdown.
- **On the side** (`/btw`, Claude Code): a question answered from what Claude already knows,
  while it goes on working. Start the message with `/btw`, or tick **btw** by the send button
  (there while Claude works and something is written). The answer shows over the message box,
  with room for follow-ups, and never enters the chat; "Add to message" puts it in the
  message box. It runs no tools, takes no images, and is not kept over a restart.
- **Long pastes** (10 lines or 1,000 characters) go into the message box as one pill,
  "Pasted text · 40 lines", where the cursor is: one unit (the cursor steps over it, one
  Backspace takes it), with a card above the box to show it in the text field or remove it.
  Sending puts the whole text back in its place. In the chat a paste folds to a line that
  opens it, Wundur's own and Claude Code's (its `<pasted_content>` markers), so older
  conversations fold too.
- **Run** on a `!` command in the chat (`! git push`): the command, without the `!`, is
  typed into a terminal of the session's folder and run, so a password or login prompt has
  somewhere to be answered.
- **Tool and agent cards.** A running Bash command's card shows its latest output live;
  running cards spin and show their elapsed time. A subagent's report (or a teammate's
  message) is a one-line card that opens to the whole report. When a tool call fails in a
  known, avoidable way (so far: zsh refusing an unquoted `?`, `*` or `[`, as in a URL), its
  card says so and offers "Fix so it doesn't happen again": a Claude Code hook, a CLAUDE.md
  line or a shell setting, each saying what it writes where before anything is written.
  Wundur never changes or retries the call itself.
- **Diffs**: a file the session edited can show everything the session changed in it, as one
  diff (rebuilt by undoing its edits): Open diff on an edit card, the Edited list, or
  Cmd+click on a path in a terminal.
- **Files**: the tree follows the folder as it changes (a file made in a terminal shows at
  once; git-ignored files stay out). New File… and New Folder… from the buttons in the
  panel's header (at the project root) or a right-click (in that folder): the name is typed
  in place, `a/b.rs` makes the folders between, and a new file opens.
- **Model and permission mode** from the composer. A new model, effort or permission mode
  ends the agent's process; the next message starts it again on the same conversation with
  it (Claude Code's own `/model` would also save the model as the default for every new
  session in the person's settings).
- **Images**: images sent from Chat go to Claude Code with the message. Images in history
  show as thumbnails. They are kept in `~/Library/Caches/wundur/images/<session>` and
  removed after 30 days; nothing is uploaded anywhere else.
- **Light and dark** follow the macOS appearance, live; the System | Light | Dark buttons in
  the titlebar (or View > Appearance) set it (saved as `appearance`). Both carry the round 4 hierarchy; the terminal has a light
  palette too and answers programs that ask for its colours (OSC 10/11), so those that adapt
  can. The accent is the icon's periwinkle (#6084E8); crane yellow marks what wants
  attention.
- **The icon** (`crates/wundur-app/assets/icon`): the owner's art at 128 px and up, the
  character alone for 16 to 64 px, in `Wundur.icns`; the Dock shows it while the app runs.
- **Worktrees** are explicit: the browser's right side is titled with the folder's repository
  and branch, and "New session in a git worktree..." first shows what it will make ("Copy of
  proj (main) into ../proj-2, branch wundur/proj-2") with the name editable.
- **Panel headers and sheet tabs** (after an earlier app): a tool panel (Files, Skills,
  Agent) has a title bar with a grip to drag it by, its title, its actions and
  options on hover; tool panels sharing a spot put their tabs along the bottom, the shown one
  joined to the content above with an accent line. Rows carry icons: files by type and coloured
  by language (folders in one warm tone), skills by kind and coloured by source (green
  project, cyan user, violet plugin; the description is the row's tooltip), terminals green
  while running, subagents by status. Blue is kept for focus. Documents (the chat, files, terminals) keep
  their tabs on top in the same style. Everything drags between groups or onto an edge to
  split (gpui-component's DockArea under a custom renderer, `dock_skin.rs`); "Reset layout"
  restores the default, and the arrangement is saved per folder.
- **Subagents** run live: a strip on top of the chat while they run, a list in the Agent
  panel (finished ones folded under Completed), and a card per subagent in the chat. A
  restored session shows only the subagents of its loaded part (after the last compaction).
- **About Wundur** (the app menu): what it is and what it is built with; its memory (the
  figure Activity Monitor shows, with a chart of the last minute) apart from the agents' own
  programs and web pages; and the machine. A session is one conversation: earlier and
  running sessions of a folder are found in the session browser (Cmd+N), not inside a session.
- When the agent in one session edits a file another session in the same folder has open,
  that file shows "also edited by session ...".

| Keys | What |
| --- | --- |
| Cmd+N / Cmd+Shift+W | New session (the browser) / close the session |
| Cmd+O | Open a folder (the system picker) |
| Cmd+Shift+B | Fold or unfold the session list |
| Ctrl+Tab / Ctrl+Shift+Tab | Next / previous session |
| Cmd+T | New terminal tab |
| Cmd+B | Fold or unfold the tool panels |
| Cmd+\\ / Cmd+Shift+\\ | Move the shown file or terminal into a new group beside / below |
| Cmd+Shift+C / Cmd+Shift+E | Zoom the chat / zoom the code group (again to unzoom) |
| Cmd+S, Cmd+W | Save, close tab |
| Cmd+E | Markdown: rendered or editor |
| F2 | Rename the focused tab |
| Cmd+click in code | Go to definition (quick symbol index) |
| Ctrl+- / Ctrl+Shift+- | Back / forward through jumps |
| Cmd+L | Focus the message box |
| Cmd+Opt+C | Copy the conversation as Markdown |
| Cmd+, | Settings: appearance, sessions, the chat, the message box, terminals, alerts |

Environment: `WUNDUR_MODEL=haiku` picks the model; `WUNDUR_PERMISSION_MODE=default`
starts sessions in that permission mode; `WUNDUR_PERF=1` prints timings;
`WUNDUR_CONTROL=<fifo>` accepts test commands (`open`, `term`, `type`, `split`, `send`,
`allow`, `new`, `browse`, `tab`, `tabs`, `move-session`, `fold-sessions`, `chat`, `chat-top`, `chat-scroll`, `panel`, `earlier`, `resume`, `fork`, `takeover`, `key`, `state`,
...; see `control.rs`, `shell.rs`, `workspace.rs`); `WUNDUR_BACKGROUND=1` opens windows
without taking focus; `WUNDUR_CONFIG_DIR` moves the settings folder (and the window's
socket with it); `WUNDUR_TEST_BACKENDS=1` adds the scripted test agent to the browser.

## Layout of the code

- `crates/wundur-core`: no UI. The gitignore-aware file tree, skills and frontmatter, the
  chat state built from agent events (tool calls, permission prompts, diffs, subagents,
  cost), `path:line` link detection, tab names, and the `Host` interface every project
  operation and every program goes through.
  - `agent`: the neutral model: `Event` (text, tool call and result with an optional diff,
    permission request, subagent start, progress and end, usage and cost, status), the
    `Agent` trait (start, send, answer a permission prompt, interrupt, stop), `Backend`
    (what a kind of agent offers) with `Capabilities`, and the `Registry`.
  - `backends::claude`: Claude Code. Its `stream-json` format, session files under
    `~/.claude/projects`, skill folders and process discovery live here and nowhere else.
  - `backends::scripted`: a fake agent for tests that plays a fixed turn of neutral events.
- `crates/wundur-app`: the gpui window. It only knows `Backend`, `Agent` and `Event`;
  `src/backends.rs` is the one file that names a backend, and a test fails if another file
  does.

## Adding an agent backend

1. Add `crates/wundur-core/src/backends/<name>/` (or one file) and list it in
   `backends/mod.rs`.
2. Implement `Agent` for one running conversation: build a `ProgramSpec` (program, arguments,
   environment, folder) and start it with `host.program_command(&spec)`, so it runs locally or
   over SSH the same way. Read its output on a thread, map each line onto `agent::Event`s and
   pass them to the `Sink` as `Message::Event`; stderr lines as `Message::Log`; `Message::Closed`
   when it ends.
3. Implement `Backend`: an `id` (saved with sessions), a `name` (shown in the window),
   `capabilities()`, and `new_agent()`. Implement only the optional parts it has: `skills` and
   `create_skill`, `earlier_sessions`, `session_count`, `load_session`, `running` and
   `running_elsewhere`. The window hides what `capabilities()` says is missing (skills, earlier
   sessions, forking, subagents, permission prompts, side questions, the accept-edits toggle, models).
4. Register it in `crates/wundur-app/src/backends.rs`. The new-session browser then offers
   it.
5. Test it the way `backends/scripted.rs` and `backends/claude/mod.rs` do: drive the `Agent`
   through the trait and apply its events to a `Conversation`. Recorded output belongs in
   `crates/wundur-core/tests/fixtures`.

## How Claude runs

Each session runs `claude -p --output-format stream-json --input-format stream-json
--verbose --include-partial-messages --permission-prompt-tool stdio` in the project folder
(`--resume <id>` to continue a conversation, with `--fork-session` for a fork), started with
the first message, locally or over SSH the same way. One JSON object per line arrives on its
output: the session's start, the reply as it streams, each tool call and result, permission
prompts (`control_request`, answered from Chat with a `control_response`) and the end of each
turn with its cost and usage. Messages, permission answers and interrupts go back on its
input. `backends/claude/stream.rs` has the format; lines it does not know are skipped, so a
newer `claude` does not break the window.

A question on the side (`/btw`) is a `control_request` of ours, `side_question`, answered with a
`control_response` while the turn goes on. Claude Code does not document it (found in 2.1.355);
a version without it says so, and the card over the message box passes that on.

On this machine it is also started with `--mcp-config <file>`: a tool servers file of the window's own (in a
`wundur-<tag>-<pid>` folder in the system's temporary folder, removed when the window closes)
naming `wundur-mcp` (built next to `wundur`), the tool server for Wundur's own tools, which
passes each call to the window over a local socket. Nothing in `~/.claude` is changed.

An earlier session is read from its file under `~/.claude/projects` when it is opened again:
messages, tool calls and results, diffs, subagents and token counts. The file has no cost,
so that is an estimate, marked `~`, from the token counts and the published per-token prices
(`backends/claude/pricing.rs`).

## Remote over SSH: the plan

Every project operation goes through `wundur_core::host::Host`: list and read files, read
and write skills, watch for changes, the terminal's shell, and the `claude` command.

- `LocalHost`: this machine.
- `SshHost` (first steps, in the prototype): one `ssh` command per operation over a shared
  control connection (`ControlMaster`). The terminal is `ssh -t host 'cd dir && exec $SHELL -l'`
  in the local PTY; Claude is `ssh -T host claude -p ...` with the same stream over the ssh
  pipes. Files are read with `cat`, listed with `git ls-files`. No file watching.
- Next: a small headless helper binary (`wundur-remote`), copied to the host on first
  connect and started over `ssh` (the approach Zed uses for remote development). It speaks a
  compact length-prefixed protocol over its stdin and stdout: list, read, write, watch
  (notify on the remote), spawn PTY, spawn `claude`, and later spawn language servers. One
  connection carries everything; the `Host` trait stays the same, with an `RemoteHost`
  implementation talking to the helper.

## Code intelligence: the plan

For reading and navigating code in the editor (not for the Claude panel).

- Now: every `path:line` or file name in Claude's messages, tool cards and diffs is a link
  that opens the file at that line.
- Next: a tree-sitter symbol index (definitions per file, outline, go to definition by name),
  built on a background thread through `Host`.
- Then LSP: hover for type and docs, Cmd+click go to definition, find references, back and
  forward through jumps; completions last. gpui-component's code editor already has hooks for
  LSP hover, completion and diagnostics. Language servers run where the code is: on the remote
  host through the helper binary, with the protocol forwarded over the same connection.

## What is missing

- Remote: `--ssh host:/path` is wired (terminal and Claude over ssh, files over one `ssh`
  command each) but untested, since no SSH host was available. No remote file watching.
- Code intelligence: definitions come from line patterns, not tree-sitter queries or LSP. No
  hover, no find references, no outline view yet.
- Editor: a file changed on disk while it has unsaved edits is not reloaded and not flagged.
- Claude: images in tool results show as `[image]`.
- Sessions: sessions on other machines (SSH) are not restored after a restart; worktree
  sessions are local only; the shared-folder warning covers edits by
  Claude, not edits typed in another session's editor.
- Docking: dock tabs cannot be double-clicked to rename (F2 or the tab menu instead). Tabs
  that do not fit scroll rather than shrink; there is no overflow menu.
- Session list and browser: the browser has no remote recent folders and lists folders only (not files). The live dot sees agents
  on this machine only.
- Claude Code sessions: a reopened session's cost is an estimate from token counts. What
  only Claude Code's own interface does (its `/login`, its interactive commands) is done in
  a shell terminal, not in Chat.
- Terminal: no mouse reporting, no kitty keyboard protocol, no IME composition (dead keys
  and CJK input), no cursor blink, fixed colours and font (Menlo 12.5).
- Skills that come with Wundur are folders in `crates/wundur-core/skills/`: add one with a
  SKILL.md and every agent gets it through the `read_skill` tool, and the Skills tab lists it.
- Skills: plugin skills are found from `installed_plugins.json` and their `skills/` folder
  only (custom skill paths in a plugin manifest are not read). No delete or rename.
- Idle CPU is about 1 percent: gpui wakes the main thread on every display refresh even
  when nothing is drawn.
- Windows and Linux: nothing Mac-only in the core, but the app was only built and run on
  macOS.
