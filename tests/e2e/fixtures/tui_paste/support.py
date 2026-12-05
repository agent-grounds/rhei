"""Real PTY fixture ported from the rhei.148 intake drive.py for #803.

§FS-rhei-run-tui.1.5.5 §FS-rhei-run-tui.1.8
The slave stays open to measure unread input and restored terminal attributes.
"""
import codecs
import fcntl
import os
import re
import select
import signal
import struct
import termios
import time

ROWS, COLS = 40, 130
ANSWER_SECS = float(os.environ.get("PASTE_FIXTURE_MARGIN", "60"))
AGENT_SECS = 120    # the agent outlives the whole script

SETTINGS = """{ "defaults": { "agent": "reader" },
  "agents": { "reader": { "command": ["bash", "%s"],
                          "stdin_prompt": true, "intervene_stdin": true, "timeout": "5m" } } }
"""
STATES = """name: repro-148
version: 1
states:
  work: { initial: true, agent: reader, instructions: Do the work. }
  completed: { final: true }
transitions:
  - { from: work, to: completed }
"""
PLAN = """# Rhei: Repro 148

## Tasks

### Task 1: An agent that can be messaged
**State:** work
"""


class Unreached(Exception):
    pass


class Screen:
    """Just enough of a terminal to read the text ratatui leaves on it."""

    CSI = re.compile(r"\x1b\[([?>=]?)([0-9;:]*)([@-~])")

    def __init__(self):
        self.clear()
        self.r = self.c = 0
        self.tail = ""

    def clear(self):
        self.cells = [[" "] * COLS for _ in range(ROWS)]

    def feed(self, text):
        text, self.tail, i = self.tail + text, "", 0
        while i < len(text):
            ch = text[i]
            if ch == "\x1b":
                m = self.CSI.match(text, i)
                if m:
                    self.csi(*m.groups())
                    i = m.end()
                elif text[i + 1:i + 2] in ("", "["):
                    self.tail = text[i:]    # cut in the middle of a sequence
                    return
                else:
                    i += 2
                continue
            if ch == "\r":
                self.c = 0
            elif ch == "\n":
                self.r = min(self.r + 1, ROWS - 1)
            elif ch >= " ":
                if self.r < ROWS and self.c < COLS:
                    self.cells[self.r][self.c] = ch
                self.c += 1
            i += 1

    def csi(self, private, params, final):
        nums = [int(p) if p.isdigit() else 0 for p in params.split(";")]
        if private:
            if nums[0] == 1049:             # the alternate screen starts empty
                self.clear()
        elif final == "H":
            self.r = max(nums[0], 1) - 1
            self.c = (max(nums[1], 1) if len(nums) > 1 else 1) - 1
        elif final == "J" and nums[0] == 2:
            self.clear()

    def text(self):
        return "\n".join("".join(row).rstrip() for row in self.cells)


class Run:
    """`rhei run` with its TUI on a pseudo-terminal of its own."""

    def __init__(self, rhei, work, mode="live"):
        here = os.path.dirname(os.path.abspath(__file__))
        self.ws, self.out = f"{work}/ws", f"{work}/out"
        for d in (f"{work}/home", f"{work}/state", self.out, f"{self.ws}/.agent-grounds/rhei"):
            os.makedirs(d)
        states = STATES
        plan = PLAN
        if mode == "gate":
            states = STATES.replace("work: { initial: true, agent: reader, instructions: Do the work. }",
                                    "work: { initial: true, gating: true }")
        for name, body in (
            (".agent-grounds/rhei/settings.json", SETTINGS % f"{here}/agent.sh"),
            ("states.yaml", states),
            ("plan.rhei.md", plan),
        ):
            with open(f"{self.ws}/{name}", "w") as f:
                f.write(body)
        # A surrounding rhei run must not leak in.
        env = {k: v for k, v in os.environ.items()
               if not k.startswith(("RHEI_", "GIT_", "XDG_"))}
        env.update(HOME=f"{work}/home", XDG_STATE_HOME=f"{work}/state", TERM="xterm-256color",
                   REPRO_OUT=self.out, REPRO_AGENT_SECS=str(AGENT_SECS))
        self.screen = Screen()
        self.raw = bytearray()
        self.decoder = codecs.getincrementaldecoder("utf-8")("replace")
        self.eof, self.status, self.t0 = False, None, time.monotonic()
        # The terminal's own end stays open here too, to count the bytes that
        # rhei has not read yet.
        self.fd, self.tty = os.openpty()
        self.original_termios = termios.tcgetattr(self.tty)
        fcntl.ioctl(self.tty, termios.TIOCSWINSZ, struct.pack("HHHH", ROWS, COLS, 0, 0))
        self.pid = os.fork()
        if self.pid == 0:
            os.setsid()
            fcntl.ioctl(self.tty, termios.TIOCSCTTY, 0)
            for std in (0, 1, 2):
                os.dup2(self.tty, std)
            os.closerange(3, 64)
            os.chdir(self.ws)
            os.execve(rhei, [rhei, "run", "plan.rhei.md", "--state-machine", "states.yaml",
                            "--no-dashboard"], env)

    def pump(self, seconds, until=None):
        """Read the TUI's output for up to `seconds`, or until `until()` holds.
        Returns (bytes the TUI drew, whether it held)."""
        total, end = 0, time.monotonic() + seconds
        while True:
            if until and until():
                return total, True
            left = end - time.monotonic()
            if left <= 0:
                return total, False
            if self.eof:
                time.sleep(min(left, 0.1))
                continue
            if select.select([self.fd], [], [], min(left, 0.1))[0]:
                try:
                    data = os.read(self.fd, 65536)
                except OSError:
                    data = b""
                self.eof = not data
                total += len(data)
                self.raw.extend(data)
                self.screen.feed(self.decoder.decode(data))

    def wait_for(self, what, until):
        if not self.pump(ANSWER_SECS, until)[1]:
            raise Unreached(what)

    def unread(self):
        """Bytes typed that rhei has not read from its terminal."""
        return struct.unpack("i", fcntl.ioctl(self.tty, termios.FIONREAD, b"\0" * 4))[0]

    def shows(self, text):
        return text in self.screen.text()

    def got(self, message):
        """Whether `message` is on the stdin of the agent, whole."""
        try:
            with open(f"{self.out}/stdin") as f:
                return message in f.read()
        except OSError:
            return False

    def agent_alive(self):
        try:
            with open(f"{self.out}/agent.pid") as f:
                os.kill(int(f.read()), 0)
        except (OSError, ValueError):
            return False
        return True

    def ended(self):
        if self.status is None:
            done, status = os.waitpid(self.pid, os.WNOHANG)
            if done:
                self.status = status
        return self.status is not None

    def stop(self):
        for sig, grace in ((signal.SIGINT, 5), (signal.SIGTERM, 3), (signal.SIGKILL, 3)):
            if self.ended():
                break
            os.kill(self.pid, sig)
            self.pump(grace, self.ended)
        if self.agent_alive():
            with open(f"{self.out}/agent.pid") as f:
                agent = int(f.read())
            try:
                os.killpg(agent, signal.SIGKILL)
            except ProcessLookupError:
                pass
        os.close(self.fd)
        os.close(self.tty)

    def say(self, text):
        print(f"  [{time.monotonic() - self.t0:5.1f}s] {text}", flush=True)

    def paste(self, message):
        """Open the composer, then send `message` and Enter in one write."""
        os.write(self.fd, b"m")
        self.wait_for("'m' did not open the message composer",
                      lambda: self.shows("intervene → plan.1") and not self.unread())
        burst = message.encode() + b"\r"
        if os.write(self.fd, burst) != len(burst):
            raise Unreached(f"the terminal did not take {len(burst)} bytes in one write")
        return len(burst)
