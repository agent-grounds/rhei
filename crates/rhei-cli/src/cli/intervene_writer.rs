/// Acknowledgement and exit cancellation share this short critical section;
/// blocking pipe I/O never holds it. There is at most one pending write because
/// the invocation's delivered guard serializes admission. §FS-rhei-evidence.5.4
#[derive(Default)]
struct InterveneWriterState {
    closed: bool,
    pending: Option<Sender<Result<(), String>>>,
}

/// The writer publishes its result through the same boundary exit closes.
/// A cancelled write may finish later, but cannot acknowledge success or touch
/// the final delivery snapshot. §FS-rhei-evidence.5.4
///
/// Dropping one unanswered fails its write at once: a writer that stops with
/// the write still queued, after an earlier failed write or by unwinding, leaves
/// nothing else to answer it, and its delivery would otherwise wait for exit
/// (agent-grounds/rhei#872). The one pending write is this one's, because
/// admission is serialized and closure is final. §FS-rhei-evidence.5.4
struct InterveneAck {
    writer: Arc<Mutex<InterveneWriterState>>,
    settled: bool,
}

impl InterveneAck {
    fn new(writer: Arc<Mutex<InterveneWriterState>>) -> Self {
        Self { writer, settled: false }
    }

    fn pending(&self) -> bool {
        self.writer.lock().is_ok_and(|writer| !writer.closed && writer.pending.is_some())
    }

    fn send(mut self, result: Result<(), String>) -> Result<(), String> {
        self.settled = true;
        let mut writer = self.writer.lock().map_err(|_| "intervene writer poisoned".to_string())?;
        let ack = writer.pending.take().ok_or_else(|| "agent stdin is closed".to_string())?;
        // Send while locked: exit cannot cancel between taking the sender and
        // publishing the successful acknowledgement. §FS-rhei-evidence.5.4
        ack.send(result).map_err(|_| "intervention receiver is closed".to_string())
    }

    /// A write the channel refused was never queued: the delivery that holds
    /// the writer lock fails it itself, so dropping this must not lock again.
    fn unqueued(mut self) {
        self.settled = true;
    }
}

impl Drop for InterveneAck {
    fn drop(&mut self) {
        if self.settled {
            return;
        }
        // Poisoning cannot leave a delivery waiting either. §FS-rhei-evidence.5.4
        let mut writer = self.writer.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(ack) = writer.pending.take() {
            let _ = ack.send(Err("agent stdin is closed".to_string()));
        }
    }
}
