# ADR-0040: Files with a known checksum may be downloaded through redirects
Status: Accepted
Date: 2026-12-31
Related: ADR-0017 (egress gateway), ADR-0020 (voice)

## Context
Speech recognition needs whisper.cpp and a 148 MB model. Fetching and unpacking them by hand is more than most people
will do. The egress gateway refuses redirects and large answers, but GitHub and Hugging Face always redirect downloads
to a storage server.

## Decision
`egress::download` may fetch a file whose checksum is written in the code. It follows up to 5 redirects by hand, over
https only, and only to the download site or its named storage hosts. It sends nothing about the user, stops at a size
limit, and throws the file away unless the checksum matches. A download starts only when the user presses its button.

## Consequences
- What runs is exactly the version that was tested. A new version needs a code change.
- whisper.cpp publishes only SHA-1 for its models. That still rules out a swapped file, because nobody can make a
  different file that matches an existing SHA-1.
- If a site moves its storage to a new host name, the download stops working until that name is added.

## Alternatives
- Shipping the files in the app: every download would grow by about 150 MB, also for people who never talk to her.
- Following any redirect: works too, given the checksum, but would let a site send requests anywhere.

## Revisit when
The app gets an updater, or a second file needs downloading.
