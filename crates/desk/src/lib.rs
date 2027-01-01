//! Her work as an assistant (ADR-0043). Pure rules and file handling: no AI, no network, no windows.
//!
//! - `wants`: which sentences ask for this kind of help,
//! - `read`: the text inside a document,
//! - `task`: what an AI is told to do with that text, and how its answer is taken apart,
//! - `steps`: several things in one sentence, and routines,
//! - `tidy`: sorting the loose files of a folder, and putting them back,
//! - `log`: what she did.

pub mod log;
pub mod read;
pub mod steps;
pub mod task;
pub mod tidy;
pub mod wants;
