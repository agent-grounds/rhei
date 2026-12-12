"""Bounded Linux PTY assertions for #803. No wake-up keys during measurements.

§FS-rhei-run-tui.1.5.5 §FS-rhei-run-tui.1.8
Port of the intake's drive.py and observational after-paste.py.
"""
import os
from pathlib import Path
import sys
import termios

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
from support import Run, Unreached, ANSWER_SECS


def require(condition, message):
    if not condition:
        raise AssertionError(message)


def write(run, burst):
    require(os.write(run.fd, burst) == len(burst),
            "infrastructure: PTY did not accept the burst in one write")


def delivered(run, message):
    journal = Path(run.ws, "runtime/interventions.log")
    if not journal.exists():
        return False
    entries = [line.split(" message=", 1)[1] for line in journal.read_text().splitlines()
               if "outcome=delivered message=" in line]
    return (entries.count(message) == 1 and run.got(message)
            and Path(run.out, "stdin").read_text().splitlines().count(message) == 1)


def submitted(run, message, label):
    drawn, done = run.pump(ANSWER_SECS, lambda: delivered(run, message) and not run.unread())
    if not done:
        require(not run.ended() and run.agent_alive(),
                "infrastructure: run/reading agent ended before measurement")
        require(drawn > 0, "infrastructure: no redraws; this is not input starvation")
    run.say(f"{label}: unread={run.unread()}, drawn={drawn}, exact_delivery={done}")
    require(done, f"{label}: complete message must arrive exactly once without wake-up input; "
            f"{run.unread()} terminal bytes unread while TUI drew {drawn} bytes")
    run.wait_for("composer did not close", lambda: not run.shows("intervene → plan.1"))


def control(run):
    run.wait_for("reading agent did not start",
                 lambda: Path(run.out, "agent.started").exists())
    run.wait_for("Flow view missing", lambda: run.shows("surroundings"))
    run.paste("hello")
    submitted(run, "hello", "short-message control")


def open_paste(run):
    write(run, b"m")
    run.wait_for("message composer missing",
                 lambda: run.shows("intervene → plan.1") and not run.unread())
    write(run, b"y" * 3000)
    # Same separate-key scenario as after-paste.py. Do not require the backlog
    # itself: it should disappear after the fix. Continue draining only output.
    run.pump(2)
    run.say(f"separate paste: {run.unread()} terminal bytes unread")


def restored(run):
    run.pump(0.2)
    require(termios.tcgetattr(run.tty) == run.original_termios,
            "Ctrl+C must restore the terminal attributes")
    require(b"\x1b[?1049l" in run.raw, "Ctrl+C must leave the alternate screen")


def interrupt(run, live=True):
    write(run, b"\x03")
    ended = run.pump(ANSWER_SECS, run.ended)[1]
    run.say(f"first Ctrl+C: ended={ended}, unread={run.unread()}")
    require(ended, f"first Ctrl+C must end the run without wake-up input; "
            f"{run.unread()} terminal bytes unread, agent_alive={run.agent_alive()}")
    require(os.waitstatus_to_exitcode(run.status) == 130,
            f"Ctrl+C must exit 130, got {os.waitstatus_to_exitcode(run.status)}")
    restored(run)
    if live:
        require(not run.agent_alive(), "Ctrl+C must reap the reading agent")
        reader = int(Path(run.out, "reader.pid").read_text())
        require(not Path(f"/proc/{reader}").exists(), "Ctrl+C must reap the stdin reader")
        require("**State:** work" in Path(run.ws, "plan.rhei.md").read_text(),
                "Ctrl+C must not transition the task")


def gate(run, message="y" * 3000):
    run.wait_for("gate Flow view missing", lambda: run.shows("surroundings"))
    write(run, b"\r")
    run.wait_for("plain gate block missing", lambda: run.shows("work → completed"))
    write(run, b"1")
    run.wait_for("gate result composer missing", lambda: run.shows("gate result"))
    write(run, message.encode() + b"\r")
    result = Path(run.ws, "runtime/results/plan.1.md")
    done = run.pump(ANSWER_SECS, lambda: result.exists() and message in result.read_text())[1]
    require(done, f"plain gate must submit the complete result on first Enter; "
            f"{run.unread()} terminal bytes unread")
    require(result.read_text() == f"## Result\n\n{message}\n\n",
            f"gate must preserve the exact result, got {result.read_text()!r}")
    ledger = Path(run.ws, "runtime/state-transitions.log").read_text()
    require(ledger.count("plan.1 work@completed") == 1, "gate must transition exactly once")


def exercise(run, name):
    if name == "gate":
        return gate(run)
    control(run)
    if name == "finished":
        Path(run.out, "finish").touch()
        run.wait_for("finished screen missing", lambda: run.shows("[finished — q to quit]"))
        # 'x' is inert; 4094 characters pin the review's per-key redraw delay.
        write(run, b"x" * 4094)
        run.pump(2)
        return interrupt(run, live=False)
    if name in ("enter", "interrupt"):
        open_paste(run)
        if name == "interrupt":
            return interrupt(run)
        write(run, b"\r")
        return submitted(run, "y" * 3000, "first separate Enter")
    if name == "boundary":
        run.paste("a" * 1023)
        submitted(run, "a" * 1023, "1023 characters + Enter control")
        run.paste("y" * 1024)
        return submitted(run, "y" * 1024, "1024 characters + Enter")
    require(name == "burst", f"unknown scenario {name}")
    run.paste("y" * 3000)
    submitted(run, "y" * 3000, "3000 characters + Enter")


def main():
    rhei, work, name = sys.argv[1:]
    if name == "gate":
        short = Run(os.path.abspath(rhei), str(Path(work, "short")), "gate")
        try:
            gate(short, "hello")
            short.say("short plain-gate result control: exact result and one transition")
        finally:
            short.stop()
        work = str(Path(work, "long"))
    run = Run(os.path.abspath(rhei), work, "gate" if name == "gate" else "live")
    try:
        exercise(run, name)
    except (AssertionError, Unreached) as error:
        print(f"{type(error).__name__}: {error}\nLast screen:\n{run.screen.text()}",
              file=sys.stderr)
        return 1 if isinstance(error, AssertionError) else 2
    finally:
        run.stop()
    return 0


if __name__ == "__main__":
    sys.exit(main())
