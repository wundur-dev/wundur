# Message times

**Why.** Agents have no clock. They assume time has passed between messages when it hasn't (or the
reverse). Tell them when each message was sent, and let the person see times on hover.

**Goals**
- Each message the person sends ends with one line for the agent:
  `<message-time>Sun 27 Dec 2026, 15:48 (UTC-5). 40 seconds after your last reply.</message-time>`
  The gap is left out when the last reply's time is not known.
- The tag never shows: not in the chat, titles, search, copy or export, live or reopened.
- Hovering a message of the person's shows when it was sent; hovering the end of a reply shows when
  it finished. Reopened Claude chats show times from the session file.

**Non-goals.** Timing work inside a turn (the agent can run `date`). A setting. Times always on show.

**Constraints**
- At the end of the message: the history reader takes text starting with `<` as the system's, and a
  slash command must come first.
- Not added to slash commands (it would become part of their arguments), nor for an agent whose own
  program already tells the model the time (Cursor: to confirm).
- Only our exact tag at the very end is stripped, so one the person typed elsewhere stays.
- The agent's instructions say what the tag is and not to mention it.
- No time known (an agent's history has none): nothing shows.

**Approaches**
1. *A tag on the message, stripped when history is read* (picked): works for any agent, over SSH and
   on Windows; needs stripping wherever history is read.
2. A Claude Code prompt hook adding context: nothing to strip, but Claude only, and a command run on
   every message on every platform.
3. A bare timestamp without the gap: simpler, but models subtract times unreliably.

**Left to the builder.** How chat items carry their times, and the wording of the hover text.
