// What consumes a run's events: the sink every frontend implements, the tee
// that fans one stream out to several, and the sink that drops them.
//
// Its own part because the records say what happened and the sinks decide who
// hears it; the two change for different reasons.

// §AR-source-file-size.3

use std::sync::Arc;

use super::event::RunEvent;

/// Sink that consumes `RunEvent`s. Implementations must be cheap to clone and
/// safe to share across threads (the engine spawns parallel workers).
pub trait EventSink: Send + Sync {
    fn emit(&self, event: RunEvent);

    /// Emit `events` in order, with nothing another thread emits between them
    /// in this sink's stream: a halt line and the record that follows it.
    /// The default suits a sink whose stream numbers nothing. §FS-rhei-run-json.2.1
    fn emit_together(&self, events: Vec<RunEvent>) {
        for event in events {
            self.emit(event);
        }
    }

    /// A process of `task`'s visit `visit`, by the invocation `identity` names,
    /// is about to start. The run spawns only a visit that is not spent, so a
    /// sink that remembers the spent-visit halts it reported forgets that one:
    /// a halt after this is a new spending. Every other sink ignores it.
    /// §FS-rhei-run-json.2.1 §FS-rhei-reset.2.5.3
    fn visit_launched(&self, _task: &str, _visit: u64, _identity: Option<&str>) {}
}

/// Composite sink that forwards every event to each inner sink in order.
#[derive(Clone)]
pub struct Tee {
    inners: Arc<Vec<Arc<dyn EventSink>>>,
}

impl Tee {
    pub fn new(sinks: Vec<Arc<dyn EventSink>>) -> Self {
        Self { inners: Arc::new(sinks) }
    }
}

impl EventSink for Tee {
    fn emit(&self, event: RunEvent) {
        for sink in self.inners.iter() {
            sink.emit(event.clone());
        }
    }

    fn emit_together(&self, events: Vec<RunEvent>) {
        for sink in self.inners.iter() {
            sink.emit_together(events.clone());
        }
    }

    fn visit_launched(&self, task: &str, visit: u64, identity: Option<&str>) {
        for sink in self.inners.iter() {
            sink.visit_launched(task, visit, identity);
        }
    }
}

/// Sink that discards every event. Useful as the default frontend when the
/// engine is responsible for producing stdout (backward-compatible mode).
pub struct NullSink;

impl EventSink for NullSink {
    fn emit(&self, _event: RunEvent) {}
}
