//! Semantic validation for parsed Rhei markdown plans.
//!
//! This crate provides two main pieces:
//! - [`StateMachine`], loaded from YAML, which defines allowed task states
//! - validation helpers such as [`validate_with_machine`] and
//!   [`validate_from_machine_file`] that check a parsed
//!   [`crate::ast::Rhei`]
//!
//! The current validator enforces the behaviors implemented in this repository:
//! dependency existence, required `**State:**` metadata, state validity,
//! `**State:**` before `**Prior:**`, circular dependency detection,
//! ancestor-as-prior rejection, subtask parent-number consistency, and
//! terminal parent/subtask coherence.

// §AR-source-file-size: The validator is split into bounded include parts.
include!("validator/preamble.rs");
include!("validator/registry_entries.rs");
include!("validator/agent_effort.rs");
include!("validator/state_defs.rs");
include!("validator/top_level_types.rs");
include!("validator/profile_defs.rs");
include!("validator/metrics_decl.rs");
include!("validator/state_machine_impl.rs");
include!("validator/state_machine_shape.rs");
include!("validator/state_machine_prompt_templates.rs");
include!("validator/state_machine_machine_only.rs");
include!("validator/state_machine_snapshots.rs");
include!("validator/state_machine_runtime_validation.rs");
include!("validator/exit_code_overlap.rs");
include!("validator/state_machine_profiles.rs");
include!("validator/validation_helpers.rs");
include!("validator/state_machine_dead_ends.rs");
include!("validator/reserved_names.rs");
include!("validator/transition_sources.rs");
include!("validator/supervisor_finish.rs");
include!("validator/state_machine_warnings.rs");
include!("validator/callback_bound.rs");
include!("validator/callback_mapping.rs");
include!("validator/validator_dependencies.rs");
include!("validator/validator_retired.rs");
include!("validator/validator_prior_states.rs");
include!("validator/validator_entry.rs");
include!("validator/validator_tree_coherence.rs");
include!("validator/validator_links.rs");
include!("validator/link_containment.rs");
include!("validator/gate_validation.rs");

#[cfg(test)]
mod tests {
    include!("validator/tests_state_machine.rs");
    include!("validator/tests_plan_validation.rs");
    include!("validator/tests_cycles.rs");
    include!("validator/tests_cancelled_prior.rs");
    include!("validator/tests_retired.rs");
    include!("validator/tests_task_exports.rs");
    include!("validator/tests_links_tooling.rs");
    include!("validator/tests_task_tooling.rs");
    include!("validator/tests_withhold_task_tooling.rs");
    include!("validator/tests_links_fences.rs");
    include!("validator/tests_link_containment.rs");
    include!("validator/tests_profiles.rs");
    include!("validator/tests_machine_only.rs");
    include!("validator/tests_dead_end_states.rs");
    include!("validator/tests_poll.rs");
    include!("validator/tests_exit_code_overlap.rs");
    include!("validator/tests_supervision.rs");
    include!("validator/tests_snapshots.rs");
    include!("validator/tests_prompt_templates.rs");
    include!("validator/tests_callback_bound.rs");
    include!("validator/tests_callback_mapping.rs");
    include!("validator/tests_top_level_types.rs");
    include!("validator/tests_byte_order_mark.rs");
}
