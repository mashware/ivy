import { currentSnapshot, projectSnapshot, record, SNAPSHOT_SCHEMA, type PanelDocument } from "./projection.ts";
import { HelperTransport, TOKEN, type AttachReply, type Outcome } from "./transport.ts";

export const SERVICE_SCHEMA = "gentle-pi.desktop-session-service/v1";
export const SERVICE_CHANNEL = "gentle:desktop:session-service";
export interface Context {
  hasUI: boolean;
  mode: string;
  sessionManager: { getSessionId(): string | undefined };
  ui: { notify(text: string, level: "warning"): void };
}
export interface Pi {
  events: { emit(channel: string, request: { context: Context; respond(service: unknown): void }): void };
  on(event: "session_start" | "session_shutdown", handler: (event: unknown, ctx: Context) => void | Promise<void>): void;
}
interface Service {
  schema: string;
  read(): unknown;
  observe(callback: (snapshot: unknown) => void): () => void;
  dispose(): void;
}
export interface Transport {
  attach(token: string, session: string, deadline?: number): Promise<AttachReply>;
  update(generation: string, sequence: number, outcome: Outcome, document?: unknown, deadline?: number): Promise<void>;
  close(): Promise<void>;
}
export interface Runtime {
  now(): number;
  later(callback: () => void, delay: number): ReturnType<typeof setTimeout>;
  cancel(timer: ReturnType<typeof setTimeout>): void;
  connect(binary: string, env: NodeJS.ProcessEnv, fail: (reason: string) => void): Transport;
}
export const runtime: Runtime = {
  now: () => Date.now(), later: (callback, delay) => setTimeout(callback, delay), cancel: timer => clearTimeout(timer),
  connect: (binary, env, fail) => new HelperTransport(binary, env, fail),
};
const serviceShape = (value: unknown): value is Service => {
  const service = record(value);
  return service.schema === SERVICE_SCHEMA && [service.read, service.observe, service.dispose].every(fn => typeof fn === "function");
};

export class SessionOwner {
  private service?: Service;
  private unobserve?: () => void;
  private timer?: ReturnType<typeof setTimeout>;
  private transport?: Transport;
  private generation?: string;
  private sequence = 0;
  private epoch = 0;
  private stopped = false;
  private ending = false;
  private ownedToken: string;
  private helper: string;
  private latest?: PanelDocument;
  private publishing?: Promise<void>;
  private shutdownPromise?: Promise<boolean>;
  private notified = false;
  private pi: Pi;
  private ctx: Context;
  private session: string;
  private env: NodeJS.ProcessEnv;
  private clock: Runtime;
  private terminal: () => void;

  constructor(pi: Pi, ctx: Context, session: string, launch: { token: string; helper: string }, env: NodeJS.ProcessEnv, clock: Runtime, terminal: () => void) {
    this.pi = pi; this.ctx = ctx; this.session = session; this.env = env; this.clock = clock; this.terminal = terminal;
    this.ownedToken = launch.token;
    this.helper = launch.helper;
  }

  start(): void {
    const epoch = this.epoch;
    this.timer = this.clock.later(() => { this.timer = undefined; void this.begin(epoch); }, 0);
  }

  private contextCurrent(): boolean {
    try { return this.ctx.hasUI && this.ctx.mode === "tui" && this.ctx.sessionManager.getSessionId() === this.session; }
    catch { return false; }
  }
  private current(epoch: number): boolean {
    return !this.stopped && !this.ending && epoch === this.epoch && this.contextCurrent();
  }
  private clearToken(): void {
    if (this.env.IVY_GENTLE_ATTACH_TOKEN === this.ownedToken) delete this.env.IVY_GENTLE_ATTACH_TOKEN;
  }
  private stopObservation(): void {
    this.epoch++;
    if (this.timer !== undefined) this.clock.cancel(this.timer);
    this.timer = undefined;
    const unobserve = this.unobserve;
    this.unobserve = undefined;
    try { unobserve?.(); } catch { /* Upstream cleanup must not prevent helper revocation. */ }
    const service = this.service;
    this.service = undefined;
    try { service?.dispose(); } catch { /* The owned observer was uncoupled first. */ }
    this.latest = undefined;
  }
  private fail(): void {
    if (this.stopped) return;
    this.stopped = true;
    this.stopObservation();
    this.clearToken();
    this.terminal();
    if (!this.notified && this.contextCurrent()) {
      this.notified = true;
      try { this.ctx.ui.notify("Ivy stopped observing this Gentle session. Open a new Gentle console to connect again.", "warning"); } catch { /* A disposed context cannot receive diagnostics. */ }
    }
    void this.transport?.close();
  }

  private async begin(epoch: number): Promise<void> {
    if (!this.current(epoch)) return;
    try {
      const deadline = this.clock.now() + 2000;
      this.transport = this.clock.connect(this.helper, this.env, () => this.fail());
      const reply = await this.transport.attach(this.ownedToken, this.session, deadline);
      if (!this.current(epoch)) { this.clearToken(); await this.transport.close(); return; }
      if (!TOKEN.test(reply.generation) || !TOKEN.test(reply.next_token) || !TOKEN.test(reply.watch_token) || this.env.IVY_GENTLE_ATTACH_TOKEN !== this.ownedToken) {
        this.fail(); return;
      }
      this.generation = reply.generation;
      this.ownedToken = reply.next_token;
      this.env.IVY_GENTLE_ATTACH_TOKEN = this.ownedToken;
      this.bootstrap(epoch, this.clock.now() + 10000);
    } catch { this.fail(); }
  }

  private bootstrap(epoch: number, deadline: number): void {
    if (!this.current(epoch)) return;
    try {
      let unsupported = false;
      if (!this.service) this.pi.events.emit(SERVICE_CHANNEL, { context: this.ctx, respond: candidate => {
        if (!this.current(epoch) || this.service) return;
        if (serviceShape(candidate)) this.service = candidate;
        else unsupported = true;
      } });
      if (unsupported) { void this.finish("unsupported_service"); return; }
      const snapshot = this.service?.read();
      if (snapshot !== undefined) {
        const outcome = this.validateSnapshot(snapshot);
        if (outcome) { void this.finish(outcome); return; }
        const unobserve = this.service!.observe(next => {
          if (!this.current(epoch)) return;
          const invalid = this.validateSnapshot(next);
          if (invalid) void this.finish(invalid);
          else this.publish(next, epoch);
        });
        if (!this.current(epoch)) { unobserve(); return; }
        this.unobserve = unobserve;
        this.publish(snapshot, epoch);
        this.heartbeat(epoch);
        return;
      }
      if (this.clock.now() >= deadline) { void this.finish(this.service ? "unavailable" : "missing_service"); return; }
      this.timer = this.clock.later(() => { this.timer = undefined; this.bootstrap(epoch, deadline); }, 100);
    } catch { void this.finish("unavailable"); }
  }

  private validateSnapshot(snapshot: unknown): "unsupported_service" | "unavailable" | undefined {
    if (record(snapshot).schema !== SNAPSHOT_SCHEMA) return "unsupported_service";
    return currentSnapshot(snapshot, this.session) ? undefined : "unavailable";
  }
  private heartbeat(epoch: number): void {
    if (!this.current(epoch)) return;
    this.timer = this.clock.later(() => {
      this.timer = undefined;
      if (!this.current(epoch)) return;
      try {
        const snapshot = this.service?.read();
        if (snapshot === undefined) { void this.finish("unavailable"); return; }
        const invalid = this.validateSnapshot(snapshot);
        if (invalid) { void this.finish(invalid); return; }
        this.publish(snapshot, epoch);
        this.heartbeat(epoch);
      } catch { void this.finish("unavailable"); }
    }, 5000);
  }
  private publish(snapshot: unknown, epoch: number): void {
    if (!this.current(epoch)) return;
    try { this.latest = projectSnapshot(snapshot, this.session, new Date(this.clock.now())); }
    catch { void this.finish("unavailable"); return; }
    if (!this.publishing) this.publishing = this.drain(epoch);
  }
  private async drain(epoch: number): Promise<void> {
    try {
      while (this.latest && this.current(epoch)) {
        const document = this.latest;
        this.latest = undefined;
        await this.transport!.update(this.generation!, ++this.sequence, "snapshot", document, this.clock.now() + 2000);
      }
    } catch { this.fail(); }
    finally { this.publishing = undefined; }
  }

  private finish(outcome: "missing_service" | "unsupported_service" | "unavailable"): Promise<boolean> {
    return this.shutdown(outcome);
  }
  shutdown(reason: string): Promise<boolean> {
    if (this.shutdownPromise) return this.shutdownPromise;
    const replace = ["new", "resume", "fork", "reload"].includes(reason);
    this.ending = true;
    this.stopObservation();
    this.shutdownPromise = this.end(replace, reason);
    return this.shutdownPromise;
  }
  private async end(replace: boolean, reason: string): Promise<boolean> {
    const deadline = this.clock.now() + 2000;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let parked = false;
    try {
      if (!this.stopped && this.generation && this.transport) {
        const deadlineExpired = new Promise<never>((_, reject) => {
          timer = this.clock.later(() => reject(new Error("Shutdown deadline exceeded")), Math.max(0, deadline - this.clock.now()));
        });
        const drainAndEnd = async () => {
          await this.publishing;
          if (this.stopped || this.clock.now() >= deadline) throw new Error("Shutdown unavailable");
          const outcome: Outcome = replace ? "detach" : reason === "quit" ? "ended" :
            ["missing_service", "unsupported_service"].includes(reason) ? reason as Outcome : "unavailable";
          await this.transport!.update(this.generation!, ++this.sequence, outcome, undefined, deadline);
        };
        await Promise.race([drainAndEnd(), deadlineExpired]);
        parked = replace && !this.stopped;
      }
    } catch { this.fail(); }
    finally {
      if (timer !== undefined) this.clock.cancel(timer);
      if (!parked) { this.clearToken(); this.terminal(); }
      await this.transport?.close();
      // An already emitted nonreplacement watch can still drain after the detach ack.
      parked = parked && !this.stopped;
      if (!parked) { this.clearToken(); this.terminal(); }
      this.stopped = true;
    }
    return parked;
  }
}
