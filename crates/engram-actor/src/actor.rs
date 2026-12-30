use std::fmt::Debug;
use std::sync::{Arc, Mutex, PoisonError};

use acton_reactive::prelude::*;

use crate::error::Refused;
use crate::home::Home;
use crate::keeper::Keeper;

/// The actor that owns one memory.
///
/// It takes one message at a time, in the order in which they arrive, and
/// finishes each before the next. The memory is read from its journal when the
/// first message comes.
#[derive(Debug, Default)]
pub struct MemoryActor {
    keeper: Slot,
}

/// Where the memory is between two messages.
///
/// The work runs on Acton's threads for blocking work, and what it needs has to
/// go there and come back. Only one message is handled at a time, so nothing ever
/// waits for this lock.
///
/// It is empty until the first message, and again after a panic or a problem
/// with the journal. What was in working memory can't be trusted then, so the
/// next message reads the journal again.
type Slot = Arc<Mutex<Option<Keeper>>>;

impl MemoryActor {
    /// Returns what sets up an actor for the memory at `home`.
    ///
    /// Pass it to a supervisor, which can use it again for every restart, or call
    /// it on a new actor yourself.
    pub fn blueprint(home: Home) -> impl Fn(&mut ManagedActor<Idle, Self>) + Send + Sync + 'static {
        move |actor| {
            on(actor, &home, Keeper::wake);
            on(actor, &home, Keeper::settle);
            on(actor, &home, Keeper::form);
            on(actor, &home, Keeper::weigh_situation);
            on(actor, &home, Keeper::forget);
            on(actor, &home, Keeper::make_room);
            on(actor, &home, Keeper::advance);
            // A supervisor starts the next actor after this, and that one needs
            // the journal to be closed.
            actor.after_stop(|actor| {
                drop(take(&actor.model.keeper));
                Reply::ready()
            });
        }
    }
}

/// Answers every message of one kind with what `work` returns.
fn on<M, T>(
    actor: &mut ManagedActor<Idle, MemoryActor>,
    home: &Home,
    work: fn(&mut Keeper, &M) -> Result<T, Refused>,
) where
    M: Request<Response = Result<T, Refused>> + Clone,
    T: Clone + Debug + Send + Sync + 'static,
{
    let home = home.clone();
    // Even a message that only reads is handled as one that writes, because the
    // order of the journal has to be the order of what happened.
    actor.mutate_on::<M>(move |actor, context| {
        let reply = context.reply_envelope();
        let message = context.message().clone();
        let (slot, home) = (Arc::clone(&actor.model.keeper), home.clone());
        Reply::pending(async move {
            let done =
                runtime::task::spawn_blocking(move || handle(&slot, home, &message, work)).await;
            reply.send(done.unwrap_or(Err(Refused::Crashed))).await;
        })
    });
}

fn handle<M, T>(
    slot: &Mutex<Option<Keeper>>,
    home: Home,
    message: &M,
    work: fn(&mut Keeper, &M) -> Result<T, Refused>,
) -> Result<T, Refused> {
    let mut keeper = match take(slot) {
        Some(keeper) => keeper,
        None => Keeper::open(home)?,
    };
    let answer = work(&mut keeper, message);
    if !matches!(answer, Err(Refused::Journal(_))) {
        *slot.lock().unwrap_or_else(PoisonError::into_inner) = Some(keeper);
    }
    answer
}

fn take(slot: &Mutex<Option<Keeper>>) -> Option<Keeper> {
    slot.lock().unwrap_or_else(PoisonError::into_inner).take()
}
