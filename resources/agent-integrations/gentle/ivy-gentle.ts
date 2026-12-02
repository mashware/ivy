import { isAbsolute } from "node:path";
import { SessionOwner, runtime, type Context, type Pi, type Runtime } from "./owner.ts";
import { record } from "./projection.ts";
import { TOKEN } from "./transport.ts";

export function admitted(env: NodeJS.ProcessEnv): env is NodeJS.ProcessEnv & { IVY_GENTLE_ATTACH_TOKEN: string; IVY_SESSION_HELPER: string } {
  return env.GENTLE_PI_AGENTS_CHILD !== "1" && Boolean(env.PANEL_ID) &&
    Boolean(env.PANEL_DIR && isAbsolute(env.PANEL_DIR)) &&
    Boolean(env.IVY_SESSION_HELPER && isAbsolute(env.IVY_SESSION_HELPER)) &&
    TOKEN.test(env.IVY_GENTLE_ATTACH_TOKEN ?? "") &&
    (process.platform !== "win32" || /^[1-9][0-9]*$/.test(env.PANEL_SERVER_PID ?? ""));
}

export function bind(pi: Pi, env: NodeJS.ProcessEnv, clock: Runtime): void {
  if (!admitted(env)) return;
  let owner: SessionOwner | undefined;
  let terminal = false;
  pi.on("session_start", (_event, ctx: Context) => {
    if (terminal || owner || !admitted(env)) return;
    let session: string | undefined;
    try { if (!ctx.hasUI || ctx.mode !== "tui") return; session = ctx.sessionManager.getSessionId(); }
    catch { return; }
    if (!session || Buffer.byteLength(session) > 256) return;
    owner = new SessionOwner(pi, ctx, session, { token: env.IVY_GENTLE_ATTACH_TOKEN, helper: env.IVY_SESSION_HELPER }, env, clock, () => { terminal = true; });
    owner.start();
  });
  pi.on("session_shutdown", async event => {
    const previous = owner;
    if (!previous) return;
    const parked = await previous.shutdown(String(record(event).reason ?? "unknown"));
    if (owner === previous) owner = undefined;
    if (!parked) terminal = true;
  });
}

export default function ivyGentle(pi: Pi): void { bind(pi, process.env, runtime); }
