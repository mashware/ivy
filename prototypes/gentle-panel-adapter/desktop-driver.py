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
        pass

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


def model_server(evidence):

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
            marker = next((value for value in reversed(users) if value.startswith(("STATE_A_", "CLIP_A_"))), None)
            delta, finish = {"role": "assistant", "content": "Local helper response" if helper else "Local proof response"}, "stop"
            if helper:
                time.sleep(0.7)
            elif marker:
                tag = marker.split()[0]
                actions = [
                    ("todo", {"action": "write", "tasks": [{"title": ("UTF8_BOUNDARY_" + "\u00e9\U0001f642" * 1800) if marker.startswith("CLIP_A_") else "Observe live fixture state", "status": "in_progress"}]}),
                    ("write", {"path": "proof-created.txt", "content": tag + "\n"}),
                    ("ask_user_choice", {"question": "Continue the isolated state proof? " + tag + ((" LONG_QUESTION_" + "\u00e9\U0001f642" * 1800) if marker.startswith("CLIP_A_") else ""),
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


    return server


def sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def document(answer):
    if answer.get("result", {}).get("isError") is True and answer["result"].get("content") == [{"text": "nothing has been published on this console yet", "type": "text"}]:
        return {}
    assert not answer.get("error") and not answer.get("result", {}).get("isError"), answer
    value = json.loads(answer["result"]["content"][0]["text"])
    assert value is None or isinstance(value, dict), value
    return value or {}


def assert_readable(doc):
    assert doc.get("phase") == "Gentle", doc
    assert set(doc) <= {"v", "updated_at", "phase", "header", "stale_after_minutes", "attention", "lines"}, doc
    assert doc.get("attention") != "done", doc
    assert len(doc["lines"]) <= 128, doc
    for row in doc["lines"]:
        text = row if isinstance(row, str) else row.get("text", "")
        assert len(text.encode()) <= 2048, text
        if isinstance(row, dict): assert set(row) <= {"key", "text", "style", "mark"}, row
        assert not text.lower().startswith(("usage:", "spend:", "cost:", "tokens:")), text
        assert not text.lstrip().startswith(("{", "[")), text
    assert len(json.dumps(doc, ensure_ascii=False).encode()) <= 49152


def validate_manifest(manifest, holder_only=False):
    assert manifest.get("verified") is True, "Actual current GUI coordinates must be verified before running"
    assert manifest.get("entry") == "New Gentle session", "The separate New Gentle task entry is out of scope"
    assert manifest.get("app_sha256"), "Manifest must bind measured coordinates to the current app binary"
    for key in (("launch_a",) if holder_only else ("launch_a", "launch_b", "disable", "reenable", "launch_c")):
        assert manifest.get(key), "Missing actual GUI action sequence: " + key
        for action in manifest[key]:
            assert action[0] in ("click", "key", "type_project", "project_shell_directory"), action
            if action[0] == "key":
                assert action[1] in ("Return", "Tab", "Escape", "ctrl+a", "ctrl+l", "Down", "Up", "space", "ctrl+shift+t"), action
    for key in (("input_a",) if holder_only else ("input_a", "input_b", "input_c")):
        assert len(manifest[key]) in (2,4), key


def run(args):
    from lifecycle_witness import changed_lifecycle
    from PIL import ImageGrab
    manifest = json.loads(args.gui_manifest.read_text())
    validate_manifest(manifest, args.holder_refusal)
    assert sha(args.app) == manifest["app_sha256"], "GUI manifest belongs to another app binary"
    assert args.source_sha != "unverified", "Record exact tested source SHA"
    evidence = args.evidence.resolve()
    assert not evidence.exists(), "Use a fresh evidence path"
    evidence.mkdir(parents=True, mode=0o700)
    root = evidence / "scratch"
    (evidence / "owned-paths.json").write_text(json.dumps({"evidence": str(evidence), "scratch": str(root)}, indent=2))
    root.mkdir(mode=0o700)
    node, launcher = args.node.resolve(), args.launcher.resolve()
    observer = Path(__file__).with_name("receipt-observer.ts").resolve()
    toolroot = args.gui_tools.resolve()
    producers = evidence / "receipts"
    producers.mkdir(mode=0o700)
    env = {
        "HOME": str(root / "home"), "PATH": f"{root / 'bin'}:{node.parent}:/usr/bin:/bin",
        "XDG_CONFIG_HOME": str(root / "config"), "XDG_CACHE_HOME": str(root / "cache"),
        "XDG_DATA_HOME": str(root / "data"), "XDG_RUNTIME_DIR": str(root / "runtime"),
        "SHELL": "/bin/bash", "TERM": "xterm-256color", "LANG": "C.UTF-8",
        "LD_LIBRARY_PATH": str(toolroot / "usr/lib/x86_64-linux-gnu"), "LIBGL_ALWAYS_SOFTWARE": "1",
        "PI_OFFLINE": "1", "GENTLE_SHELL_NO_AUTO_SETUP": "1", "IVY328_ROOT": str(root),
        "IVY328_RECEIPTS": str(producers),
    }
    for path in (root / "home", root / "config/ivy", root / "cache", root / "data", root / "runtime", root / "bin"):
        path.mkdir(parents=True, mode=0o700)
    (root / "config/ivy/config").write_text("version=2\nstartup.restore=none\nsize=10\ngentle.enabled=on\n")
    pi_cli = launcher.parents[2] / "@earendil-works/pi-coding-agent/dist/bundle/cli.js"
    assert pi_cli.is_file(), "Pinned installed adjacent Pi CLI missing"
    pi = root / "bin/pi"
    pi.write_text("#!/bin/sh\nexec " + shlex.quote(str(node)) + " " + shlex.quote(str(pi_cli)) + ' "$@"\n')
    pi.chmod(0o700)
    projects = [root / "A/project with spaces", root / "B/project with spaces", root / "C/project with spaces"]
    for project in projects:
        project.mkdir(parents=True)
        subprocess.run(["/usr/bin/git", "init", "--quiet", str(project)], check=True, env=env)
        subprocess.run(["/usr/bin/git", "-C", str(project), "-c", "user.name=Ivy isolated fixture", "-c", "user.email=fixture@example.invalid", "commit", "--quiet", "--allow-empty", "-m", "Initialize isolated fixture"], check=True, env=env)
    server = model_server(evidence)
    (root / "run-config.json").write_text(json.dumps({"node": str(node), "launcher": str(launcher), "observer": str(observer), "port": server.server_port, "holder_gate": args.holder_refusal}))
    wrapper = root / "bin/gentle-shell"
    wrapper.write_text('''#!/usr/bin/python3
import hashlib, json, os, sys, time
from pathlib import Path
root = Path(os.environ["IVY328_ROOT"])
c = json.loads((root / "run-config.json").read_text())
args = sys.argv[1:]
assert os.environ.get("PANEL_ID") and os.environ.get("PANEL_DIR"), "Missing actual pane identity"
assert "-e" in args, "Production GUI launch did not install its extension"
i = args.index("-e")
asset = Path(args[i+1])
assert asset.is_absolute() and asset.is_file(), "Missing absolute installed production adapter"
assert "--home" not in args, "Unexpected inherited profile override"
agent = root / "agents" / os.environ["PANEL_ID"]
agent.mkdir(parents=True, mode=0o700)
(agent / "settings.json").write_text(json.dumps({"defaultProvider":"ivy-local","defaultModel":"fixture","extensions":["-builtin:codemode",c["observer"]],"tuiMode":"fullscreen"}))
provider = {"baseUrl":"http://127.0.0.1:"+str(c["port"])+"/v1","api":"openai-completions","apiKey":"local-fixture","models":[{"id":"fixture","name":"fixture","reasoning":False,"input":["text"],"contextWindow":64000,"maxTokens":4096}]}
(agent / "models.json").write_text(json.dumps({"providers":{"ivy-local":provider}}))
os.environ["GENTLE_PI_CONFIG_HOME"] = str(root / "gentle-config" / os.environ["PANEL_ID"])
# No environment dump: attach tokens remain private to the production runtime.
record = {"pid":os.getpid(),"cwd":os.getcwd(),"panelId":os.environ["PANEL_ID"],"panelDir":os.environ["PANEL_DIR"],"argv":args,"adapter":str(asset),"adapter_sha256":hashlib.sha256(asset.read_bytes()).hexdigest()}
with (root / "launches.jsonl").open("a") as out: out.write(json.dumps(record)+"\\n")
if c.get("holder_gate"):
    barrier = root / ("continue-" + str(os.getpid()))
    deadline = time.monotonic() + 30
    while not barrier.is_file():
        if time.monotonic() >= deadline: raise SystemExit("Owned pre-exec holder barrier deadline exceeded")
        time.sleep(0.02)
os.execv(c["node"], [c["node"], c["launcher"], *args, "--home", str(agent)])
''')
    wrapper.chmod(0o700)
    handles, identities, clients, procs = {}, {}, [], []
    checks = {}

    def remember(pid):
        if pid in handles: return
        try:
            fd = os.pidfd_open(pid)
            path = Path("/proc") / str(pid)
            # Never record environ (the app issues secret attach tokens).
            identities[str(pid)] = {"exe": os.readlink(path / "exe"), "cwd": os.readlink(path / "cwd"), "argv": (path / "cmdline").read_bytes().decode().split("\0")}
            handles[pid] = fd
        except (OSError, ValueError): pass

    def descend(pid):
        try: children = (Path("/proc") / str(pid) / "task" / str(pid) / "children").read_text().split()
        except OSError: return
        for child in children:
            remember(int(child)); descend(int(child))

    def xdo(*command):
        with (evidence / "desktop-input.jsonl").open("a") as out:
            out.write(json.dumps({"at": time.time(), "command": command}) + "\n")
        value = subprocess.run([str(toolroot / "usr/bin/xdotool"), *map(str, command)], env=env, capture_output=True, text=True, timeout=10)
        if value.returncode and command[0] != "search": value.check_returncode()
        if len(procs) > 1: descend(procs[1].pid)
        return value.stdout.strip()

    def screenshot(name):
        ImageGrab.grab(xdisplay=env["DISPLAY"]).save(evidence / (name + ".png"))

    def journey(name, project):
        screenshot(name + "-before")
        for action in manifest[name]:
            if action[0] == "click": xdo("mousemove", action[1], action[2], "click", "1")
            elif action[0] == "key": xdo("key", action[1])
            elif action[0] == "project_shell_directory": xdo("type", "--clearmodifiers", "--delay", "10", "--", "cd -- " + shlex.quote(str(project)))
            elif action[0] == "type_project": xdo("type", "--clearmodifiers", "--delay", "10", "--", str(project))
            time.sleep(0.2)
        screenshot(name + "-after")

    def rows(owner, kind):
        return [r for r in records(producers) if r["kind"] == kind and r.get("sessionId") == owner["sessionId"]]

    def typed(owner, text, position):
        if len(position) == 4:
            xdo("mousemove", *position[:2], "click", "1"); time.sleep(0.2)
            position = position[2:]
        xdo("mousemove", *position, "click", "1")
        before = int(time.time() * 1000)
        xdo("type", "--clearmodifiers", "--delay", "20", "--", text)
        wait_for(lambda: any(r.get("text") == text and r["at"] >= before for r in rows(owner, "editor")), "exact native editor text")
        xdo("key", "Return")

    def reader(owner):
        client = PanelClient(args.bridge, {**env, "PANEL_ID": owner["panelId"], "PANEL_DIR": owner["panelDir"]})
        clients.append(client); remember(client.process.pid)
        return client

    def read(client, label):
        answer = client.call("panel_get")
        with (evidence / "receiver-readbacks.jsonl").open("a") as out:
            out.write(json.dumps({"at": time.time(), "label": label, "answer": answer}) + "\n")
        return document(answer)

    try:
        rd, wr = os.pipe()
        display = subprocess.Popen([str(toolroot / "usr/bin/Xvfb"), "-displayfd", str(wr), "-screen", "0", "1600x1000x24", "-nolisten", "tcp", "-ac", "-fp", "built-ins"], env=env, pass_fds=(wr,), stdout=(evidence / "xvfb.log").open("w"), stderr=subprocess.STDOUT, start_new_session=True)
        procs.append(display); remember(display.pid); os.close(wr)
        assert select.select([rd], [], [], 15)[0], "No private X display"
        env["DISPLAY"] = ":" + os.read(rd, 100).decode().strip(); os.close(rd)
        app = subprocess.Popen([str(args.app)], cwd=projects[0], env=env, stdout=(evidence / "app.log").open("w"), stderr=subprocess.STDOUT, start_new_session=True)
        procs.append(app); remember(app.pid)
        wid = wait_for(lambda: xdo("search", "--onlyvisible", "--pid", app.pid), "mapped new Ivy window")
        xdo("windowsize", wid, "1580", "960"); xdo("windowmove", wid, "0", "0"); xdo("windowfocus", wid)
        journey("launch_a", projects[0])
        if args.holder_refusal:
            from holder_journey import run_holder_journey
            def launch_receipt():
                path = root / "launches.jsonl"
                if not path.exists(): return None
                for line in path.read_text().splitlines():
                    try: return json.loads(line)
                    except json.JSONDecodeError: return None
            launch = wait_for(launch_receipt, "actual GUI wrapper paused before native exec")
            assert Path(launch["cwd"]) == projects[0], launch
            def release(launch):
                (root / ("continue-" + str(launch["pid"]))).write_text("Owned fixture release; no grant mutation\n")
            def started():
                return wait_for(lambda: next((row for row in records(producers) if row["kind"] == "start"), None), "ordinary TUI after holder barrier")
            checks["competing_holder"] = run_holder_journey(launch=launch, root=evidence, reader=reader, read=read, release=release, owner_start=started, typed=typed, rows=rows, wait_for=wait_for, input_position=manifest["input_a"], nonce="HOLDER_" + os.urandom(8).hex(), screenshot=screenshot)
            checks["unverified"] = ["named private attach/refusal requires complementary actual endpoint witness", "AC1 and other AC2-8 journeys run separately"]
        else:
            first = wait_for(lambda: next((r for r in records(producers) if r["kind"] == "start"), None), "GUI launched ordinary TUI A")
            assert Path(first["cwd"]) == projects[0], first
            wait_for(lambda: rows(first, "bound"), "real first owner source")
            descend(app.pid)
            assert any(Path(identity["exe"]).resolve() == args.helper.resolve() for identity in identities.values()), "No actual matching ivy-session helper process observed"
            a = reader(first)
            initial = wait_for(lambda: (v if (v := read(a, "automatic-A")).get("phase") == "Gentle" else None), "automatic production panel")
            assert_readable(initial)
            if args.pause_after_a:
                screenshot("ready-A")
                (evidence / "display.json").write_text(json.dumps({"display":env["DISPLAY"],"wid":wid}))
                wait_for(lambda: (evidence / "continue").exists(), "owned inspection continuation", 300)
            journey("launch_b", projects[1])
            second = wait_for(lambda: next((r for r in records(producers) if r["kind"] == "start" and r["pid"] != first["pid"]), None), "GUI launched ordinary TUI B")
            assert Path(second["cwd"]) == projects[1] and second["panelId"] != first["panelId"] and second["sessionId"] != first["sessionId"], second
            wait_for(lambda: rows(second, "bound"), "real second owner source")
            b = reader(second)
            wait_for(lambda: (v if (v := read(b, "automatic-B")).get("phase") == "Gentle" else None), "second automatic panel")
            if args.noisy_neighbor:
                noise = root / "noise.py"
                noise.write_text("import os,time,json\nfrom pathlib import Path\np=Path(" + repr(str(root / "noise.json")) + ")\nstart=time.time();end=time.monotonic()+8;n=0\nwhile time.monotonic()<end:\n n+=os.write(1,b'noise '*1024+b'\\n');time.sleep(.001)\np.write_text(json.dumps({'start':start,'end':time.time(),'bytes':n}))\n")
                xdo("mousemove",150,20,"click",1); time.sleep(.2)
                xdo("mousemove",300,90,"click",1)
                xdo("type","--clearmodifiers","--delay","1","--","/usr/bin/python3 " + shlex.quote(str(noise)))
                xdo("key","Return"); time.sleep(.1); descend(app.pid)
                noisy_start = time.time()
            ownership = []
            for label, owner, other, position in [("A", first, second, manifest["input_a"]), ("B", second, first, manifest["input_b"]), ("A_FOLLOW", first, second, manifest["input_a"])]:
                nonce = "OWNER_" + label + "_" + os.urandom(8).hex()
                typed(owner, nonce, position)
                wait_for(lambda: any(r.get("text") == nonce for r in rows(owner, "user-input")), "exact owner input receiver")
                wait_for(lambda: (evidence / "model-requests.jsonl").exists() and any(nonce in user_messages(r["body"]) for r in map(json.loads, (evidence / "model-requests.jsonl").read_text().splitlines())), "actual local model receiver")
                assert not any(r.get("text") == nonce for r in rows(other, "user-input")), "Cross-session delivery"
                ownership.append({"label": label, "nonce": nonce, "sessionId": owner["sessionId"], "panelId": owner["panelId"]})
            checks["exact_A_B_A_receivers"] = ownership
            if args.noisy_neighbor:
                inputs_done = time.time()
                wait_for(lambda: (root / "noise.json").exists(), "bounded noisy neighbor receipt", 15)
                noise_receipt = json.loads((root / "noise.json").read_text())
                assert noise_receipt["bytes"] > 1024*1024 and noise_receipt["start"] <= noisy_start < inputs_done < noise_receipt["end"], noise_receipt
                checks["noisy_neighbor_exact_inputs"] = {**noise_receipt,"input_start":noisy_start,"input_end":inputs_done}
            marker = "STATE_A_" + os.urandom(8).hex()
            typed(first, marker, manifest["input_a"])
            wait_for(lambda: any(marker in json.dumps(r["snapshot"].get("pendingQuestion")) for r in rows(first, "snapshot")), "real native question")
            pending = wait_for(lambda: (v if (v := read(a, "question")).get("attention") == "wait" and marker in json.dumps(v) else None), "real receiver wait and question")
            assert marker not in json.dumps(read(b, "other-during-question"))
            screenshot("native-question")
            xdo("key", "Return")
            wait_for(lambda: any(r.get("toolName") == "ask_user_choice" and not r.get("isError") for r in rows(first, "tool-result")), "native answer tool receiver")
            wait_for(lambda: any("HELPER_PROOF" in text for r in map(json.loads, (evidence / "model-requests.jsonl").read_text().splitlines()) for text in user_messages(r["body"])), "genuine helper model receiver", 40)
            expected = ("proof-created.txt", "Observe live fixture state", "Local proof job", "completed")
            settled = wait_for(lambda: (v if all(value in json.dumps(v := read(a, "settled")) for value in expected) and v.get("attention") != "wait" else None), "readable task/helper/job/change and cleared wait", 40)
            assert_readable(settled); screenshot("readable-projection")
            checks["native_question_and_readable_projection"] = True
            if args.clipping_fixture:
                from clipping_witness import clipping_result
                clip_marker = "CLIP_A_" + os.urandom(8).hex()
                start_index = len(rows(first, "snapshot"))
                start_tools = len(rows(first, "tool-result"))
                typed(first, clip_marker, manifest["input_a"])
                wait_for(lambda: any(r.get("toolName") == "todo" and not r.get("isError") for r in rows(first, "tool-result")[start_tools:]), "native todo tool receiver for clipping fixture")
                wait_for(lambda: any("UTF8_BOUNDARY_" in json.dumps(row["snapshot"].get("todo")) for row in rows(first, "snapshot")[start_index:]), "actual large native todo source")
                wait_for(lambda: any("LONG_QUESTION_" in json.dumps(row["snapshot"].get("pendingQuestion")) for row in rows(first, "snapshot")[start_index:]), "actual large native question source")
                time.sleep(0.5)
                source_rows = rows(first, "snapshot")[start_index:]
                # Only a genuinely observed oversized source can establish adapter clipping.
                largest = max((r["snapshot"] for r in source_rows), key=lambda snap: len(json.dumps([snap.get("todo"),snap.get("pendingQuestion")], ensure_ascii=True)))
                time.sleep(0.5)
                clipped = wait_for(lambda: (v if "UTF8_BOUNDARY_" in json.dumps(v := read(a, "actual-source-clipping")) and "observation unavailable" not in json.dumps(v).lower() else None), "large native source reaches live receiving panel")
                result = clipping_result(largest, clipped)
                checks["optional_real_source_clipping"] = result
                (evidence / "clipping-witness.json").write_text(json.dumps({"source": largest, "receiver": clipped, "result": result}, ensure_ascii=True, indent=2))
                screenshot("actual-source-clipping")
                # The native question remains in the TUI and must be answered with real keyboard.
                wait_for(lambda: any(clip_marker in json.dumps(r["snapshot"].get("pendingQuestion")) for r in rows(first, "snapshot")), "clipping fixture native question")
                xdo("key", "Return")
            bound = rows(second, "bound")[0]["snapshot"]
            feed = Path(bound["identity"]["agentDir"]) / "desktop/sessions" / (second["sessionId"] + ".json")
            source_mtime = feed.stat().st_mtime_ns
            quiet_before = read(b, "quiet-before")
            time.sleep(11)
            quiet_after = read(b, "quiet-after")
            assert feed.stat().st_mtime_ns == source_mtime, "Source changed during quiet check; repeat quiet journey"
            assert quiet_before.get("updated_at") and quiet_after.get("updated_at") != quiet_before["updated_at"], "No successful quiet live observation advancement"
            assert quiet_after.get("attention") != "done"
            checks["quiet_live_positive_only"] = True
            before_replacement = read(a, "before-replacement")
            typed(first, "/new", manifest["input_a"])
            replacement = wait_for(lambda: next((r for r in records(producers) if r["kind"] == "start" and r["pid"] == first["pid"] and r["sessionId"] != first["sessionId"]), None), "actual native replacement")
            assert replacement["panelId"] == first["panelId"]
            wait_for(lambda: rows(replacement, "bound"), "replacement owner source")
            nonce = "REPLACED_" + os.urandom(8).hex()
            typed(replacement, "/ivy328-receipt " + nonce, manifest["input_a"])
            wait_for(lambda: any(r.get("text") == nonce for r in rows(replacement, "input")), "replacement exact command receiver")
            assert_readable(wait_for(lambda: (v if (v := read(a, "replacement")).get("phase") == "Gentle" and v.get("updated_at", "") > before_replacement.get("updated_at", "") and "No tasks reported" in json.dumps(v) and not any(word in json.dumps(v).lower() for word in ("connection ended", "observation unavailable")) else None), "fresh automatic replacement panel with reset native task list"))
            checks["replacement_native_positive_only"] = True
            before_kill = read(b, "before-attached-forced-kill")
            descend(app.pid)
            assert second["pid"] in handles, "Missing exact owned process handle"
            signal_owned(handles[second["pid"]], signal.SIGKILL)
            wait_for(lambda: select.select([handles[second["pid"]]], [], [], 0)[0], "attached TUI forced-kill process exit")
            wait_for(lambda: changed_lifecycle(before_kill, read(b, "attached-forced-kill-lifecycle"), ("unavailable", "lost", "stopped", "disconnected")), "new honest unavailable lifecycle line after forced kill")
            screenshot("attached-forced-kill-lifecycle")
            checks["attached_forced_kill_receiver_lifecycle"] = True
            journey("disable", projects[0])
            wait_for(lambda: read(a, "disabled").get("phase") != "Gentle", "owned integration contribution removed")
            nonce = "DISABLED_" + os.urandom(8).hex()
            typed(replacement, "/ivy328-receipt " + nonce, manifest["input_a"])
            wait_for(lambda: any(r.get("text") == nonce for r in rows(replacement, "input")), "TUI survives disable")
            journey("reenable", projects[0])
            time.sleep(6)
            assert read(a, "reenabled-no-launch").get("phase") != "Gentle", "Old TUI reattached without explicit launch"
            journey("launch_c", projects[2])
            third = wait_for(lambda: next((r for r in records(producers) if r["kind"] == "start" and r["pid"] not in (first["pid"], second["pid"])), None), "fresh explicit launch after reenable")
            c = reader(third)
            wait_for(lambda: read(c, "fresh-after-reenable").get("phase") == "Gentle", "new explicit attachment")
            checks["settings_real_GUI_positive"] = True
            # First and second are intentionally disabled already; lifecycle must use attached C.
            before_quit = read(c, "before-graceful-quit")
            typed(third, "/quit", manifest["input_c"])
            descend(app.pid)
            assert third["pid"] in handles, "Missing owned TUI identity"
            wait_for(lambda: select.select([handles[third["pid"]]], [], [], 0)[0], "graceful attached TUI exit")
            final = wait_for(lambda: (v if changed_lifecycle(before_quit, v := read(c, "graceful-lifecycle"), ("ended", "unavailable", "stopped", "disconnected")) else None), "new honest lifecycle line after native quit")
            assert final.get("attention") != "done", final
            screenshot("graceful-lifecycle")
            checks["graceful_native_quit_receiver_lifecycle"] = True
            checks["unverified"] = ["AC1 disabled startup no-discovery", "competing holder refusal", "cached-no-read negative", "old callback/grant denial", "native macOS/Windows"]
            if not checks.get("noisy_neighbor_exact_inputs"):
                checks["unverified"].append("noisy neighbor")
            if not checks.get("optional_real_source_clipping", {}).get("verified"):
                checks["unverified"].append("clipping warning receiver")
    except BaseException as error:
        (evidence / "failure.json").write_text(json.dumps({"error": str(error), "checks": checks, "full_acceptance": False}, indent=2))
        if "DISPLAY" in env:
            try: screenshot("failure")
            except OSError: pass
        raise
    finally:
        for client in clients: client.close()
        for process in reversed(procs):
            if process.poll() is None:
                process.terminate()
                try: process.wait(timeout=5)
                except subprocess.TimeoutExpired: process.kill(); process.wait()
        for pid, fd in handles.items():
            if not select.select([fd], [], [], 0)[0]:
                signal_owned(fd, signal.SIGTERM)
                if not select.select([fd], [], [], 3)[0]: signal_owned(fd, signal.SIGKILL); select.select([fd], [], [], 3)
        cleanup = [{"pid": pid, "exited": bool(select.select([fd], [], [], 0)[0])} for pid, fd in handles.items()]
        (evidence / "processes.json").write_text(json.dumps(identities, indent=2))
        (evidence / "cleanup.json").write_text(json.dumps(cleanup, indent=2))
        for fd in handles.values(): os.close(fd)
        server.shutdown(); server.server_close()
        assert all(row["exited"] for row in cleanup), cleanup
    result = {"status": "partial_journeys_only", "full_acceptance": False, "source_sha": args.source_sha, "checks": checks, "limits": ["Linux virtual X11", "Unverified scenarios are explicit", "No real account configuration copied"], "sha256": {str(path): sha(path) for path in [args.app, args.bridge, args.helper, node, launcher, observer]}}
    (evidence / "result.json").write_text(json.dumps(result, indent=2))
    print(json.dumps(result))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="Isolated production Gentle desktop candidate; incomplete acceptance never reports pass")
    for name in ("node", "launcher", "app", "bridge", "helper", "gui-tools", "gui-manifest", "evidence"):
        parser.add_argument("--" + name, required=True, type=Path)
    parser.add_argument("--source-sha", required=True)
    parser.add_argument("--pause-after-a", action="store_true")
    parser.add_argument("--noisy-neighbor", action="store_true")
    parser.add_argument("--clipping-fixture", action="store_true", help="Ask real native todo tool for a large Unicode value; verify only if actual source exposes it")
    parser.add_argument("--holder-refusal", action="store_true", help="Separate actual GUI pre-exec barrier/generic competing holder journey")
    args = parser.parse_args()
    assert os.name == "posix" and Path("/proc/self").exists(), "Linux draft only"
    run(args)
