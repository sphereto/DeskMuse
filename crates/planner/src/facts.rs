//! Things she can look up without the internet: days and dates, conversions, the time elsewhere, and chance.

use crate::sums::{digits, number_text};
use crate::times::{Words, clock, count, day_of, duration, moment};
use crate::when::{clock_text, days_after, local};
use jiff::civil::Date;
use jiff::tz::TimeZone;

/// An amount and its unit, ready to be given in another one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Amount {
    /// In the base unit of its kind.
    base: f64,
    unit: &'static Unit,
    value: f64,
}

#[derive(Debug, PartialEq)]
struct Unit {
    kind: Kind,
    /// How many base units one is.
    size: f64,
    one: &'static str,
    many: &'static str,
    /// Other ways to write it.
    also: &'static [&'static str],
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Length,
    Weight,
    Volume,
    Speed,
    Data,
    Time,
    Area,
    Energy,
    Heat,
}

const fn unit(
    kind: Kind,
    size: f64,
    one: &'static str,
    many: &'static str,
    also: &'static [&'static str],
) -> Unit {
    Unit {
        kind,
        size,
        one,
        many,
        also,
    }
}

static UNITS: [Unit; 52] = [
    unit(
        Kind::Length,
        0.001,
        "millimeter",
        "millimeters",
        &["mm", "millimetre", "millimetres"],
    ),
    unit(
        Kind::Length,
        0.01,
        "centimeter",
        "centimeters",
        &["cm", "cms", "centimetre", "centimetres"],
    ),
    unit(
        Kind::Length,
        1.0,
        "meter",
        "meters",
        &["m", "metre", "metres"],
    ),
    unit(
        Kind::Length,
        1000.0,
        "kilometer",
        "kilometers",
        &["km", "kms", "kilometre", "kilometres"],
    ),
    unit(Kind::Length, 0.0254, "inch", "inches", &["in", "\""]),
    unit(Kind::Length, 0.3048, "foot", "feet", &["ft", "'"]),
    unit(Kind::Length, 0.9144, "yard", "yards", &["yd", "yds"]),
    unit(Kind::Length, 1609.344, "mile", "miles", &["mi"]),
    unit(Kind::Length, 1852.0, "nautical mile", "nautical miles", &[]),
    unit(Kind::Weight, 0.001, "milligram", "milligrams", &["mg"]),
    unit(
        Kind::Weight,
        1.0,
        "gram",
        "grams",
        &["g", "gr", "gramme", "grammes"],
    ),
    unit(
        Kind::Weight,
        1000.0,
        "kilogram",
        "kilograms",
        &["kg", "kgs", "kilo", "kilos"],
    ),
    unit(
        Kind::Weight,
        1e6,
        "tonne",
        "tonnes",
        &["metric ton", "metric tons"],
    ),
    unit(
        Kind::Weight,
        907_184.74,
        "ton",
        "tons",
        &["short ton", "short tons"],
    ),
    unit(Kind::Weight, 28.349_523_125, "ounce", "ounces", &["oz"]),
    unit(Kind::Weight, 453.592_37, "pound", "pounds", &["lb", "lbs"]),
    unit(
        Kind::Weight,
        6_350.293_18,
        "stone",
        "stone",
        &["stones", "st"],
    ),
    unit(
        Kind::Volume,
        0.001,
        "milliliter",
        "milliliters",
        &["ml", "millilitre", "millilitres"],
    ),
    unit(
        Kind::Volume,
        1.0,
        "liter",
        "liters",
        &["l", "litre", "litres"],
    ),
    unit(
        Kind::Volume,
        0.004_928_921_593_75,
        "teaspoon",
        "teaspoons",
        &["tsp"],
    ),
    unit(
        Kind::Volume,
        0.014_786_764_781_25,
        "tablespoon",
        "tablespoons",
        &["tbsp"],
    ),
    unit(
        Kind::Volume,
        0.029_573_529_562_5,
        "fluid ounce",
        "fluid ounces",
        &["fl oz"],
    ),
    unit(Kind::Volume, 0.236_588_236_5, "cup", "cups", &[]),
    unit(Kind::Volume, 0.473_176_473, "pint", "pints", &["pt"]),
    unit(Kind::Volume, 0.946_352_946, "quart", "quarts", &["qt"]),
    unit(Kind::Volume, 3.785_411_784, "gallon", "gallons", &["gal"]),
    unit(
        Kind::Speed,
        1.0,
        "meter per second",
        "meters per second",
        &["m/s", "metres per second"],
    ),
    unit(
        Kind::Speed,
        1.0 / 3.6,
        "kilometer per hour",
        "kilometers per hour",
        &["km/h", "kmh", "kph", "kilometres per hour"],
    ),
    unit(
        Kind::Speed,
        0.447_04,
        "mile per hour",
        "miles per hour",
        &["mph"],
    ),
    unit(Kind::Speed, 1852.0 / 3600.0, "knot", "knots", &["kn"]),
    unit(Kind::Data, 1.0, "byte", "bytes", &[]),
    unit(Kind::Data, 1024.0, "kilobyte", "kilobytes", &["kb"]),
    unit(Kind::Data, 1_048_576.0, "megabyte", "megabytes", &["mb"]),
    unit(
        Kind::Data,
        1_073_741_824.0,
        "gigabyte",
        "gigabytes",
        &["gb", "gigs"],
    ),
    unit(
        Kind::Data,
        1_099_511_627_776.0,
        "terabyte",
        "terabytes",
        &["tb"],
    ),
    unit(Kind::Time, 1.0, "second", "seconds", &["sec", "secs"]),
    unit(Kind::Time, 60.0, "minute", "minutes", &["min", "mins"]),
    unit(Kind::Time, 3600.0, "hour", "hours", &["hr", "hrs"]),
    unit(Kind::Time, 86_400.0, "day", "days", &[]),
    unit(Kind::Time, 604_800.0, "week", "weeks", &[]),
    unit(Kind::Time, 31_536_000.0, "year", "years", &[]),
    unit(
        Kind::Area,
        1.0,
        "square meter",
        "square meters",
        &["square metre", "square metres", "sqm", "m2"],
    ),
    unit(
        Kind::Area,
        0.092_903_04,
        "square foot",
        "square feet",
        &["sq ft", "sqft"],
    ),
    unit(Kind::Area, 4_046.856_422_4, "acre", "acres", &[]),
    unit(Kind::Area, 10_000.0, "hectare", "hectares", &["ha"]),
    unit(
        Kind::Area,
        1e6,
        "square kilometer",
        "square kilometers",
        &["square kilometre", "square kilometres"],
    ),
    unit(
        Kind::Area,
        2_589_988.110_336,
        "square mile",
        "square miles",
        &[],
    ),
    unit(Kind::Energy, 1.0, "kilojoule", "kilojoules", &["kj"]),
    unit(Kind::Energy, 4.184, "calorie", "calories", &["kcal", "cal"]),
    unit(
        Kind::Heat,
        1.0,
        "degree Celsius",
        "degrees Celsius",
        &[
            "celsius",
            "c",
            "°c",
            "degrees c",
            "degrees celsius",
            "centigrade",
        ],
    ),
    unit(
        Kind::Heat,
        5.0 / 9.0,
        "degree Fahrenheit",
        "degrees Fahrenheit",
        &["fahrenheit", "f", "°f", "degrees f", "degrees fahrenheit"],
    ),
    unit(Kind::Heat, 1.0, "kelvin", "kelvin", &["kelvins", "k"]),
];

impl Unit {
    fn named(name: &str) -> Option<&'static Unit> {
        let name = name.trim();
        UNITS
            .iter()
            .find(|u| u.one == name || u.many == name || u.also.contains(&name))
    }

    /// What is added to reach the base unit: only temperatures have different zeroes.
    fn zero(&self) -> f64 {
        match self.one {
            "degree Fahrenheit" => -32.0 * 5.0 / 9.0,
            "kelvin" => -273.15,
            _ => 0.0,
        }
    }
}

/// "10 miles", "5 feet 7 inches", "a mile", "half a pound", "72°f". The whole text must be amounts.
fn amount(text: &str) -> Option<Amount> {
    let text = text
        .strip_prefix("half a ")
        .map(|rest| format!("0.5 {rest}"))
        .or_else(|| {
            text.strip_prefix("half an ")
                .map(|rest| format!("0.5 {rest}"))
        })
        .unwrap_or_else(|| text.into());
    let mut spaced = String::new();
    // "10km" is "10 km".
    let chars: Vec<char> = digits(&text).chars().collect();
    for (i, c) in chars.iter().enumerate() {
        if i > 0 && chars[i - 1].is_ascii_digit() && (c.is_alphabetic() || "°'\"".contains(*c)) {
            spaced.push(' ');
        }
        if *c == '\'' && chars.get(i + 1).is_some_and(char::is_ascii_digit) {
            spaced.push_str("' ");
            continue;
        }
        spaced.push(*c);
    }
    let words: Vec<&str> = spaced.split_whitespace().filter(|w| *w != "and").collect();
    let mut found: Option<Amount> = None;
    let mut i = 0;
    while i < words.len() {
        let value: f64 = match words[i] {
            "a" | "an" | "one" => 1.0,
            n => n
                .replace(',', "")
                .parse()
                .ok()
                .filter(|v: &f64| v.is_finite())?,
        };
        // The longest unit name that fits.
        let (unit, next) = (1..=3)
            .rev()
            .filter(|n| i + 1 + n <= words.len())
            .find_map(|n| Some((Unit::named(&words[i + 1..=i + n].join(" "))?, i + 1 + n)))
            // "5 foot 7": the rest is inches.
            .or_else(|| {
                let feet = found.is_some_and(|a| a.unit.one == "foot");
                let inch = Unit::named("inch").filter(|_| feet && i + 1 == words.len())?;
                Some((inch, i + 1))
            })?;
        let base = value * unit.size + unit.zero();
        found = Some(match found {
            None => Amount { base, unit, value },
            // "5 feet 7 inches"
            Some(a)
                if a.unit.kind == unit.kind
                    && unit.kind != Kind::Heat
                    && unit.size < a.unit.size =>
            {
                Amount {
                    base: a.base + base,
                    unit: a.unit,
                    value: (a.base + base) / a.unit.size,
                }
            }
            Some(_) => return None,
        });
        i = next;
    }
    found
}

/// "16.09", "0.0311": enough to be useful, no more.
fn rounded(value: f64) -> String {
    let places = if value.abs() >= 1.0 { 100.0 } else { 10_000.0 };
    number_text((value * places).round() / places)
}

pub(crate) fn convert(from: Amount, to: &str) -> Option<String> {
    // An ounce of milk is a fluid ounce.
    let fluid = from.unit.kind == Kind::Volume && matches!(to, "ounce" | "ounces" | "oz");
    let to = Unit::named(if fluid { "fluid ounces" } else { to })
        .filter(|to| to.kind == from.unit.kind && **to != *from.unit)?;
    let value = (from.base - to.zero()) / to.size;
    let value_text = rounded(value);
    let name = |unit: &Unit, text: &str| if text == "1" { unit.one } else { unit.many }.to_string();
    // Somebody's height is not "5.58 feet".
    let text = if to.one == "foot" && value >= 1.0 && from.unit.one == "centimeter" {
        let inches = (value * 12.0).round();
        let (feet, inches) = ((inches / 12.0).floor(), inches % 12.0);
        format!("{value_text} feet, or {feet} foot {inches}")
    } else {
        format!("{value_text} {}", name(to, &value_text))
    };
    let given = rounded(from.value);
    let verb = if given == "1" || from.unit.kind == Kind::Heat {
        "is"
    } else {
        "are"
    };
    Some(format!(
        "{given} {} {verb} {text}.",
        name(from.unit, &given)
    ))
}

/// A conversion as it was asked: "convert 10 miles to km", "how many feet in a mile", "5 kg in pounds".
fn conversion(s: &str) -> Option<(Amount, String)> {
    let asked = if let Some(rest) = s.strip_prefix("how many ") {
        let (to, from) = [
            " are there in ",
            " are in ",
            " is in ",
            " in ",
            " is ",
            " are ",
        ]
        .iter()
        .find_map(|w| rest.split_once(w))?;
        (from, to)
    } else {
        let s = s.strip_prefix("convert ").unwrap_or(s);
        [" into ", " to ", " in ", " as "]
            .iter()
            .find_map(|w| s.rsplit_once(w))?
    };
    Some((amount(asked.0)?, asked.1.to_string()))
}

/// The time zone of a city or a country, and its name as she says it.
fn place_zone(name: &str) -> Option<(TimeZone, String)> {
    // Places the time zone list files under another city.
    const ALSO: [(&str, &str); 62] = [
        ("japan", "Asia/Tokyo"),
        ("osaka", "Asia/Tokyo"),
        ("kyoto", "Asia/Tokyo"),
        ("korea", "Asia/Seoul"),
        ("south korea", "Asia/Seoul"),
        ("china", "Asia/Shanghai"),
        ("beijing", "Asia/Shanghai"),
        ("shenzhen", "Asia/Shanghai"),
        ("taiwan", "Asia/Taipei"),
        ("philippines", "Asia/Manila"),
        ("the philippines", "Asia/Manila"),
        ("cebu", "Asia/Manila"),
        ("davao", "Asia/Manila"),
        ("vietnam", "Asia/Ho_Chi_Minh"),
        ("hanoi", "Asia/Ho_Chi_Minh"),
        ("thailand", "Asia/Bangkok"),
        ("malaysia", "Asia/Kuala_Lumpur"),
        ("bali", "Asia/Makassar"),
        ("india", "Asia/Kolkata"),
        ("mumbai", "Asia/Kolkata"),
        ("delhi", "Asia/Kolkata"),
        ("new delhi", "Asia/Kolkata"),
        ("bangalore", "Asia/Kolkata"),
        ("pakistan", "Asia/Karachi"),
        ("uae", "Asia/Dubai"),
        ("abu dhabi", "Asia/Dubai"),
        ("saudi arabia", "Asia/Riyadh"),
        ("turkey", "Europe/Istanbul"),
        ("egypt", "Africa/Cairo"),
        ("nigeria", "Africa/Lagos"),
        ("kenya", "Africa/Nairobi"),
        ("south africa", "Africa/Johannesburg"),
        ("cape town", "Africa/Johannesburg"),
        ("uk", "Europe/London"),
        ("the uk", "Europe/London"),
        ("england", "Europe/London"),
        ("manchester", "Europe/London"),
        ("scotland", "Europe/London"),
        ("ireland", "Europe/Dublin"),
        ("france", "Europe/Paris"),
        ("germany", "Europe/Berlin"),
        ("munich", "Europe/Berlin"),
        ("italy", "Europe/Rome"),
        ("milan", "Europe/Rome"),
        ("spain", "Europe/Madrid"),
        ("barcelona", "Europe/Madrid"),
        ("portugal", "Europe/Lisbon"),
        ("netherlands", "Europe/Amsterdam"),
        ("the netherlands", "Europe/Amsterdam"),
        ("switzerland", "Europe/Zurich"),
        ("geneva", "Europe/Zurich"),
        ("sweden", "Europe/Stockholm"),
        ("nyc", "America/New_York"),
        ("boston", "America/New_York"),
        ("miami", "America/New_York"),
        ("washington", "America/New_York"),
        ("la", "America/Los_Angeles"),
        ("san francisco", "America/Los_Angeles"),
        ("seattle", "America/Los_Angeles"),
        ("las vegas", "America/Los_Angeles"),
        ("dallas", "America/Chicago"),
        ("houston", "America/Chicago"),
    ];
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    if matches!(name, "utc" | "gmt") {
        return Some((TimeZone::UTC, name.to_uppercase()));
    }
    let said = match name {
        "uk" | "the uk" => name.replace("uk", "UK"),
        "uae" | "nyc" | "la" => name.to_uppercase(),
        _ => name
            .split(' ')
            .map(|word| {
                let mut chars = word.chars();
                let first = chars.next().filter(|_| word != "the");
                first.map_or_else(
                    || word.to_string(),
                    |c| c.to_uppercase().chain(chars).collect(),
                )
            })
            .collect::<Vec<String>>()
            .join(" "),
    };
    if let Some((_, id)) = ALSO.iter().find(|(city, _)| *city == name) {
        return Some((TimeZone::get(id).ok()?, said));
    }
    let wanted = name.replace(' ', "_");
    let listed = jiff::tz::db().available().find(|id| {
        let id = id.as_str();
        // "Europe/London", not "GB" or "Etc/GMT+5".
        !id.starts_with("Etc/")
            && id
                .rsplit_once('/')
                .is_some_and(|(_, city)| city.eq_ignore_ascii_case(&wanted))
    })?;
    Some((TimeZone::get(listed.as_str()).ok()?, said))
}

pub(crate) fn time_in(place: &str, now_ms: u64, zone: &TimeZone) -> Option<String> {
    let (there, name) = place_zone(place)?;
    Some(format!(
        "It's {} in {name}{}.",
        clock_text(now_ms, &there),
        other_day(now_ms, &there, zone)
    ))
}

/// ", tomorrow already" when the date there is not the date here.
fn other_day(ms: u64, there: &TimeZone, here: &TimeZone) -> &'static str {
    match (local(ms, there), local(ms, here)) {
        (Some(a), Some(b)) if a.date() > b.date() => ", the next day",
        (Some(a), Some(b)) if a.date() < b.date() => ", the day before",
        _ => "",
    }
}

/// "5pm london time", "5pm in london": what that is here.
fn time_from(s: &str, now_ms: u64, zone: &TimeZone) -> Option<String> {
    let w = Words::new(s);
    let (time, end) = clock(&w, 0).filter(|(time, _)| time.plain)?;
    let rest = w.low[end..].join(" ");
    let place = rest
        .strip_suffix(" time")
        .or_else(|| rest.strip_suffix(" here"))
        .unwrap_or(&rest);
    let place = place.strip_prefix("in ").unwrap_or(place);
    let (there, name) = place_zone(place)?;
    let date = local(now_ms, &there)?.date();
    let at = moment(date, time.hour * 60 + time.minute, &there)?;
    Some(format!(
        "{} in {name} is {} here{}.",
        clock_text(at, &there),
        clock_text(at, zone),
        other_day(at, zone, &there)
    ))
}

/// "Wednesday, 3 March", with the year when it is not this one.
fn date_text(date: Date, today: Date) -> String {
    let form = if date.year() == today.year() {
        "%A, %-d %B"
    } else {
        "%A, %-d %B %Y"
    };
    date.strftime(form).to_string()
}

fn days_text(days: i32) -> String {
    match days.abs() {
        1 => "1 day".into(),
        n => format!("{} days", number_text(f64::from(n))),
    }
}

pub(crate) fn how_long_until(what: &str, now_ms: u64, zone: &TimeZone) -> Option<String> {
    let today = local(now_ms, zone)?.date();
    let w = Words::new(what);
    if let Some((date, end)) = day_of(&w, 0, today)
        && end == w.low.len()
    {
        let days = today.until(date).ok()?.get_days();
        return Some(match days {
            0 => "That's today!".into(),
            1 => "That's tomorrow!".into(),
            n if n < 0 => format!("That was {} ago.", days_text(n)),
            n if n >= 14 => format!(
                "{}. That's {} weeks, on a {}.",
                days_text(n),
                rounded((f64::from(n) / 7.0 * 10.0).round() / 10.0),
                date.strftime("%A")
            ),
            n => format!("{}. It's on {}.", days_text(n), date.strftime("%A")),
        });
    }
    let (time, end) = clock(&w, 0)?;
    if end != w.low.len() {
        return None;
    }
    let hours = if time.either {
        vec![time.hour % 12, time.hour % 12 + 12]
    } else {
        vec![time.hour]
    };
    let next = [today, days_after(today, 1)?]
        .iter()
        .flat_map(|date| hours.iter().map(move |h| (*date, *h)))
        .filter_map(|(date, h)| moment(date, h * 60 + time.minute, zone))
        .filter(|at| *at > now_ms)
        .min()?;
    // Nobody counts seconds here.
    let left = (next - now_ms).div_ceil(60_000) * 60_000;
    Some(format!(
        "{}, until {}.",
        crate::duration_text(left),
        clock_text(next, zone)
    ))
}

fn dates(s: &str, now_ms: u64, zone: &TimeZone) -> Option<String> {
    let strip = |leads: &[&str]| {
        leads
            .iter()
            .find_map(|lead| s.strip_prefix(lead))
            .map(str::to_string)
    };
    let today = local(now_ms, zone)?.date();
    if let Some(what) = strip(&[
        "how many days until ",
        "how many days till ",
        "how many days to ",
        "how many days left until ",
        "how many days before ",
        "how many weeks until ",
        "how many sleeps until ",
        "how many hours until ",
        "how long until ",
        "how long till ",
        "how long is it until ",
        "how much time until ",
        "days until ",
        "time until ",
    ]) {
        return how_long_until(&what, now_ms, zone);
    }
    if let Some(what) = strip(&["how many days since ", "how long since ", "days since "]) {
        let w = Words::new(&what);
        let (mut date, end) = day_of(&w, 0, today)?;
        if end != w.low.len() {
            return None;
        }
        // "Since march 3rd" is the last one, "since friday" too.
        if date > today {
            let back = date.yesterday().ok()?;
            date = if what.contains("day") && crate::times::weekday(w.at(0)).is_some() {
                back.checked_sub(jiff::Span::new().days(6)).ok()?
            } else {
                date.checked_sub(jiff::Span::new().years(1)).ok()?
            };
        }
        let days = date.until(today).ok()?.get_days();
        return Some(format!(
            "{}, since {}.",
            days_text(days),
            date_text(date, today)
        ));
    }
    if let Some(what) = strip(&[
        "what day of the week is ",
        "what day of the week was ",
        "what weekday is ",
        "what day is ",
        "what day was ",
        "what day will it be ",
        "what date is ",
        "what date will it be ",
        "what's the date ",
        "what is the date ",
        "what will the date be ",
        "when is ",
        "when's ",
    ]) {
        let what = what.strip_prefix("it ").unwrap_or(&what);
        let what = what.strip_prefix("on ").unwrap_or(what);
        let w = Words::new(what);
        // "In 10 days", "3 weeks from now".
        let length = w.any(0, &["in"]).unwrap_or(0);
        if let Some((ms, end)) = duration(&w, length)
            && w.any(end, &["from now", "from today"]).unwrap_or(end) == w.low.len()
            && ms >= 86_400_000
        {
            let date = days_after(today, ms / 86_400_000)?;
            return Some(format!("That's {}.", date_text(date, today)));
        }
        let (date, end) = day_of(&w, 0, today)?;
        if end != w.low.len() {
            return None;
        }
        let days = today.until(date).ok()?.get_days();
        let away = match days {
            0 => ", today".into(),
            1 => ", tomorrow".into(),
            n if n < 0 => format!(", {} ago", days_text(n)),
            n => format!(", {} from now", days_text(n)),
        };
        return Some(format!("That's {}{away}.", date_text(date, today)));
    }
    None
}

/// Numbers nobody can guess, for coins and dice. Not for secrets.
struct Chance(u64);

impl Chance {
    fn new(now_ms: u64) -> Self {
        Self(now_ms ^ 0x9E37_79B9_7F4A_7C15)
    }

    /// 0 up to but not including `n`.
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) % n.max(1)
    }
}

/// Coins, dice and picking for you. `s` still has its commas.
pub(crate) fn chance(s: &str, now_ms: u64) -> Option<String> {
    let mut luck = Chance::new(now_ms);
    if matches!(
        s,
        "flip a coin"
            | "toss a coin"
            | "heads or tails"
            | "flip a coin for me"
            | "coin flip"
            | "coin toss"
    ) {
        return Some(
            if luck.below(2) == 0 {
                "Heads!"
            } else {
                "Tails!"
            }
            .into(),
        );
    }
    if let Some(dice) = s.strip_prefix("roll ").or_else(|| s.strip_prefix("throw ")) {
        let dice = dice.strip_suffix(" for me").unwrap_or(dice);
        let (n, sides) = match dice {
            "a dice" | "a die" | "the dice" | "the die" | "dice" => (1, 6),
            _ => {
                let w = Words::new(dice);
                let (n, next) = count(&w, 0).unwrap_or((1, 0));
                let word = w.at(next);
                let sides = match word {
                    "dice" => 6,
                    _ => word.strip_prefix('d')?.parse().ok()?,
                };
                (n, sides)
            }
        };
        if !(1..=10).contains(&n) || !(2..=1000).contains(&sides) {
            return None;
        }
        let rolls: Vec<u64> = (0..n).map(|_| luck.below(sides) + 1).collect();
        let all = rolls.iter().map(u64::to_string).collect::<Vec<_>>();
        return Some(if n == 1 {
            format!("You got a {}!", all[0])
        } else {
            format!(
                "{}. That's {}!",
                crate::when::listed(&all),
                rolls.iter().sum::<u64>()
            )
        });
    }
    let between = [
        "pick a number ",
        "pick a random number ",
        "random number ",
        "give me a random number ",
        "choose a number ",
    ]
    .iter()
    .find_map(|lead| s.strip_prefix(lead));
    if let Some(range) = between {
        let w = Words::new(range);
        let (low, next) = count(&w, w.any(0, &["between", "from"])?)?;
        let (high, end) = count(&w, w.any(next, &["and", "to"])?)?;
        if low >= high || end != w.low.len() {
            return None;
        }
        let pick = u64::from(low) + luck.below(u64::from(high - low) + 1);
        return Some(format!("{}!", number_text(pick as f64)));
    }
    let choice = [
        "choose between ",
        "pick between ",
        "decide between ",
        "choose ",
        "pick ",
    ]
    .iter()
    .find_map(|lead| s.strip_prefix(lead))?;
    let choice = choice.replace(" or ", ", ");
    let choice = if s.contains("between ") {
        choice.replace(" and ", ", ")
    } else {
        choice
    };
    let all: Vec<&str> = choice
        .split(", ")
        .map(|c| c.trim().trim_end_matches(','))
        .filter(|c| !c.is_empty())
        .collect();
    (all.len() > 1).then(|| format!("I pick {}!", all[luck.below(all.len() as u64) as usize]))
}

/// What a following "and in london?" or "in km?" is about.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum About {
    Nothing,
    Clock,
    Until,
    Amount(Amount),
}

/// Answers a question, without its "what's", if it is one of these.
pub(crate) fn answer(s: &str, now_ms: u64, zone: &TimeZone) -> Option<(String, About)> {
    let place = [
        "what time is it in ",
        "what time it is in ",
        "what's the time in ",
        "what is the time in ",
        "the time in ",
        "time in ",
    ]
    .iter()
    .find_map(|lead| s.strip_prefix(lead));
    if let Some(place) = place {
        let place = ["right now", "now", "at the moment"]
            .iter()
            .find_map(|end| place.strip_suffix(end))
            .unwrap_or(place);
        return Some((time_in(place, now_ms, zone)?, About::Clock));
    }
    if let Some(line) = dates(s, now_ms, zone) {
        let until = s.contains(" until ") || s.contains(" till ");
        return Some((line, if until { About::Until } else { About::Nothing }));
    }
    let bare = ["what's ", "what is ", "what time is ", "how much is "]
        .iter()
        .find_map(|lead| s.strip_prefix(lead))
        .unwrap_or(s);
    if let Some((from, to)) = conversion(bare) {
        return Some((convert(from, &to)?, About::Amount(from)));
    }
    Some((time_from(bare, now_ms, zone)?, About::Nothing))
}
