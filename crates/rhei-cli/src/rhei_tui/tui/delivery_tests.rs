use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use crossterm::event::{KeyCode, KeyModifiers};

use super::input::handle_key_event;
use super::state::UiState;
use super::tests::state_with_plan;
use crate::rhei_tui::dashboard::InterveneSink;
use crate::rhei_tui::event::{MessageLevel, RunEvent, Slot};

// §FS-rhei-run-tui.1.5.5: a sent message never holds the screen.

/// An agent that takes a message only when the test lets it, as one busy in a
/// tool call does, and refuses it when told to.
struct HeldAgent {
    release: Mutex<Receiver<Result<(), String>>>,
    delivered: Mutex<Vec<String>>,
}

impl HeldAgent {
    fn new() -> (Arc<Self>, Sender<Result<(), String>>) {
        let (tx, rx) = channel();
        (Arc::new(Self { release: Mutex::new(rx), delivered: Mutex::new(Vec::new()) }), tx)
    }
}

impl InterveneSink for HeldAgent {
    fn deliver(
        &self,
        _task_id: Option<&str>,
        _slot: Option<Slot>,
        message: &str,
    ) -> Result<(), String> {
        let release = self.release.lock().unwrap();
        match release.recv_timeout(Duration::from_secs(5)) {
            Ok(Ok(())) => {
                self.delivered.lock().unwrap().push(message.to_string());
                Ok(())
            }
            Ok(Err(reason)) => Err(reason),
            Err(_) => Err("the test never released the agent".to_string()),
        }
    }

    fn reachable(&self, _task_id: &str, _slot: Option<Slot>) -> bool {
        true
    }
}

fn running_agent(sink: Arc<dyn InterveneSink>) -> UiState {
    let mut state = state_with_plan();
    state.intervene = Some(sink);
    state.apply(&RunEvent::SlotAssigned {
        slot: 0,
        task: "1".into(),
        from: "in-progress".into(),
        to: "in-progress".into(),
        agent: Some("claude-code".into()),
        template_context: None,
        log_path: PathBuf::from("1.log"),
        started_at: Instant::now(),
        wall_clock: SystemTime::now(),
    });
    state.select_task("1");
    state
}

fn press(state: &mut UiState, code: KeyCode) {
    handle_key_event(state, code, KeyModifiers::NONE);
}

/// Type `message` into a fresh composer and press `Enter`, returning how long
/// `Enter` held the render thread.
fn send(state: &mut UiState, message: &str) -> Duration {
    press(state, KeyCode::Char('m'));
    assert!(state.composer.is_some(), "the composer opens on a reachable agent");
    for ch in message.chars() {
        press(state, KeyCode::Char(ch));
    }
    let enter = Instant::now();
    press(state, KeyCode::Enter);
    enter.elapsed()
}

/// Poll as the render loop does until every sent message is answered for.
fn settle(state: &mut UiState) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !state.deliveries.is_idle() {
        assert!(Instant::now() < deadline, "the sent messages were never answered for");
        state.poll_deliveries(Instant::now());
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn journal(state: &UiState) -> Vec<(MessageLevel, String)> {
    state.journal.iter().map(|entry| (entry.level, entry.text.clone())).collect()
}

#[test]
fn intervene_composer_delivers_message() {
    let (agent, release) = HeldAgent::new();
    let mut state = running_agent(agent.clone());
    release.send(Ok(())).unwrap();
    send(&mut state, "ping");
    assert!(state.composer.is_none());
    settle(&mut state);
    assert_eq!(agent.delivered.lock().unwrap().as_slice(), ["ping".to_string()]);
    assert_eq!(
        journal(&state).last().cloned(),
        Some((MessageLevel::Info, "⌨ intervene → 1: ping".to_string()))
    );
}

/// The freeze in rhei#801: an agent busy in a tool call held `Enter`, and with
/// it every key, `Ctrl+C` included, until it read the message.
#[test]
fn enter_returns_while_the_agent_holds_the_message() {
    let (agent, release) = HeldAgent::new();
    let mut state = running_agent(agent.clone());
    let held = send(&mut state, "a long message");
    assert!(held < Duration::from_secs(1), "Enter held the render thread for {held:?}");

    state.poll_deliveries(Instant::now());
    assert!(
        !journal(&state).iter().any(|(_, text)| text.starts_with("⌨ intervene → 1: a long")),
        "the journal said the message was delivered before the agent took it"
    );

    release.send(Ok(())).unwrap();
    settle(&mut state);
    assert_eq!(agent.delivered.lock().unwrap().as_slice(), ["a long message".to_string()]);
}

#[test]
fn a_message_the_agent_holds_is_said_to_wait_once() {
    let (agent, release) = HeldAgent::new();
    let mut state = running_agent(agent);
    send(&mut state, "hello");

    state.poll_deliveries(Instant::now() + Duration::from_secs(2));
    state.poll_deliveries(Instant::now() + Duration::from_secs(3));
    let waiting: Vec<_> =
        journal(&state).into_iter().filter(|(_, text)| text.contains("waiting")).collect();
    assert_eq!(
        waiting,
        [(
            MessageLevel::Info,
            "⌨ intervene → 1: waiting for the agent to read the message (5 bytes)".to_string()
        )]
    );

    release.send(Ok(())).unwrap();
    settle(&mut state);
}

/// The run cancels a message its agent never took when the agent ends; the
/// journal says so rather than nothing. §FS-rhei-evidence.5.4
#[test]
fn a_message_the_run_cancels_is_echoed_as_failed() {
    let (agent, release) = HeldAgent::new();
    let mut state = running_agent(agent);
    send(&mut state, "too late");
    release.send(Err("agent stdin is closed".to_string())).unwrap();
    settle(&mut state);
    assert_eq!(
        journal(&state).last().cloned(),
        Some((MessageLevel::Warn, "intervene to 1 failed: agent stdin is closed".to_string()))
    );
}

#[test]
fn messages_to_one_agent_arrive_in_the_order_they_were_sent() {
    let (agent, release) = HeldAgent::new();
    let mut state = running_agent(agent.clone());
    for message in ["one", "two", "three"] {
        send(&mut state, message);
    }
    for _ in 0..3 {
        release.send(Ok(())).unwrap();
    }
    settle(&mut state);
    assert_eq!(agent.delivered.lock().unwrap().as_slice(), ["one", "two", "three"]);

    // A message after the queue emptied starts a new worker and still arrives.
    release.send(Ok(())).unwrap();
    send(&mut state, "four");
    settle(&mut state);
    assert_eq!(agent.delivered.lock().unwrap().last().map(String::as_str), Some("four"));
}
