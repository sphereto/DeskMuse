# M17: an assistant that needs no AI

Status: built. Checked on Linux by tests, and the Windows code only by the compiler. Not tried by hand on Windows.

Everything here works offline, without an AI service or an account. The rules are in `crates/planner`.

## What she understands

- **Sums** (`sums.rs`): brackets, powers, roots, fractions, number words, `20% off 50`, `15% tip on 60`,
  `split 90 between 4`, averages.
- **Days and dates**: `how many days until Christmas`, `what day is March 3`, `what's the date in 3 weeks`.
- **Conversions**: length, weight, volume, temperature, speed, data, time, area and energy. Not money, which needs
  today's rates.
- **The time elsewhere**: `what time is it in Tokyo`, `what is 5pm London time`.
- **Chance**: coins, dice, a number between two others, `choose pizza or sushi`. Not for passwords.
- **Follow-ups** (`quick::Mind`): for three minutes, `and in London?`, `and tomorrow?`, `times 2` and `half of that` go
  on from the question before.
- **The PC** (ADR-0047): music, volume in percent, lock, screenshot, desktop, battery, folders and settings pages.
- **Notes**: `remember that my passport is in the blue drawer`, then `where is my passport?`. `Forget what I said about
  my passport` removes it. They are listed under Plans and saved with the reminders.
- **Typing mistakes** (`mend.rs`): `remnd me tommorow`. Only tried when a sentence meant nothing as typed.

## Rules

- A sentence she is not sure of stays ordinary talk. Each part has tests for sentences it must leave alone.
- A question about your things is only answered from notes if one has every telling word of it.
- A misspelled place or name is not corrected: there is no list of those to correct it to.

## Not built

Money, spelling and dictionary questions, and general knowledge (`who is the president`), which goes to the AI if there
is one or to a web search if you ask for it.
