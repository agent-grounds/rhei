# FS-rhei-agent-log-failure: An Agent Log Write That Fails

Once an agent's subprocess has started, its log is the record of the
invocation and never its verdict. Storage that refuses a write to the log — a
disk that is full for a few seconds, a quota, an I/O error — costs the
transcript and nothing else: the agent keeps its pipes, the run says so while
it happens, the log marks what it lost, and the invocation is judged by its
exit and its outputs exactly as it would have been with a complete log
([§FS-rhei-agents.8.5](rhei-agents.spec.md#85-a-log-write-that-fails)). Every other write that can fail once a worker is running
is already a warning that leaves the outcome alone: a prompt that cannot be
delivered ([§FS-rhei-agents.1.1.2](rhei-agents.spec.md#112-agents)), a group record ([§FS-rhei-evidence.3.4](rhei-evidence.spec.md#34-the-group-record)), a
completion record ([§FS-rhei-agents.8.4](rhei-agents.spec.md#84-spawn-records)). The log is held to the same rule.

## 1. One Writer per Invocation

Every write to an agent's log after its spawn goes through one writer the
invocation owns: the stdout reader, the stderr reader, the intervention mirror
([§FS-rhei-evidence.5.4](rhei-evidence.spec.md#54-interventions)) and the exit footer ([§FS-rhei-agents.8.2](rhei-agents.spec.md#82-log-format)). What a failed
write means is decided there once, so it is the same whichever of them meets
it, in sequential and parallel runs alike. The writer keeps three facts and
nothing more: that a gap is pending, that a line was cut short, and that the
log is incomplete. Output a failed write lost is never held back to be written
later.

## 2. The Agent Keeps Its Pipes

A reader whose log write fails goes on reading its stream. The agent therefore
never meets a closed stdout or stderr — `EPIPE`, or `SIGPIPE` for a process
that does not ignore it — because rhei's storage refused a write. Every line
still reaches provider-limit recognition, the usage capture and the live
`AgentOutput` events ([§FS-rhei-agent-output-drain.1](rhei-agent-output-drain.spec.md#1-output-written-before-the-exit-is-captured-whole), [§FS-rhei-run-tui.1.2](rhei-run-tui.spec.md#12-live-agent-traffic));
only the log loses it.

## 3. One Warning, When It Fails

The first write or flush to the log that fails emits one run warning at that
moment, while the agent is still running. It names the task, the log path and
the underlying cause, and says that the log is incomplete and that capture
resumes once writable storage is restored. It is an ordinary warn-level run
message: on stderr in plain mode, in the journal under the TUI and the
dashboard, and a `message` record of level `warn` in `--json` output and
`runtime/events.jsonl` ([§FS-rhei-run-json.2.3](rhei-run-json.spec.md#23-agent-output)).

No later failure of the same invocation repeats it: not on the other stream,
not at the intervention mirror, not at the footer. Each invocation warns at
most once; another invocation whose log fails warns once for itself.

## 4. The Gap Marker

Every write after a failure tries the log again. The first one that succeeds
first ends a line the failure cut short with a newline, then writes the gap
marker on a line of its own, exactly:

```text
[rhei: log gap: output was lost here while the log could not be written]
```

and only then the content it carries. The gap stays pending until the marker
itself has landed: a marker that storage cuts short is written whole again, on
a fresh line, before anything else. One marker stands where each run of lost
writes was; what was read while storage refused it is not in the log.

## 5. The Incomplete-Log Note

An invocation whose log lost anything — in the body, at a mirror or in the
footer — gets one note as the first line of its footer, after the body and
above any ending line of [§FS-rhei-agents.8.2](rhei-agents.spec.md#82-log-format) and above `=== exit ===`, exactly:

```text
agent log incomplete: output was lost while the log could not be written
```

Once incomplete, always incomplete: the note is written even when every write
after the gap succeeded. A log that lost nothing has neither the marker nor the
note, so a healthy log reads byte for byte as it did and the format stays `v1`.
Both lines are rhei's annotations of the transcript, never agent output:
recognition, the usage capture and the live events never see them.

## 6. The Outcome Is the Subprocess's

A failed log write, in the body or in the footer, changes none of these: the
exit code; a timeout, interruption or provider-limit ending; the output check;
the transition chosen; the spawn record ([§FS-rhei-agents.8.4](rhei-agents.spec.md#84-spawn-records)); the evidence end
record ([§FS-rhei-evidence.4](rhei-evidence.spec.md#4-the-end-record)); the run's exit status. A footer that storage
refuses is attempted, falls under the one warning of
[§FS-rhei-agent-log-failure.3](rhei-agent-log-failure.spec.md#3-one-warning-when-it-fails), and is passed over: the spawn record is still
written, and the end record still finishes, hashing the bytes the log does
hold. A delivered intervention whose mirror storage refuses stays delivered and
is still retained in the end record ([§FS-rhei-evidence.5.4](rhei-evidence.spec.md#54-interventions)).

Storage that stays unwritable keeps the marker and the note out of the log too:
bytes that cannot be written are not promised. Then the warning, carried by the
run's own diagnostics wherever those still work, is what says the log is
incomplete.

## 7. What This Does Not Cover

- A failed read from the agent's pipe is still an error of the invocation.
- A log that cannot be created, or whose header cannot be written, still fails
  the spawn before the subprocess starts ([§FS-rhei-agents.8.1](rhei-agents.spec.md#81-log-file-naming)).
- A program's log keeps its own rules ([§FS-rhei-programs](rhei-programs.spec.md#fs-rhei-programs-rhei-program-states-specification)).
- A dropped display event is not a failed write ([§FS-rhei-run-tui.1.2](rhei-run-tui.spec.md#12-live-agent-traffic)).
- The log an earlier invocation left without a spawn record, and the run
  report's Attention row, are read as they always were.
