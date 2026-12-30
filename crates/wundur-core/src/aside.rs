//! Questions on the side: asked about the conversation without joining it, and answered while
//! the agent goes on working (`/btw` in the message box). The agent answers from what it
//! already knows, runs nothing, and its main thread never sees the question or the answer.
//!
//! What is asked and answered is kept here, apart from the conversation, until it is dismissed;
//! earlier ones go along with the next, so a follow-up makes sense.

/// The word that starts one in the message box, without its `/`.
pub const COMMAND: &str = "btw";
/// What it does, for the `/` list.
pub const DESCRIPTION: &str = "Ask on the side, without interrupting the work";

/// One question and its answer.
#[derive(Clone, Debug, PartialEq)]
pub struct Exchange {
    /// Names it to the agent; unique within the session.
    pub id: String,
    pub question: String,
    /// `None` while the agent answers; `Err`: why there is no answer.
    pub answer: Option<Result<String, String>>,
}

/// The side questions of a session since they were last dismissed.
#[derive(Clone, Debug, Default)]
pub struct Aside {
    exchanges: Vec<Exchange>,
    asked: u64,
}

impl Aside {
    pub fn exchanges(&self) -> &[Exchange] {
        &self.exchanges
    }

    pub fn is_empty(&self) -> bool {
        self.exchanges.is_empty()
    }

    /// The question the agent is answering. One at a time: a follow-up needs the answer.
    pub fn pending(&self) -> Option<&Exchange> {
        self.exchanges.iter().find(|e| e.answer.is_none())
    }

    /// The questions answered so far, which go along with the next.
    pub fn answered(&self) -> Vec<(String, String)> {
        self.exchanges
            .iter()
            .filter_map(|e| match &e.answer {
                Some(Ok(a)) => Some((e.question.clone(), a.clone())),
                _ => None,
            })
            .collect()
    }

    /// Add a question; returns its id.
    pub fn ask(&mut self, question: &str) -> String {
        self.asked += 1;
        let id = format!("aside-{}", self.asked);
        self.exchanges.push(Exchange { id: id.clone(), question: question.trim().to_string(), answer: None });
        id
    }

    /// An answer came. One to a question dismissed meanwhile is dropped (false).
    pub fn answer(&mut self, id: &str, answer: Result<String, String>) -> bool {
        match self.exchanges.iter_mut().find(|e| e.id == id && e.answer.is_none()) {
            Some(e) => {
                e.answer = Some(answer);
                true
            }
            None => false,
        }
    }

    /// The agent is gone: what it was answering gets no answer.
    pub fn agent_ended(&mut self, why: &str) {
        for e in self.exchanges.iter_mut().filter(|e| e.answer.is_none()) {
            e.answer = Some(Err(why.to_string()));
        }
    }

    /// Put them away. Returns the question still being answered, to call off.
    pub fn dismiss(&mut self) -> Option<String> {
        let pending = self.pending().map(|e| e.id.clone());
        self.exchanges.clear();
        pending
    }

    /// The answers as text for the main conversation, which has not seen them.
    pub fn as_text(&self) -> Option<String> {
        let parts: Vec<String> = self.answered().into_iter().map(|(q, a)| format!("Q: {q}\n\nA: {a}")).collect();
        (!parts.is_empty())
            .then(|| format!("{}\n\n(Asked on the side: this conversation has not seen it.)", parts.join("\n\n")))
    }
}

/// How many bytes of `message` are the `/btw` that makes it a side question, with the space
/// after it; `None` when it does not start with one. A `/btw` alone counts only when `whole`
/// (it is being sent, so no more is coming).
pub fn command_len(message: &str, whole: bool) -> Option<usize> {
    let rest = message.strip_prefix('/')?.strip_prefix(COMMAND)?;
    match rest.chars().next() {
        Some(c) if c.is_whitespace() => Some(1 + COMMAND.len() + c.len_utf8()),
        None if whole => Some(message.len()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_starting_with_btw_is_a_side_question() {
        assert_eq!(command_len("/btw why?", false), Some(5));
        assert_eq!(command_len("/btw\nwhy?", false), Some(5));
        assert_eq!(command_len("/btw", false), None, "more may be coming");
        assert_eq!(command_len("/btw", true), Some(4));
        assert_eq!(command_len("/btwx y", true), None);
        assert_eq!(command_len("so /btw why?", true), None);
    }

    #[test]
    fn follow_ups_take_the_answered_ones_along() {
        let mut aside = Aside::default();
        let one = aside.ask(" why? ");
        assert!(aside.answered().is_empty());
        assert!(aside.answer(&one, Ok("because".into())));
        assert!(!aside.answer(&one, Ok("again".into())), "answered once");
        let two = aside.ask("and?");
        assert_ne!(one, two);
        assert!(aside.answer(&two, Err("no".into())));
        assert_eq!(aside.answered(), [("why?".to_string(), "because".to_string())], "a failed one is left out");
        let text = aside.as_text().unwrap();
        assert!(text.contains("why?") && text.contains("because") && !text.contains("and?"));
    }

    #[test]
    fn dismissing_calls_off_the_open_one_and_drops_its_late_answer() {
        let mut aside = Aside::default();
        let id = aside.ask("why?");
        assert_eq!(aside.dismiss(), Some(id.clone()));
        assert!(aside.is_empty() && aside.as_text().is_none());
        let next = aside.ask("what?");
        assert!(!aside.answer(&id, Ok("late".into())), "not taken for the next one's");
        aside.agent_ended("stopped");
        assert_eq!(aside.exchanges()[0].answer, Some(Err("stopped".into())));
        assert_ne!(id, next);
        assert_eq!(aside.dismiss(), None);
    }
}
