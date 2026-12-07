# Changelog

*Each release's section is generated from the pull requests merged since the
previous release; nothing here is written by hand.*

## 2. [0.7.2] - 2026-12-07

- [Record transition ledgers deleted by narrowed resets in reset events](https://github.com/agent-grounds/rhei/pull/848) (PR #848)
- [Keep activity deadline tests stable across a second boundary](https://github.com/agent-grounds/rhei/pull/850) (PR #850)
- [Let a supervisor rewrite a step nothing has acted on, and put back what it may not change when its visit exits](https://github.com/agent-grounds/rhei/pull/836) (PR #836)
- [Record reset removals relative to the run root from every plan spelling](https://github.com/agent-grounds/rhei/pull/846) (PR #846)
- [Give every spawn its own identity, so a ticket reset during its live run spawns again in that run](https://github.com/agent-grounds/rhei/pull/840) (PR #840)
- [Pass over a run-lock descriptor closed mid-inspection in the Linux ownership probe](https://github.com/agent-grounds/rhei/pull/845) (PR #845)
- [Find parser-accepted task headings and keep results under the right task](https://github.com/agent-grounds/rhei/pull/843) (PR #843)
- [Add rhei schedule: a read-only projection of a plan's whole schedule under a declared outcome policy](https://github.com/agent-grounds/rhei/pull/838) (PR #838)
- [Write a spent visit's halt as a spent_visit_halt record after its line, and mark its row in rhei list --json](https://github.com/agent-grounds/rhei/pull/839) (PR #839)
- [Keep precise parse remedies and the invoking command in closing help](https://github.com/agent-grounds/rhei/pull/835) (PR #835)
- [Offer deliberate recovery for a budget journal ahead of its witness](https://github.com/agent-grounds/rhei/pull/833) (PR #833)
- [Share TUI journal and event timestamp formatting](https://github.com/agent-grounds/rhei/pull/830) (PR #830)
- [Read every non-creating run-lock probe through one shared probe, and stop budget recovery reading an unopenable held lock as gone](https://github.com/agent-grounds/rhei/pull/832) (PR #832)
- [Say in the root-guard lever that XDG_STATE_HOME also places the budget witness](https://github.com/agent-grounds/rhei/pull/834) (PR #834)
- [Quote the error text an agent's stream carried when rhei run reports an exit nothing recognizes](https://github.com/agent-grounds/rhei/pull/831) (PR #831)
- [Take startup and live-admission run locks through one helper](https://github.com/agent-grounds/rhei/pull/828) (PR #828)
- [Make live checkpoint fixtures tolerate healthy scheduling delays](https://github.com/agent-grounds/rhei/pull/827) (PR #827)
- [Drive agent and callback modes through one run lifecycle and pass driver](https://github.com/agent-grounds/rhei/pull/829) (PR #829)
- [Write a callback's transition.timestamp with the agent log's UTC formatter, so the two cannot disagree about an instant](https://github.com/agent-grounds/rhei/pull/826) (PR #826)
- [Release every e2e test lock through a guard that unlocks before it closes, so a sibling test's spawn cannot keep a dropped lock held](https://github.com/agent-grounds/rhei/pull/825) (PR #825)
- [Refuse unsafe YAML block scalar input placements by name](https://github.com/agent-grounds/rhei/pull/820) (PR #820)
- [Park a Claude limit whose reset is printed with a date, within its period](https://github.com/agent-grounds/rhei/pull/823) (PR #823)
- [Recognize a Codex model at capacity as provider unavailability, so the run waits and spawns the step again](https://github.com/agent-grounds/rhei/pull/821) (PR #821)
- [Stop reading a PATH-editing python3 launcher's entries as rhei's in the running-rhei e2e tests, so they pass on a pyenv machine](https://github.com/agent-grounds/rhei/pull/822) (PR #822)
- [Say the run journal's columns are two-space separated and unpadded, show its examples as the lines rhei run writes, and stop calling it fixed-column](https://github.com/agent-grounds/rhei/pull/819) (PR #819)
- [Pass over a stalled or unpromptable ticket before giving a non-concurrent state's claim, so the next sibling takes the state within the pass](https://github.com/agent-grounds/rhei/pull/818) (PR #818)
- [Report a member published mid-run outside the --rhei scope as locked and not scheduled, not as admitted](https://github.com/agent-grounds/rhei/pull/814) (PR #814)
- [Deliver a TUI message away from the render thread, so an agent that is not reading its stdin no longer freezes the screen](https://github.com/agent-grounds/rhei/pull/810) (PR #810)
- [Keep spawned workers on the running Rhei](https://github.com/agent-grounds/rhei/pull/809) (PR #809)
- [Make remove dry runs refuse live runs](https://github.com/agent-grounds/rhei/pull/800) (PR #800)
- [Keep a running agent's pipes open and judge its outcome as usual when a write to its log fails, and mark the gap](https://github.com/agent-grounds/rhei/pull/794) (PR #794)
- [Fill a free --parallel slot when work becomes ready while other workers run](https://github.com/agent-grounds/rhei/pull/793) (PR #793)
- [Write one transitions.log usage line per invocation, on its final report](https://github.com/agent-grounds/rhei/pull/792) (PR #792)
- [List a live run waiting on a gate or a poll as waiting, with what it waits on and its next attempt](https://github.com/agent-grounds/rhei/pull/790) (PR #790)

## 3. Older releases

- [0.7.1](changelog/0.7.1.md) - 2026-11-30: 3 pull requests.
- [0.7.0](changelog/0.7.0.md) - 2026-11-25: 9 pull requests.
- [0.6.6](changelog/0.6.6.md) - 2026-11-23: 9 pull requests.
- [0.6.5](changelog/0.6.5.md) - 2026-11-16: 41 pull requests.
- [0.6.4](changelog/0.6.4.md) - 2026-11-09: 69 pull requests.
- [0.6.3](changelog/0.6.3.md) - 2026-10-26: 6 pull requests.
- [0.6.2](changelog/0.6.2.md) - 2026-10-19: 5 pull requests.
- [0.6.1](changelog/0.6.1.md) - 2026-10-12: 28 pull requests.
- [0.6.0](changelog/0.6.0.md) - 2026-10-03: 51 pull requests.
- [0.5.1](changelog/0.5.1.md) - 2026-09-28: - Let an `agents.<id>` profile name the built-in family it belongs to.
- [0.5.0](changelog/0.5.0.md) - 2026-09-14: - **Price books now accept and preserve the extension metadata their published v1 schema permits.** Additional document and entry properties retain their JSON values in every participating run-owned copy without affecting price selection, validation, coverage, or calculated amounts.
- [0.4.1](changelog/0.4.1.md) - 2026-09-07: - **Parallel refills preserve each task's requested execution identity.** When a freed `--parallel` slot schedules newly ready work, the reloaded task's full `**Target:**` override now continues to select its agent, mode, provider, and model instead of silently falling back to the state's target.
- [0.4.0](changelog/0.4.0.md) - 2026-09-05: - **The fissile config lives at `.agent-grounds/fissile.toml`, where an agent working in the repository can still reach it.** `.agents/` is where agent *instructions* live, and a managed permission profile mounts it read-only inside a checkout, so an agent that hit a size finding could not adjust a budget or record an exception without leaving its sandbox — tool config had ended up in the one directory it was least able to repair.
- [0.3.3](changelog/0.3.3.md) - 2026-08-31: - **`dir_template` can now name a per-working-directory session store.** A `FlatById` layout's `dir_template` may contain the placeholder `{cwd_dashed}`, which expands to this spawn's own canonicalized working directory with every character outside `[A-Za-z0-9-]` replaced by `-` — the convention Claude Code uses for its own per-project session directories — so a template like `~/.claude/projects/{cwd_dashed}` names the directory a supervised checkout actually writes into, instead of one literal path shared across every checkout.
- [0.3.2](changelog/0.3.2.md) - 2026-08-30: - **The re-spawn note on a poll state names its own `poll.max_attempts` instead of an internal sentinel.** A poll state is exempt from the visit attempt budget — `poll.max_attempts` already bounds it — and that exemption was encoded internally as `u64::MAX`, which `rhei run` then printed verbatim: `attempt 4 of 18446744073709551615`.
- [0.3.1](changelog/0.3.1.md) - 2026-08-30: - **The release commit stages `xtask/Cargo.toml`.** `Auto bump` had failed on its last three runs, always at `release.yml`'s version check and always before the publish step, with `xtask/Cargo.toml internal dependency requirement is stale: ...
- [0.3.0](changelog/0.3.0.md) - 2026-08-23: - Give a cold invocation the project's **mid-term memory**.
- [0.2.0](changelog/0.2.0.md) - 2026-08-22: - Separate a run from the surface that watches it.
- [0.1.0](changelog/0.1.0.md) - 2026-05-21: - Initial alpha release line for the Rhei CLI, Rust crates, npm wrappers, and PyPI wrappers.
