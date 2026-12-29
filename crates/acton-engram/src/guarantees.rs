//! Uses that must not compile, each beside the closest use that must.
//!
//! These are only built as documentation tests. Each block that has to fail
//! names the compiler error it fails with, which the compiler checks when CI
//! runs these tests with `RUSTC_BOOTSTRAP=1`. The block that compiles shows
//! that the setup around it isn't what fails.
//!
//! # An engram associates at least two traces
//!
//! ```
//! # use acton_engram::*;
//! fn pattern(gist: NewTrace, detail: NewTrace) -> NewEngram {
//!     NewEngram::new(gist, detail)
//! }
//! ```
//! ```compile_fail,E0061
//! # use acton_engram::*;
//! fn pattern(gist: NewTrace, detail: NewTrace) -> NewEngram {
//!     NewEngram::new(gist)
//! }
//! ```
//!
//! # A gist can't have an end date
//!
//! ```
//! # use acton_engram::*;
//! fn pattern(gist: NewTrace, detail: NewTrace, friday: Time) -> NewEngram {
//!     NewEngram::new(gist, detail.until(friday))
//! }
//! ```
//! ```compile_fail,E0308
//! # use acton_engram::*;
//! fn pattern(gist: NewTrace, detail: NewTrace, friday: Time) -> NewEngram {
//!     NewEngram::new(gist.until(friday), detail)
//! }
//! ```
//!
//! # What woke is settled at most once
//!
//! ```
//! # use acton_engram::*;
//! fn settle(memory: &mut Memory, now: Now, woken: Woken) {
//!     let _ = memory.settle(now, woken);
//! }
//! ```
//! ```compile_fail,E0382
//! # use acton_engram::*;
//! fn settle(memory: &mut Memory, now: Now, woken: Woken) {
//!     let _ = memory.settle(now, woken);
//!     let _ = memory.settle(now, woken);
//! }
//! ```
//! ```compile_fail,E0599
//! # use acton_engram::*;
//! fn settle(memory: &mut Memory, now: Now, woken: Woken) {
//!     let _ = memory.settle(now, woken.clone());
//! }
//! ```
//!
//! # Only what woke can be credited
//!
//! ```
//! # use acton_engram::*;
//! fn credit(woken: &mut Woken) {
//!     for trace in woken.traces_mut() {
//!         trace.judge(Verdict::Used(Credit::FULL));
//!     }
//! }
//! ```
//! ```compile_fail,E0599
//! # use acton_engram::*;
//! fn credit(memory: &mut Memory, now: Now, trace: TraceId) {
//!     memory.strengthen(now, trace, Credit::FULL);
//! }
//! ```
//! ```compile_fail,E0451
//! # use acton_engram::*;
//! fn woken(memory: MemoryId, cue: Embedding) -> Woken {
//!     Woken { memory, cue, engrams: Vec::new(), tokens: TokenCount::ZERO }
//! }
//! ```
//!
//! # What is dormant can't be read
//!
//! ```
//! # use acton_engram::*;
//! fn look(woken: &Woken) -> Option<&MemoryText> {
//!     woken.traces().next().map(WokenTrace::text)
//! }
//! ```
//! ```compile_fail,E0599
//! # use acton_engram::*;
//! fn look(memory: &Memory) -> Option<&MemoryText> {
//!     memory.traces().next().map(|trace| trace.text())
//! }
//! ```
//! ```compile_fail,E0616
//! # use acton_engram::*;
//! fn look(memory: &Memory) {
//!     let _ = &memory.store;
//! }
//! ```
//!
//! # A memory has one owner, who can be on any thread
//!
//! ```
//! # use acton_engram::*;
//! fn movable<T: Send + Sync + 'static>() {}
//! movable::<Memory>();
//! movable::<Woken>();
//! movable::<Settled>();
//! movable::<Unsettled>();
//! ```
//! ```compile_fail,E0308
//! # use acton_engram::*;
//! // Without `Clone`, this only copies the reference.
//! fn copy(memory: &Memory) -> Memory {
//!     memory.clone()
//! }
//! ```
