//! When messages were sent, for the agent and for the chat. An agent has no clock and guesses
//! wrongly how long the person was away, so each message ends with a line saying when it was
//! sent and how long after the agent's last reply:
//! `<message-time>Sun 27 Dec 2026, 15:48 (UTC-5). 40 seconds after your last reply.</message-time>`
//! It is at the end because a message starting with `<` reads as the interface's own, and a
//! slash command has to come first. The chat never shows it: it is taken off again where a
//! recorded message is read ([`strip`]).

use std::time::{SystemTime, UNIX_EPOCH};

const OPEN: &str = "<message-time>";
const CLOSE: &str = "</message-time>";

/// What the agent is told about the line, in its instructions.
pub const INSTRUCTIONS: &str = "Wundur ends the person's messages with a <message-time> line: when the message was sent and how long after your last reply. The person did not write it and does not see it. Use it to judge how much time has passed instead of assuming, and don't mention it unless time matters to the answer.";

/// Seconds since the epoch, now.
pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// `message` with its time at the end. `clock`: the local time in words; `since_reply`: seconds
/// since the agent's last reply, when known. A slash command stays as it is (the line would
/// become part of its arguments), and so does an empty message.
pub fn add(message: &str, clock: &str, since_reply: Option<u64>) -> String {
    if message.trim().is_empty() || is_command(message) {
        return message.to_string();
    }
    let gap = since_reply.map(|s| format!(" {} after your last reply.", gap(s))).unwrap_or_default();
    format!("{message}\n\n{OPEN}{clock}.{gap}{CLOSE}")
}

/// `message` without the time [`add`] put at its end. One anywhere else is the person's own.
pub fn strip(message: &str) -> &str {
    let Some(body) = message.trim_end().strip_suffix(CLOSE) else { return message };
    match body.rfind(OPEN) {
        Some(at) if !body[at..].contains('\n') && body[..at].ends_with("\n\n") => body[..at].trim_end(),
        _ => message,
    }
}

/// `/compact`, `/plugin:skill words`: a command, not a path (`/Users/me/notes.txt`).
fn is_command(message: &str) -> bool {
    let first = message.split_whitespace().next().unwrap_or_default();
    first.strip_prefix('/').is_some_and(|name| !name.is_empty() && !name.contains('/'))
}

/// A length of time in words, in its two largest units at most.
fn gap(seconds: u64) -> String {
    let n = |n: u64, unit: &str| format!("{n} {unit}{}", if n == 1 { "" } else { "s" });
    let two = |a: String, b: u64, unit: &str| if b == 0 { a } else { format!("{a} {}", n(b, unit)) };
    match seconds {
        0..60 => n(seconds, "second"),
        60..3600 => n(seconds / 60, "minute"),
        3600..86400 => two(n(seconds / 3600, "hour"), seconds % 3600 / 60, "minute"),
        _ => two(n(seconds / 86400, "day"), seconds % 86400 / 3600, "hour"),
    }
}

/// Seconds since the epoch of a UTC time as session files write it (`2026-12-27T15:48:32.586Z`).
pub fn parse_iso(text: &str) -> Option<u64> {
    let (date, time) = text.strip_suffix('Z')?.split_once('T')?;
    let mut date = date.splitn(3, '-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (date.next()??, date.next()??, date.next()??);
    let mut time = time.split('.').next()?.splitn(3, ':').map(|p| p.parse::<i64>().ok());
    let (h, min, s) = (time.next()??, time.next()??, time.next()??);
    if !(1970..10000).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) || !(0..24).contains(&h) || !(0..60).contains(&min) || !(0..=60).contains(&s) {
        return None;
    }
    // Days since the epoch, counting years from March so a leap day ends one.
    let y = if m <= 2 { y - 1 } else { y };
    let day_of_year = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let days = 365 * y + y / 4 - y / 100 + y / 400 + day_of_year - 719_468;
    u64::try_from(days * 86400 + h * 3600 + min * 60 + s).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLOCK: &str = "Sun 27 Dec 2026, 15:48 (UTC-5)";

    #[test]
    fn the_time_goes_at_the_end_and_comes_off_again() {
        let sent = add("fix the boss\nplease", CLOCK, Some(40));
        assert_eq!(
            sent,
            "fix the boss\nplease\n\n<message-time>Sun 27 Dec 2026, 15:48 (UTC-5). 40 seconds after your last reply.</message-time>"
        );
        assert_eq!(strip(&sent), "fix the boss\nplease");
        assert_eq!(strip(&format!("{sent}\n")), "fix the boss\nplease");
        assert!(add("hi", CLOCK, None).ends_with("(UTC-5).</message-time>"));
    }

    #[test]
    fn only_our_line_at_the_end_comes_off() {
        for own in [
            "why does <message-time>x</message-time> show?",
            "it says <message-time>x</message-time>",
            "<message-time>x</message-time>",
            "a\n\n<message-time>\nx</message-time>",
            "x</message-time>",
            "plain",
        ] {
            assert_eq!(strip(own), own);
            assert_eq!(strip(&add(own, CLOCK, Some(1))), own);
        }
    }

    #[test]
    fn commands_and_empty_messages_get_none() {
        for m in ["/compact", "/plugin:skill do it", "", "  "] {
            assert_eq!(add(m, CLOCK, Some(1)), m);
        }
        assert_ne!(add("/Users/me/a.txt is broken", CLOCK, None), "/Users/me/a.txt is broken");
    }

    #[test]
    fn gaps_read_as_words() {
        let words = [0, 1, 59, 60, 3599, 3600, 3660, 86399, 86400, 180_000].map(gap);
        assert_eq!(
            words,
            ["0 seconds", "1 second", "59 seconds", "1 minute", "59 minutes", "1 hour", "1 hour 1 minute", "23 hours 59 minutes", "1 day", "2 days 2 hours"]
        );
    }

    #[test]
    fn session_file_times_are_read() {
        assert_eq!(parse_iso("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_iso("2000-02-29T12:00:00.000Z"), Some(951_825_600));
        assert_eq!(parse_iso("2001-09-09T01:46:40.123Z"), Some(1_000_000_000));
        for bad in ["", "yesterday", "2026-13-01T00:00:00Z", "2026-12-27", "2026-12-27T15:48:32+01:00"] {
            assert_eq!(parse_iso(bad), None, "{bad}");
        }
    }
}
