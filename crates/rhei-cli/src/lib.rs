// Former workspace crates, kept under their crate-level names so the CLI body
// included at this root spells them unchanged; `doc(hidden) pub` lets `xtask`
// reach `rhei_viz`. §FS-rhei-distribution.1
#[doc(hidden)]
pub mod rhei_output;
#[doc(hidden)]
pub mod rhei_tui;
#[doc(hidden)]
pub mod rhei_validator;
#[doc(hidden)]
pub mod rhei_viz;
#[doc(hidden)]
pub mod rhei_viz_model;

// §FS-rhei-version.2: shared with build.rs, which is the only caller of `resolve`
// outside the module's own unit tests.
#[cfg_attr(not(test), allow(dead_code))]
mod build_identity;

// §AR-source-file-size: The CLI is split into bounded include parts.
include!("cli/crate_imports.rs");
include!("cli/path_guards.rs");
include!("cli/cli_declarations.rs");
include!("cli/cli_subcommands.rs");
include!("cli/complete_result_input.rs");
include!("cli/cli_dispatch.rs");
include!("cli/command_target_dispatch.rs");
include!("cli/completion_candidates.rs");
include!("cli/completion_context.rs");
include!("cli/list_command.rs");
include!("cli/list_spent_visit.rs");
include!("cli/show_command.rs");
// §FS-rhei-gate-cmd: one part per concern, the brief's inputs to its printing.
include!("cli/gate_cli.rs");
include!("cli/gate_inputs.rs");
include!("cli/gate_view.rs");
include!("cli/gate_commands.rs");
include!("cli/gate_answer.rs");
include!("cli/gate_answer_input.rs");
include!("cli/gate_surface.rs");
include!("cli/error_guidance.rs");
include!("cli/state_machine_shape_help.rs");
include!("cli/diagnostic_causes.rs");
include!("cli/reset_offer.rs");
include!("cli/offered_command.rs");
include!("cli/plan_input_guidance.rs");
include!("cli/help_strings.rs");
include!("cli/help_target.rs");
include!("cli/help_retry.rs");
include!("cli/plan_slot_id.rs");
include!("cli/rendering_attribution.rs");
include!("cli/rhei_home.rs");

mod templates {
    use crate::rhei_validator;

    include!("cli/templates_builtin.rs");
    include!("cli/templates_list.rs");
    include!("cli/templates_completion.rs");
    // §AR-rhei-library.2: the union is split by the decision each part owns.
    include!("cli/templates_union_yaml.rs");
    include!("cli/templates_union_machine.rs");
    include!("cli/templates_union_place.rs");
    include!("cli/templates_union_index.rs");
    include!("cli/templates_union_host.rs");
    include!("cli/templates_union_project.rs");
    include!("cli/templates_union_artifacts.rs");
    include!("cli/templates_union_write.rs");
    include!("cli/templates_union_includes.rs");
    include!("cli/templates_union.rs");
    include!("cli/templates_instantiate.rs");
    include!("cli/templates_member_lay.rs");
    include!("cli/templates_finish.rs");
    // §FS-rhei-templates.6.4: laying a project, and rebinding one that exists.
    include!("cli/templates_project_lay.rs");
    include!("cli/templates_project_rebind.rs");
    include!("cli/templates_project_links.rs");
    include!("cli/templates_publication.rs");
    include!("cli/templates_placement_report.rs");
    include!("cli/templates_rename.rs");
    include!("cli/templates_project.rs");
    include!("cli/templates_discovery.rs");
    include!("cli/templates_input_schema.rs");
    include!("cli/templates_inputs.rs");
    include!("cli/templates_render_scan.rs");
    include!("cli/templates_render.rs");
    // §FS-rhei-templates.5.3: effective sources and unsafe block-scalar placements.
    include!("cli/templates_render_inputs.rs");
    include!("cli/templates_render_concat.rs");
    include!("cli/templates_value_placement.rs");
    include!("cli/templates_yaml_blocks.rs");
    include!("cli/templates_render_diagnostics.rs");
    include!("cli/templates_materialize.rs");
    include!("cli/templates_summary.rs");
    include!("cli/templates_source_identity.rs");

    #[cfg(test)]
    mod tests {
        include!("cli/tests_templates_render.rs");
        include!("cli/tests_templates_publication.rs");
        include!("cli/tests_templates_union.rs");
        include!("cli/tests_templates_union_keyword_prior.rs");
        include!("cli/tests_templates_union_artifacts.rs");
        include!("cli/tests_templates_union_hold.rs");
        include!("cli/tests_templates_union_fence.rs");
        include!("cli/tests_templates_union_flow.rs");
        include!("cli/tests_templates_project.rs");
    }
}

include!("cli/skills_builtin.rs");
include!("cli/states_render.rs");
include!("cli/loose_rhei_pick.rs");
include!("cli/loaded_document_role.rs");
include!("cli/ticket_file_layout.rs");
include!("cli/loop_budget.rs");
include!("cli/metadata_conditions.rs");
include!("cli/metadata_rewrite.rs");
#[path = "cli/provider_local_time.rs"]
mod provider_local_time;
include!("cli/provider_limit_grammar.rs");
include!("cli/provider_limits.rs");
include!("cli/provider_event_text.rs");
include!("cli/provider_unavailable.rs");
include!("cli/agent_stream_error_text.rs");
include!("cli/codex_config_fallbacks.rs");
include!("cli/subtree_supervision.rs");
include!("cli/subtree_supervision_owner.rs");
include!("cli/subtree_supervision_barrier.rs");
include!("cli/transition_context.rs");
include!("cli/checkout_roots.rs");
include!("cli/exclusion_policy.rs");
include!("cli/writable_roots.rs");
include!("cli/exclusion_requirements.rs");
include!("cli/artifacts.rs");
include!("cli/task_exports.rs");
include!("cli/transition_checks.rs");
include!("cli/transition_live_budget.rs");
include!("cli/operator_ceremony.rs");
include!("cli/operator_force.rs");
include!("cli/operator_force_prepare.rs");
include!("cli/operator_marker.rs");
include!("cli/operator_owners.rs");
include!("cli/operator_transaction.rs");
include!("cli/operator_recover.rs");
include!("cli/claim_transaction.rs");
include!("cli/claim_revalidation.rs");
include!("cli/system_transition_triggers.rs");
include!("cli/transition_result_files.rs");
include!("cli/system_transition_execution.rs");
include!("cli/run_descriptor.rs");
include!("cli/run_lock_ownership.rs");
include!("cli/run_registry.rs");
include!("cli/run_registry_access.rs");
include!("cli/rhei_own_env.rs");
include!("cli/headless_launcher.rs");
include!("cli/headless_startup_locks.rs");
include!("cli/headless_child.rs");
include!("cli/control_client.rs");
include!("cli/run_options.rs");
include!("cli/run_frontend.rs");
include!("cli/settings_types.rs");
include!("cli/built_in_agents.rs");
include!("cli/settings_ceiling_policy.rs");
include!("cli/agent_family.rs");
include!("cli/settings_load_validate.rs");
include!("cli/budget_bounds.rs");
include!("cli/budget_ancestry.rs");
include!("cli/budget_runtime.rs");
include!("cli/budget_settle.rs");
include!("cli/budget_program.rs");
include!("cli/budget_travel.rs");
include!("cli/budget_command.rs");
include!("cli/budget_report.rs");
include!("cli/budget_ahead.rs");
include!("cli/budget_forget.rs");
include!("cli/roster_command.rs");
include!("cli/tooling_resolution.rs");
include!("cli/agent_effort.rs");
include!("cli/agent_resolution.rs");
include!("cli/agent_model_resolution.rs");
include!("cli/settings_validate_references.rs");
include!("cli/task_tooling_references.rs");
include!("cli/orchestrator_timeout_validation.rs");
include!("cli/agent_log_files.rs");
include!("cli/agent_spawn_records.rs");
include!("cli/spawn_identity.rs");
include!("cli/spawn_record_writes.rs");
include!("cli/retry_discovery.rs");
include!("cli/retry_command.rs");
include!("cli/visit_halt_recovery.rs");
include!("cli/spent_visit_halt.rs");
include!("cli/manual_supervision_release.rs");
include!("cli/agent_spawn_plan.rs");
include!("cli/killed_attempt.rs");
include!("cli/killed_attempt_spawn.rs");
include!("cli/run_helpers.rs");
include!("cli/run_completion_condition.rs");
include!("cli/run_visit_pairing.rs");
include!("cli/run_prompt_sections.rs");
include!("cli/run_prompt_handoffs.rs");
include!("cli/subtree_supervision_prompt.rs");
include!("cli/run_prompt_memory.rs");
include!("cli/note_store.rs");
include!("cli/note_options.rs");
include!("cli/note_command.rs");
include!("cli/run_prompt_tree.rs");
include!("cli/run_prompt_position.rs");
include!("cli/run_prompt_history.rs");
include!("cli/run_prompt_visits.rs");
include!("cli/run_prompt_navigation.rs");
include!("cli/run_diag.rs");
include!("cli/run_git_consistency.rs");
include!("cli/running_executable_environment.rs");
include!("cli/provenance_identity.rs");
include!("cli/supervised.rs");
include!("cli/agent_command.rs");
include!("cli/mcp_config_file.rs");
include!("cli/codex_mcp.rs");
include!("cli/mcp_preflight.rs");
include!("cli/agent_log_writer.rs");
include!("cli/agent_output_reader.rs");
include!("cli/agent_spawn.rs");
include!("cli/worker_spawn_compat.rs");
include!("cli/intervene_writer.rs");
include!("cli/intervene.rs");
include!("cli/accounting_price_book.rs");
include!("cli/accounting_profile_prices.rs");
include!("cli/accounting_coverage.rs");
include!("cli/accounting_schemas.rs");
include!("cli/accounting_records.rs");
include!("cli/accounting_pricing.rs");
include!("cli/accounting_reading.rs");
include!("cli/accounting_session.rs");
include!("cli/accounting_selection.rs");
include!("cli/accounting_identity.rs");
include!("cli/accounting_roots.rs");
include!("cli/accounting_spawns.rs");
include!("cli/accounting.rs");
include!("cli/accounting_claude_display.rs");
include!("cli/accounting_cost_command.rs");
include!("cli/accounting_presentation.rs");
include!("cli/run_lock_owner_read.rs");
include!("cli/summary_repricing.rs");
include!("cli/summary_command.rs");
include!("cli/summary_steps.rs");
include!("cli/summary_checkpoint.rs");
include!("cli/summary_tally.rs");
include!("cli/programs.rs");
include!("cli/program_exit_route.rs");
include!("cli/snapshot_pointer.rs");
include!("cli/snapshot_records.rs");
// §FS-rhei-evidence: per-invocation evidence and the run manifest.
include!("cli/evidence_store.rs");
include!("cli/executable_lookup.rs");
include!("cli/evidence_version.rs");
include!("cli/evidence_invocation.rs");
include!("cli/evidence_manifest.rs");
include!("cli/evidence_reset.rs");
include!("cli/evidence_callback.rs");
include!("cli/verify_source.rs");
include!("cli/verify_findings.rs");
include!("cli/archive_reader.rs");
include!("cli/archive_pack.rs");
include!("cli/archive_command.rs");
include!("cli/verify_command.rs");
include!("cli/snapshot_session_locator.rs");
include!("cli/snapshot_list_show.rs");
include!("cli/snapshot_store_scan.rs");
include!("cli/snapshot_refs_gc.rs");
include!("cli/snapshot_continue_lock.rs");
include!("cli/init_command.rs");
include!("cli/init_access.rs");
include!("cli/new_options.rs");
include!("cli/new_lock.rs");
include!("cli/new_description.rs");
include!("cli/new_ids.rs");
include!("cli/new_markdown.rs");
include!("cli/new_command.rs");
include!("cli/new_rhei.rs");
include!("cli/new_ticket.rs");
include!("cli/new_task_tooling.rs");
include!("cli/new_ticket_write.rs");
include!("cli/new_verify.rs");
include!("cli/run_identity.rs");
include!("cli/run_lock_wait.rs");
include!("cli/run_command.rs");
#[cfg(test)]
thread_local! {
    static RUN_IDENTITY_TEST_WALL: std::cell::Cell<Option<std::time::SystemTime>> = const {
        std::cell::Cell::new(None)
    };
}
#[cfg(test)]
#[path = "../../../tests/e2e/run_id_allocation_tests.rs"]
mod run_id_allocation_tests;
include!("cli/run_live_admission.rs");
include!("cli/run_strict_inputs.rs");
include!("cli/run_slot_release.rs");
include!("cli/run_worker_regions.rs");
include!("cli/run_worker_edits.rs");
include!("cli/run_worker_edit_charge.rs");
include!("cli/run_supervisor_edits.rs");
include!("cli/run_supervisor_fields.rs");
include!("cli/run_supervisor_restore.rs");
include!("cli/run_supervisor_put_back.rs");
include!("cli/run_work_items.rs");
include!("cli/run_spawn_refusals.rs");
include!("cli/run_empty_visit_holds.rs");
include!("cli/run_parallel_spawn.rs");
include!("cli/run_parallel_program_spawn.rs");
include!("cli/run_parallel_schedule.rs");
include!("cli/run_inflight_refill.rs");
include!("cli/run_parallel_program_completion.rs");
include!("cli/run_until_idle.rs");
include!("cli/run_activity.rs");
include!("cli/run_dry_work.rs");
include!("cli/run_driver.rs");
include!("cli/run_driver_finish.rs");
include!("cli/run_callback_advance.rs");
include!("cli/run_agent_mode.rs");
include!("cli/run_agent_collect.rs");
include!("cli/run_pass_plan.rs");
include!("cli/run_program_sequential.rs");
include!("cli/run_agent_sequential.rs");
include!("cli/run_agent_sequential_completion.rs");
include!("cli/run_agent_pool.rs");
include!("cli/run_parallel_agent_exit.rs");
include!("cli/run_parallel_agent_failure.rs");
include!("cli/run_callback_mode.rs");
include!("cli/run_missing_outputs.rs");
include!("cli/run_provider_waits.rs");
include!("cli/run_failure_transitions.rs");
include!("cli/run_pass_remaining_work.rs");
// The second `current_unix_secs` answers on this thread while a unit test holds
// the clock, to show it turning between two reads. §FS-rhei-run.5.1
#[cfg(test)]
thread_local! {
    static HELD_UNIX_SECS: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
}
include!("cli/run_summary_usage.rs");
include!("cli/run_summary_accounting.rs");
include!("cli/run_summary_bounds.rs");
include!("cli/run_summary_fold.rs");
include!("cli/run_summary.rs");
include!("cli/schedule_projection.rs");
include!("cli/schedule_settle.rs");
include!("cli/schedule_command.rs");
include!("cli/artifact_observation.rs");
include!("cli/ready_transition.rs");
include!("cli/ready_blocking_priors.rs");
include!("cli/ready_run_views.rs");
include!("cli/ready_halt_causes.rs");
include!("cli/ready_halt_report.rs");
include!("cli/subtree_supervision_release.rs");
include!("cli/next_diagnostics.rs");
include!("cli/ready_auto_advance.rs");
include!("cli/snapshot_runtime_emit.rs");
include!("cli/snapshot_runtime_preload.rs");
include!("cli/snapshot_runtime_override.rs");
include!("cli/snapshot_plan_validation.rs");
include!("cli/snapshot_runtime_continue.rs");
include!("cli/task_metadata_lines.rs");
include!("cli/next_command.rs");
include!("cli/reset_authored_states.rs");
include!("cli/reset_refusal.rs");
include!("cli/reset_writability.rs");
include!("cli/reset_locks.rs");
include!("cli/reset_runtime_cleanup.rs");
include!("cli/complete_reset_commands.rs");
include!("cli/complete_reset_rewrites.rs");
include!("cli/reset_plan_lines.rs");
include!("cli/reset_command.rs");
include!("cli/reset_task_scope.rs");
include!("cli/reset_task_scope_report.rs");
include!("cli/reset_held_supervisor.rs");
include!("cli/reset_runtime_owners.rs");
include!("cli/reset_component_pattern.rs");
include!("cli/file_locks.rs");
include!("cli/migrate_export_priors.rs");
include!("cli/session_report_parse.rs");
include!("cli/session_report_parse_claude.rs");
include!("cli/session_report_parse_codex.rs");
include!("cli/session_report_render.rs");
include!("cli/metrics_ledger.rs");
include!("cli/report_command.rs");
include!("cli/locked_runtime_journal.rs");
include!("cli/transition_ledger.rs");
include!("cli/release_command.rs");
include!("cli/seal_record.rs");
include!("cli/seal_command.rs");
include!("cli/remove_command.rs");
include!("cli/remove_evidence.rs");
include!("cli/remove_residue.rs");
include!("cli/remove_edit.rs");
include!("cli/remove_pending.rs");
include!("cli/next_output.rs");
include!("cli/render_install_commands.rs");
include!("cli/install_skill_agents.rs");
include!("cli/viz_command.rs");
include!("cli/intervene_command.rs");
include!("cli/attach_tail.rs");
include!("cli/attach_command.rs");
include!("cli/runs_command.rs");
include!("cli/runs_history.rs");
include!("cli/diagnostics.rs");

#[cfg(test)]
mod tests {
    include!("cli/tests_index.rs");
}

#[cfg(test)]
mod state_dir_pin {
    include!("cli/tests_state_dir_pin.rs");
}

#[cfg(test)]
mod operator_recovery_tests {
    use super::*;
    include!("cli/tests_operator_transaction.rs");
    include!("cli/tests_operator_basin.rs");
    include!("cli/tests_operator_basin_exclusion.rs");
    include!("cli/tests_operator_state_home.rs");
    include!("cli/tests_operator_launcher.rs");
    include!("cli/tests_operator_guards.rs");
    include!("cli/tests_operator_consumers.rs");
    include!("cli/tests_operator_exclusion.rs");
    include!("cli/tests_operator_init.rs");
    include!("cli/tests_operator_registry.rs");
}

#[cfg(test)]
mod remove_tests {
    use super::*;
    include!("cli/tests_remove.rs");
}
