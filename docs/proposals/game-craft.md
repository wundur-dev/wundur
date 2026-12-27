# The `game-craft` skill

Status: built 2026-12-27 (`crates/wundur-core/skills/game-craft/`). The first design had four
parts; testing cut it to the one agents needed. This says what it does, what was left out and why.

## Why

The person should be able to tell their story, say what they want in their own words, and get a
good game without knowing what to ask for. It is for someone making a game from their own story
first, and for quick test games second.

## What testing found

Fresh agents (Claude Opus) got plain requests on copies of real projects, without a skill first.

| Request | Without the skill |
|---|---|
| "The shooting feels weak" | Good. Added input buffering, recoil and stronger hits unasked, and measured them |
| "What's keeping this from being a really good game?" | Good. Found that nothing was at stake; added a goal, choices and an ending |
| "Make me the first scene" of a two-sentence story (2 runs) | Good scenes. What the agent invented was listed only in chat |
| The next session on that story (2 runs) | **Failed.** Gave the first agent's inventions back as the person's story, and built on them |
| "Plan the next scene" in a large story game (2 runs) | Good scenes, the plan's own inventions marked. Neither noticed what was already in the game with no record of being agreed |

So this model knows how games are made, and a list of techniques would add nothing for it. What it
lacks is a memory of whose idea each thing was. The chat ends, and an agent's guess becomes fact.

## What it does

- Keeps one page, `GAME.md`: **Decided** (only what the person said), **Made up, not agreed yet**,
  **Open**, and **Not now**. A project with design documents of its own keeps using those.
- Points `AGENTS.md` at it, so a session that never loads the skill still sees it.
- Says when an idea would change something decided, and leaves the big answers to the person.
- Goes for the strongest scene all the same. The first wording made an agent timid: it moved the
  scene the story had been promising into a message. It now says to play such a moment in front of
  the player, and to write down what that took.

With the skill, both first scenes kept the record. The next session asked "what did I decide?"
answered with the three things the person had said, and listed the rest as made up. In the large
story game all three runs noticed that `AGENTS.md` didn't mention the design documents, and
one found a name and a whole scene that nobody had recorded as agreed.

These are one to three runs of each, with one model: enough to choose what to write, not a
measurement. Other agents and smaller models haven't been tried.

## How it reaches the agent

- Every agent gets it through `read_skill`; the tool server's instructions name it.
- New projects' `AGENTS.md` says to read `GAME.md` first.

## Left out

- **Techniques by scene, and a review checklist.** Agents did both well without help. Worth
  another look if a smaller model does them badly.
- **Seeing and playing the running game with a tool of Wundur's.** Agents managed with a headless
  browser for web games. Unity and Godot weren't tried.

## Next

**Recommended skills:** the Discover list in `skills-installer.md` (part 2). The installer is
built; the list and its place in the Skills tab are not. One rule to add, which this skill showed
the worth of: a skill gets on the list after it was tried on a real project, with and without it,
and with a note of what it changed.
