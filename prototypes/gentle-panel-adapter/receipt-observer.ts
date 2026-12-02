import { appendFileSync, mkdirSync } from "node:fs";
import { join } from "node:path";

// Fixture instrumentation only. No transport, publisher, grant access or UI mutation.
export default function receiptObserver(pi: any) {
  if (process.env.GENTLE_PI_AGENTS_CHILD === "1") return;
  const directory = process.env.IVY328_RECEIPTS;
  if (!directory) throw new Error("Private fixture receipt directory missing");
  mkdirSync(directory, { recursive: true, mode: 0o700 });
  const path = join(directory, `producer-${process.pid}.jsonl`);
  let epoch = 0;
  let sessionId: string | undefined;
  let service: any;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let unobserve: (() => void) | undefined;
  let inputObserver: (() => void) | undefined;
  let count = 0;
  const record = (kind: string, value: any = {}) => {
    if (++count > 12000) throw new Error("Fixture receipt bound exceeded");
    appendFileSync(path, JSON.stringify({ at: Date.now(), kind, pid: process.pid, sessionId, ...value }) + "\n", { mode: 0o600 });
  };
  const stop = () => {
    epoch++;
    if (timer) clearTimeout(timer);
    timer = undefined;
    unobserve?.(); unobserve = undefined;
    inputObserver?.(); inputObserver = undefined;
    service?.dispose(); service = undefined;
  };
  pi.on("session_start", (_event: any, ctx: any) => {
    stop();
    sessionId = ctx.sessionManager.getSessionId();
    const current = epoch;
    record("start", { ppid: process.ppid, cwd: ctx.cwd, panelId: process.env.PANEL_ID, panelDir: process.env.PANEL_DIR, mode: ctx.mode });
    inputObserver = ctx.ui.onTerminalInput(() => {
      setTimeout(() => {
        if (epoch !== current) return;
        try { record("editor", { text: ctx.ui.getEditorText() }); }
        catch { record("editor-unavailable"); }
      }, 30);
      return undefined;
    });
    pi.events.emit("gentle:desktop:session-service", { context: ctx, respond: (candidate: any) => {
      if (candidate.schema !== "gentle-pi.desktop-session-service/v1") throw new Error("Unexpected real owner service");
      service = candidate;
    }});
    const deadline = Date.now() + 10000;
    const bind = () => {
      if (epoch !== current) return;
      const snapshot = service?.read();
      if (!snapshot) {
        if (Date.now() >= deadline) { record("unavailable"); return; }
        timer = setTimeout(bind, 100); return;
      }
      if (snapshot.identity?.sessionId !== sessionId) throw new Error("Fixture owner identity mismatch");
      record("bound", { snapshot });
      unobserve = service.observe((next: any) => {
        if (epoch === current) record("snapshot", { snapshot: next });
      });
    };
    timer = setTimeout(bind, 100);
  });
  pi.on("session_shutdown", (event: any) => { record("shutdown", { reason: event.reason }); stop(); });
  pi.on("input", (event: any, ctx: any) => record("user-input", { text: event.text, source: event.source, sessionId: ctx.sessionManager.getSessionId() }));
  pi.on("tool_execution_end", (event: any) => record("tool-result", { toolName: event.toolName, isError: event.isError, result: event.result }));
  pi.registerCommand("ivy328-receipt", {
    description: "Record an isolated native command receiver receipt",
    handler: async (text: string, ctx: any) => record("input", { text, sessionId: ctx.sessionManager.getSessionId() }),
  });
}
