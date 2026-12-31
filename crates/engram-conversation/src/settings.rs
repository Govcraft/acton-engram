use acton_engram::{
    Activity, CreditTotal, Curve, EmbeddingLength, FadeSettings, Hops, InvalidRules, Matching,
    Probability, Rivals, Rules, Strength, TokenCount, WakeSettings,
};

use crate::listener::Listener;

/// How many times over the room is filled before a detail that nothing used
/// fades by itself. Room then runs out first, and decides what goes.
const FADING: f64 = 16.0;

/// Unwraps a setting that is written in this file. A wrong one doesn't compile.
macro_rules! setting {
    ($made:expr) => {
        const {
            match $made {
                Ok(value) => value,
                Err(_) => panic!("a setting in this file is out of range"),
            }
        }
    };
}

/// The rules that the experiments used, for embeddings of this length.
///
/// `room` is how many tokens the memory may hold: pass the same number to
/// [`Memory::make_room`](acton_engram::Memory::make_room) after every message.
/// Activity has to count the tokens of what is said.
///
/// How likely a match is to be the right one depends on the embedding model.
/// These numbers were fitted to
/// [Harrier](https://huggingface.co/microsoft/harrier-oss-v1-0.6b), on English
/// conversations. For another model they are only a place to start.
///
/// # Errors
///
/// Returns [`InvalidRules`] if `room` is 0, because then everything would fade at
/// once.
pub fn tested_rules(model: EmbeddingLength, room: TokenCount) -> Result<Rules, InvalidRules> {
    let traces = FadeSettings {
        fade_activity: Activity::new(f64::from(room.as_u32()) * FADING).unwrap_or(Activity::MAX),
        curve: Curve::EXPONENTIAL,
        formed: Strength::ONE,
        floor: setting!(Strength::new(0.05)),
        boost: setting!(Strength::new(0.5)),
        boost_halves_at: setting!(CreditTotal::new(5.0)),
        ceiling: setting!(Strength::new(1.5)),
    };
    let associations = FadeSettings {
        fade_activity: Activity::MAX,
        formed: setting!(Strength::new(0.5)),
        ceiling: Strength::ONE,
        ..traces
    };
    let meaning = Matching {
        slope: 1.106,
        middle: 4.184,
        rivals: Rivals {
            most: 50,
            usual: 0.51,
            usual_spread: 0.0255,
        },
    };
    let waking = WakeSettings {
        traces: meaning,
        situations: Matching {
            slope: 0.607,
            middle: 9.163,
            ..meaning
        },
        learned_from_use: setting!(Probability::new(0.3)),
        hops: setting!(Hops::new(1)),
        passed_on: setting!(Probability::new(0.75)),
        ease: 0.0,
        thrift: 0.0,
        least_probability: setting!(Probability::new(0.001)),
        missed_chance: Activity::NONE,
        embedding_length: Listener::length(model),
    };
    Rules::new(traces, associations, waking)
}
