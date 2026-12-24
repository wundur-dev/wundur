<p align="center">
  <img src="crates/wundur-app/assets/icon/wundur-512.png" alt="Wundur icon: a cream voxel character beside a golden crane lowering a cube" width="128" height="128">
</p>

<h1 align="center">Wundur Studio</h1>

<p align="center"><b>Make games with Claude Code, and the characters to put in them.</b><br>
A free, open source Mac app. <a href="https://wundur.ai">wundur.ai</a></p>

![A zombie shooter running in Wundur Studio beside the chat that built it](docs/images/zombie-shooter.jpg)

Wundur is a window around the coding agent you already use. You describe the game in the chat, the
agent builds it, and a web game runs right beside it as it changes. When the game needs people, the
agent makes them with Wundur's character builder: rigged, animated and yours to adjust.

The game in the picture was built that way: six prompts, a page of notes and 43 minutes. The town
is code; the hero and the zombies came from the character builder.

## Get it

**[Download the latest release](https://github.com/wundur-dev/wundur/releases/latest)**, open the
`.dmg` and drag Wundur Studio to Applications.

You need:

- A Mac with macOS 12 or later, Apple silicon or Intel.
- [Claude Code](https://claude.com/claude-code), installed and signed in. Wundur runs it with your
  own account and adds no charge. Cursor's agent works too.

**Your first five minutes:** choose New Project, pick Three.js, name it, and ask for a small game.
Then ask for a hero.

## What it does

- **Characters.** People, elves, orcs, demons and undead, in styles from realistic to Saturday
  cartoon. Pick a type and move a few sliders, open all of them, or let the agent do it. They export
  as rigged, animated GLB files for Three.js, Godot, Unity and others. This runs on your Mac and
  costs nothing.
- **Projects.** New Project starts a game in Three.js, Phaser, Godot or Unity, with notes that tell
  the agent how that engine likes to work.
- **The game beside the chat.** Web pages, 3D models, pictures and terminals open as tabs next to
  the conversation, so you see what the agent sees.
- **Many sessions at once.** Each has its own folder, chat, files and terminals, and comes back
  after a restart.
- **Smaller tools:** voxel models, sprite sheets and a model viewer, for you and for the agent.

Optional tool packs connect paid services for images, sound and 3D models. Nothing above needs them.

## Is it for you?

**Probably,** if you use Claude Code on a Mac and want to make games, above all if characters are
where you get stuck.

**Probably not** if you want a game engine (Wundur works with one, it isn't one), if you don't want
to use a coding agent, or if you are on Windows or Linux: it has only been built and run on macOS.

It is early. It started as a tool to fix our own hangups with working with Claude, and it is shared
in case it helps with yours. Expect rough edges, and please
[tell us about them](https://github.com/wundur-dev/wundur/issues).

## More

- [The guide](docs/guide.md): every feature in detail, keys, building from source, how the code is
  laid out, and [what is missing](docs/guide.md#what-is-missing).
- Build it yourself: with Rust installed, `cargo run -p wundur-app --release`. Set up the build
  folder first, as [the guide says](docs/guide.md#run-it).

[Apache-2.0](LICENSE), copyright Wundur AI Learning, LLC. Work by others that comes with it is
credited in [NOTICE](NOTICE).
