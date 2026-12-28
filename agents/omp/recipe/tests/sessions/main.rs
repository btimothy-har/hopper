//! Real omp in a terminal. Its model is a stand-in, so it costs nothing.
//!
//! Skipped where omp is not installed. `HOPPER_REQUIRE_OMP=1` makes that a failure instead.

mod guard;
mod own;
mod server;
mod support;

/// The contract that every engine is held to.
mod contract {
    hopper_fake_engine::contract_tests!(crate::support::omp);
}
