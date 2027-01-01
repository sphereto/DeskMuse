//! Sitting on a window's top edge: getting there, going with the window, and what happens when the seat is gone.

use crate::{Brain, Directive, Doing, Event, LANDED_PX, Perch, SeatedReaction};

/// When something covers her seat she moves over by up to this much.
const SCOOT_PX: f64 = 120.0;
/// A seat has to be gone for this long before she gets up: windows come and go while the user switches between them.
const SEAT_GONE_MS: u64 = 600;
/// The window's own buttons are in this much of its right end. Choosing for herself, she leaves them free.
const BUTTONS_PX: f64 = 170.0;

/// The seat she had to get up from. If it is there again and she has not been moved, she sits down again.
#[derive(Debug, Clone)]
pub(crate) struct LostSeat {
    window_id: u64,
    rel_x: f64,
    stand: f64,
    /// Where she has stood since.
    x: f64,
    y: f64,
}

impl Brain {
    /// The user let go of her on a window's top edge. `stand` is how far below the edge her feet are when she gets up
    /// without moving her hips. `None` if she cannot sit there (any more), and then this was an ordinary drop.
    pub fn sit_on(&mut self, now_ms: u64, window_id: u64, x: f64, stand: f64) -> Option<Event> {
        self.advance_to(now_ms);
        let at = self
            .perches
            .iter()
            .find(|p| p.id == window_id && p.holds(x))?
            .clone();
        Some(self.sit(now_ms, &at, x, stand, None))
    }

    pub fn can_sit(&self) -> bool {
        self.perches.iter().any(|p| own_choice(p, 0.0).is_some())
    }

    /// She sits down on the front-most window that has room. `None` if there is none, or she sits already.
    pub fn sit_down(&mut self, now_ms: u64, stand: f64) -> Option<Event> {
        self.advance_to(now_ms);
        if self.is_sitting() {
            return None;
        }
        let spot = self.spot();
        let (at, x) = self
            .perches
            .iter()
            .find_map(|p| Some((p.clone(), own_choice(p, spot.0)?)))?;
        self.stood = Some(spot);
        Some(self.sit(now_ms, &at, x, stand, None))
    }

    /// Back to where she was before she sat down. `None` if she is not sitting on a window.
    pub fn get_down(&mut self, now_ms: u64) -> Option<Event> {
        self.advance_to(now_ms);
        if !self.is_sitting() {
            return None;
        }
        let here = self.position_at(now_ms);
        let (x, y) = self.stood.take().unwrap_or((here, 0.0));
        let x = x.clamp(self.floor.min_x, self.floor.max_x);
        if self.life {
            return Some(self.choose_next(now_ms, x));
        }
        let y = if self.gravity { 0.0 } else { y };
        Some(self.place(now_ms, x, x, y))
    }

    pub fn is_sitting(&self) -> bool {
        self.current.doing == Doing::Perched
    }

    pub(crate) fn sit(
        &mut self,
        now_ms: u64,
        at: &Perch,
        x: f64,
        stand: f64,
        react: Option<SeatedReaction>,
    ) -> Event {
        self.lost_seat = None;
        let directive = Directive::Perch {
            window_id: at.id,
            rel_x: x - at.left,
            x,
            y: at.y,
            stand,
            react,
        };
        self.set_current(Doing::Perched, now_ms, u64::MAX, directive)
    }

    /// The windows have moved. She rides along (the Stage follows the window by itself), moves over, or loses her seat.
    pub(crate) fn ride(&mut self, now_ms: u64) -> Option<Event> {
        let Directive::Perch {
            window_id,
            rel_x,
            x,
            y,
            ..
        } = &mut self.current.directive
        else {
            return self.sit_again(now_ms);
        };
        let seat = self
            .perches
            .iter()
            .find(|p| p.id == *window_id)
            .and_then(|p| Some((p, near(p, p.left + *rel_x)?)));
        if let Some((p, seat_x)) = seat {
            let moved = (seat_x - p.left - *rel_x).abs() > 0.5;
            (*rel_x, *x, *y) = (seat_x - p.left, seat_x, p.y);
            self.current.ends_ms = u64::MAX;
            return moved.then(|| Event {
                at_ms: now_ms,
                activity: self.activity_id().to_string(),
                directive: self.current.directive.clone(),
                say: None,
            });
        }
        let (x, y) = (*x, *y);
        if self.has_gravity() {
            return Some(self.fall(now_ms, x, y));
        }
        self.current.ends_ms = self.current.ends_ms.min(now_ms + SEAT_GONE_MS);
        None
    }

    /// Her seat has been gone for a while: she gets up on the spot.
    pub(crate) fn lose_seat(&mut self, now_ms: u64) -> Event {
        let Directive::Perch {
            window_id,
            rel_x,
            x,
            y,
            stand,
            ..
        } = self.current.directive
        else {
            let x = self.position_at(now_ms);
            return self.choose_next(now_ms, x);
        };
        if self.has_gravity() {
            return self.fall(now_ms, x, y);
        }
        let y = (y - stand).max(0.0);
        self.lost_seat = Some(LostSeat {
            window_id,
            rel_x,
            stand,
            x,
            y,
        });
        self.place(now_ms, x, x, y)
    }

    fn sit_again(&mut self, now_ms: u64) -> Option<Event> {
        let lost = self.lost_seat.as_ref()?;
        let (x, y, react) = match &self.current.directive {
            Directive::Float { x, y, .. } => (*x, *y, None),
            Directive::React {
                x,
                y,
                kind,
                start_ms,
                duration_ms,
            } => {
                let react = SeatedReaction {
                    kind: kind.clone(),
                    start_ms: *start_ms,
                    duration_ms: *duration_ms,
                };
                (*x, *y, Some(react))
            }
            _ => return None,
        };
        if (x - lost.x).abs() > LANDED_PX || (y - lost.y).abs() > LANDED_PX {
            return None;
        }
        let at = self.perches.iter().find(|p| p.id == lost.window_id)?;
        let x = near(at, at.left + lost.rel_x)?;
        let (at, stand) = (at.clone(), lost.stand);
        Some(self.sit(now_ms, &at, x, stand, react))
    }

    /// A reaction that does not make her get up. `None` if she is not sitting on a window.
    pub(crate) fn react_seated(
        &mut self,
        now_ms: u64,
        kind: &str,
        duration_ms: u64,
    ) -> Option<Event> {
        let Directive::Perch { react, .. } = &mut self.current.directive else {
            return None;
        };
        *react = Some(SeatedReaction {
            kind: kind.to_string(),
            start_ms: now_ms,
            duration_ms,
        });
        Some(Event {
            at_ms: now_ms,
            activity: self.activity_id().to_string(),
            directive: self.current.directive.clone(),
            say: None,
        })
    }
}

/// The place on the edge nearest to `x` that is free, if it is not too far to move over to.
fn near(at: &Perch, x: f64) -> Option<f64> {
    at.seats()
        .map(|[low, high]| x.clamp(low, high))
        .min_by(|a, b| (a - x).abs().total_cmp(&(b - x).abs()))
        .filter(|seat| (seat - x).abs() <= SCOOT_PX)
}

/// Where she would sit of her own choice: nearest to `x`, off the window's buttons if there is room.
fn own_choice(at: &Perch, x: f64) -> Option<f64> {
    at.seats()
        .map(|[low, high]| x.clamp(low, high.min(at.right - BUTTONS_PX).max(low)))
        .min_by(|a, b| (a - x).abs().total_cmp(&(b - x).abs()))
}
