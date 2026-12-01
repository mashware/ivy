"""Probe an ordinary Gentle TUI; this is experimental instrumentation, not an Ivy adapter."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import pty
import select
import shlex
import signal
import subprocess
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


def wait_for(predicate, description, timeout=20):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        result = predicate()
        if result:
            return result
        time.sleep(0.1)
    raise AssertionError(f"Timed out: {description}")


def records(directory):
    result = []
    for path in directory.glob("producer-*.jsonl"):
        text = path.read_text()
        lines = text.splitlines()
        if text and not text.endswith("\n"):
            lines = lines[:-1]
        for line in lines:
            result.append(json.loads(line))
    return result


def user_messages(body):
    return ["".join(block.get("text", "") for block in message.get("content", []) if block.get("type") == "text")
            if isinstance(message.get("content"), list) else str(message.get("content", ""))
            for message in body["messages"] if message.get("role") == "user"]


def signal_owned(fd, sig):
    try:
        signal.pidfd_send_signal(fd, sig)
    except ProcessLookupError:
        pass  # The owned process can exit between polling and signaling.


class PanelClient:
    def __init__(self, binary, env):
        self.process = subprocess.Popen([str(binary)], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        self.serial = 0
        try:
            answer = self.request("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "panel-proof-controller", "version": "1"}})
            assert not answer.get("error"), answer
            self.process.stdin.write(b'{"jsonrpc":"2.0","method":"notifications/initialized"}\n')
            self.process.stdin.flush()
        except BaseException:
            self.close()
            raise

    def request(self, method, params):
        self.serial += 1
        self.process.stdin.write((json.dumps({"jsonrpc": "2.0", "id": self.serial, "method": method, "params": params}) + "\n").encode())
        self.process.stdin.flush()
        if not select.select([self.process.stdout], [], [], 10)[0]:
            raise AssertionError("Panel bridge response deadline exceeded")
        result = json.loads(self.process.stdout.readline())
        assert result.get("id") == self.serial, result
        return result

    def call(self, name, args=None):
        return self.request("tools/call", {"name": name, "arguments": args or {}})

    def close(self):
        try:
            if not self.process.stdin.closed:
                self.process.stdin.close()
        except BrokenPipeError:
            pass
        try:
            self.process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            self.process.kill()
            self.process.wait()


def isolated(root, evidence, node, nonce):
    home = root / "home"
    agent = root / "agent"
    config = root / "config"
    project = root / "project with spaces"
    panel = root / "synthetic-capability-panel"
    for path in (home, agent, config, project, panel):
        path.mkdir(parents=True, mode=0o700)
    settings = {
        "extensions": ["-builtin:codemode", str(Path(__file__).with_name("panel-proof.ts").resolve())],
        "tuiMode": "fullscreen",
        "defaultProvider": "ivy-local", "defaultModel": "fixture",
    }
    (agent / "settings.json").write_text(json.dumps(settings))
    provider = {
        "baseUrl": "http://127.0.0.1:9/v1", "api": "openai-completions", "apiKey": "local-fixture",
        "models": [{"id": "fixture", "name": "fixture", "reasoning": False,
                    "input": ["text"], "contextWindow": 64000, "maxTokens": 4096}],
    }
    (agent / "models.json").write_text(json.dumps({"providers": {"ivy-local": provider}}))
    env = {
        "HOME": str(home), "PATH": f"{node.parent}:/home/linuxbrew/.linuxbrew/bin:/usr/bin:/bin",
        "XDG_CONFIG_HOME": str(config), "XDG_CACHE_HOME": str(root / "cache"),
        "XDG_DATA_HOME": str(root / "data"), "TERM": "xterm-256color", "LANG": "C.UTF-8",
        "PI_OFFLINE": "1", "GENTLE_SHELL_NO_AUTO_SETUP": "1",
        "GENTLE_PI_CONFIG_HOME": str(root / "gentle-config"),
        "IVY_PROOF_EVIDENCE": str(evidence), "IVY_PROOF_NONCE": nonce,
        "IVY_PROOF_EDITOR_DIAGNOSTICS": "1",
        "PANEL_ID": "synthetic-capability-only", "PANEL_DIR": str(panel),
    }
    return agent, project, env


def capability(args):
    evidence = args.evidence.resolve()
    evidence.mkdir(parents=True, exist_ok=False, mode=0o700)
    root = Path(tempfile.mkdtemp(prefix="ivy-gentle-tui-proof-"))
    (evidence / "owned-paths.json").write_text(json.dumps({"scratch": str(root), "evidence": str(evidence)}, indent=2))
    node = args.node.resolve()
    launcher = args.launcher.resolve()
    agent, project, env = isolated(root, evidence, node, "capability-check")
    master, slave = pty.openpty()
    # A real PTY is necessary for TUI admission; stdout records are not a state protocol.
    import fcntl
    import struct
    import termios
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 50, 180, 0, 0))
    command = [str(node), str(launcher), "--home", str(agent)]
    process = subprocess.Popen(
        command, cwd=project, env=env, stdin=slave, stdout=slave, stderr=slave,
        start_new_session=True,
        preexec_fn=lambda: fcntl.ioctl(0, termios.TIOCSCTTY, 0),
    )
    os.close(slave)
    transcript = bytearray()

    def observe(kind):
        if select.select([master], [], [], 0.05)[0]:
            try:
                transcript.extend(os.read(master, 131072))
            except OSError:
                pass
        return next((row for row in records(evidence) if row["kind"] == kind), None)

    try:
        bound = wait_for(lambda: observe("bound"), "ordinary-TUI owner service")
        assert bound["snapshot"]["identity"]["mode"] == "tui", bound
        nonce = os.urandom(12).hex()
        (evidence / "sent-input.json").write_text(json.dumps({"nonce": nonce, "at": time.time()}))
        os.write(master, ("/ivy-proof-receipt " + nonce).encode())
        wait_for(
            lambda: next((row for row in records(evidence) if row["kind"] == "editor" and row.get("text", "").endswith(nonce)), None)
            or observe("never-a-receipt"),
            "typed text present in the real editor",
        )
        os.write(master, b"\r")
        receipt = wait_for(lambda: observe("input"), "Gentle command-handler input receipt")
        assert receipt["text"] == nonce, receipt
        assert receipt["sessionId"] == bound["snapshot"]["identity"]["sessionId"]
        result = {
            "status": "capability_pass_only", "ordinary_tui": True,
            "service_schema": "gentle-pi.desktop-session-service/v1", "input_receipt": True,
            "real_ivy_pane": False, "desktop_focus": False, "provider_calls": 0,
            "argv": command, "node_sha256": hashlib.sha256(node.read_bytes()).hexdigest(),
            "launcher_sha256": hashlib.sha256(launcher.read_bytes()).hexdigest(),
        }
        (evidence / "result.json").write_text(json.dumps(result, indent=2))
        print(json.dumps(result), flush=True)
    finally:
        if process.poll() is None:
            os.killpg(process.pid, signal.SIGTERM)
            try:
                process.wait(timeout=8)
            except subprocess.TimeoutExpired:
                os.killpg(process.pid, signal.SIGKILL)
                process.wait()
        os.close(master)
        (evidence / "tui-output.bin").write_bytes(transcript)
        (evidence / "cleanup.json").write_text(json.dumps({"root_process_exited": process.returncode is not None, "exit_code": process.returncode}))


def desktop(args):
    from PIL import ImageGrab

    evidence = args.evidence.resolve()
    evidence.mkdir(parents=True, exist_ok=False, mode=0o700)
    root = Path(tempfile.mkdtemp(prefix="ivy-gentle-desktop-proof-"))
    (evidence / "owned-paths.json").write_text(json.dumps({"scratch": str(root), "evidence": str(evidence)}, indent=2))
    node, launcher = args.node.resolve(), args.launcher.resolve()
    toolroot = args.gui_tools.resolve()
    app = args.app.resolve()
    bridge = args.bridge.resolve()
    producers = evidence / "producers"
    producers.mkdir(mode=0o700)
    env = {
        "HOME": str(root / "home"), "PATH": f"{node.parent}:/home/linuxbrew/.linuxbrew/bin:/usr/bin:/bin",
        "XDG_CONFIG_HOME": str(root / "config"), "XDG_CACHE_HOME": str(root / "cache"),
        "XDG_DATA_HOME": str(root / "data"), "XDG_RUNTIME_DIR": str(root / "runtime"),
        "SHELL": "/bin/bash", "TERM": "xterm-256color", "LANG": "C.UTF-8",
        "LD_LIBRARY_PATH": str(toolroot / "usr/lib/x86_64-linux-gnu"), "LIBGL_ALWAYS_SOFTWARE": "1",
        "PI_OFFLINE": "1", "GENTLE_SHELL_NO_AUTO_SETUP": "1", "IVY_PROOF_ROOT": str(root),
        "IVY_PROOF_EVIDENCE": str(producers), "IVY_PROOF_BRIDGE": str(bridge),
        "IVY_PROOF_NONCE": os.urandom(16).hex(),
        "IVY_PROOF_EDITOR_DIAGNOSTICS": "1",
    }
    for path in (root / "home", root / "config/ivy", root / "cache", root / "data", root / "runtime"):
        path.mkdir(parents=True, mode=0o700)
    (root / "config/ivy/config").write_text("version=2\nstartup.restore=none\nsize=10\ngentle.enabled=on\n")
    private_bin = root / "bin"
    private_bin.mkdir(mode=0o700)
    pi_cli = launcher.parents[2] / "@earendil-works/pi-coding-agent/dist/bundle/cli.js"
    assert pi_cli.is_file(), "The probe requires the adjacent pinned Pi CLI"
    pi_wrapper = private_bin / "pi"
    pi_wrapper.write_text("#!/bin/sh\nexec " + shlex.quote(str(node)) + " " + shlex.quote(str(pi_cli)) + ' "$@"\n')
    pi_wrapper.chmod(0o700)
    env["PATH"] = str(private_bin) + ":" + env["PATH"]
    projects = [root / "A/project with spaces", root / "B/project with spaces"]
    for project in projects:
        project.mkdir(parents=True)
        subprocess.run(["/usr/bin/git", "init", "--quiet", str(project)], check=True, env=env)
        subprocess.run(["/usr/bin/git", "-C", str(project), "-c", "user.name=Ivy proof", "-c", "user.email=proof@example.invalid", "commit", "--quiet", "--allow-empty", "-m", "Initialize isolated fixture"], check=True, env=env)

    request_lock = threading.Lock()
    class Model(BaseHTTPRequestHandler):
        def do_POST(self):
            body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
            with request_lock:
                with (evidence / "model-requests.jsonl").open("a") as log:
                    log.write(json.dumps({"at": time.time(), "path": self.path, "body": body}) + "\n")
            self.send_response(200)
            self.send_header("Content-Type", "text/event-stream")
            self.send_header("Connection", "close")
            self.end_headers()
            time.sleep(0.35)
            messages = body["messages"]
            users = user_messages(body)
            helper = bool(users and "HELPER_PROOF" in users[-1])
            marker = next((value for value in reversed(users) if value.startswith("STATE_A_")), None)
            delta, finish = {"role": "assistant", "content": "Local helper response" if helper else "Local proof response"}, "stop"
            if helper:
                time.sleep(0.7)
            elif marker:
                tag = marker.split()[0]
                actions = [
                    ("todo", {"action": "write", "tasks": [{"title": "Observe live fixture state", "status": "in_progress"}]}),
                    ("write", {"path": "proof-created.txt", "content": tag + "\n"}),
                    ("ask_user_choice", {"question": "Continue the isolated state proof? " + tag,
                        "options": [{"label": "Continue proof", "description": "Continue this local test", "value": "continue-proof"},
                                    {"label": "Cancel proof", "description": "Stop this local test", "value": "cancel-proof"}], "allowCustomResponse": False}),
                    ("subagent_run", {"agent": "gentle-ai-explore", "task": "HELPER_PROOF: return a short local fixture observation without editing files.", "label": "Observe local fixture", "mode": "background"}),
                    ("bash_background", {"command": "sleep 2", "label": "Local proof job"}),
                    ("todo", {"action": "update", "id": 1, "status": "done"}),
                ]
                prefix = "state-" + tag + "-"
                step = sum(message.get("role") == "tool" and str(message.get("tool_call_id", "")).startswith(prefix) for message in messages)
                if step < len(actions):
                    name, parameters = actions[step]
                    delta = {"role": "assistant", "tool_calls": [{"index": 0, "id": prefix + str(step), "type": "function", "function": {"name": name, "arguments": json.dumps(parameters)}}]}
                    finish = "tool_calls"
            for delta, reason in [(delta, None), ({}, finish)]:
                event = {"id": "fixture", "object": "chat.completion.chunk", "created": 1700000000,
                         "model": "fixture", "choices": [{"index": 0, "delta": delta, "finish_reason": reason}]}
                self.wfile.write(("data: " + json.dumps(event) + "\n\n").encode())
                self.wfile.flush()
            self.wfile.write(b"data: [DONE]\n\n")
            self.wfile.flush()
            self.close_connection = True

        def log_message(self, *_):
            pass

    server = ThreadingHTTPServer(("127.0.0.1", 0), Model)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    config = {
        "node": str(node), "launcher": str(launcher),
        "extension": str(Path(__file__).with_name("panel-proof.ts").resolve()), "port": server.server_port,
    }
    (root / "run-config.json").write_text(json.dumps(config))
    wrapper = root / "launch-gentle"
    wrapper.write_text('''#!/usr/bin/python3
import json, os
from pathlib import Path
root = Path(os.environ["IVY_PROOF_ROOT"])
c = json.loads((root / "run-config.json").read_text())
assert os.environ.get("PANEL_ID") and os.environ.get("PANEL_DIR"), "No inherited Ivy pane"
agent = root / "agents" / os.environ["PANEL_ID"]
agent.mkdir(parents=True, mode=0o700)
(agent / "settings.json").write_text(json.dumps({"defaultProvider":"ivy-local","defaultModel":"fixture","extensions":["-builtin:codemode",c["extension"]],"tuiMode":"fullscreen"}))
provider = {"baseUrl":"http://127.0.0.1:"+str(c["port"])+"/v1","api":"openai-completions","apiKey":"local-fixture","models":[{"id":"fixture","name":"fixture","reasoning":False,"input":["text"],"contextWindow":64000,"maxTokens":4096}]}
(agent / "models.json").write_text(json.dumps({"providers":{"ivy-local":provider}}))
os.environ["GENTLE_PI_CONFIG_HOME"] = str(root / "gentle-config" / os.environ["PANEL_ID"])
os.execv(c["node"], [c["node"], c["launcher"], "--home", str(agent)])
''')
    wrapper.chmod(0o700)
    procs, handles, identities, clients = [], {}, {}, []

    def remember(pid):
        if pid in handles:
            return
        try:
            fd = os.pidfd_open(pid)
            p = Path("/proc") / str(pid)
            identity = {"exe": os.readlink(p / "exe"), "cwd": os.readlink(p / "cwd"),
                        "argv": (p / "cmdline").read_bytes().decode().split("\0")}
            handles[pid], identities[str(pid)] = fd, identity
        except (OSError, ValueError):
            pass

    def descendants(pid):
        try:
            children = (Path("/proc") / str(pid) / "task" / str(pid) / "children").read_text().split()
        except OSError:
            return
        for value in children:
            child = int(value)
            remember(child)
            descendants(child)

    def xdo(*command):
        with (evidence / "desktop-input.jsonl").open("a") as log:
            log.write(json.dumps({"at": time.time(), "command": command}) + "\n")
        result = subprocess.run([str(toolroot / "usr/bin/xdotool"), *map(str, command)], env=env, capture_output=True, text=True, timeout=10)
        with (evidence / "desktop-results.jsonl").open("a") as log:
            log.write(json.dumps({"command": command, "returncode": result.returncode, "stdout": result.stdout, "stderr": result.stderr}) + "\n")
        if result.returncode and command[0] != "search":
            result.check_returncode()
        if len(procs) > 1:
            descendants(procs[1].pid)
        return result.stdout.strip()

    def keys(text):
        before = int(time.time() * 1000)
        xdo("type", "--clearmodifiers", "--delay", "20", "--", text)
        if text.startswith(("/ivy-proof-", "OWNER_", "STATE_A_")) or text in ("/new", "/quit"):
            wait_for(lambda: any(row["kind"] == "editor" and row["at"] >= before and row.get("text") == text for row in records(producers)), "exact command in TUI editor: " + text)
        xdo("key", "Return")

    def find(kind, exclude=()):
        if len(procs) > 1:
            descendants(procs[1].pid)
        return next((row for row in records(producers) if row["kind"] == kind and row.get("pid") not in exclude), None)

    def session_rows(session_id, kind):
        return [row for row in records(producers) if row["kind"] == kind and
                (row.get("sessionId") == session_id or row.get("snapshot", {}).get("identity", {}).get("sessionId") == session_id)]

    def control(owner):
        client = PanelClient(bridge, {**env, "PANEL_ID": owner["panelId"], "PANEL_DIR": owner["panelDir"]})
        clients.append(client)
        remember(client.process.pid)
        return client

    try:
        rd, wr = os.pipe()
        display = subprocess.Popen([str(toolroot / "usr/bin/Xvfb"), "-displayfd", str(wr), "-screen", "0", "1600x1000x24", "-nolisten", "tcp", "-ac", "-fp", "built-ins"], env=env, pass_fds=(wr,), stdout=(evidence / "xvfb.log").open("w"), stderr=subprocess.STDOUT, start_new_session=True)
        procs.append(display)
        remember(display.pid)
        os.close(wr)
        assert select.select([rd], [], [], 15)[0], "No private X display"
        env["DISPLAY"] = ":" + os.read(rd, 100).decode().strip()
        os.close(rd)
        window = subprocess.Popen([str(app)], cwd=projects[0], env=env, stdout=(evidence / "app.log").open("w"), stderr=subprocess.STDOUT, start_new_session=True)
        procs.append(window)
        remember(window.pid)
        wid = wait_for(lambda: xdo("search", "--onlyvisible", "--pid", window.pid), "mapped Ivy window")
        xdo("windowsize", wid, "1580", "960")
        xdo("windowmove", wid, "0", "0")
        xdo("windowfocus", wid)
        time.sleep(0.5)
        xdo("mousemove", "140", "200", "click", "1")
        keys("cd " + repr(str(projects[0])))
        keys(str(wrapper))
        first = wait_for(lambda: find("start"), "first actual Ivy-owned TUI")
        wait_for(lambda: find("bound"), "first TUI producer service")
        ImageGrab.grab(xdisplay=env["DISPLAY"]).save(evidence / "01-first-tui.png")
        xdo("mousemove", "150", "900", "click", "1")
        nonce = os.urandom(12).hex()
        keys("/ivy-proof-receipt " + nonce)
        receipt = wait_for(lambda: next((row for row in records(producers) if row["kind"] == "input" and row.get("text") == nonce), None), "actual desktop command-handler receipt")
        assert receipt["sessionId"] == first["sessionId"], receipt
        keys("/ivy-proof-publish")
        publication = wait_for(lambda: find("publication"), "actual owning panel publication")
        assert not publication["answer"].get("error") and not publication["answer"].get("result", {}).get("isError"), publication
        time.sleep(0.3)
        ImageGrab.grab(xdisplay=env["DISPLAY"]).save(evidence / "02-first-panel.png")
        xdo("key", "ctrl+shift+d")
        time.sleep(0.4)
        xdo("mousemove", "1000", "200", "click", "1")
        keys("cd " + repr(str(projects[1])))
        keys(str(wrapper))
        second = wait_for(lambda: find("start", (first["pid"],)), "second actual Ivy-owned TUI")
        assert second["panelId"] != first["panelId"] and second["sessionId"] != first["sessionId"], second
        wait_for(lambda: session_rows(second["sessionId"], "bound"), "second producer service")
        time.sleep(0.3)

        reader_a = control(first)
        holder_b = control(second)
        foreign = {"v": 1, "lines": ["OTHER PRODUCER MUST REMAIN"], "phase": "Other owner"}
        answer = holder_b.call("panel_set", {"source": "other-proof-owner", "document": foreign})
        assert not answer.get("error") and not answer.get("result", {}).get("isError"), answer
        before = holder_b.call("panel_get")
        xdo("mousemove", "900", "900", "click", "1")
        keys("/ivy-proof-publish")
        refused = wait_for(lambda: session_rows(second["sessionId"], "publication"), "competing owner refusal")[-1]
        assert refused["answer"].get("result", {}).get("isError"), refused
        assert "other-proof-owner" in json.dumps(refused["answer"]), refused
        wait_for(lambda: any(not row["publishing"] for row in session_rows(second["sessionId"], "publish-command")), "publisher stopped after refusal")
        after = holder_b.call("panel_get")
        assert before.get("result") == after.get("result"), (before, after)
        (evidence / "holder-refusal.json").write_text(json.dumps({"before": before, "refused": refused, "after": after}, indent=2))
        holder_b.close()
        clients.remove(holder_b)
        keys("/ivy-proof-publish")
        accepted = wait_for(lambda: next((row for row in session_rows(second["sessionId"], "publication") if not row["answer"].get("result", {}).get("isError")), None), "publication after explicit holder release")
        assert accepted["panelId"] == second["panelId"]
        reader_b = control(second)

        requests = []
        for owner, x, label in [(first, 100, "A"), (second, 900, "B"), (first, 100, "A_FOLLOW")]:
            nonce = "OWNER_" + label + "_" + os.urandom(8).hex()
            before_snapshots = len(session_rows(owner["sessionId"], "snapshot"))
            xdo("mousemove", str(x), "900", "click", "1")
            keys(nonce)
            wait_for(lambda: next((row for row in session_rows(owner["sessionId"], "user-input") if row.get("text") == nonce), None), "session-scoped user input " + label)
            wait_for(lambda: (evidence / "model-requests.jsonl").exists() and any(nonce in line for line in (evidence / "model-requests.jsonl").read_text().splitlines()), "local model receipt " + label)
            def working_then_idle():
                states = [row["snapshot"]["activity"]["state"] for row in session_rows(owner["sessionId"], "snapshot")[before_snapshots:]]
                return "working" in states and "idle" in states[states.index("working") + 1:]
            wait_for(working_then_idle, "working then settled producer " + label)
            other = second if owner is first else first
            assert not any(row.get("text") == nonce for row in session_rows(other["sessionId"], "user-input")), "Input crossed sessions"
            requests.append({"label": label, "nonce": nonce, "sessionId": owner["sessionId"], "panelId": owner["panelId"]})
        (evidence / "input-ownership.json").write_text(json.dumps(requests, indent=2))
        panels = {"A": reader_a.call("panel_get"), "B": reader_b.call("panel_get")}
        for label, owner, other in [("A", first, second), ("B", second, first)]:
            document = json.loads(panels[label]["result"]["content"][0]["text"])
            body = json.dumps(document)
            assert owner["sessionId"] in body and other["sessionId"] not in body, panels
            assert document.get("attention") != "done", document
        (evidence / "panel-readback.json").write_text(json.dumps(panels, indent=2))
        ImageGrab.grab(xdisplay=env["DISPLAY"]).save(evidence / "03-two-owned-panels.png")
        state_marker = "STATE_A_" + os.urandom(8).hex()
        xdo("mousemove", "100", "900", "click", "1")
        keys(state_marker)
        question = wait_for(lambda: next((row for row in session_rows(first["sessionId"], "snapshot") if row["snapshot"].get("pendingQuestion") and state_marker in json.dumps(row["snapshot"]["pendingQuestion"])), None), "real Gentle question")
        wait_for(lambda: next((row for row in session_rows(first["sessionId"], "publication") if row["document"].get("attention") == "wait"), None), "question attention in owning panel")
        question_panel = reader_a.call("panel_get")
        assert state_marker in json.dumps(question_panel), question_panel
        assert json.loads(question_panel["result"]["content"][0]["text"])["attention"] == "wait", question_panel
        assert state_marker not in json.dumps(reader_b.call("panel_get")), "Question crossed panels"
        assert not any(state_marker in json.dumps(row["snapshot"].get("pendingQuestion")) for row in session_rows(second["sessionId"], "snapshot"))
        ImageGrab.grab(xdisplay=env["DISPLAY"]).save(evidence / "04-native-question-and-panel.png")
        xdo("key", "Return")
        wait_for(lambda: any(row.get("toolName") == "ask_user_choice" for row in session_rows(first["sessionId"], "tool-result")), "question answered through TUI")
        snapshots = lambda: [row["snapshot"] for row in session_rows(first["sessionId"], "snapshot")]
        wait_for(lambda: any(snapshot.get("agents", {}).get("items") for snapshot in snapshots()), "real helper observation", 40)
        wait_for(lambda: any(snapshot.get("jobs", {}).get("running") for snapshot in snapshots()), "real background job")
        wait_for(lambda: any(snapshot.get("todo", {}).get("progress", {}).get("done") == 1 for snapshot in snapshots()), "producer-declared completed todo")
        wait_for(lambda: any(snapshot.get("changes", {}).get("files") for snapshot in snapshots()), "producer-declared changes")
        wait_for(lambda: snapshots()[-1]["activity"]["state"] == "idle" and snapshots()[-1].get("pendingQuestion") is None, "settled state sequence", 40)
        wait_for(lambda: any(agent.get("state") == "completed" for snapshot in snapshots() for agent in (snapshot.get("agents") or {}).get("items", [])), "producer-declared helper completion", 40)
        helper_requests = [request for request in map(json.loads, (evidence / "model-requests.jsonl").read_text().splitlines())
                           if any(text.startswith("HELPER_PROOF") for text in user_messages(request["body"]))]
        assert helper_requests, "No real helper request reached the local fixture"
        job = next(job for snapshot in snapshots() for job in snapshot.get("jobs", {}).get("running", []) if job.get("label") == "Local proof job")
        def all_sections_published():
            publications = session_rows(first["sessionId"], "publication")
            for name in ("todo", "agents", "jobs", "changes"):
                assert name in json.dumps(publications), name
            panel = reader_a.call("panel_get")
            body = json.dumps(panel)
            return panel if all(value in body for value in ("proof-created.txt", "completed", "Observe live fixture state", job["id"], job["label"], "exited")) else None
        settled_panel = wait_for(all_sections_published, "real panel readback of completed helper, task and changed file")
        assert "attention" not in json.loads(settled_panel["result"]["content"][0]["text"]), settled_panel
        (evidence / "state-observations.json").write_text(json.dumps({"marker": state_marker, "question": question, "tool_results": session_rows(first["sessionId"], "tool-result")}, indent=2))
        ImageGrab.grab(xdisplay=env["DISPLAY"]).save(evidence / "05-live-state-panels.png")
        b_bound = session_rows(second["sessionId"], "bound")[0]["snapshot"]
        b_feed = Path(b_bound["identity"]["agentDir"]) / "desktop/sessions" / (second["sessionId"] + ".json")
        b_stat = b_feed.stat().st_mtime_ns
        assert second["pid"] in handles, "Missing owned process handle"
        time.sleep(2)
        idle = {"source_mtime_unchanged": b_feed.stat().st_mtime_ns == b_stat,
                "process_alive": not select.select([handles[second["pid"]]], [], [], 0)[0], "observation_seconds": 2}
        assert idle["source_mtime_unchanged"] and idle["process_alive"], idle

        xdo("mousemove", "100", "900", "click", "1")
        keys("/new")
        replacement = wait_for(lambda: next((row for row in records(producers) if row["kind"] == "start" and row.get("pid") == first["pid"] and row.get("sessionId") != first["sessionId"]), None), "new session in the same TUI")
        assert replacement["panelId"] == first["panelId"]
        replaced = wait_for(lambda: next((row for row in session_rows(first["sessionId"], "shutdown") if row.get("readUnavailable")), None), "old service disposal during extension reload")
        new_bound = wait_for(lambda: session_rows(replacement["sessionId"], "bound"), "replacement owner service")[0]["snapshot"]
        keys("/ivy-proof-publish")
        wait_for(lambda: session_rows(replacement["sessionId"], "publication"), "replacement panel document")
        new_nonce = "REPLACED_" + os.urandom(8).hex()
        keys("/ivy-proof-receipt " + new_nonce)
        wait_for(lambda: next((row for row in session_rows(replacement["sessionId"], "input") if row.get("text") == new_nonce), None), "replacement input receipt")
        new_feed = Path(new_bound["identity"]["agentDir"]) / "desktop/sessions" / (replacement["sessionId"] + ".json")
        assert new_feed.is_file()
        a_bridges = [row["pid"] for row in records(producers) if row["kind"] == "bridge" and row.get("sessionId") in [first["sessionId"], replacement["sessionId"]]]
        keys("/quit")
        wait_for(lambda: select.select([handles[first["pid"]]], [], [], 0)[0], "graceful TUI process exit")
        wait_for(lambda: not new_feed.exists(), "graceful producer snapshot removal")
        for pid in a_bridges:
            if pid in handles:
                wait_for(lambda: select.select([handles[pid]], [], [], 0)[0], "graceful bridge disconnect")
        a_lifecycle = reader_a.call("panel_set", {"source": "gentle-proof-supervisor", "document": {"v": 1, "phase": "Observed TUI exit", "lines": ["Probe lifecycle witness: /quit requested and owned process exited.", "This is not a task-completion assertion."]}})
        assert not a_lifecycle.get("result", {}).get("isError"), a_lifecycle

        b_bridges = [row["pid"] for row in records(producers) if row["kind"] == "bridge" and row.get("sessionId") == second["sessionId"]]
        signal_owned(handles[second["pid"]], signal.SIGKILL)
        wait_for(lambda: select.select([handles[second["pid"]]], [], [], 0)[0], "killed TUI process exit")
        for pid in b_bridges:
            if pid in handles:
                wait_for(lambda: select.select([handles[pid]], [], [], 0)[0], "killed session bridge disconnect")
        assert b_feed.is_file(), "Crash should retain last producer snapshot in this observed runtime"
        b_lifecycle = reader_b.call("panel_set", {"source": "gentle-proof-supervisor", "document": {"v": 1, "phase": "Observed TUI loss", "lines": ["Probe lifecycle witness: owned process was killed; source file is last known.", "Task completion is unavailable."]}})
        assert not b_lifecycle.get("result", {}).get("isError"), b_lifecycle
        lifecycle = {"idle": idle, "replacement": replaced, "graceful_snapshot_removed": True, "crash_snapshot_retained": True, "A_publication": a_lifecycle, "B_publication": b_lifecycle}
        (evidence / "lifecycle.json").write_text(json.dumps(lifecycle, indent=2))
        ImageGrab.grab(xdisplay=env["DISPLAY"]).save(evidence / "06-exit-witness-panels.png")
        result = {"status": "desktop_proof_pass", "input": receipt, "panel": publication,
                  "display": env["DISPLAY"], "app": str(app), "app_sha256": hashlib.sha256(app.read_bytes()).hexdigest(),
                  "app_revision": args.app_revision, "bridge": str(bridge), "bridge_sha256": hashlib.sha256(bridge.read_bytes()).hexdigest(),
                  "node": str(node), "launcher": str(launcher), "external_provider_calls": 0,
                  "two_sessions": True, "input_requests": requests, "holder_refusal": True, "full_acceptance": True,
                  "limits": ["Virtual Linux/X11 only", "No production adapter", "Upstream integrations section unavailable", "Two-second idle observation is not a production stale-time acceptance"]}
    except BaseException as error:
        (evidence / "failure.json").write_text(json.dumps({"error": str(error), "full_acceptance": False}, indent=2))
        if "DISPLAY" in env:
            try:
                ImageGrab.grab(xdisplay=env["DISPLAY"]).save(evidence / "failure.png")
            except OSError:
                pass
        raise
    finally:
        for client in clients:
            if client.process.poll() is None:
                client.close()
        for process in reversed(procs):
            if process.poll() is None:
                process.terminate()
                try:
                    process.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait()
        for pid, fd in handles.items():
            if not select.select([fd], [], [], 0)[0]:
                signal_owned(fd, signal.SIGTERM)
                if not select.select([fd], [], [], 3)[0]:
                    signal_owned(fd, signal.SIGKILL)
                    select.select([fd], [], [], 3)
        (evidence / "processes.json").write_text(json.dumps(identities, indent=2))
        cleanup = [{"pid": pid, "exited": bool(select.select([fd], [], [], 0)[0])} for pid, fd in handles.items()]
        (evidence / "cleanup.json").write_text(json.dumps(cleanup, indent=2))
        for fd in handles.values():
            os.close(fd)
        server.shutdown()
        server.server_close()
        assert all(row["exited"] for row in cleanup), cleanup
    (evidence / "result.json").write_text(json.dumps(result, indent=2))
    print(json.dumps({k: v for k, v in result.items() if k not in ["input", "panel"]}), flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--node", required=True, type=Path)
    parser.add_argument("--launcher", required=True, type=Path)
    parser.add_argument("--evidence", required=True, type=Path)
    parser.add_argument("--desktop", action="store_true")
    parser.add_argument("--app", type=Path)
    parser.add_argument("--bridge", type=Path)
    parser.add_argument("--gui-tools", type=Path)
    parser.add_argument("--app-revision", default="unverified")
    args = parser.parse_args()
    if os.name != "posix" or not Path("/proc/self").exists():
        parser.error("This experimental probe currently requires Linux; other platforms are unverified")
    if args.desktop:
        if not all([args.app, args.bridge, args.gui_tools]):
            parser.error("--desktop requires --app, --bridge and --gui-tools")
        desktop(args)
    else:
        capability(args)
