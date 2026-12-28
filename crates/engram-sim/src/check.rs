use std::time::Duration;

use crate::failure::Failure;
use crate::run::{Run, play};
use crate::script::Script;
use crate::shadow;
use crate::tally::Tally;

/// Plays one seed several ways and checks that the memory kept its rules.
///
/// 1. Playing the seed twice gives the same run, including every ID.
/// 2. Fading every hour gives the same changes, the same waking and the same
///    survivors as fading only when a message arrives.
/// 3. Saving the memory and loading it again after every call changes nothing.
/// 4. Both runs agree with [`shadow`], the second model of waking and fading.
///
/// # Errors
///
/// Returns [`Failure`] saying which rule was broken.
pub fn check_seed(seed: u64, script: &Script) -> Result<Tally, Failure> {
    let quiet = play(seed, script)?;
    if play(seed, script)? != quiet {
        return Err(Failure::NotRepeatable);
    }
    if play(seed, &script.clone().with_reloads())? != quiet {
        return Err(Failure::ReloadMattered);
    }
    let hourly = script.clone().with_heartbeat(Duration::from_hours(1));
    let ticking = play(seed, &hourly)?;
    if !same_outcome(&quiet, &ticking) {
        return Err(Failure::HeartbeatMattered);
    }
    shadow::verify(script, &quiet)?;
    shadow::verify(&hourly, &ticking)?;
    Ok(Tally::of(&quiet))
}

fn same_outcome(a: &Run, b: &Run) -> bool {
    a.changes().eq(b.changes()) && a.wakings().eq(b.wakings()) && a.alive == b.alive
}
