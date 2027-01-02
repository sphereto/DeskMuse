//! Sums as people say them: "what's 15% of 80", "split 90 between 4", "the square root of two hundred and twenty five".

/// A worked-out answer, and the number a following "times 2" goes on from.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Sum {
    pub line: String,
    pub value: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Token {
    Number(f64),
    Op(char),
}

enum Fail {
    /// Not a sum at all.
    Talk,
    Zero,
    Impossible,
}

/// Number words to digits: "two hundred and twenty five" is "225", "three point five" is "3.5", "1.5 million" is
/// "1500000". Other words stay as they are.
pub(crate) fn digits(text: &str) -> String {
    const SMALL: [&str; 20] = [
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    const TENS: [&str; 8] = [
        "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
    ];
    let small = |w: &str| SMALL.iter().position(|s| *s == w).map(|n| n as f64);
    let tens = |w: &str| {
        TENS.iter()
            .position(|t| *t == w)
            .map(|n| (n as f64 + 2.0) * 10.0)
    };
    let scale = |w: &str| match w {
        "hundred" => Some(100.0),
        "thousand" => Some(1e3),
        "million" => Some(1e6),
        "billion" => Some(1e9),
        _ => None,
    };
    let typed = |w: &str| -> Option<f64> {
        let plain = w.replace(',', "");
        (w.starts_with(|c: char| c.is_ascii_digit())).then(|| plain.parse().ok())?
    };
    let words: Vec<&str> = text
        .split(' ')
        .flat_map(|w| match w.split_once('-') {
            Some((a, b)) if tens(a).is_some() && small(b).is_some() => vec![a, b],
            _ => vec![w],
        })
        .collect();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < words.len() {
        // `total` holds finished thousands; `part` is what is being built below them.
        let (mut total, mut part) = (0.0, 0.0);
        let (mut any, mut spoken, mut room) = (false, false, f64::INFINITY);
        while i < words.len() {
            let w = words[i];
            if let Some(n) = small(w).or_else(|| tens(w)) {
                // "Twenty five" adds up, "five twenty" is two numbers.
                if n >= room {
                    break;
                }
                part += n;
                room = if n >= 20.0 { 10.0 } else { 0.0 };
                spoken = true;
            } else if let Some(n) = typed(w).filter(|_| !any) {
                part = n;
                room = 0.0;
            } else if let Some(by) = scale(w).filter(|_| any) {
                if by == 100.0 {
                    part *= by;
                } else {
                    total += part * by;
                    part = 0.0;
                }
                room = by;
                spoken = true;
            } else if w == "and"
                && any
                && room >= 100.0
                && room.is_finite()
                && words
                    .get(i + 1)
                    .is_some_and(|n| small(n).or(tens(n)).is_some())
            {
                i += 1;
                continue;
            } else {
                break;
            }
            any = true;
            i += 1;
        }
        if !any {
            out.push(words[i].to_string());
            i += 1;
            continue;
        }
        let mut number = total + part;
        if words.get(i) == Some(&"point")
            && let Some(first) = words.get(i + 1).and_then(|w| small(w).or(typed(w)))
        {
            let mut decimals = first.to_string();
            i += 2;
            while spoken && let Some(n) = words.get(i).and_then(|w| small(w)).filter(|n| *n < 10.0)
            {
                decimals.push_str(&n.to_string());
                i += 1;
            }
            number = format!("{number}.{decimals}").parse().unwrap_or(number);
            spoken = true;
        }
        // What was typed in digits stays exactly as typed.
        out.push(if spoken {
            number.to_string()
        } else {
            words[i - 1].to_string()
        });
    }
    out.join(" ")
}

/// Up to four decimals, and commas between the thousands.
pub(crate) fn number_text(value: f64) -> String {
    if value.abs() >= 1e15 || (value != 0.0 && value.abs() < 0.00005) {
        return format!("{value:.4e}");
    }
    let text = format!("{:.4}", value.abs());
    let text = text.trim_end_matches('0').trim_end_matches('.');
    let (whole, rest) = text.split_once('.').unwrap_or((text, ""));
    let mut grouped = String::new();
    for (i, digit) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    if !rest.is_empty() {
        grouped = format!("{grouped}.{rest}");
    }
    if value < 0.0 && grouped != "0" {
        format!("-{grouped}")
    } else {
        grouped
    }
}

fn plain_number(text: &str) -> Option<f64> {
    let text = text.trim().trim_start_matches(['$', '€', '£']);
    let text = text.strip_suffix(" dollars").unwrap_or(text);
    text.starts_with(|c: char| c.is_ascii_digit())
        .then(|| text.replace(',', "").parse().ok())?
}

/// Questions with a shape of their own.
fn worded(s: &str) -> Option<Sum> {
    let sum = |line: String, value: f64| value.is_finite().then_some(Sum { line, value });
    let percent = |s: &str| {
        let s = s.trim();
        plain_number(s.strip_suffix('%').or_else(|| s.strip_suffix(" percent"))?)
    };
    // "15% tip on 60".
    for (word, sign) in [
        (" tip on ", 1.0),
        (" tax on ", 1.0),
        (" off of ", -1.0),
        (" off ", -1.0),
    ] {
        if let Some((rate, of)) = s.split_once(word)
            && let (Some(rate), Some(of)) =
                (percent(rate.trim_start_matches("a ")), plain_number(of))
        {
            let part = of * rate / 100.0;
            let all = of + sign * part;
            let (part_text, all_text) = (number_text(part), number_text(all));
            return if sign > 0.0 {
                sum(format!("That's {part_text}, so {all_text} in all."), all)
            } else {
                sum(format!("That's {all_text}. You save {part_text}."), all)
            };
        }
    }
    // "20 is what percent of 80", "what percent of 80 is 20".
    let share = s.split_once(" is what percent of ").or_else(|| {
        let (of, n) = s
            .strip_prefix("what percent of ")
            .or_else(|| s.strip_prefix("percent of "))?
            .split_once(" is ")?;
        Some((n, of))
    });
    if let Some((n, of)) = share {
        let (n, of) = (plain_number(n)?, plain_number(of)?);
        let value = n / of * 100.0;
        return sum(format!("That's {}%.", number_text(value)), value);
    }
    // "Split 90 between 4 people", "90 split 3 ways".
    let split = s
        .strip_prefix("split ")
        .or_else(|| s.strip_prefix("divide "))
        .and_then(|rest| {
            [" between ", " among ", " by ", " into "]
                .iter()
                .find_map(|w| rest.split_once(w))
                .or_else(|| {
                    rest.trim_end_matches(" ways")
                        .rsplit_once(' ')
                        .filter(|_| rest.ends_with(" ways"))
                })
        })
        .or_else(|| s.strip_suffix(" ways")?.split_once(" split "));
    if let Some((of, by)) = split {
        let by = by.split(' ').next()?;
        let (of, by) = (plain_number(of)?, plain_number(by)?);
        let value = of / by;
        return sum(format!("That's {} each.", number_text(value)), value);
    }
    // "The average of 3, 5 and 10".
    for (lead, mean) in [
        ("average of ", true),
        ("mean of ", true),
        ("sum of ", false),
        ("total of ", false),
    ] {
        if let Some(list) = s.strip_prefix(lead) {
            let list = list.replace(" and ", " ");
            let all: Option<Vec<f64>> = list
                .split(' ')
                .map(|n| plain_number(n.trim_end_matches(',')))
                .collect();
            let all = all.filter(|all| all.len() > 1)?;
            let total: f64 = all.iter().sum();
            let value = if mean {
                total / all.len() as f64
            } else {
                total
            };
            return sum(format!("That's {}.", number_text(value)), value);
        }
    }
    None
}

fn tokens(text: &str) -> Option<Vec<Token>> {
    let mut s = format!(" {text} ");
    // Longer wordings first.
    for (words, op) in [
        (" to the power of ", " ^ "),
        (" multiplied by ", " * "),
        (" divided by ", " / "),
        (" percent of ", " o "),
        ("% of ", " o "),
        (" percent ", "p "),
        (" per cent ", "p "),
        ("% ", "p "),
        (" the square root of ", " r "),
        (" square root of ", " r "),
        (" the cube root of ", " c "),
        (" cube root of ", " c "),
        (" sqrt ", " r "),
        (" squared ", " ^ 2 "),
        (" cubed ", " ^ 3 "),
        (" three quarters of ", " 0.75 * "),
        (" 3 quarters of ", " 0.75 * "),
        (" a quarter of ", " 0.25 * "),
        (" quarter of ", " 0.25 * "),
        (" a third of ", " 1 / 3 * "),
        (" two thirds of ", " 2 / 3 * "),
        (" 2 thirds of ", " 2 / 3 * "),
        (" half of ", " 0.5 * "),
        (" twice ", " 2 * "),
        (" double ", " 2 * "),
        (" triple ", " 3 * "),
        (" plus ", " + "),
        (" minus ", " - "),
        (" times ", " * "),
        (" over ", " / "),
        (" x ", " * "),
    ] {
        // Twice, because two in a row share a space.
        s = s.replace(words, op).replace(words, op);
    }
    let chars: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_digit() || (c == '.' && chars.get(i + 1).is_some_and(char::is_ascii_digit)) {
            let from = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || ".,".contains(chars[i])) {
                i += 1;
            }
            let number: String = chars[from..i].iter().filter(|c| **c != ',').collect();
            out.push(Token::Number(number.parse().ok()?));
            continue;
        }
        match c {
            ' ' | '$' | '€' | '£' => {}
            '×' | 'x' => out.push(Token::Op('*')),
            '÷' => out.push(Token::Op('/')),
            '+' | '-' | '*' | '/' | 'o' | '^' | '(' | ')' | 'r' | 'c' | 'p' => {
                out.push(Token::Op(c))
            }
            _ => return None,
        }
        i += 1;
    }
    Some(out)
}

/// Reads a sum from left to right: + and - last, then * and /, then powers, then roots and brackets.
struct Reader<'a> {
    tokens: &'a [Token],
    at: usize,
    depth: u32,
}

impl Reader<'_> {
    fn op(&mut self, wanted: &str) -> Option<char> {
        match self.tokens.get(self.at) {
            Some(Token::Op(c)) if wanted.contains(*c) => {
                self.at += 1;
                Some(*c)
            }
            _ => None,
        }
    }

    fn sum(&mut self) -> Result<f64, Fail> {
        // Nobody says this many brackets.
        self.depth += 1;
        if self.depth > 40 {
            return Err(Fail::Talk);
        }
        let mut total = self.product()?;
        while let Some(op) = self.op("+-") {
            let mut next = self.product()?;
            // "60 plus 15%" is 15% of the 60.
            if self.op("p").is_some() {
                next = total * next / 100.0;
            }
            total += if op == '+' { next } else { -next };
        }
        self.depth -= 1;
        Ok(total)
    }

    fn product(&mut self) -> Result<f64, Fail> {
        let mut total = self.power()?;
        while let Some(op) = self.op("*/o") {
            let mut next = self.power()?;
            if self.op("p").is_some() {
                next /= 100.0;
            }
            total = match op {
                '*' => total * next,
                '/' if next == 0.0 => return Err(Fail::Zero),
                '/' => total / next,
                _ => total / 100.0 * next,
            };
        }
        Ok(total)
    }

    fn power(&mut self) -> Result<f64, Fail> {
        let base = self.single()?;
        if self.op("^").is_some() {
            self.depth += 1;
            if self.depth > 40 {
                return Err(Fail::Talk);
            }
            let by = self.power()?;
            self.depth -= 1;
            return Ok(base.powf(by));
        }
        Ok(base)
    }

    fn single(&mut self) -> Result<f64, Fail> {
        if self.op("-").is_some() {
            return Ok(-self.nested()?);
        }
        match self.op("rc") {
            Some('r') => {
                let n = self.nested()?;
                return if n < 0.0 {
                    Err(Fail::Impossible)
                } else {
                    Ok(n.sqrt())
                };
            }
            Some(_) => return Ok(self.nested()?.cbrt()),
            None => {}
        }
        if self.op("(").is_some() {
            let inside = self.sum()?;
            return self.op(")").map(|_| inside).ok_or(Fail::Talk);
        }
        match self.tokens.get(self.at) {
            Some(Token::Number(n)) => {
                self.at += 1;
                Ok(*n)
            }
            _ => Err(Fail::Talk),
        }
    }

    fn nested(&mut self) -> Result<f64, Fail> {
        self.depth += 1;
        if self.depth > 40 {
            return Err(Fail::Talk);
        }
        let n = self.single();
        self.depth -= 1;
        n
    }
}

/// Works out a question without its "what's". `last` is the answer before, for "times 2" and "half of that".
pub(crate) fn work_out(text: &str, last: Option<f64>) -> Option<Sum> {
    let mut s = digits(text.strip_prefix("the ").unwrap_or(text));
    if let Some(last) = last {
        let last = last.to_string();
        s = format!(" {s} ");
        for word in [" that ", " it "] {
            s = s.replace(word, &format!(" {last} "));
        }
        s = s.trim().to_string();
        let goes_on = [
            "plus ",
            "minus ",
            "times ",
            "divided by ",
            "multiplied by ",
            "squared",
            "cubed",
            "+",
            "*",
            "/",
            "x ",
        ];
        if goes_on.iter().any(|w| s.starts_with(w)) {
            s = format!("{last} {s}");
        }
    }
    if let Some(sum) = worded(&s) {
        return Some(sum);
    }
    let tokens = tokens(&s)?;
    // A lone number, or "-5", is not a question.
    let sign_only = matches!(tokens.as_slice(), [Token::Op('-'), Token::Number(_)]);
    if sign_only
        || !tokens
            .iter()
            .any(|t| matches!(t, Token::Op(c) if !"()p".contains(*c)))
    {
        return None;
    }
    let mut reader = Reader {
        tokens: &tokens,
        at: 0,
        depth: 0,
    };
    let value = reader.sum();
    if reader.at != tokens.len() && !matches!(value, Err(Fail::Zero | Fail::Impossible)) {
        return None;
    }
    let (line, value) = match value {
        Ok(value) if value.is_finite() => (format!("That's {}.", number_text(value)), value),
        Ok(_) => ("That's too big for me.".into(), f64::NAN),
        Err(Fail::Zero) => ("I can't divide by zero.".into(), f64::NAN),
        Err(Fail::Impossible) => (
            "There's no real square root of a negative number.".into(),
            f64::NAN,
        ),
        Err(Fail::Talk) => return None,
    };
    Some(Sum { line, value })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_people_say_them() {
        for (asked, answer) in [
            ("2 plus 3 times 4", "That's 14."),
            ("(2 + 3) * 4", "That's 20."),
            ("2 to the power of 10", "That's 1,024."),
            ("2^3^2", "That's 512."),
            ("12 squared", "That's 144."),
            (
                "the square root of two hundred and twenty five",
                "That's 15.",
            ),
            (
                "square root of -4",
                "There's no real square root of a negative number.",
            ),
            ("half of 90", "That's 45."),
            ("a third of 90", "That's 30."),
            ("60 plus 15%", "That's 69."),
            ("200 minus 25 percent", "That's 150."),
            ("15% of 80", "That's 12."),
            ("20% off 50", "That's 40. You save 10."),
            ("a 15% tip on 60", "That's 9, so 69 in all."),
            ("20 is what percent of 80", "That's 25%."),
            ("split 90 between 4 people", "That's 22.5 each."),
            ("average of 3, 5 and 10", "That's 6."),
            ("three point five times two", "That's 7."),
            ("one thousand two hundred minus 1", "That's 1,199."),
            ("2.5 million divided by 2", "That's 1,250,000."),
            ("0.1 + 0.2", "That's 0.3."),
            ("10 / (5 - 5)", "I can't divide by zero."),
            ("9 ^ 9 ^ 9", "That's too big for me."),
        ] {
            let got = work_out(asked, None).map(|s| s.line);
            assert_eq!(got.as_deref(), Some(answer), "{asked}");
        }
        for talk in [
            "love",
            "42",
            "-5",
            "5 minus",
            "split up",
            "(2 + 3",
            "2 cats",
            "",
            "average of people",
        ] {
            assert_eq!(work_out(talk, None), None, "{talk}");
        }
        let deep = "(".repeat(5_000) + "1";
        assert_eq!(work_out(&deep, None), None);
        assert_eq!(work_out(&("-".repeat(5_000) + "1"), None), None);
    }

    #[test]
    fn going_on_from_the_last_answer() {
        for (asked, answer) in [
            ("times 2", "That's 20."),
            ("half of that", "That's 5."),
            ("minus 3", "That's 7."),
            ("20% of that", "That's 2."),
        ] {
            assert_eq!(
                work_out(asked, Some(10.0)).map(|s| s.line).as_deref(),
                Some(answer),
                "{asked}"
            );
        }
        assert_eq!(work_out("times 2", None), None);
    }

    #[test]
    fn number_words() {
        assert_eq!(digits("five twenty"), "5 20");
        assert_eq!(digits("two hundred and five and six"), "205 and 6");
        assert_eq!(digits("a hundred"), "a hundred");
        assert_eq!(digits("ninety-nine red balloons"), "99 red balloons");
    }
}
