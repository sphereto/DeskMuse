//! Standing behind a window and looking out from one of its sides: where that is possible, and how she gets there and
//! back. Like `surfaces`, this knows rectangles only.

use crate::surfaces::{WindowRect, subtract};
use crate::{Brain, Directive, Doing, Event, LANDED_PX, Side, spoken};
use serde::{Deserialize, Serialize};

/// One side of a window that she can look out from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hideout {
    pub id: u64,
    pub side: Side,
    /// Where that side is.
    pub x: f64,
    /// Height of the window's top edge above the floor line.
    pub top: f64,
    /// Heights above the floor at which the space beside the window is free, as `[low, high]` pairs.
    pub open: Vec<[f64; 2]>,
    /// What covers her there: the window itself and every window in front of it, as `[left, top, right, bottom]` in
    /// Stage pixels.
    pub covers: Vec<[f64; 4]>,
}

impl Hideout {
    /// Can her head show at this height?
    pub fn holds(&self, head: f64) -> bool {
        self.open
            .iter()
            .any(|[low, high]| head >= low + HEAD_MARGIN_PX && head <= high - HEAD_MARGIN_PX)
    }
}

/// -1 when she looks out to the left, 1 to the right.
fn outward(side: Side) -> f64 {
    match side {
        Side::Left => -1.0,
        Side::Right => 1.0,
    }
}

/// Windows smaller than this cannot hide her.
const MIN_WIDTH_PX: f64 = 200.0;
const MIN_HEIGHT_PX: f64 = 160.0;
/// This much of the screen beside the window has to be there for her head.
const BESIDE_PX: f64 = 60.0;
/// Her head stays this far from the ends of a free stretch.
pub const HEAD_MARGIN_PX: f64 = 40.0;
/// How long she waits to be found.
const SEEK_MS: u64 = 100_000;

/// Every side she could look out from. `windows` runs from the front-most window to the back-most.
pub fn hideouts(
    windows: &[WindowRect],
    stage_width: f64,
    stage_height: f64,
    floor_margin: f64,
) -> Vec<Hideout> {
    let floor_line = stage_height - floor_margin;
    let mut result = Vec::new();
    for (index, window) in windows.iter().enumerate() {
        if !window.has_title_bar
            || window.right - window.left < MIN_WIDTH_PX
            || window.bottom - window.top < MIN_HEIGHT_PX
        {
            continue;
        }
        for (side, x) in [(Side::Left, window.left), (Side::Right, window.right)] {
            let beside = x + outward(side) * BESIDE_PX / 2.0;
            if beside - BESIDE_PX / 2.0 < 0.0 || beside + BESIDE_PX / 2.0 > stage_width {
                continue;
            }
            // Screen heights next to the window, without what the windows in front of it cover.
            let mut free = vec![[window.top.max(0.0), window.bottom.min(stage_height)]];
            for front in &windows[..index] {
                if front.left < beside && beside < front.right {
                    free = free
                        .into_iter()
                        .flat_map(|piece| subtract(piece, [front.top, front.bottom]))
                        .collect();
                }
            }
            let mut open: Vec<[f64; 2]> = free
                .into_iter()
                .map(|[top, bottom]| [floor_line - bottom, floor_line - top])
                .filter(|[low, high]| high - low >= 2.0 * HEAD_MARGIN_PX)
                .collect();
            open.reverse();
            if open.is_empty() {
                continue;
            }
            let covers = windows[..=index]
                .iter()
                .rev()
                .map(|w| [w.left, w.top, w.right, w.bottom])
                .collect();
            result.push(Hideout {
                id: window.id,
                side,
                x,
                top: floor_line - window.top,
                open,
                covers,
            });
        }
    }
    result
}

impl Brain {
    /// The user let go of her at a window's side: she stays behind it. `head` is how far her head is above her feet.
    /// `None` if she cannot be there (any more), and then this was an ordinary drop.
    pub fn tuck(
        &mut self,
        now_ms: u64,
        window_id: u64,
        side: Side,
        y: f64,
        head: f64,
    ) -> Option<Event> {
        self.advance_to(now_ms);
        let at = self
            .hideouts
            .iter()
            .find(|h| h.id == window_id && h.side == side && h.holds(y + head))?
            .clone();
        Some(self.stay_behind(now_ms, &at, y, head, false))
    }

    /// Is there a window she could go behind?
    pub fn can_hide(&self, head: f64) -> bool {
        self.hideouts.iter().any(|h| feet_range(h, head).is_some())
    }

    /// She goes behind a window by herself: the nearest one, or, to be looked for, any. `None` if there is none.
    pub fn hide_behind(&mut self, now_ms: u64, head: f64, seek: bool) -> Option<Event> {
        self.advance_to(now_ms);
        let x = self.position_at(now_ms);
        let usable: Vec<_> = self
            .hideouts
            .iter()
            .filter_map(|h| Some((h, feet_range(h, head)?)))
            .collect();
        let (at, [low, high]) = if seek {
            let pick = self.rng.range(0.0, usable.len() as f64) as usize;
            usable.get(pick)?
        } else {
            usable
                .iter()
                .min_by(|(a, _), (b, _)| (a.x - x).abs().total_cmp(&(b.x - x).abs()))?
        };
        let (at, low, high) = ((*at).clone(), *low, *high);
        let y = if seek {
            self.rng.range(low, high)
        } else {
            self.height().clamp(low, high)
        };
        Some(self.stay_behind(now_ms, &at, y, head, seek))
    }

    fn stay_behind(&mut self, now_ms: u64, at: &Hideout, y: f64, head: f64, seek: bool) -> Event {
        let directive = Directive::Behind {
            window_id: at.id,
            side: at.side,
            x: at.x,
            y,
            below_top: at.top - y,
            head,
            seek,
        };
        let ends_ms = if seek { now_ms + SEEK_MS } else { u64::MAX };
        self.set_current(Doing::Behind, now_ms, ends_ms, directive)
    }

    pub fn is_behind(&self) -> bool {
        self.current.doing == Doing::Behind
    }

    /// She is waiting to be found.
    pub fn is_seeking(&self) -> bool {
        matches!(self.current.directive, Directive::Behind { seek: true, .. })
    }

    /// Out from behind the window, to just beside it. Also out from the side of the screen. `None` if not hiding.
    pub fn come_out(&mut self, now_ms: u64) -> Option<Event> {
        self.advance_to(now_ms);
        if self.is_behind() {
            return Some(self.step_out(now_ms));
        }
        matches!(self.current.directive, Directive::Hide { .. })
            .then(|| self.poke(now_ms))
            .flatten()
    }

    /// Where she stands: along the floor, and above it.
    pub fn spot(&self) -> (f64, f64) {
        (self.position_at(self.now_ms()), self.height())
    }

    /// Gives something she does a line to say with it.
    pub fn saying(&mut self, mut event: Event, text: &str) -> Event {
        self.last_said_ms = Some(event.at_ms);
        event.say = Some(spoken(
            text,
            (4000 + 60 * text.chars().count() as u64).min(8000),
        ));
        event
    }

    /// Back to where she was before she went behind a window of her own accord.
    pub fn return_to(&mut self, now_ms: u64, x: f64, y: f64) -> Event {
        self.advance_to(now_ms);
        self.place(now_ms, x, x, y)
    }

    pub(crate) fn step_out(&mut self, now_ms: u64) -> Event {
        let Directive::Behind {
            side, x, y, head, ..
        } = self.current.directive
        else {
            let x = self.position_at(now_ms);
            return self.choose_next(now_ms, x);
        };
        // Clear of the window by half her width.
        let to_x = (x + outward(side) * head * 0.3).clamp(self.floor.min_x, self.floor.max_x);
        let y = y.max(0.0);
        if self.has_gravity() && y > LANDED_PX {
            return self.fall(now_ms, to_x, y);
        }
        if self.life {
            return self.choose_next(now_ms, to_x);
        }
        self.place(now_ms, x, to_x, y)
    }

    /// The host reports where the windows' sides are now. Behind one, she goes with it. If it is gone, or something
    /// covers the place where she looks out, she steps out to where she can be seen.
    pub fn set_hideouts(&mut self, now_ms: u64, hideouts: Vec<Hideout>) -> Vec<Event> {
        let mut events = self.advance_to(now_ms);
        self.hideouts = hideouts;
        if let Directive::Behind {
            window_id,
            side,
            x,
            y,
            below_top,
            head,
            ..
        } = &mut self.current.directive
        {
            let at = self
                .hideouts
                .iter()
                .find(|h| h.id == *window_id && h.side == *side)
                .filter(|h| h.holds(h.top - *below_top + *head));
            match at {
                Some(at) => {
                    *x = at.x;
                    *y = at.top - *below_top;
                }
                None => events.push(self.step_out(now_ms)),
            }
        }
        events
    }
}

/// How high her feet can be with her head showing. Her feet stay hidden too where the window is tall enough, and on
/// the floor or above it where there is room.
fn feet_range(at: &Hideout, head: f64) -> Option<[f64; 2]> {
    let [low, high] = at
        .open
        .iter()
        .max_by(|a, b| (a[1] - a[0]).total_cmp(&(b[1] - b[0])))?;
    let bottom = at.open.iter().map(|o| o[0]).fold(f64::INFINITY, f64::min);
    let highest = high - HEAD_MARGIN_PX - head;
    let lowest = (low + HEAD_MARGIN_PX - head).max(bottom.max(0.0));
    Some([lowest.min(highest), highest])
}
