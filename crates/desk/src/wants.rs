//! Which sentences ask her to read something or to tidy up. Like the other commands, this only claims what it is sure
//! about; anything else goes on to the chat.

use planner::quick::tidy;

#[derive(Debug, Clone, PartialEq)]
pub enum Task {
    Summarize,
    Explain,
    Translate(String),
    Fix,
    /// A question about the document, as it was asked.
    Question(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The file last dropped on her. `sure` is false for "explain that", which is often about the conversation.
    Dropped { sure: bool },
    /// The text on the clipboard.
    Copied,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Downloads,
    Desktop,
    /// The folder last dropped on her.
    Dropped,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Want {
    Read { task: Task, from: Source },
    Tidy(Place),
    PutBack,
}

fn source(object: &str) -> Option<Source> {
    Some(match object {
        "it" | "this" | "that" => Source::Dropped { sure: false },
        "this file" | "that file" | "the file" | "this document" | "that document"
        | "the document" | "this pdf" | "that pdf" | "the pdf" | "the text" | "this text" => {
            Source::Dropped { sure: true }
        }
        "what i copied"
        | "what i just copied"
        | "what i've copied"
        | "the text i copied"
        | "the text i just copied"
        | "the copied text"
        | "copied text"
        | "my clipboard"
        | "the clipboard"
        | "clipboard" => Source::Copied,
        _ => return None,
    })
}

fn after<'a>(s: &'a str, leads: &[&str]) -> Option<&'a str> {
    leads.iter().find_map(|lead| s.strip_prefix(lead))
}

fn reading(s: &str, text: &str) -> Option<Want> {
    let want = |task, from| Some(Want::Read { task, from });
    if let Some(object) = after(
        s,
        &[
            "summarize ",
            "summarise ",
            "sum up ",
            "give me a summary of ",
            "make a summary of ",
            "what's in ",
        ],
    ) {
        let from = source(object)?;
        // "What's in this?" could be about anything, "summarize this" could not.
        let from = match from {
            Source::Dropped { .. } if !s.starts_with("what's in ") => {
                Source::Dropped { sure: true }
            }
            other => other,
        };
        return want(Task::Summarize, from);
    }
    if let Some(object) = s.strip_prefix("explain ") {
        return want(Task::Explain, source(object)?);
    }
    if let Some(rest) = s.strip_prefix("translate ") {
        let (object, language) = rest.rsplit_once(" to ").or(rest.rsplit_once(" into "))?;
        let plain = language.split(' ').count() <= 3
            && language.chars().all(|c| c.is_alphabetic() || c == ' ');
        return plain
            .then(|| want(Task::Translate(language.to_string()), source(object)?))
            .flatten();
    }
    if let Some(object) = after(
        s,
        &[
            "fix the grammar of ",
            "fix the grammar in ",
            "fix the spelling of ",
            "fix the spelling in ",
            "check the grammar of ",
            "check the spelling of ",
            "proofread ",
        ],
    ) {
        return want(Task::Fix, source(object)?);
    }
    for (lead, sure) in [
        ("what does it say about ", false),
        ("what does this say about ", false),
        ("does it say ", false),
        ("does it mention ", false),
        ("what does the document say about ", true),
        ("what does the file say about ", true),
        ("what does the pdf say about ", true),
        ("does the document mention ", true),
        ("does the pdf mention ", true),
        ("according to the document ", true),
        ("in the document ", true),
    ] {
        if s.strip_prefix(lead).is_some_and(|rest| !rest.is_empty()) {
            let question = text.trim().to_string();
            return want(Task::Question(question), Source::Dropped { sure });
        }
    }
    None
}

fn tidying(s: &str) -> Option<Want> {
    if matches!(
        s,
        "put them back"
            | "put everything back"
            | "put the files back"
            | "undo the tidying"
            | "undo tidying"
            | "undo the tidy up"
    ) {
        return Some(Want::PutBack);
    }
    let object = after(
        s,
        &[
            "tidy up ",
            "tidy ",
            "clean up ",
            "organize ",
            "organise ",
            "sort out ",
            "sort ",
        ],
    )?;
    Some(Want::Tidy(match object {
        "my downloads"
        | "downloads"
        | "my downloads folder"
        | "the downloads folder"
        | "my download folder" => Place::Downloads,
        "my desktop" | "the desktop" | "my desktop files" => Place::Desktop,
        "it" | "this folder" | "that folder" | "the folder" => Place::Dropped,
        _ => return None,
    }))
}

pub fn parse(text: &str) -> Option<Want> {
    let s = tidy(text);
    reading(&s, text).or_else(|| tidying(&s))
}

/// A plain yes or no, for when she has just asked.
pub fn yes_or_no(text: &str) -> Option<bool> {
    match tidy(text).as_str() {
        "yes" | "yeah" | "yep" | "yup" | "sure" | "ok" | "okay" | "go ahead" | "do it"
        | "yes do it" | "send it" | "yes send it" | "yes go ahead" | "please do" => Some(true),
        "no" | "nope" | "don't" | "no don't" | "not now" | "no thanks" | "no thank you"
        | "cancel" | "never mind" | "nevermind" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reading_is_recognised() {
        let from = Source::Dropped { sure: true };
        for (text, task, from) in [
            ("Summarize it, please.", Task::Summarize, from),
            ("can you summarise this file?", Task::Summarize, from),
            ("Summarize what I copied.", Task::Summarize, Source::Copied),
            (
                "Explain that.",
                Task::Explain,
                Source::Dropped { sure: false },
            ),
            (
                "translate what I copied to Brazilian Portuguese",
                Task::Translate("brazilian portuguese".into()),
                Source::Copied,
            ),
            ("Proofread my clipboard", Task::Fix, Source::Copied),
            (
                "What does the document say about Rent?",
                Task::Question("What does the document say about Rent?".into()),
                from,
            ),
        ] {
            assert_eq!(parse(text), Some(Want::Read { task, from }), "{text}");
        }
    }

    #[test]
    fn tidying_is_recognised() {
        assert_eq!(
            parse("Can you tidy up my downloads?"),
            Some(Want::Tidy(Place::Downloads))
        );
        assert_eq!(parse("tidy it"), Some(Want::Tidy(Place::Dropped)));
        assert_eq!(parse("Put them back."), Some(Want::PutBack));
    }

    #[test]
    fn ordinary_talk_is_left_alone() {
        for text in [
            "explain quantum physics",
            "summarize the plot of Hamlet",
            "I should tidy my room",
            "tidy my room",
            "translate hello to French",
            "what's in the fridge",
            "sort my life out",
            "does it say",
        ] {
            assert_eq!(parse(text), None, "{text}");
        }
        assert_eq!(yes_or_no("Yes, please!"), Some(true));
        assert_eq!(yes_or_no("no thanks"), Some(false));
        assert_eq!(yes_or_no("yes I had a great day"), None);
    }
}
