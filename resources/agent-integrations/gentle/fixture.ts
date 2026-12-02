import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

// A PATH dispatcher can fork Node; exec the exact engine and quote spaced fixture paths.
export function helperBinary(root: string): string {
  const script = join(root, "fixture.mjs");
  const binary = join(root, "helper");
  const quote = (value: string) => "'" + value.replaceAll("'", "'\\''") + "'";
  writeFileSync(script, readFileSync(new URL("./fake-helper.mjs", import.meta.url)), { mode: 0o600 });
  writeFileSync(binary, `#!/bin/sh\nexec ${quote(process.execPath)} ${quote(script)} "$@"\n`, { mode: 0o700 });
  return binary;
}

import { SNAPSHOT_SCHEMA } from "./projection.ts";
export const fixture = () => ({
  schema: SNAPSHOT_SCHEMA, updatedAt: "2026-01-01T00:00:00Z",
  identity: { sessionId: "native-one", cwd: "/secret/project", sessionFile: "/secret/history", pid: 123 },
  activity: { label: "Working with reviewer", state: "alien-state" },
  todo: { items: [{ title: "Validate invoices", state: "in_progress" }], progress: { done: 2, total: 3, open: 1 }, truncated: false },
  agents: { items: [{ id: "helper-7", name: "Auditor", state: "reviewing", step: "Checking totals", spend: { cost: "DO-NOT-EXPOSE", tokens: 900 } }], spend: { cost: "DO-NOT-EXPOSE" } },
  jobs: { running: [{ id: "job-4", label: "Invoice suite" }], recent: [{ id: "job-3", label: "Previous suite", status: "interrupted" }] },
  pendingQuestion: { header: "Scope", question: "Which invoices?", options: [{ label: "All", description: "Every invoice" }], questions: [] },
  changes: { files: [{ path: "/secret/project/src/invoice.ts", status: "modified", added: 5, deleted: 2 }], summary: { files: 1, added: 5, deleted: 2 }, worktrees: [{ root: "/secret/project" }], truncated: true },
  integrations: null, usage: "DO-NOT-EXPOSE", commands: "DO-NOT-EXPOSE", cost: "DO-NOT-EXPOSE",
});
