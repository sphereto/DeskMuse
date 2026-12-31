# M10: the assistant half

Status: M10a built. Checked by tests and in the real app on Linux, with a pretend AI. Not run on Windows, and no real AI
service has been tried with it yet.

## M10a. Built (ADR-0043)

| Say | What happens |
|---|---|
| Drop a file, then "summarize it", "explain it", "translate it to Spanish", "proofread it" | One sentence aloud, the rest in History, with a Copy button |
| "what does it say about rent?" | An answer from the document only |
| The same with "what I copied" | Works on the clipboard |
| "open Notepad and set a timer for 25 minutes" | Both |
| "when I say study time, open Notepad, mute yourself and set a timer for 25 minutes" | A routine; "study time" runs it |
| "tidy my downloads", "tidy my desktop", or drop a folder and "tidy it" | Shows the plan, asks, sorts. "Put them back" undoes it |

- `crates/desk` has the rules: sentences (`wants.rs`, `steps.rs`), reading (`read.rs`), the AI's instructions (`task.rs`),
  sorting (`tidy.rs`) and the log (`log.rs`).
- `apps/stage/src-tauri/src/helper.rs` joins them to the app; the panel page is `floating/Assistant.svelte`.
- At most 60,000 bytes of a document are sent (about 10,000 words of English), 12,000 to an AI on this computer, and 6,000 for
  translating or proofreading. She says when it was only the first part.

## Next

- Excel files, and text in pictures and scans.
- Tidying with rules of your own.

## What to try on Windows

- Copy text in a browser, then "summarize what I copied".
- Copy a password from a password manager, then the same: she must find nothing.
- A PDF from a scanner, one with a password, and one of a few hundred pages.
- "Tidy my downloads" with a download still running. Then "put them back".
- With a local Ollama: no question before reading, and is the answer any good?
