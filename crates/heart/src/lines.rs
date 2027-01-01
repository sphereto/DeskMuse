//! Her words for each occasion, by temperament, from the character's `temperaments.json`.

use serde::Deserialize;
use std::collections::BTreeMap;

/// The choices, the default first.
pub const TEMPERAMENTS: [&str; 5] = ["sweet", "tsundere", "cool", "shy", "lively"];

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Temperament {
    /// How she talks, for an AI's prompt.
    manner: String,
    lines: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, Clone)]
pub struct Lines {
    all: BTreeMap<String, Temperament>,
    last: BTreeMap<String, usize>,
}

impl Lines {
    pub fn from_json(text: &str) -> Result<Self, String> {
        let all: BTreeMap<String, Temperament> =
            serde_json::from_str(text).map_err(|e| format!("temperaments: {e}"))?;
        for wanted in TEMPERAMENTS {
            if !all.contains_key(wanted) {
                return Err(format!("temperaments: '{wanted}' is missing"));
            }
        }
        Ok(Self {
            all,
            last: BTreeMap::new(),
        })
    }

    pub fn manner(&self, temperament: &str) -> &str {
        self.all.get(temperament).map_or("", |t| &t.manner)
    }

    /// The lines that replace her usual ones when she is touched ("react.happy"...).
    pub fn reactions(&self, temperament: &str) -> BTreeMap<String, Vec<String>> {
        self.all.get(temperament).map_or_else(BTreeMap::new, |t| {
            t.lines
                .iter()
                .filter(|(key, _)| key.starts_with("react."))
                .map(|(key, lines)| (key.clone(), lines.clone()))
                .collect()
        })
    }

    /// A line for `key`, not the same one twice running. Lines that need a name she does not know are left out.
    pub(crate) fn pick(
        &mut self,
        temperament: &str,
        key: &str,
        seed: u64,
        event: &str,
        name: Option<&str>,
    ) -> Option<String> {
        let lines = self
            .all
            .get(temperament)
            .and_then(|t| t.lines.get(key))
            .or_else(|| self.all.get(TEMPERAMENTS[0])?.lines.get(key))?;
        let mut fit: Vec<usize> = (0..lines.len())
            .filter(|i| name.is_some() || !lines[*i].contains("{name}"))
            .collect();
        if fit.len() > 1
            && let Some(last) = self.last.get(key)
        {
            fit.retain(|i| i != last);
        }
        // Spreads neighbouring times (a millisecond clock) over the choices.
        let roll = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 33;
        let chosen = *fit.get(usize::try_from(roll).ok()? % fit.len().max(1))?;
        self.last.insert(key.into(), chosen);
        Some(
            lines[chosen]
                .replace("{event}", event)
                .replace("{name}", name.unwrap_or_default()),
        )
    }

    #[cfg(test)]
    pub(crate) fn every_line(&self) -> impl Iterator<Item = (&str, &str, &str)> {
        self.all.iter().flat_map(|(temperament, t)| {
            t.lines.iter().flat_map(move |(key, lines)| {
                lines
                    .iter()
                    .map(move |line| (temperament.as_str(), key.as_str(), line.as_str()))
            })
        })
    }
}
