import { appendFileSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import { spawn } from "node:child_process";
import { createInterface } from "node:readline";

const schema = "gentle-pi.desktop-session-service/v1";
const channel = "gentle:desktop:session-service";

class Bridge {
  child: any;
  serial = 0;
  pending = new Map<number, { resolve: (value: any) => void; reject: (error: Error) => void }>();
  constructor(binary: string) {
    this.child = spawn(binary, [], { stdio: ["pipe", "pipe", "inherit"], env: process.env });
    createInterface({ input: this.child.stdout }).on("line", (line) => {
      const value = JSON.parse(line);
      const pending = this.pending.get(value.id);
      if (pending) {
        this.pending.delete(value.id);
        pending.resolve(value);
      }
    });
    this.child.on("exit", () => {
      for (const pending of this.pending.values()) pending.reject(new Error("Panel bridge exited"));
      this.pending.clear();
    });
    this.child.on("error", (error: Error) => {
      for (const pending of this.pending.values()) pending.reject(error);
      this.pending.clear();
    });
  }
  request(method: string, params: any) {
    const id = ++this.serial;
    return new Promise<any>((resolve, reject) => {
      const deadline = setTimeout(() => {
        this.pending.delete(id);
        reject(new Error("Proof panel bridge response deadline exceeded"));
      }, 10000);
      this.pending.set(id, {
        resolve: value => { clearTimeout(deadline); resolve(value); },
        reject: error => { clearTimeout(deadline); reject(error); },
      });
      this.child.stdin.write(JSON.stringify({ jsonrpc: "2.0", id, method, params }) + "\n");
    });
  }
  async initialize() {
    const result = await this.request("initialize", { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "gentle-panel-proof", version: "1" } });
    if (result.error) throw new Error(JSON.stringify(result.error));
    this.child.stdin.write(JSON.stringify({ jsonrpc: "2.0", method: "notifications/initialized" }) + "\n");
  }
  call(name: string, args: any = {}) {
    return this.request("tools/call", { name, arguments: args });
  }
  close() { this.child.stdin.end(); }
}

function documentFor(snapshot: any) {
  const bounded = (value: any) => {
    const text = JSON.stringify(value, (key, field) => /cost|spend|usage|token/i.test(key) ? undefined : field) ?? "Unavailable from producer";
    return text.length > 1800 ? text.slice(0, 1800) + "… [clipped]" : text;
  };
  const lines: any[] = [
    { text: "Gentle TUI — experimental projection", style: "title" },
    { text: `Session ${bounded(snapshot.identity.sessionId)}`, style: "dim" },
    { text: `Activity: ${bounded(snapshot.activity)}`, mark: "info" },
  ];
  for (const name of ["todo", "agents", "jobs", "pendingQuestion", "changes", "integrations"]) {
    const value = snapshot[name];
    lines.push({ text: name, style: "section" });
    lines.push({ text: value == null ? "Unavailable from producer" : bounded(value), mark: "info" });
  }
  return {
    v: 1, phase: "Gentle", stale_after_minutes: 1,
    ...(snapshot.pendingQuestion ? { attention: "wait" } : {}), lines,
  };
}

export default function panelProof(pi: any) {
  if (process.env.GENTLE_PI_AGENTS_CHILD === "1") return;
  const directory = process.env.IVY_PROOF_EVIDENCE;
  if (!directory) throw new Error("IVY_PROOF_EVIDENCE is required for this experimental extension");
  mkdirSync(directory, { recursive: true, mode: 0o700 });
  const path = join(directory, `producer-${process.pid}.jsonl`);
  let service: any;
  let unobserve: (() => void) | undefined;
  let inputObserver: (() => void) | undefined;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let closed = false;
  let bridge: Bridge | undefined;
  let publishing = false;
  let queued: any;
  let sending = false;
  let count = 0;
  let boundSession: string | undefined;
  const record = (kind: string, value: any) => {
    if (++count > 3000) throw new Error("Proof evidence bound exceeded");
    appendFileSync(path, JSON.stringify({ at: Date.now(), kind, ...value }) + "\n", { mode: 0o600 });
  };
  const publish = async (snapshot: any) => {
    queued = snapshot;
    if (sending || !publishing || !bridge) return;
    sending = true;
    try {
      while (queued && publishing && !closed) {
        const current = queued;
        queued = undefined;
        const document = documentFor(current);
        const answer = await bridge.call("panel_set", { source: "gentle-proof", document });
        record("publication", { sessionId: current.identity.sessionId, panelId: process.env.PANEL_ID, sourceUpdatedAt: current.updatedAt, document, answer });
        if (answer.error || answer.result?.isError) publishing = false;
      }
    } catch (error) {
      publishing = false;
      record("publication-error", { error: String(error) });
    } finally { sending = false; }
  };

  pi.on("session_start", async (_event: any, ctx: any) => {
    const id = ctx.sessionManager.getSessionId();
    inputObserver?.();
    if (boundSession) {
      record("replaced", { oldSessionId: boundSession, newSessionId: id, previousReadUnavailable: service?.read() === undefined });
      unobserve?.();
      service?.dispose();
      if (timer) clearTimeout(timer);
      queued = undefined;
      publishing = false;
    }
    closed = false;
    boundSession = id;
    record("start", {
      pid: process.pid, ppid: process.ppid, sessionId: id, mode: ctx.mode,
      cwd: ctx.cwd, panelId: process.env.PANEL_ID, panelDir: process.env.PANEL_DIR,
      nonce: process.env.IVY_PROOF_NONCE,
    });
    if (process.env.IVY_PROOF_EDITOR_DIAGNOSTICS === "1") inputObserver = ctx.ui.onTerminalInput((data: string) => {
      record("terminal-input", { data });
      setTimeout(() => {
        if (closed || boundSession !== id) return;
        try { record("editor", { text: ctx.ui.getEditorText() }); }
        catch { record("editor-unavailable", { sessionId: id }); }
      }, 30);
      return undefined;
    });
    pi.events.emit(channel, { context: ctx, respond: (candidate: any) => {
      if (candidate.schema !== schema) throw new Error("Unexpected producer service schema");
      service = candidate;
    }});
    const deadline = Date.now() + 10000;
    const observe = () => {
      if (closed) return;
      const snapshot = service?.read();
      if (!snapshot) {
        if (Date.now() >= deadline) {
          record("unavailable", { reason: "Session service did not supply a live snapshot" });
          return;
        }
        timer = setTimeout(observe, 100);
        return;
      }
      if (snapshot.identity?.sessionId !== id) throw new Error("Producer session identity mismatch");
      record("bound", { snapshot });
      unobserve = service.observe((next: any) => {
        record("snapshot", { snapshot: next });
        void publish(next);
      });
    };
    timer = setTimeout(observe, 100);
  });
  pi.on("session_shutdown", () => {
    closed = true;
    const readUnavailableBeforeDispose = service?.read() === undefined;
    if (timer) clearTimeout(timer);
    unobserve?.();
    inputObserver?.();
    service?.dispose();
    bridge?.close();
    bridge = undefined;
    record("shutdown", { sessionId: boundSession, readUnavailableBeforeDispose, readUnavailable: service?.read() === undefined });
  });
  pi.on("input", (event: any, ctx: any) => {
    record("user-input", { text: event.text, source: event.source, sessionId: ctx.sessionManager.getSessionId() });
  });
  pi.on("tool_execution_end", (event: any, ctx: any) => {
    record("tool-result", { toolName: event.toolName, isError: event.isError, result: event.result, sessionId: ctx.sessionManager.getSessionId() });
  });
  pi.registerCommand("ivy-proof-receipt", {
    description: "Write an input receipt for the isolated integration proof",
    handler: async (args: string, ctx: any) => {
      record("input", { text: args, sessionId: ctx.sessionManager.getSessionId(), snapshot: service?.read() });
      ctx.ui.notify("Proof input received", "info");
    },
  });
  pi.registerCommand("ivy-proof-publish", {
    description: "Publish the current owned snapshot through the existing Ivy panel bridge",
    handler: async (_args: string, ctx: any) => {
      if (!process.env.PANEL_ID || !process.env.PANEL_DIR || !process.env.IVY_PROOF_BRIDGE) throw new Error("Actual pane identity and bridge required");
      if (!bridge) {
        bridge = new Bridge(process.env.IVY_PROOF_BRIDGE);
        await bridge.initialize();
        record("bridge", { pid: bridge.child.pid, sessionId: ctx.sessionManager.getSessionId() });
      }
      publishing = true;
      const snapshot = service?.read();
      if (!snapshot) throw new Error("Producer session unavailable");
      await publish(snapshot);
      record("publish-command", { sessionId: ctx.sessionManager.getSessionId(), publishing });
    },
  });
}
