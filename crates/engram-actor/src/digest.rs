use std::fmt;

use acton_engram::{Activity, Change, FadeReason, Strength};

use crate::error::Refused;
use crate::replies::{Awake, Changes};

/// A short number that stands for the results of every call so far.
///
/// It uses the FNV-1a hash of IDs and of the exact bits of numbers. It finds
/// accidents, not forgeries. Words are left out, so that they can be removed
/// from a journal later.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Digest(u64);

impl Digest {
    pub const START: Self = Self(0xcbf2_9ce4_8422_2325);

    pub const fn from_u64(value: u64) -> Self {
        Self(value)
    }

    pub const fn as_u64(self) -> u64 {
        self.0
    }

    pub fn add_awake(&mut self, result: &Result<Awake, Refused>) {
        let Ok(awake) = result else {
            return self.text("refused");
        };
        self.text("woke");
        for engram in &awake.engrams {
            self.number(engram.silent.into());
            self.number(engram.left_out.into());
        }
        for trace in awake.traces() {
            self.text(&trace.id);
            self.number(trace.probability.as_f64().to_bits());
            self.number(trace.strength.as_f64().to_bits());
        }
    }

    pub fn add_changes(&mut self, result: Result<&Changes, &Refused>) {
        match result {
            Ok(changes) => {
                self.text("changed");
                for change in changes {
                    self.change(change);
                }
            }
            Err(_) => self.text("refused"),
        }
    }

    fn change(&mut self, change: &Change) {
        match change {
            Change::Formed { id, details } => {
                self.text("formed");
                self.text(id);
                self.number((*details).into());
            }
            Change::Strengthened {
                trace,
                before,
                after,
                faint_at,
            } => {
                self.text("strengthened");
                self.text(trace);
                self.moved(*before, *after, *faint_at);
            }
            Change::Weakened {
                trace,
                before,
                after,
                faint_at,
            } => {
                self.text("weakened");
                self.text(trace);
                self.moved(*before, *after, *faint_at);
            }
            Change::SituationWeighed {
                trace,
                before,
                after,
            } => {
                self.text("situation weighed");
                self.text(trace);
                self.number(before.as_f64().to_bits());
                self.number(after.as_f64().to_bits());
            }
            Change::Associated {
                between: (a, b),
                strength,
                faint_at,
            } => {
                self.text("associated");
                self.text(a);
                self.text(b);
                self.moved(Strength::NONE, *strength, *faint_at);
            }
            Change::Reassociated {
                between: (a, b),
                before,
                after,
                faint_at,
            } => {
                self.text("reassociated");
                self.text(a);
                self.text(b);
                self.moved(*before, *after, *faint_at);
            }
            Change::Dissociated {
                between: (a, b),
                at,
            } => {
                self.text("dissociated");
                self.text(a);
                self.text(b);
                self.number(at.as_f64().to_bits());
            }
            Change::Silenced { trace, reason } => {
                self.text("silenced");
                self.text(trace);
                self.reason(reason);
            }
            Change::Ended { id } => {
                self.text("ended");
                self.text(id);
            }
            Change::Superseded { old, by } => {
                self.text("superseded");
                self.text(old);
                self.text(by);
            }
            Change::Forgotten { id } => {
                self.text("forgotten");
                self.text(id);
            }
            // A kind of change that is newer than this crate.
            other => self.text(format_args!("{other:?}")),
        }
    }

    fn moved(&mut self, before: Strength, after: Strength, faint_at: Activity) {
        for value in [before.as_f64(), after.as_f64(), faint_at.as_f64()] {
            self.number(value.to_bits());
        }
    }

    fn reason(&mut self, reason: &FadeReason) {
        match reason {
            FadeReason::EndDate { at } => {
                self.text("end date");
                self.number(at.as_unix_millis());
            }
            FadeReason::TooFaint { at } => {
                self.text("too faint");
                self.number(at.as_f64().to_bits());
            }
            FadeReason::NoRoom { at } => {
                self.text("no room");
                self.number(at.as_f64().to_bits());
            }
            other => self.text(format_args!("{other:?}")),
        }
    }

    fn text(&mut self, text: impl fmt::Display) {
        for byte in text.to_string().bytes() {
            self.byte(byte);
        }
        self.byte(0);
    }

    fn number(&mut self, number: u64) {
        for byte in number.to_le_bytes() {
            self.byte(byte);
        }
    }

    const fn byte(&mut self, byte: u8) {
        self.0 = (self.0 ^ byte as u64).wrapping_mul(0x0100_0000_01b3);
    }
}
