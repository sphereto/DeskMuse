# Testing strategy

| Layer | What | Where |
|---|---|---|
| Unit and property | Simulation invariants (range, no NaN, monotone recovery, bounded drift), scoring functions, parsers | `cargo test`, property tests |
| Golden and replay | Input journal fixtures produce an expected state hash | CI |
| Headless soak | Weeks of virtual life with the default profile: activity distribution, no starvation, no loops, bounded drift, sublinear memory growth | Nightly |
| Memory lifecycle | Decay to archive to recall. Invariant: record count never decreases without an explicit user delete. Archived records untouched by the hot path | CI |
| Retrieval quality | Labeled synthetic corpus: recall at k, latency | CI benchmark |
| Permissions | Policy matrix, taint rule, fail-closed, perceive vs act separation | CI |
| Fuzzing | Directive parser, config and pack parsers, IPC messages | Scheduled |
| Prompt-injection corpus | Hostile screen text and titles must trigger taint and confirmation | CI |
| Script sandbox | Infinite loops, memory bombs, forbidden API access | CI |
| IPC contract | Generated-type drift, handshake mismatch, mock renderer attach, detach, resync | CI |
| Pack validation | Good and bad pack fixtures for L0 to L4 | CI |
| Renderer | Pose golden and property tests, arbiter scenarios, subtitle layout | Vitest |
| Migrations | Old-version fixtures migrate cleanly | CI |
| No-hardcoded-character lint | Engine crates must not contain default-character identifiers | CI |
| Windows smoke | App launches, creates windows, attaches a Stage | `windows` job |
| Load | The app left alone: standing, sitting, hiding, behind a full-screen app. See below | `scripts/load_test.py`, `load-test` job |
| Provider tests | Use the mock and record-replay providers (ADR-0030); real providers only in labeled checks | CI and manual |

Hosted runners have no interactive desktop or real GPU. Overlay, click-through, audio and rendering cost are
verified by running the app on a Windows machine, using the short checklist in each slice file.

## The load test

`scripts/load_test.py` runs the built app for about six minutes with the pointer resting near her, and fails when:

- she asks for more than 25 pictures a second with nothing going on (left alone it is 15, and 30 during a movement);
- the app itself, without its browser part, takes more than 25% of a processor core;
- behind a full-screen app she still draws, or everything together takes more than 15% of a core;
- she does not come back afterwards, or drawing went wrong even once.

It also starts the app slowly (`COMPANION_SLOW_START`), as a slow PC would: the engine once crashed when her window took
longer than 7.5 seconds to open.

CI machines have no graphics card, so the processor draws her there. What that takes is shown but never fails the test,
because it says little about a real PC. With `COMPANION_LOG=1` the app prints the same numbers (`[renderer] drawing:`).

Every slice adds tests for new logic before the slice is done.
