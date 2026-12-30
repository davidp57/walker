//! User-defined task states with positional roles (BIZ-056, ADR-0011).
//!
//! The first state is the initial one, the last is the terminal one, the second is the
//! start-timer nudge target. Ids are opaque and never derived from the label.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Fewest states allowed, so the initial and terminal roles stay distinct.
pub const MIN_STATES: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskState {
    pub id: String,
    pub label: String,
}

impl TaskState {
    fn new(id: &str, label: &str) -> Self {
        Self { id: id.into(), label: label.into() }
    }
}

/// The five historical defaults.
pub fn default_states() -> Vec<TaskState> {
    vec![
        TaskState::new("todo", "To-do"),
        TaskState::new("in_progress", "In progress"),
        TaskState::new("waiting", "Waiting"),
        TaskState::new("test", "Test"),
        TaskState::new("done", "Done"),
    ]
}

/// Keep the well-formed, non-duplicate `{id, label}` entries of a stored value; fall back to the
/// defaults when fewer than [`MIN_STATES`] remain.
pub fn resolve_states(stored: &Value) -> Vec<TaskState> {
    let mut out: Vec<TaskState> = Vec::new();
    if let Value::Array(items) = stored {
        for item in items {
            let (Some(id), Some(label)) =
                (item.get("id").and_then(Value::as_str), item.get("label").and_then(Value::as_str))
            else {
                continue;
            };
            if !id.is_empty() && !label.is_empty() && !out.iter().any(|s| s.id == id) {
                out.push(TaskState::new(id, label));
            }
        }
    }
    if out.len() < MIN_STATES { default_states() } else { out }
}

pub fn initial_id(states: &[TaskState]) -> &str {
    &states[0].id
}

pub fn nudge_id(states: &[TaskState]) -> &str {
    &states[1].id
}

pub fn terminal_id(states: &[TaskState]) -> &str {
    &states[states.len() - 1].id
}

fn new_id() -> String {
    format!("{:08x}", fastrand::u32(..))
}

/// Insert a state before the terminal one, with a fresh id.
pub fn add_state(states: &[TaskState], label: &str) -> Result<Vec<TaskState>, String> {
    let label = label.trim();
    if label.is_empty() {
        return Err("A state label cannot be empty.".into());
    }
    let mut out = states.to_vec();
    out.insert(out.len().saturating_sub(1), TaskState { id: new_id(), label: label.into() });
    Ok(out)
}

/// Rename a state; its id (and so every Task in it) is untouched.
pub fn rename_state(states: &[TaskState], id: &str, label: &str) -> Result<Vec<TaskState>, String> {
    let label = label.trim();
    if label.is_empty() {
        return Err("A state label cannot be empty.".into());
    }
    let mut out = states.to_vec();
    let state = out.iter_mut().find(|s| s.id == id).ok_or_else(|| format!("Unknown state: {id}"))?;
    state.label = label.into();
    Ok(out)
}

/// Move a state one step left (`-1`) or right (`+1`).
pub fn move_state(states: &[TaskState], id: &str, delta: i32) -> Vec<TaskState> {
    let mut out = states.to_vec();
    if let Some(i) = out.iter().position(|s| s.id == id) {
        let j = i as i32 + delta;
        if j >= 0 && (j as usize) < out.len() {
            out.swap(i, j as usize);
        }
    }
    out
}

/// Remove a state (never below [`MIN_STATES`]); reassigning its Tasks is the caller's job.
pub fn delete_state(states: &[TaskState], id: &str) -> Result<Vec<TaskState>, String> {
    if !states.iter().any(|s| s.id == id) {
        return Err(format!("Unknown state: {id}"));
    }
    if states.len() <= MIN_STATES {
        return Err(format!("A minimum of {MIN_STATES} states is required."));
    }
    Ok(states.iter().filter(|s| s.id != id).cloned().collect())
}
