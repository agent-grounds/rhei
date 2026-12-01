//! Delivers a composer's message away from the render thread, so an agent that
//! is not reading its stdin holds the message and never the screen.
//! §FS-rhei-run-tui.1.5.5

use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use crate::rhei_tui::dashboard::InterveneSink;
use crate::rhei_tui::event::{MessageLevel, Slot};

/// How long a message may wait on its agent before the journal says so.
const WAIT_NOTICE: Duration = Duration::from_secs(1);

type Agent = (String, Option<Slot>);

struct Outcome {
    id: u64,
    message: String,
    result: Result<(), String>,
}

struct Pending {
    id: u64,
    agent: Agent,
    bytes: usize,
    since: Instant,
    noted: bool,
}

/// The messages handed to agents and not yet answered for. Each agent gets one
/// worker, so its messages arrive in the order they were sent; the worker goes
/// once its queue is empty.
pub(super) struct Deliveries {
    workers: HashMap<Agent, Sender<(u64, String)>>,
    outcomes_tx: Sender<Outcome>,
    outcomes_rx: Receiver<Outcome>,
    pending: Vec<Pending>,
    next_id: u64,
}

impl Default for Deliveries {
    fn default() -> Self {
        let (outcomes_tx, outcomes_rx) = channel();
        Self { workers: HashMap::new(), outcomes_tx, outcomes_rx, pending: Vec::new(), next_id: 0 }
    }
}

impl Deliveries {
    /// Whether every sent message has been answered for.
    #[cfg(test)]
    pub(super) fn is_idle(&self) -> bool {
        self.pending.is_empty()
    }

    /// Queue `message` for the agent and return at once; [`Deliveries::poll`]
    /// reports what became of it.
    pub(super) fn send(
        &mut self,
        sink: &Arc<dyn InterveneSink>,
        task: &str,
        slot: Option<Slot>,
        message: String,
    ) {
        let id = self.next_id;
        self.next_id += 1;
        let agent: Agent = (task.to_string(), slot);
        self.pending.push(Pending {
            id,
            agent: agent.clone(),
            bytes: message.len(),
            since: Instant::now(),
            noted: false,
        });
        let request = (id, message);
        let request = match self.workers.get(&agent) {
            Some(worker) => match worker.send(request) {
                Ok(()) => return,
                Err(returned) => returned.0,
            },
            None => request,
        };
        let worker = self.spawn_worker(sink.clone(), agent.clone());
        // The receiver was just made and lives in the worker until this sender goes.
        let _ = worker.send(request);
        self.workers.insert(agent, worker);
    }

    fn spawn_worker(&self, sink: Arc<dyn InterveneSink>, agent: Agent) -> Sender<(u64, String)> {
        let (tx, rx) = channel::<(u64, String)>();
        let outcomes = self.outcomes_tx.clone();
        thread::spawn(move || {
            let (task, slot) = agent;
            while let Ok((id, message)) = rx.recv() {
                let result = sink.deliver(Some(&task), slot, &message);
                if outcomes.send(Outcome { id, message, result }).is_err() {
                    break;
                }
            }
        });
        tx
    }

    /// The journal lines owed as of `now`: one per message the agent took or
    /// refused, and one per message waiting past [`WAIT_NOTICE`].
    pub(super) fn poll(&mut self, now: Instant) -> Vec<(MessageLevel, String)> {
        let mut lines = Vec::new();
        while let Ok(outcome) = self.outcomes_rx.try_recv() {
            let Some(index) = self.pending.iter().position(|p| p.id == outcome.id) else {
                continue;
            };
            let task = self.pending.remove(index).agent.0;
            lines.push(match outcome.result {
                Ok(()) => {
                    (MessageLevel::Info, format!("⌨ intervene → {task}: {}", outcome.message))
                }
                Err(reason) => {
                    (MessageLevel::Warn, format!("intervene to {task} failed: {reason}"))
                }
            });
        }
        for pending in self.pending.iter_mut().filter(|p| !p.noted) {
            if now.saturating_duration_since(pending.since) >= WAIT_NOTICE {
                pending.noted = true;
                lines.push((
                    MessageLevel::Info,
                    format!(
                        "⌨ intervene → {}: waiting for the agent to read the message ({} bytes)",
                        pending.agent.0, pending.bytes
                    ),
                ));
            }
        }
        // A worker with nothing left to deliver goes; the next message starts another.
        let pending = &self.pending;
        self.workers.retain(|agent, _| pending.iter().any(|p| &p.agent == agent));
        lines
    }
}
