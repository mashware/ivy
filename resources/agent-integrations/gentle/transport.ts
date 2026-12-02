import { spawn, type ChildProcessWithoutNullStreams } from "node:child_process";
import { isAbsolute } from "node:path";
import { DOCUMENT_LIMIT, record } from "./projection.ts";

export const TOKEN = /^[a-f0-9]{64}$/;
export const isToken = (value: unknown): value is string => typeof value === "string" && TOKEN.test(value);
const MAX_LINE = 64 * 1024;
const REASONS = new Set(["disabled", "replaced", "closed", "failed"]);
const OUTCOMES = new Set(["snapshot", "missing_service", "unsupported_service", "unavailable", "ended", "detach"]);
export interface AttachReply { ok: true; generation: string; next_token: string; watch_token: string }
export type Outcome = "snapshot" | "missing_service" | "unsupported_service" | "unavailable" | "ended" | "detach";
interface Pending {
  accept(value: Record<string, unknown>): void;
  reject(error: Error): void;
  timer: ReturnType<typeof setTimeout>;
}
const keysAre = (value: Record<string, unknown>, keys: string[]) =>
  Object.keys(value).length === keys.length && keys.every(key => Object.hasOwn(value, key));

export class HelperTransport {
  private child: ChildProcessWithoutNullStreams;
  private pending?: Pending;
  private buffer = Buffer.alloc(0);
  private terminal = false;
  private detaching: "none" | "pending" | "acknowledged" = "none";
  private closing = false;
  private closePromise?: Promise<void>;
  private onFailure: (reason: string) => void;

  constructor(binary: string, env: NodeJS.ProcessEnv, onFailure: (reason: string) => void) {
    this.onFailure = onFailure;
    if (!isAbsolute(binary)) throw new Error("Absolute session helper required");
    const childEnv = { ...env };
    delete childEnv.IVY_GENTLE_ATTACH_TOKEN;
    this.child = spawn(binary, ["gentle"], { env: childEnv, stdio: ["pipe", "pipe", "pipe"], windowsHide: true });
    this.child.stderr.resume();
    this.child.stdout.on("data", (chunk: Buffer) => this.receive(chunk));
    this.child.stdout.on("end", () => { if (!this.closing && this.detaching !== "acknowledged") this.fail("Helper output ended"); });
    this.child.on("exit", () => { if (!this.closing && this.detaching !== "acknowledged") this.fail("Helper exited"); });
    this.child.on("error", () => this.fail("Helper could not start"));
    this.child.stdin.on("error", () => { if (!this.closing) this.fail("Helper input failed"); });
  }

  private receive(chunk: Buffer): void {
    if (this.terminal || (this.closing && this.detaching !== "acknowledged")) return;
    let offset = 0;
    while (offset < chunk.length) {
      const newline = chunk.indexOf(10, offset);
      const end = newline < 0 ? chunk.length : newline;
      const size = end - offset;
      if (this.buffer.length + size > MAX_LINE) { this.fail("Helper reply too large"); return; }
      this.buffer = Buffer.concat([this.buffer, chunk.subarray(offset, end)]);
      if (newline < 0) return;
      let value: Record<string, unknown>;
      try { value = record(JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(this.buffer))); }
      catch { this.fail("Malformed helper reply"); return; }
      this.buffer = Buffer.alloc(0);
      offset = newline + 1;
      if (value.event !== undefined) {
        if (!keysAre(value, ["ok", "event", "reason"]) || value.ok !== true || value.event !== "revoked" || (typeof value.reason !== "string" || !REASONS.has(value.reason))) {
          this.fail("Malformed helper notification"); return;
        }
        // Receiver detach can revoke its watch before or after acknowledging parking.
        if (value.reason === "replaced" && this.detaching !== "none") continue;
        this.fail(`Gentle observation revoked: ${value.reason}`);
        return;
      }
      if (!this.pending) { this.fail("Unexpected helper reply"); return; }
      const pending = this.pending;
      this.pending = undefined;
      clearTimeout(pending.timer);
      if (value.ok === false) {
        const valid = keysAre(value, ["ok", "error", "terminal"]) && typeof value.error === "string" && [...value.error].length <= 256 && value.terminal === true;
        const reason = valid ? "Helper refused Gentle observation" : "Malformed helper refusal";
        pending.reject(new Error(reason));
        this.fail(reason);
        return;
      }
      pending.accept(value);
      if (this.terminal) return;
    }
  }

  private request<T>(request: Record<string, unknown>, validate: (value: Record<string, unknown>) => T, deadline = Date.now() + 2000): Promise<T> {
    if (this.terminal || this.closing) return Promise.reject(new Error("Helper is closed"));
    if (this.pending) return Promise.reject(new Error("Helper already has a pending request"));
    if (this.detaching !== "none") return Promise.reject(new Error("Helper is detached"));
    const encoded = JSON.stringify(request) + "\n";
    if (Buffer.byteLength(encoded) - 1 > MAX_LINE) return Promise.reject(new Error("Helper request too large"));
    return new Promise<T>((resolve, reject) => {
      this.pending = {
        accept: value => {
          try { resolve(validate(value)); }
          catch {
            reject(new Error("Malformed helper acknowledgment"));
            this.fail("Malformed helper acknowledgment");
          }
        },
        reject,
        timer: setTimeout(() => this.fail("Helper acknowledgment deadline exceeded"), Math.max(0, deadline - Date.now())),
      };
      if (Date.now() >= deadline) { this.fail("Helper acknowledgment deadline exceeded"); return; }
      if (request.outcome === "detach") this.detaching = "pending";
      this.child.stdin.write(encoded, error => { if (error) this.fail("Helper input failed"); });
    });
  }

  attach(token: string, session: string, deadline?: number): Promise<AttachReply> {
    if (!isToken(token) || !session || Buffer.byteLength(session) > 256) return Promise.reject(new Error("Invalid Gentle launch identity"));
    return this.request({ tool: "gentle_attach", v: 1, token, session }, value => {
      if (!keysAre(value, ["ok", "generation", "next_token", "watch_token"]) || value.ok !== true ||
        !isToken(value.generation) || !isToken(value.next_token) || !isToken(value.watch_token)) throw new Error("Invalid attach");
      return value as unknown as AttachReply;
    }, deadline);
  }

  update(generation: string, sequence: number, outcome: Outcome, document?: unknown, deadline?: number): Promise<void> {
    if (!isToken(generation) || !Number.isSafeInteger(sequence) || sequence <= 0 ||
      !OUTCOMES.has(outcome) || (outcome === "snapshot") !== (document !== undefined) ||
      (document !== undefined && Buffer.byteLength(JSON.stringify(document)) > DOCUMENT_LIMIT)) return Promise.reject(new Error("Invalid update"));
    return this.request({ tool: "gentle_update", v: 1, generation, sequence, outcome, ...(document === undefined ? {} : { document }) }, value => {
      if (!keysAre(value, ["ok", "sequence"]) || value.ok !== true || value.sequence !== sequence) throw new Error("Invalid sequence acknowledgment");
      if (outcome === "detach") this.detaching = "acknowledged";
    }, deadline);
  }

  private fail(reason: string): void {
    if (this.terminal || (this.closing && this.detaching !== "acknowledged")) return;
    this.terminal = true;
    if (this.pending) {
      clearTimeout(this.pending.timer);
      this.pending.reject(new Error(reason));
      this.pending = undefined;
    }
    this.onFailure(reason);
    void this.close();
  }

  close(): Promise<void> {
    if (this.closePromise) return this.closePromise;
    this.closing = true;
    if (this.pending) {
      clearTimeout(this.pending.timer);
      this.pending.reject(new Error("Helper closed"));
      this.pending = undefined;
    }
    if (this.detaching !== "acknowledged") this.buffer = Buffer.alloc(0);
    this.closePromise = new Promise(resolve => {
      if (this.child.exitCode !== null || this.child.signalCode !== null) { resolve(); return; }
      let timer: ReturnType<typeof setTimeout>;
      const finish = () => { clearTimeout(timer); this.child.stdout.destroy(); resolve(); };
      this.child.once("exit", finish);
      timer = setTimeout(() => {
        this.child.kill("SIGKILL");
        this.child.removeListener("exit", finish);
        this.child.stdout.destroy();
        resolve();
      }, 250);
      this.child.stdin.end();
      if (this.detaching !== "acknowledged") this.child.stdout.destroy();
    });
    return this.closePromise;
  }
}
