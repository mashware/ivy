import test from "node:test";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
const nativeTest = process.platform === "win32" ? test.skip : test;
import assert from "node:assert/strict";
import { bind } from "./ivy-gentle.ts";
import { SERVICE_CHANNEL, SERVICE_SCHEMA, type Context, type Pi, type Runtime, type Transport } from "./owner.ts";
import { fixture } from "./fixture.ts";
import type { AttachReply, Outcome } from "./transport.ts";
import { runtime } from "./owner.ts";
import { mkdtempSync, readFileSync } from "node:fs";

const flush = async () => { for (let i = 0; i < 15; i++) await Promise.resolve(); };
const token = "d".repeat(64);
function harness(options: { missing?: boolean; unsupported?: boolean; absentRead?: boolean; hold?: boolean; child?: boolean } = {}) {
  let time = Date.UTC(2026, 0, 2);
  let timerSerial = 0;
  const timers = new Map<number, { at: number; callback(): void }>();
  const requests: Array<{ tool: string; token?: string; session?: string; outcome?: string; document?: unknown; deadline?: number }> = [];
  const trace: string[] = [];
  const notifications: string[] = [];
  const handlers = new Map<string, (event: unknown, ctx: Context) => void | Promise<void>>();
  let snapshot: unknown = options.absentRead ? undefined : fixture();
  let session = "native-one";
  let reads = 0;
  let discovers = 0;
  let observers = new Set<(value: unknown) => void>();
  let lastObserver: ((value: unknown) => void) | undefined;
  let hold = options.hold;
  let release: (() => void) | undefined;
  let rejectHeld: ((error: Error) => void) | undefined;
  let revoke: ((reason: string) => void) | undefined;
  const env: NodeJS.ProcessEnv = { PANEL_ID: "pane-one", PANEL_DIR: resolve("ivy-test-pane"), IVY_SESSION_HELPER: process.execPath, PANEL_SERVER_PID: String(process.pid), IVY_GENTLE_ATTACH_TOKEN: token, ...(options.child ? { GENTLE_PI_AGENTS_CHILD: "1" } : {}) };
  const ctx: Context = { hasUI: true, mode: "tui", sessionManager: { getSessionId: () => session }, ui: { notify: text => notifications.push(text) } };
  const service = {
    schema: options.unsupported ? "future" : SERVICE_SCHEMA,
    read: () => { reads++; return snapshot; },
    observe: (observer: (value: unknown) => void) => {
      trace.push("observe"); observers.add(observer); lastObserver = observer;
      return () => { trace.push("unobserve"); observers.delete(observer); };
    },
    dispose: () => { trace.push("dispose"); assert.equal(observers.size, 0, "uncouple observer before dispose"); },
  };
  const pi: Pi = {
    on: (name, handler) => { handlers.set(name, handler); },
    events: { emit: (channel, request) => {
      assert.equal(channel, SERVICE_CHANNEL); assert.equal(request.context, ctx); discovers++;
      if (!options.missing) request.respond(service);
    } },
  };
  const clock: Runtime = {
    now: () => time,
    later: (callback, delay) => {
      const id = ++timerSerial; timers.set(id, { at: time + delay, callback });
      return id as unknown as ReturnType<typeof setTimeout>;
    },
    cancel: id => { timers.delete(id as unknown as number); },
    connect: (_binary, _env, fail) => {
      revoke = fail;
      const transport: Transport = {
        attach: async (grant, id, deadline): Promise<AttachReply> => {
          requests.push({ tool: "attach", token: grant, session: id, deadline });
          return { ok: true, generation: "a".repeat(64), next_token: "b".repeat(64), watch_token: "c".repeat(64) };
        },
        update: async (_generation, _sequence, outcome: Outcome, document, deadline) => {
          trace.push(outcome); requests.push({ tool: "update", outcome, document, deadline });
          if (hold && outcome === "snapshot") await new Promise<void>((resolve, reject) => { release = resolve; rejectHeld = reject; });
        },
        close: async () => { trace.push("close"); rejectHeld?.(new Error("closed")); },
      };
      return transport;
    },
  };
  bind(pi, env, clock);
  const advance = async (delta: number) => {
    const target = time + delta;
    await flush();
    for (let i = 0; i < 1000; i++) {
      const next = [...timers.entries()].filter(([, timer]) => timer.at <= target).sort((a, b) => a[1].at - b[1].at)[0];
      if (!next) break;
      timers.delete(next[0]); time = next[1].at; next[1].callback(); await flush();
    }
    time = target; await flush();
  };
  return {
    env, requests, trace, notifications, timers, handlers, ctx,
    start: () => handlers.get("session_start")?.({}, ctx),
    shutdown: (reason: string) => handlers.get("session_shutdown")?.({ reason }, ctx),
    advance, get reads() { return reads; }, get discovers() { return discovers; },
    get observerCount() { return observers.size; },
    setSnapshot: (value: unknown) => { snapshot = value; },
    publish: (value: unknown) => { snapshot = value; for (const observer of observers) observer(value); },
    late: (value: unknown) => lastObserver?.(value),
    revoke: () => revoke?.("disabled"),
    setSession: (id: string) => { session = id; },
    release: () => { hold = false; release?.(); },
  };
}
const snapshotDocs = (h: ReturnType<typeof harness>) => h.requests.filter(request => request.outcome === "snapshot").map(request => request.document as { updated_at: string; lines: Array<{ text: string }> });

test("child and absent complete launch grant return before handlers or service discovery", async () => {
  const child = harness({ child: true });
  assert.equal(child.handlers.size, 0); assert.equal(child.discovers, 0);
  let registrations = 0;
  bind({ on: () => { registrations++; }, events: { emit: () => assert.fail("No discovery") } }, {}, {} as Runtime);
  assert.equal(registrations, 0);
});
test("start returns before discovery and source bootstrap, keeping only native lifecycle handlers", async () => {
  const h = harness();
  assert.equal(h.start(), undefined);
  assert.equal(h.discovers, 0); assert.equal(h.requests.length, 0);
  assert.deepEqual([...h.handlers.keys()], ["session_start", "session_shutdown"]);
  await h.advance(0);
  assert.equal(h.requests[0].session, "native-one");
  assert.equal(h.env.IVY_GENTLE_ATTACH_TOKEN, "b".repeat(64));
  assert.ok(snapshotDocs(h)[0].lines.some(line => line.text.includes("Validate invoices")));
  await h.shutdown("quit");
});
test("unchanged source time gets heartbeat only after fresh live reads, never from cached state", async () => {
  const h = harness(); h.start(); await h.advance(0);
  const reads = h.reads;
  await h.advance(5000);
  assert.equal(h.reads, reads + 1);
  const docs = snapshotDocs(h);
  assert.equal(docs.length, 2); assert.notEqual(docs[0].updated_at, docs[1].updated_at);
  assert.ok(docs.every(doc => doc.lines.some(line => line.text.includes("2026-01-01T00:00:00Z"))));
  h.setSnapshot(undefined); await h.advance(5000);
  assert.equal(snapshotDocs(h).length, 2);
  assert.equal(h.requests.at(-1)?.outcome, "unavailable");
  assert.equal(h.observerCount, 0); assert.equal(h.timers.size, 0);
  assert.equal(h.env.IVY_GENTLE_ATTACH_TOKEN, undefined);
});
test("bounded absent service/read stop after ten seconds and name distinct lifecycle outcomes", async () => {
  for (const [options, outcome] of [[{ missing: true }, "missing_service"], [{ absentRead: true }, "unavailable"], [{ unsupported: true }, "unsupported_service"]] as const) {
    const h = harness(options); h.start(); await h.advance(10000);
    assert.equal(h.requests.at(-1)?.outcome, outcome);
    const attempts = h.discovers; await h.advance(50000);
    assert.equal(h.discovers, attempts); assert.equal(h.timers.size, 0);
    assert.equal(snapshotDocs(h).length, 0);
  }
});
test("wrong source session/schema cannot publish document or leave an observer", async () => {
  for (const source of [{ ...fixture(), identity: { sessionId: "native-other" } }, { ...fixture(), schema: "future" }]) {
    const h = harness(); h.setSnapshot(source); h.start(); await h.advance(0);
    assert.equal(snapshotDocs(h).length, 0); assert.equal(h.observerCount, 0);
    assert.ok(["unavailable", "unsupported_service"].includes(h.requests.at(-1)?.outcome ?? ""));
  }
});
test("publication backpressure retains one latest readable snapshot instead of a source queue", async () => {
  const h = harness({ hold: true }); h.start(); await h.advance(0);
  for (let i = 0; i < 100; i++) {
    const source = fixture(); source.activity.label = `Activity ${i}`; h.publish(source);
  }
  assert.equal(snapshotDocs(h).length, 1);
  h.release(); await flush();
  assert.equal(snapshotDocs(h).length, 2);
  assert.ok(snapshotDocs(h)[1].lines.some(line => line.text.includes("Activity 99")));
  assert.ok(!JSON.stringify(snapshotDocs(h)[1]).includes("Activity 98"));
  await h.shutdown("quit");
});
test("revoke uncouples observer, cancels timers and denies old callbacks/re-enable without input effects", async () => {
  const h = harness(); h.start(); await h.advance(0);
  const callbacks = h.requests.length;
  h.revoke(); h.late(fixture()); await h.advance(20000);
  assert.equal(h.requests.length, callbacks); assert.equal(h.observerCount, 0); assert.equal(h.timers.size, 0);
  assert.equal(h.notifications.length, 1); assert.ok(h.trace.indexOf("unobserve") < h.trace.indexOf("dispose"));
  h.env.IVY_GENTLE_ATTACH_TOKEN = token; h.start(); await h.advance(0);
  assert.equal(h.requests.length, callbacks);
});
test("acknowledged replacement drains publication before detach and binds rotated token to new session", async () => {
  const h = harness({ hold: true }); h.start(); await h.advance(0);
  const ending = h.shutdown("new"); await flush();
  assert.equal(h.requests.some(request => request.outcome === "detach"), false);
  h.late(fixture()); h.release(); await ending;
  assert.equal(h.requests.at(-1)?.outcome, "detach");
  assert.equal(h.env.IVY_GENTLE_ATTACH_TOKEN, "b".repeat(64));
  h.setSession("native-two"); const source = fixture(); source.identity.sessionId = "native-two"; h.setSnapshot(source);
  h.start(); await h.advance(0);
  const attaches = h.requests.filter(request => request.tool === "attach");
  assert.equal(attaches.length, 2); assert.equal(attaches[1].token, "b".repeat(64)); assert.equal(attaches[1].session, "native-two");
  await h.shutdown("quit"); assert.equal(h.env.IVY_GENTLE_ATTACH_TOKEN, undefined);
});
test("detach deadline includes draining old publication, fails terminally and never sends late detach", async () => {
  const h = harness({ hold: true }); h.start(); await h.advance(0);
  const ending = h.shutdown("reload"); await h.advance(2000);
  assert.ok(h.trace.includes("close"), "Owned helper must close within the shared drain/detach budget");
  await ending;
  h.release(); await flush();
  assert.equal(h.requests.some(request => request.outcome === "detach"), false);
  assert.equal(h.env.IVY_GENTLE_ATTACH_TOKEN, undefined); assert.equal(h.timers.size, 0);
});
test("old cleanup cannot delete replacement environment token and disposed context gets no notice", async () => {
  const h = harness(); h.start(); await h.advance(0);
  h.env.IVY_GENTLE_ATTACH_TOKEN = "e".repeat(64);
  h.setSession("replacement"); h.revoke(); await flush();
  assert.equal(h.env.IVY_GENTLE_ATTACH_TOKEN, "e".repeat(64));
  assert.equal(h.notifications.length, 0);
});

for (const mode of ["normal", "detach-before", "detach-after", "detach-fragment-after", "detach-eof-after", "detach-disabled", "detach-disabled-after", "detach-disabled-late-after", "detach-error", "detach-malformed", "detach-hold", "detach-eof", "ended-before", "ended-after"]) nativeTest(`entry through actual helper pipes ${mode} preserves successor only after valid detach ack`, async () => {
  const root = mkdtempSync(join(tmpdir(), "ivy-gentle-owner-"));
  const log = `${root}/receipts.jsonl`;
  const env = { ...process.env, PANEL_ID: "pane-one", PANEL_DIR: root, IVY_SESSION_HELPER: fileURLToPath(new URL("./fake-helper.mjs", import.meta.url)), IVY_GENTLE_ATTACH_TOKEN: token, IVY_TEST_LOG: log, IVY_TEST_MODE: mode };
  const handlers = new Map<string, (event: unknown, ctx: Context) => void | Promise<void>>();
  let source = fixture();
  let staleObserver: ((value: unknown) => void) | undefined;
  const notices: string[] = [];
  const observers = new Set<(value: unknown) => void>();
  const ctx: Context = { hasUI: true, mode: "tui", sessionManager: { getSessionId: () => source.identity.sessionId }, ui: { notify: text => notices.push(text) } };
  bind({
    on: (name, handler) => { handlers.set(name, handler); },
    events: { emit: (_channel, request) => request.respond({
      schema: SERVICE_SCHEMA, read: () => source,
      observe: (observer: (value: unknown) => void) => { observers.add(observer); staleObserver = observer; return () => { observers.delete(observer); }; },
      dispose: () => assert.equal(observers.size, 0),
    }) },
  }, env, runtime);
  const receipts = () => { try { return readFileSync(log, "utf8").trim().split("\n").map(line => JSON.parse(line)); } catch { return []; } };
  const waitFor = async (predicate: () => boolean) => {
    const deadline = Date.now() + 2000;
    while (!predicate() && Date.now() < deadline) await new Promise(resolve => setTimeout(resolve, 10));
    assert.ok(predicate(), "Actual helper receipt missing");
  };
  try {
    handlers.get("session_start")!({}, ctx);
    await waitFor(() => receipts().some(row => row.outcome === "snapshot"));
    const oldObserver = staleObserver;
    const ended = mode.startsWith("ended-");
    await handlers.get("session_shutdown")!({ reason: ended ? "quit" : "reload" }, ctx);
    assert.equal(receipts().filter(row => row.tool).at(-1).outcome, ended ? "ended" : "detach");
    const validDetach = ["normal", "detach-before", "detach-after", "detach-fragment-after", "detach-eof-after"].includes(mode);
    if (!validDetach) {
      assert.equal(env.IVY_GENTLE_ATTACH_TOKEN, undefined);
      assert.equal(observers.size, 0);
      oldObserver?.(fixture());
      const count = receipts().filter(row => row.tool).length;
      env.IVY_GENTLE_ATTACH_TOKEN = "e".repeat(64);
      source = fixture(); source.identity.sessionId = "native-two";
      handlers.get("session_start")!({}, ctx);
      await new Promise(resolve => setTimeout(resolve, 30));
      assert.equal(receipts().filter(row => row.tool).length, count);
      assert.equal(env.IVY_GENTLE_ATTACH_TOKEN, "e".repeat(64), "Late old cleanup cannot erase a different grant");
      return;
    }
    assert.equal(env.IVY_GENTLE_ATTACH_TOKEN, "b".repeat(64));
    source = fixture(); source.identity.sessionId = "native-two";
    handlers.get("session_start")!({}, ctx);
    await waitFor(() => receipts().filter(row => row.outcome === "snapshot").length === 2);
    oldObserver?.(fixture());
    await new Promise(resolve => setTimeout(resolve, 20));
    assert.equal(receipts().filter(row => row.outcome === "snapshot").length, 2);
    assert.equal(env.IVY_GENTLE_ATTACH_TOKEN, "b".repeat(64));
    assert.deepEqual(notices, []);
    assert.deepEqual(receipts().filter(row => row.tool === "gentle_attach").map(row => row.session), ["native-one", "native-two"]);
    assert.ok(receipts().filter(row => row.event === "launch").every(row => row.tokenInherited === false));
  } finally { await handlers.get("session_shutdown")!({ reason: "quit" }, ctx); }
  assert.equal(env.IVY_GENTLE_ATTACH_TOKEN, undefined);
});
