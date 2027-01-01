# ADR-0043: An assistant that asks first
Status: Accepted
Date: 2026-12-31
Supersedes / Related: a first, smaller form of ADR-0015 (permission broker); ADR-0037 (opening apps); ADR-0018.

## Context
She should be useful with documents and files. That means sending someone's text to an AI service and moving their files,
the two things that must never happen by surprise.

## Decision
- **Reading.** She opens a file only when asked to do something with it: text and code files, PDF, Word, PowerPoint and
  OpenDocument. The clipboard is read only for "what I copied", and never if a password manager marked it as private.
- **Sending needs a yes** to that text and that service, on a card in the panel or by typing or saying "yes" within two
  minutes. A second question about the same text does not ask again. A setting turns the question off. An AI on this
  computer is never asked about, since nothing leaves it.
- **Moving files needs a yes** every time, with the counts shown first. She only sorts the loose files of one folder into
  folders inside it. She never deletes, replaces or opens anything, stays out of folders of programs and projects, and can
  put everything back.
- **What an AI writes is never carried out.** The document goes in marked as material, but the real protection is that only
  the user's own words are read for commands.
- **Several things and routines** are made only of commands that already exist, so they can do nothing new. They run without
  asking, like the commands themselves.
- **A log** of what she did, encrypted like her memory. It can be cleared.
- Web addresses can be opened by name ("open youtube.com"): a plain host name with a common ending, always https, never a path.

## Consequences
The hash-chained audit log, standing grants and panic key of ADR-0015 are not built; nothing here needs them yet. They come
before anything that can run commands (ADR-0016).
The text of a PDF is read by `pdf-extract`, on its own thread with a time limit. Scans have no text and are refused.

## Alternatives
- Letting an AI choose the actions (tool use): more flexible, but a document could then talk her into something.
- Asking before every step of a routine: tiring, and people stop reading.

## Revisit when
She should do something that cannot be undone.
