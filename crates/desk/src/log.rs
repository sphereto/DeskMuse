//! What is kept between runs: her routines, what she did, and how to undo the last tidying.

use crate::steps::{MOST_ROUTINES, Routine};
use crate::tidy::Done;
use serde::{Deserialize, Serialize};

const MOST_ENTRIES: usize = 200;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub at_ms: u64,
    pub what: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub routines: Vec<Routine>,
    /// Newest last.
    pub entries: Vec<Entry>,
    pub tidied: Option<Done>,
}

impl Saved {
    pub fn from_json(bytes: &[u8]) -> Option<Self> {
        serde_json::from_slice(bytes).ok()
    }

    pub fn to_json(&self) -> Vec<u8> {
        serde_json::to_vec(self).unwrap_or_default()
    }

    pub fn note(&mut self, at_ms: u64, what: impl Into<String>) {
        self.entries.push(Entry {
            at_ms,
            what: what.into(),
        });
        let extra = self.entries.len().saturating_sub(MOST_ENTRIES);
        self.entries.drain(..extra);
    }

    /// Adds a routine, or replaces the one of that name. False if there are too many.
    pub fn learn(&mut self, routine: Routine) -> bool {
        self.forget(&routine.name);
        if self.routines.len() >= MOST_ROUTINES {
            return false;
        }
        self.routines.push(routine);
        true
    }

    pub fn forget(&mut self, name: &str) -> bool {
        let before = self.routines.len();
        self.routines.retain(|r| r.name != name);
        self.routines.len() < before
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_and_bounded() {
        let mut saved = Saved::default();
        for i in 0..300 {
            saved.note(i, "x");
        }
        assert_eq!((saved.entries.len(), saved.entries[0].at_ms), (200, 100));
        let routine = |step: &str| Routine {
            name: "study".into(),
            steps: vec![step.into()],
        };
        assert!(saved.learn(routine("a")) && saved.learn(routine("b")));
        assert_eq!(saved.routines, [routine("b")]);
        assert_eq!(Saved::from_json(&saved.to_json()), Some(saved));
        // A file from an older version still opens.
        assert_eq!(Saved::from_json(b"{}"), Some(Saved::default()));
    }
}
