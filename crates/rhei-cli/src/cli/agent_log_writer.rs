// The one writer every write to a running agent's log goes through: both
// stream readers, the intervention mirror and the exit footer. A write that
// storage refuses costs the log alone, so this is where that is decided, once,
// for all four, and the invocation is closed past a refused footer.
// agent-grounds/rhei#780: a refused line ended the reader that owned the
// agent's pipe, and the invocation was never judged.

// §FS-rhei-agent-log-failure §FS-rhei-agents.8.5

/// The line that stands where output was lost. §FS-rhei-agent-log-failure.4
const AGENT_LOG_GAP_MARKER: &str =
    "[rhei: log gap: output was lost here while the log could not be written]";

/// The first footer line of a log that lost anything. §FS-rhei-agent-log-failure.5
const AGENT_LOG_INCOMPLETE_NOTE: &str =
    "agent log incomplete: output was lost while the log could not be written";

/// Where a warning about a refused write goes: the run's diagnostics, or a
/// test's recorder.
type AgentLogWarn = Box<dyn Fn(String) + Send + Sync>;

/// An agent's log once its subprocess has started (§FS-rhei-agent-log-failure.1).
/// Its writes never fail: a refused one is warned about once, marked where it
/// was lost, and passed over, so no caller can let it decide anything else.
struct AgentLog {
    path: PathBuf,
    task_id: String,
    warn: AgentLogWarn,
    state: Mutex<AgentLogState>,
}

/// The log's storage and the three facts the writer keeps about it. Nothing a
/// refused write lost is kept to be written later. §FS-rhei-agent-log-failure.1
struct AgentLogState {
    sink: Box<dyn Write + Send>,
    /// Output was lost and the marker that says so has not landed yet.
    gap_pending: bool,
    /// A line was cut short: the log ends partway through one, so a marker
    /// must start on a fresh line.
    mid_line: bool,
    /// The log lost something. Once set, never cleared.
    incomplete: bool,
}

impl AgentLogState {
    /// Lands `bytes` whole or fails, tracking where the log's last line stands.
    /// A plain write loop on the file, so each attempt is one `write` call.
    fn land(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        let mut rest = bytes;
        while !rest.is_empty() {
            match self.sink.write(rest) {
                Ok(0) => return Err(std::io::ErrorKind::WriteZero.into()),
                Ok(landed) => {
                    self.mid_line = rest[landed - 1] != b'\n';
                    rest = &rest[landed..];
                }
                Err(err) if err.kind() == std::io::ErrorKind::Interrupted => {}
                Err(err) => return Err(err),
            }
        }
        Ok(())
    }

    /// One write: a pending gap's marker first, on a line of its own, then
    /// `content`, then a flush. The gap clears only once its marker has landed
    /// whole. §FS-rhei-agent-log-failure.4
    fn write_unit(&mut self, content: &[u8]) -> std::io::Result<()> {
        if self.gap_pending {
            if self.mid_line {
                self.land(b"\n")?;
            }
            self.land(format!("{AGENT_LOG_GAP_MARKER}\n").as_bytes())?;
            self.gap_pending = false;
        }
        self.land(content)?;
        self.sink.flush()
    }

    /// Records that a write or flush failed. Returns its error only for the
    /// first failure of the invocation, which is the one warned about.
    /// §FS-rhei-agent-log-failure.3
    fn lost(&mut self, err: std::io::Error) -> Option<std::io::Error> {
        self.gap_pending = true;
        let first = !self.incomplete;
        self.incomplete = true;
        first.then_some(err)
    }
}

impl AgentLog {
    /// The log of `task_id` at `path`, whose header is already written.
    fn new(file: fs::File, path: &Path, task_id: &str) -> Self {
        Self::with_sink(Box::new(file), path, task_id, Box::new(|text| diag_warn!("{text}")))
    }

    fn with_sink(
        sink: Box<dyn Write + Send>,
        path: &Path,
        task_id: &str,
        warn: AgentLogWarn,
    ) -> Self {
        Self {
            path: path.to_path_buf(),
            task_id: task_id.to_string(),
            warn,
            state: Mutex::new(AgentLogState {
                sink,
                gap_pending: false,
                mid_line: false,
                incomplete: false,
            }),
        }
    }

    fn path(&self) -> &Path {
        &self.path
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, AgentLogState> {
        // Three flags and a file: a panic elsewhere leaves nothing to repair.
        self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Writes `content` to the log, or loses it to the log alone. Every write
    /// after a failure tries storage again. §FS-rhei-agent-log-failure.4
    fn write(&self, content: &[u8]) {
        if content.is_empty() {
            return;
        }
        let first_failure = {
            let mut state = self.lock();
            state.write_unit(content).err().and_then(|err| state.lost(err))
        };
        self.warn_once(first_failure);
    }

    /// Writes the exit footer, opened by the incomplete-log note when the log
    /// lost anything. A refused footer is attempted once more, as any write
    /// after a failure is, and then passed over: nothing waits on it.
    /// §FS-rhei-agent-log-failure.5 §FS-rhei-agent-log-failure.6
    fn finish(&self, footer: &str) {
        let first_failure = {
            let mut state = self.lock();
            let mut first_failure = None;
            for _attempt in 0..2 {
                let mut bytes = String::new();
                if state.incomplete {
                    bytes = format!("\n{AGENT_LOG_INCOMPLETE_NOTE}\n");
                }
                bytes.push_str(footer);
                match state.write_unit(bytes.as_bytes()) {
                    Ok(()) => break,
                    Err(err) => {
                        let lost = state.lost(err);
                        first_failure = first_failure.or(lost);
                    }
                }
            }
            first_failure
        };
        self.warn_once(first_failure);
    }

    /// Whether the log lost anything. §FS-rhei-agent-log-failure.5
    #[cfg(test)]
    fn incomplete(&self) -> bool {
        self.lock().incomplete
    }

    /// The one warning of the invocation, said while the agent still runs.
    /// Emitted outside the lock, so no reader waits on the run's diagnostics.
    /// §FS-rhei-agent-log-failure.3
    fn warn_once(&self, first_failure: Option<std::io::Error>) {
        if let Some(err) = first_failure {
            (self.warn)(format!(
                "could not write the agent log for task {} at {}: {err}. The log is incomplete; \
                 the agent keeps running and is judged by its exit and its outputs, and capture \
                 resumes once writable storage is restored.",
                self.task_id,
                self.path.display()
            ));
        }
    }
}

/// Records a spawn that ran and closes its log: the spawn record, the footer,
/// then the evidence end record. A footer storage refuses is passed over, so
/// neither record waits on it, and the end record hashes what the log holds.
/// §FS-rhei-agent-log-failure.6 §FS-rhei-agents.8.4 §FS-rhei-evidence.4
fn close_agent_invocation(
    log: &AgentLog,
    plan: &SpawnPlan,
    ended: SpawnEnding<'_>,
    footer: &str,
    evidence: Option<EvidenceInvocation>,
    interventions: Vec<DeliveredIntervention>,
) {
    let (code, ending) = (ended.code, ended.ending);
    // The spawn ran. Say so where the next pass, the next run, and the engine's
    // own account of this state will all read it. §FS-rhei-agents.8.4
    plan.record_spawn(ended);
    log.finish(footer);
    // The footer, as far as storage took it, is the log's last byte now. §FS-rhei-evidence.4
    if let Some(evidence) = evidence {
        evidence.finish(code, ending, Some(log.path()), Some(interventions));
    }
}
