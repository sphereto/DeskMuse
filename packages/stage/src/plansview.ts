// The words and times the Plans panel shows, kept apart from the page so they can be tested without a browser.

/** How often, as the engine takes it (see `Repeat` in crates/planner). */
export type Repeat = "once" | "daily" | "weekdays" | "weekly" | { everyDays: number } | { monthly: number } | { yearly: { month: number; day: number } };

/** What the "Repeat" list in the panel stands for, for something that starts at `atMs`. */
export function repeatFrom(choice: string, atMs: number): Repeat {
  switch (choice) {
    case "daily":
    case "weekdays":
    case "weekly":
      return choice;
    case "otherday":
      return { everyDays: 2 };
    case "monthly":
      return { monthly: new Date(atMs).getDate() };
    case "yearly":
      return { yearly: { month: new Date(atMs).getMonth() + 1, day: new Date(atMs).getDate() } };
    default:
      return "once";
  }
}

/** The choice in the "Repeat" list for a saved one, or "keep" for what only talking can set ("every 30 minutes"). */
export function choiceFrom(repeat: unknown): string {
  if (typeof repeat === "string") return repeat;
  const saved = (repeat ?? {}) as Record<string, unknown>;
  if ("monthly" in saved) return "monthly";
  if ("yearly" in saved) return "yearly";
  return saved.everyDays === 2 ? "otherday" : "keep";
}

export interface ReminderView {
  id: number;
  kind: "reminder" | "timer" | "alarm";
  text: string;
  atMs: number;
  repeat: unknown;
  every: string;
  ringing: boolean;
  /** How long a timer was set for, or 0 if that is not known. */
  lengthMs: number;
  /** What a paused timer has left. */
  pausedMs: number | null;
}

/** What the engine reports (see `plans_get` in the app). */
export interface PlansView {
  reminders: ReminderView[];
  todos: { id: number; text: string; done: boolean }[];
  notes: { id: number; text: string }[];
  /** What was removed last and can be put back. */
  removed: string | null;
  saved: boolean;
  problem: string | null;
}

const midnight = (ms: number): number => new Date(ms).setHours(0, 0, 0, 0);

/** "Today 5:00 PM", "Tomorrow 9:00 AM · every day", "Mon 4 Jan 2:00 PM". */
export function plansWhen(atMs: number, nowMs: number, every = ""): string {
  // Rounded, because a day with a clock change is not exactly 24 hours.
  const days = Math.round((midnight(atMs) - midnight(nowMs)) / 86_400_000);
  const at = new Date(atMs);
  const day =
    days === 0
      ? "Today"
      : days === 1
        ? "Tomorrow"
        : days === -1
          ? "Yesterday"
          : at.toLocaleDateString("en-GB", {
              weekday: "short",
              day: "numeric",
              month: "short",
              // Far enough away that the same date could mean another year.
              ...(Math.abs(days) > 300 && { year: "numeric" }),
            });
  const time = at.toLocaleTimeString("en-US", { hour: "numeric", minute: "2-digit" });
  return [`${day} ${time}`, every].filter(Boolean).join(" · ");
}

/** "Tea", or "10 min timer" for one that was given no name. */
export function timerName(timer: Pick<ReminderView, "text" | "lengthMs">): string {
  if (timer.text !== "Timer" || timer.lengthMs <= 0) return timer.text;
  const [h, m, s] = [Math.floor(timer.lengthMs / 3_600_000), Math.floor(timer.lengthMs / 60_000) % 60, Math.round(timer.lengthMs / 1000) % 60];
  const parts = [h && `${h} h`, m && `${m} min`, s && `${s} s`].filter(Boolean);
  return `${parts.join(" ")} timer`;
}

/** What is left on a timer: "4:05", "1:02:09". */
export function countdown(ms: number): string {
  const total = Math.max(0, Math.ceil(ms / 1000));
  const two = (n: number): string => String(n).padStart(2, "0");
  const [h, m, s] = [Math.floor(total / 3600), Math.floor(total / 60) % 60, total % 60];
  return h > 0 ? `${h}:${two(m)}:${two(s)}` : `${m}:${two(s)}`;
}

/** A time as the "when" box holds it: local, to the minute. */
export function boxTime(at: Date): string {
  const two = (n: number): string => String(n).padStart(2, "0");
  return `${at.getFullYear()}-${two(at.getMonth() + 1)}-${two(at.getDate())}T${two(at.getHours())}:${two(at.getMinutes())}`;
}

/** A starting value for the "when" box: the next round five minutes, at least ten minutes away, in local time. */
export function dueSoon(now: Date): string {
  const at = new Date(now.getTime() + 10 * 60_000);
  at.setMinutes(Math.ceil(at.getMinutes() / 5) * 5, 0, 0);
  return boxTime(at);
}
