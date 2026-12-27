# Design: the `game-craft` skill

Status: waiting for the owner's approval, nothing built. Written 2026-12-27.

## Why

Agents build the most literal version of what they are asked for. Game makers know dozens of
small techniques that make a game feel fair, clear and alive, and today a person gets them only
by knowing their names. The person should be able to tell their story and say what they want in
their own words. Knowing what to ask for is the skill's job.

It is for someone making a game from their own story first, and for quick test games second.

## What the person notices

- They say "make the first scene" or "the fight feels weak", never "add hitstop".
- The agent says in a line or two what it chose and why, in plain words.
- The story stays theirs. The agent doesn't quietly make up characters, history or world rules.
- Every new session already knows the game.

## What it does

### 1. Know the game

- **Existing project:** read the design documents that are there and use them. Don't make a
  second set. If the project's `AGENTS.md` doesn't mention them, offer to add a short list of
  which file answers what, so every later session finds them.
- **New project:** ask only what would change the game, in one message, then write one page,
  `GAME.md`: the idea in a sentence, what the player does, what matters most, how it looks and
  sounds, rules of play, what it is **not**, **open** questions, and **not now** (good ideas
  that wait).
- **A quick test game:** a few lines of `GAME.md`, no questions, go.

A story game also gets `STORY.md`: world rules, people, and how they talk, in short sentences.

### 2. Protect the story

- What the person wrote is fact. What is missing is written under **Open** and asked about when
  it matters, not filled in.
- Lines the agent writes are marked as drafts until the person accepts them. They are short,
  and in the voice of examples the person has approved.
- The agent may point out a contradiction, or a payoff nothing sets up. The person decides.

### 3. Choose techniques by what the player is doing in the scene

By scene, not by game: a story game can have a conversation, a puzzle and a gunfight, and each
needs something different.

| The player is | Usually helps | Usually hurts |
|---|---|---|
| Moving, jumping | forgiving jumps, acceleration, landings, a camera that leads | exact physics, text pop-ups |
| Fighting | wind-ups, a short freeze on heavy hits, knockback, sound | attacks without warning, shake on everything |
| Solving | clear contrast, one idea at a time, hints that come slowly | time pressure, giving the answer away |
| Talking, choosing | pacing, silence, faces, choices that are remembered | walls of text, explaining the feeling |
| Exploring | leading lines, light, landmarks, things to find | floating arrows, empty walks |
| Managing | clear numbers, grouping, undo | hidden rules, too many buttons at once |

Two rules go with it. Start subtle, and help more only when the player is stuck. Say what was
left out if the person might expect it.

Numbers (freeze length, jump forgiveness, shake) are starting points, kept together in one place
in the code so they are easy to tune. Shake and flashes can be turned off.

### 4. Check, and be honest about it

Measure what can be measured: words before the first action, the longest block of text, buttons
on screen, font sizes and corner styles, contrast. Report facts, with what is usual for that kind
of scene. Suggest fixes only if asked.

Say how each fact was found: counted in the code, seen in a picture, or played. An agent that
could not play the game says so. It never writes up a play session that didn't happen.

## How it reaches the agent

- `crates/wundur-core/skills/game-craft/`: `SKILL.md` (under 200 lines, as the tests require),
  with `story.md`, `feel.md` and `check.md` read only when needed. Every agent gets it through
  `read_skill`, with no code change.
- Its description covers starting a game, adding to one, and complaints such as "it feels off".
- The `wundur` tool server's instructions name it beside `character-from-picture`.
- The notes that starter projects get (`AGENTS.md`) say to read `GAME.md` first when it exists.

It is written in our own words. The ideas are common game-making knowledge.

## How we know it works

Fresh agents get the same plain request with and without the skill, on copies:

1. The zombie shooter: "the shooting feels weak".
2. An existing story game, planning only: "plan the next scene". Did it find the documents, keep
   to the world's rules, and ask instead of inventing?
3. An empty folder: a two-sentence story idea.

The owner compares the results. If there is no clear difference, the skill isn't shipped.

## Approaches

1. **Our own short skill (picked).** Fits Wundur, works in every agent, small enough to be
   followed. It covers less than a full handbook.
2. **Recommend an existing plugin** (GameDev Superpowers: 701 lessons, MIT). Little work and far
   broader, but general, and its makers haven't measured whether it helps.
3. **The skill plus a tool that plays the game.** The best checks, and a much larger job.

## Not in this

- A tool for agents to see and play a running game. Test 1 will show what it needs to do.
- Sliders in Wundur for a game's feel.
- **Recommended skills.** The next project: the Discover list in `skills-installer.md` (part 2).
  The installer is built; the list and its place in the Skills tab are not. One rule to add: a
  skill gets on the list after it was tried on a real project, with a note of what it changed.

## My calls, to correct

- The name `game-craft`, and one page (`GAME.md`) in place of seven documents.
- Techniques chosen by scene in place of by genre.
- The agent offers to change an existing `AGENTS.md`; it doesn't just do it.
