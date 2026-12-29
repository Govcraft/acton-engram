use crate::fade_reason::FadeReason;
use crate::types::{Activity, EngramId, Probability, Strength, TraceId};

/// Something that happened to a memory.
///
/// The changes from every call, in order, are the full history of a memory.
/// They hold IDs, moments and strengths, but never text, so a history doesn't
/// keep what the memory forgot.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Change {
    /// An engram formed, with every trace in it associated with every other.
    Formed {
        /// The new engram.
        id: EngramId,
        /// How many details it has. They are numbered from 1, because the gist
        /// is 0.
        details: u16,
    },
    /// Credit made a trace stronger.
    Strengthened {
        /// The trace.
        trace: TraceId,
        /// Its strength just before.
        before: Strength,
        /// Its strength just after.
        after: Strength,
        /// The activity at which it will now be too faint, if it earns nothing
        /// more.
        faint_at: Activity,
    },
    /// A missed chance made a trace weaker.
    Weakened {
        /// The trace.
        trace: TraceId,
        /// Its strength just before.
        before: Strength,
        /// Its strength just after.
        after: Strength,
        /// The activity at which it will now be too faint, if nothing else
        /// happens to it. It can be the activity of the call itself.
        faint_at: Activity,
    },
    /// A trace came to matter more, or less, in a situation.
    SituationWeighed {
        /// The trace.
        trace: TraceId,
        /// The weight just before, which is 0 if the situation is new.
        before: Probability,
        /// The weight just after, which is 0 if the situation was removed.
        after: Probability,
    },
    /// Two traces that were used together became associated.
    Associated {
        /// The two traces, in the order of their IDs.
        between: (TraceId, TraceId),
        /// How strongly.
        strength: Strength,
        /// The activity at which the association will be too faint, if it earns
        /// nothing more.
        faint_at: Activity,
    },
    /// Two associated traces were used together again.
    Reassociated {
        /// The two traces, in the order of their IDs.
        between: (TraceId, TraceId),
        /// How strongly they were associated just before.
        before: Strength,
        /// How strongly they are just after.
        after: Strength,
        /// The activity at which the association will now be too faint, if it
        /// earns nothing more.
        faint_at: Activity,
    },
    /// Two traces are no longer associated.
    Dissociated {
        /// The two traces, in the order of their IDs.
        between: (TraceId, TraceId),
        /// The activity at which the association became too faint.
        at: Activity,
    },
    /// A detail lost its words. Its cues stay for as long as its engram does,
    /// so it can still wake the rest.
    Silenced {
        /// The detail.
        trace: TraceId,
        /// Why, and since when, which can be before the call that reported it.
        reason: FadeReason,
    },
    /// The last trace of an engram faded, so all of it is gone.
    Ended {
        /// The engram.
        id: EngramId,
    },
    /// A newer engram replaced one that was still alive.
    Superseded {
        /// The engram that is gone.
        old: EngramId,
        /// The engram that replaced it.
        by: EngramId,
    },
    /// The caller removed an engram.
    Forgotten {
        /// The engram.
        id: EngramId,
    },
}
