# FS-rhei-executable-environment: Running Rhei Executable Environment

One `rhei run` uses one Rhei executable for every bare `rhei` command its
autonomous agents and program states start. Before it spawns either kind of
worker, the run resolves `std::env::current_exe()` once. The result is the
absolute **running Rhei executable** for the lifetime of that run, even if the
path by which the operator launched it was a symlink that is later replaced.
Failure to identify that executable is a run error before worker spawn; a run
must not advertise an executable identity it cannot establish.

Every autonomous agent and program subprocess receives
`RHEI_EXECUTABLE_PATH` set to that absolute path. Rhei applies this run-owned
value after agent-profile and `program.env` overlays, so authored environment
entries cannot substitute a different executable. Snapshot redactors use the
same variable name for the same meaning
([§FS-rhei-snapshot-operations.4.2](rhei-snapshot-operations.spec.md#42-privacy-redaction-hook)).

For command lookup, Rhei normally creates a run-scoped directory containing
only an entry named `rhei` for the running Rhei executable and prepends that
directory to each autonomous agent's and program state's otherwise-composed
`PATH`. On Unix the entry is a symbolic link. Thus a bare `rhei` reaches the
exact executable that started the run without putting sibling tools from its
installation or build directory ahead of the worker's own tools.

Prepending does not normalize, deduplicate, reorder, or discard the effective
`PATH` that the worker would otherwise receive: every inherited or authored
entry remains after the run-scoped directory in its original relative order.
If the worker would otherwise have no `PATH`, the run-scoped directory is its
whole `PATH`.

If Rhei cannot create the isolated entry, it prepends the running executable's
own directory instead and continues. The run emits a warning that names the
running executable, the failed isolated-entry path and filesystem error, and
the executable directory used as the fallback; it also explains that sibling
executables in that directory now precede the inherited `PATH`. The fallback
still exports the same `RHEI_EXECUTABLE_PATH` and preserves every prior `PATH`
entry in order.

This executable environment belongs only to autonomous agents and program
states. Transition callbacks retain their existing callback environment:
this point neither adds `RHEI_EXECUTABLE_PATH` nor changes `PATH` for a
callback. It refines the spawned-environment contracts in
[§FS-rhei-agents.4](rhei-agents.spec.md#4-environment-variables) and
[§FS-rhei-programs.2](rhei-programs.spec.md#2-environment-variables).
