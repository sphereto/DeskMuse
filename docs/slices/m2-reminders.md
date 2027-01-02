# M2: reminders, timers and a to-do list

Status: built. Checked on Linux: unit tests, and the real app under a virtual display (timer rings, Done, snooze, a
reminder missed while the app was closed). Not run on Windows.

## How to use it

Say it in the chat, or use the **Plans** button.

| You say | What happens |
|---|---|
| `remind me at 5 to call mom` | A reminder |
| `remind me in 10 minutes to stretch` | A reminder |
| `remind me every weekday at 17:45 to log off` | A repeating reminder (also every day, or every Monday and so on) |
| `remind me to call mum after dinner` | A reminder at a time she works out (see below) |
| `I have to call mum at 5, remind me` / `don't let me forget the bins before bed` | The same, in another order |
| `remind me to call mum` | She asks when. `after work` or just `5` is enough |
| `set an alarm for 6:15` / `wake me up at 7` | A reminder called "Alarm" |
| `timer 10 minutes for the eggs` / `set a tea timer for 5 minutes` | A timer, with a name if you give it one |
| `set a pasta timer` | She asks how long |
| `how long is left?` / `how long is left on the tea?` | What is left on every timer, or on that one |
| `pause the tea timer` / `resume it` / `restart the timer` | Pauses it, goes on, or starts it over |
| `add 5 minutes to the tea timer` / `take 2 minutes off it` | Changes what is left |
| `stop the tea timer` / `stop all timers` | Stops them. `undo that` brings them back |
| `add milk to my list` / `todo: pay rent` | A to-do |
| `what's on my list` | She reads it back |
| `done` / `snooze` / `snooze 30` | Answers something that is ringing |
| `make it 6` / `actually make it tomorrow` / `push it back 10 minutes` | Moves what was planned in the last 5 minutes |
| `cancel that` | Removes what was added last |
| `cancel the dentist reminder` / `delete my alarm` | Removes that one. `undo that` brings it back |
| `I usually have dinner at 8` | She uses that from then on |

In the **Plans** window everything can be added, changed and deleted by hand. **Undo** brings back what was deleted
last, for ten seconds. Timers can be started, paused and resumed there. Everything else you can do with something is
behind its three dots, with what takes it away in red. **Clear finished**, behind the dots of the list, empties the
ticked-off to-dos. A repeat that only talking can set (`every 30 minutes`) is kept when its words are changed.

When something is due she waves and says it, and the chat window opens (without taking the keyboard) with **Done** and
**Snooze**. Unanswered, she says it again every 5 minutes, 3 times in all.

## Several timers

- A timer goes by its name or its length: `the 10 minute timer`.
- If more than one fits, she asks which. `tea`, `the 10 minute one` and `both` are answers.
- `it` is the timer talked about in the last 5 minutes. Without one, `pause it` is about the music.
- A paused timer stays paused when the app closes.

## Times she works out

She always says the time back, and says so when she guessed what it depends on.

| Words | Time, until you tell her yours |
|---|---|
| `when I wake up` | 7:10 AM (getting up at 7) |
| `before` / `after breakfast` | 7:30 / 8:30 AM |
| `before` / `after work` | 8:30 AM / 5:00 PM |
| `before` / `after lunch` | 11:30 AM / 1:00 PM |
| `after school` | 3:00 PM |
| `before` / `after dinner` | 6:30 / 8:00 PM |
| `before bed` | 10:00 PM |
| `tomorrow`, `on the 15th`, `next week` (the Monday) | 9:00 AM |
| `this weekend` | Saturday, 9:00 AM |
| `in the afternoon` / `in the evening` / `tonight` | 3:00 / 7:00 / 8:00 PM |

## Repeats

`every day`, `every weekday`, `every weekend`, `every monday and thursday`, `every other day`, `every 3 weeks`,
`every month`, `on the last day of every month`, `every year on march 3rd`, `every 30 minutes`,
`every hour from 9 to 5`.

- The 29th to 31st become the last day of a shorter month.
- Something that repeats within the day keeps to your waking hours (7 AM to 10:30 PM until you tell her yours), and goes
  on without waiting for an answer.
- `at 8, 12 and 6` makes three reminders, and `cancel that` takes off all three.

An alarm is never set to a time she made up: `wake me up in the morning` gets a question.

## How it works

- `crates/planner`: the data, the repeat rules and the plain-phrase parser. No Tauri, no AI, no clock of its own.
  `times.rs` works out times, `phrase.rs` what is asked for, `talk.rs` the questions, answers and corrections.
- `apps/stage/src-tauri/src/plans.rs`: saves it and rings it.
- Saved to `planner.enc` with the same key as her memory, so the memory recovery key covers it too.
- A message that is a request is handled on this PC. It is not sent to an AI, not learned from and not kept in her
  transcript.

## Limits

- Reminders ring only while the app runs. Missed ones ring at the next start. **Start with Windows** helps.
- The chat window does not open over a full-screen app. She still says it.
- Only English. Wordings she does not know are ordinary talk, or go to the AI if you connected one
  ([M4c](m4c-loose-phrasing.md)).
- A custom clip for the wave goes in `reaction.alert.vrma`.
