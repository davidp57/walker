//! Walker's domain rules (pure) and storage (SQLite), independent of any user interface.
//!
//! The pure modules mirror the server's service layer (`src/walker/services/`) and the SPA's
//! domain helpers (`frontend/src/lib/`). Both versions are held to the same data files under
//! `tests/fixtures/domain_cases/` (see `tests/domain_cases.rs`).

pub mod enter_order;
pub mod http;
pub mod likely;
pub mod overlaps;
pub mod palette;
pub mod period;
pub mod planner;
pub mod recurrence;
pub mod rounding;
pub mod search;
pub mod states;
pub mod store;
pub mod time;
pub mod timer;

pub use chrono;
