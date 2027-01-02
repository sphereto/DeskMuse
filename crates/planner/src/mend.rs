//! Typing mistakes in the words she listens for: "remnd me tommorow" is "remind me tomorrow".
//!
//! Only used when a sentence meant nothing as it was typed, and only kept if it means something once mended.

/// Words of commands and times. Short ones are left out: one letter off, they are other words.
const KNOWN: [&str; 78] = [
    "remind",
    "reminder",
    "reminders",
    "remember",
    "forget",
    "tomorrow",
    "tonight",
    "today",
    "yesterday",
    "morning",
    "afternoon",
    "evening",
    "every",
    "minute",
    "minutes",
    "second",
    "seconds",
    "hours",
    "weeks",
    "month",
    "weekday",
    "weekend",
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
    "january",
    "february",
    "august",
    "september",
    "october",
    "november",
    "december",
    "christmas",
    "halloween",
    "breakfast",
    "lunch",
    "dinner",
    "midnight",
    "before",
    "after",
    "until",
    "alarm",
    "timer",
    "cancel",
    "delete",
    "snooze",
    "weather",
    "volume",
    "music",
    "pause",
    "previous",
    "screenshot",
    "battery",
    "settings",
    "bluetooth",
    "downloads",
    "documents",
    "folder",
    "search",
    "calculate",
    "convert",
    "divided",
    "multiplied",
    "percent",
    "square",
    "celsius",
    "fahrenheit",
    "kilometers",
    "kilograms",
    "pounds",
    "summarize",
    "translate",
    "quarter",
    "between",
];

/// Words that are right as they are, though close to one above.
const OTHER: [&str; 75] = [
    "very",
    "ever",
    "never",
    "diner",
    "dinners",
    "inner",
    "winner",
    "time",
    "times",
    "timed",
    "tamer",
    "cancer",
    "mouth",
    "months",
    "forgot",
    "house",
    "hour",
    "hourly",
    "whether",
    "pound",
    "launch",
    "bunch",
    "munch",
    "musical",
    "sunny",
    "money",
    "monkey",
    "party",
    "quart",
    "score",
    "secure",
    "second's",
    "reached",
    "research",
    "march",
    "mute",
    "minus",
    "tune",
    "tuned",
    "weak",
    "week",
    "works",
    "worth",
    "weird",
    "wonder",
    "wander",
    "leather",
    "sitting",
    "settling",
    "battering",
    "flutter",
    "covert",
    "concert",
    "convent",
    "consort",
    "divide",
    "dividend",
    "squire",
    "clause",
    "causes",
    "cause",
    "passed",
    "bottle",
    "alter",
    "amount",
    "angular",
    "alert",
    "alarmed",
    "today's",
    "folders",
    "holder",
    "volumes",
    "unit",
    "unity",
    "untie",
];

const SHORT: [(&str, &str); 23] = [
    ("lsit", "list"),
    ("tmr", "tomorrow"),
    ("tmrw", "tomorrow"),
    ("tmw", "tomorrow"),
    ("tomoz", "tomorrow"),
    ("2moro", "tomorrow"),
    ("2morrow", "tomorrow"),
    ("tonite", "tonight"),
    ("2nite", "tonight"),
    ("pls", "please"),
    ("plz", "please"),
    ("thx", "thanks"),
    ("teh", "the"),
    ("taht", "that"),
    ("adn", "and"),
    ("wat", "what"),
    ("wats", "what's"),
    ("wut", "what"),
    ("u", "you"),
    ("r", "are"),
    ("abt", "about"),
    ("bday", "birthday"),
    ("rn", "now"),
];

/// How many letters to change, add, leave out or swap with the next, counted up to 3.
fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().abs_diff(b.len()) > 2 {
        return 3;
    }
    let mut rows = vec![(0..=b.len()).collect::<Vec<usize>>()];
    for i in 1..=a.len() {
        let mut row = vec![i];
        for j in 1..=b.len() {
            let same = usize::from(a[i - 1] != b[j - 1]);
            let mut best = (rows[i - 1][j] + 1)
                .min(row[j - 1] + 1)
                .min(rows[i - 1][j - 1] + same);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(rows[i - 2][j - 2] + 1);
            }
            row.push(best);
        }
        rows.push(row);
    }
    rows[a.len()][b.len()].min(3)
}

/// "Reminded" and "remembering" are words of their own, not mistakes.
fn is_form_of(word: &str, known: &str) -> bool {
    const ENDINGS: [&str; 11] = [
        "s", "d", "ed", "r", "er", "or", "ly", "ing", "ion", "able", "led",
    ];
    // "Minuts" is a mistake, though "minut" and "s" look like a word and its ending.
    if word.ends_with('s') {
        return word.strip_suffix('s') == Some(known);
    }
    let stems = [
        Some(known),
        known.strip_suffix('e'),
        known.strip_suffix('s'),
    ];
    stems
        .iter()
        .flatten()
        .filter_map(|stem| word.strip_prefix(stem))
        .any(|end| ENDINGS.contains(&end))
}

fn mend_word(word: &str) -> Option<&'static str> {
    if let Some((_, full)) = SHORT.iter().find(|(short, _)| *short == word) {
        return Some(full);
    }
    let length = word.chars().count();
    // Nobody misses a letter this often in a word this long.
    if !(4..=14).contains(&length)
        || KNOWN.contains(&word)
        || OTHER.contains(&word)
        || KNOWN.iter().any(|known| is_form_of(word, known))
    {
        return None;
    }
    KNOWN
        .iter()
        .filter(|known| known.chars().next() == word.chars().next() && known.len() >= 5)
        // Of two as close, the one with the same ending: "minuts" is "minutes".
        .map(|known| {
            (
                distance(word, known),
                word.chars().last() != known.chars().last(),
                *known,
            )
        })
        .filter(|(off, _, known)| *off <= if known.len() >= 8 { 2 } else { 1 })
        .min()
        .map(|(_, _, known)| known)
}

/// The sentence with its mistakes put right, or `None` if nothing in it looks like one.
pub(crate) fn mend(text: &str) -> Option<String> {
    // Long messages are talk.
    if text.len() > 300 {
        return None;
    }
    let mut changed = false;
    let words: Vec<String> = text
        .split_whitespace()
        .map(|raw| {
            let bare = raw.trim_matches(|c: char| !c.is_alphanumeric());
            match mend_word(&bare.to_lowercase()) {
                Some(known) => {
                    changed = true;
                    raw.replacen(bare, known, 1)
                }
                None => raw.to_string(),
            }
        })
        .collect();
    changed.then(|| words.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mistakes_are_mended_and_words_left_alone() {
        for (typed, meant) in [
            ("remnd me tommorow, ok?", Some("remind me tomorrow, ok?")),
            ("set a tiemr", Some("set a timer")),
            ("ten minuts", Some("ten minutes")),
            ("Remind me Wendesday", Some("Remind me wednesday")),
            ("i was never very good at this", None),
            ("my house is on the corner", None),
            ("that is a nice diner", None),
            ("i remembered the time you reminded me", None),
            ("she forgot and cancelled it, searching the settings", None),
            ("translated documentation converter", None),
            ("caf\u{e9} \u{1f600} \u{65e5}\u{672c}\u{8a9e}", None),
        ] {
            assert_eq!(mend(typed).as_deref(), meant, "{typed}");
        }
    }
}
