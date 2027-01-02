# M6: floating UI and dialogue

Status: merged (ADR-0039). Checked by tests on Linux only.

## History

- Shows the saved conversation by day, 40 exchanges at a time, and what is said in this run.
- **Search** (Ctrl+F) looks through everything saved, up to 5,000 exchanges. It finds exchanges that hold every word.
- **Copy** and **Delete** are behind the three dots that appear when a message is pointed at. Delete takes the question
  and its answer, asks once more, and also takes them out of the AI's short-term conversation.
- **Clear history**, behind the dots at the top, deletes the whole conversation. What she learned from it stays, and is managed under Memory.
- **Try again** sends a message that could not be sent.
- Requests such as `set a timer` are never saved (see `m2-reminders.md`), so they show only until the app closes.

## What to try on Windows

- Type at the input bar, drag it, and toggle history with Ctrl+H.
- In History: search for an old word, delete an exchange, restart, and see that it stays gone.
- Right-click her and use each menu item; check the keyboard goes back to the program you were in.
- Change the talk key and size in the new Settings page.
- Watch her words appear, fall, and land on the taskbar and on window tops.
- Drop a JPEG on her while words are on screen.
