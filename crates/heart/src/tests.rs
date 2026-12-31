use super::*;
use jiff::civil::date;

const LINES: &str = include_str!("../../../characters/koharu/profile/temperaments.json");

fn at(y: i16, m: i8, d: i8, hour: i8, minute: i8) -> u64 {
    let t = date(y, m, d).at(hour, minute, 0, 0).to_zoned(TimeZone::UTC);
    u64::try_from(t.unwrap().timestamp().as_millisecond()).unwrap()
}

fn lines() -> Lines {
    Lines::from_json(LINES).unwrap()
}

fn heart(now: u64) -> Heart {
    Heart::new(None, None, now, TimeZone::UTC, lines())
}

fn now(ms: u64) -> Now<'static> {
    Now {
        ms,
        ..Now::default()
    }
}

/// What she says at `ms` with somebody at the PC.
fn says(h: &mut Heart, ms: u64) -> Option<String> {
    h.tick(&now(ms)).0
}

#[test]
fn every_line_can_be_said() {
    let all = lines();
    for (who, key, line) in all.every_line() {
        assert!(
            all.every_line().any(|(w, k, _)| w == "sweet" && k == key) || key.starts_with("react."),
            "{who}: nothing uses '{key}'"
        );
        let mood = line
            .strip_prefix('[')
            .and_then(|l| l.split_once("] "))
            .map(|(mood, _)| mood);
        assert!(
            mood.is_some_and(|m| [
                "neutral",
                "happy",
                "excited",
                "sad",
                "angry",
                "shy",
                "surprised"
            ]
            .contains(&m)),
            "{who} {key}: {line}"
        );
        let plain = line.replace("{event}", "").replace("{name}", "");
        assert!(!plain.contains(['{', '}']), "{who} {key}: {line}");
    }
    // Without a name there must still be something to say (except about a name).
    let mut all = lines();
    let keys: Vec<(String, String)> = all
        .every_line()
        .map(|(w, k, _)| (w.into(), k.into()))
        .collect();
    for (who, key) in keys.into_iter().filter(|(_, key)| key != "named") {
        assert!(all.pick(&who, &key, 1, "x", None).is_some(), "{who} {key}");
    }
}

#[test]
fn she_introduces_herself_once_and_greets_once_a_day() {
    let start = at(2027, 3, 1, 9, 0);
    let mut h = heart(start);
    assert!(says(&mut h, start).unwrap().contains("I'm Koharu"));
    assert_eq!(says(&mut h, start + 30_000), None);
    // Still the same day after midnight, with somebody here all along.
    let mut ms = start;
    while ms < at(2027, 3, 2, 0, 30) {
        ms += 4 * MINUTE_MS;
        assert_eq!(says(&mut h, ms), None);
    }
    assert_eq!(h.days(), 1);
    let morning = says(&mut h, at(2027, 3, 2, 8, 0)).unwrap();
    assert!(morning.to_lowercase().contains("morning"), "{morning}");
    assert_eq!(h.days(), 2);
}

#[test]
fn she_asks_afterwards_once_and_understands_the_answer() {
    let monday = at(2027, 3, 1, 20, 0);
    let mut h = heart(monday);
    says(&mut h, monday);
    assert!(
        h.hear("I have a math exam tomorrow", monday, true)
            .unwrap()
            .contains("math exam")
    );
    let known = h.context(monday, true).join(" ");
    assert!(known.contains("math exam tomorrow"), "{known}");
    // That morning she wishes luck, in the evening she asks.
    let morning = says(&mut h, at(2027, 3, 2, 8, 0)).unwrap();
    assert!(morning.contains("math exam"), "{morning}");
    let evening = at(2027, 3, 2, 18, 5);
    h.saved.last_present_ms = evening - MINUTE_MS;
    let question = says(&mut h, evening).unwrap();
    assert!(
        question.contains("math exam") && question.ends_with('?'),
        "{question}"
    );
    assert!(h.context(evening, true).join(" ").contains("just asked"));
    let good = h
        .hear("it went really well!", evening + 5_000, true)
        .unwrap();
    assert!(
        good.contains("[excited]") || good.contains("[happy]"),
        "{good}"
    );
    assert_eq!(h.hear("it went really well!", evening + 9_000, true), None);
    assert!(h.coming().is_empty());
}

#[test]
fn plans_that_change_are_not_asked_about() {
    let monday = at(2027, 3, 1, 12, 0);
    let mut h = heart(monday);
    h.hear("my interview is on friday", monday, true);
    h.hear("my interview got moved to thursday", monday, true);
    assert_eq!(h.coming().len(), 1);
    assert_eq!(h.day(h.coming()[0].at_ms + 12 * HOUR_MS), "2027-03-04");
    h.hear("the interview was cancelled", monday, true);
    assert!(h.coming().is_empty());
    // Told before she could ask.
    h.hear("I have a test today", monday, true);
    assert!(
        h.hear("I failed the test", monday + HOUR_MS, true)
            .unwrap()
            .contains("[sad]")
    );
    assert!(h.coming().is_empty());
}

#[test]
fn she_leaves_people_alone() {
    let start = at(2027, 3, 1, 9, 0);
    let mut h = heart(start);
    let mut n = now(start);
    n.busy = true;
    assert_eq!(h.tick(&n).0, None);
    n.busy = false;
    n.idle_ms = HOUR_MS;
    assert_eq!(h.tick(&n).0, None);
    // The greeting was only waiting.
    assert!(says(&mut h, start).is_some());
    // Switched off she says nothing, but still counts the day.
    h.set_character("cool", false);
    assert_eq!(says(&mut h, at(2027, 3, 2, 9, 0)), None);
    assert_eq!(h.days(), 2);
    // An event nobody was there to be asked about is let go.
    h.set_character("cool", true);
    h.hear("I have a test tomorrow", at(2027, 3, 2, 9, 0), true);
    let line = says(&mut h, at(2027, 3, 12, 9, 0)).unwrap();
    assert!(!line.contains("test"), "{line}");
    // Nothing is noted while remembering is off.
    h.hear("I have a test tomorrow", at(2027, 3, 12, 9, 0), false);
    assert!(h.coming().is_empty());
}

#[test]
fn she_learns_a_name_from_a_bare_answer_but_only_to_her_question() {
    let start = at(2027, 3, 1, 9, 0);
    for (answer, name) in [
        ("Sam", Some("Sam")),
        ("i'm sam!", Some("Sam")),
        ("you can call me McKay", Some("McKay")),
        ("hello", None),
        ("what can you do?", None),
        ("add milk to my list", None),
    ] {
        let mut h = heart(start);
        assert_eq!(h.name_answer(answer, start), None);
        says(&mut h, start);
        let got = h.name_answer(answer, start + 5_000);
        assert_eq!(got.as_ref().map(|(n, _)| n.as_str()), name, "{answer}");
        assert!(got.is_none_or(|(n, line)| line.contains(&n)));
        assert_eq!(h.name_answer("Alex", start + 6_000), None);
    }
}

#[test]
fn special_days_and_late_nights() {
    let met = at(2027, 3, 1, 9, 0);
    let mut h = heart(met);
    says(&mut h, met);
    let week = says(&mut h, at(2027, 3, 8, 9, 0)).unwrap();
    assert!(week.contains("one week"), "{week}");
    let mut n = now(at(2027, 4, 9, 9, 0));
    n.birthday = Some("April 9th");
    n.name = Some("Sam");
    assert!(
        h.tick(&n)
            .0
            .unwrap()
            .to_lowercase()
            .contains("happy birthday")
    );
    let night = at(2027, 4, 10, 1, 30);
    h.saved.last_present_ms = night - MINUTE_MS;
    let late = says(&mut h, night).unwrap();
    assert!(late.contains("late") || late.contains("Still up"), "{late}");
    assert_eq!(says(&mut h, night + 30 * MINUTE_MS), None);
}

#[test]
fn what_she_knows_survives_a_restart_and_an_old_friend_is_not_a_stranger() {
    let start = at(2027, 3, 1, 9, 0);
    let mut h = heart(start);
    says(&mut h, start);
    h.hear("I have a concert on friday", start, true);
    let again = Heart::new(Some(&h.to_json()), None, start, TimeZone::UTC, lines());
    assert_eq!((again.coming(), again.days()), (h.coming(), 1));
    let mut old = Heart::new(
        None,
        Some(at(2026, 1, 5, 9, 0)),
        start,
        TimeZone::UTC,
        lines(),
    );
    assert!(!says(&mut old, start).unwrap().contains("I'm Koharu"));
}
