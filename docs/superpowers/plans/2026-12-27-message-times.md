# Message times: plan

Spec: `docs/superpowers/specs/2026-12-27-message-times-design.md`. Built in one session, in order.

- [x] `wundur-core/src/message_time.rs`: `tag`, `add`, `strip`, `gap`, `parse_iso`, `now`. Tests: the
  tag strips back to the message; one elsewhere, or not ours, stays; slash commands get none, a
  path does; a clock set back gives no gap.
- [x] `conversation.rs`: `Said` (text and when, reads as a `String`) in `Item::User` and
  `Item::Assistant`; live times from the clock, replayed ones from `replay_time`;
  `last_reply_at`. The tag is stripped as a replayed message comes in.
- [x] `backends/claude/history.rs`: times from each line's `timestamp`; titles without the tag. Test:
  a recorded chat reads back with clean text, title and times.
- [x] `Backend::tells_time`: true for Cursor (its own store shows a `<timestamp>` per message, over
  ACP too), so it gets no tag.
- [x] `agent_session.rs`: `deliver` adds the tag (not to messages from other sessions); the agent's
  instructions explain it.
- [x] `chat_panel/items.rs`: the time beside Copy, on hover.
- [x] Tests, clippy, release build, and a look at it in a test copy.
