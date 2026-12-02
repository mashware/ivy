export interface PanelLine {
  key: string;
  text: string;
  style?: "title" | "section" | "dim" | "warn";
}
export interface PanelDocument {
  v: 1;
  updated_at: string;
  phase: "Gentle";
  header: true;
  stale_after_minutes: 1;
  attention?: "wait";
  lines: PanelLine[];
}
type Row = Record<string, unknown>;
export const SNAPSHOT_SCHEMA = "gentle-shell.desktop-feed/v1";
export const DOCUMENT_LIMIT = 48 * 1024;
const LINE_LIMIT = 2048;
const LINE_COUNT = 128;
export const record = (value: unknown): Row =>
  value !== null && typeof value === "object" && !Array.isArray(value) ? value as Row : {};
const list = (value: unknown): unknown[] => Array.isArray(value) ? value : [];
const word = (value: unknown, fallback = "Unavailable") =>
  typeof value === "string" && value.length ? value.toWellFormed().replace(/[\u0000-\u001f\u007f-\u009f]/g, " ") : fallback;
const count = (value: unknown) => typeof value === "number" && Number.isFinite(value) ? String(value) : "?";

export function clipUtf8(text: string, maximum: number): string {
  if (Buffer.byteLength(text) <= maximum && [...text].length <= 512) return text;
  const suffix = "… [clipped]";
  const budget = maximum - Buffer.byteLength(suffix);
  // The native painter's 512-character ceiling must not silently eat the notice.
  const scalarBudget = 512 - [...suffix].length;
  let bytes = 0;
  let scalars = 0;
  let result = "";
  for (const scalar of text) {
    bytes += Buffer.byteLength(scalar);
    scalars++;
    if (bytes > budget || scalars > scalarBudget) break;
    result += scalar;
  }
  return result + suffix;
}

export function currentSnapshot(value: unknown, session: string): boolean {
  const snapshot = record(value);
  return snapshot.schema === SNAPSHOT_SCHEMA && record(snapshot.identity).sessionId === session;
}

function relativeLabel(value: unknown, roots: unknown[]): string {
  const path = word(value).replaceAll("\\", "/");
  const absolute = /^(?:[a-zA-Z]:|\/)/.test(path);
  if (!absolute) return path;
  const prefixes = roots.filter((root): root is string => typeof root === "string")
    .map(root => ({ root, prefix: root.replaceAll("\\", "/").replace(/\/+$/, "") + "/" }))
    .filter(({ prefix }) => prefix !== "/" && !/^[a-zA-Z]:\/$/.test(prefix))
    .sort((a, b) => b.prefix.length - a.prefix.length);
  for (const { root, prefix } of prefixes) {
    const windows = /^[a-zA-Z]:/.test(root) || root.includes("\\");
    if ((windows ? path.toLowerCase() : path).startsWith(windows ? prefix.toLowerCase() : prefix)) {
      return path.slice(prefix.length);
    }
  }
  return path.split("/").at(-1) || "File";
}

export function projectSnapshot(value: unknown, session: string, observedAt: Date): PanelDocument {
  if (!currentSnapshot(value, session)) throw new Error("Unavailable current-session snapshot");
  const snapshot = record(value);
  const document: PanelDocument = {
    v: 1, updated_at: observedAt.toISOString(), phase: "Gentle", header: true,
    stale_after_minutes: 1, lines: [],
  };
  let clipped = false;
  let serial = 0;
  const add = (text: string, style?: PanelLine["style"]) => {
    const bounded = clipUtf8(text, LINE_LIMIT);
    if (bounded !== text) clipped = true;
    if (document.lines.length >= LINE_COUNT - 1) { clipped = true; return; }
    document.lines.push({ key: `gentle-${serial++}`, text: bounded, ...(style ? { style } : {}) });
  };
  const section = (name: string) => add(name, "section");
  const sourceNotice = (sectionValue: Row) => {
    if (sectionValue.truncated === true) add("Producer truncated this section", "warn");
  };
  add("Gentle", "title");
  const activity = record(snapshot.activity);
  add(`Activity: ${word(activity.label)} · ${word(activity.state)}`);
  add(`Source updated: ${word(snapshot.updatedAt)} · Observed: ${observedAt.toISOString()}`, "dim");

  section("Tasks");
  const todo = record(snapshot.todo);
  if (snapshot.todo == null) add("Tasks unavailable from producer", "dim");
  else {
    const progress = record(todo.progress);
    add(`Progress: ${count(progress.done)}/${count(progress.total)} done · ${count(progress.open)} open`);
    const items = list(todo.items);
    if (items.length === 0) add("No tasks reported", "dim");
    for (const item of items) {
      const task = record(item);
      add(`${word(task.title)} · ${word(task.state)}`);
    }
    sourceNotice(todo);
  }

  section("Helpers");
  const agents = record(snapshot.agents);
  if (snapshot.agents == null) add("Helpers unavailable from producer", "dim");
  else {
    const items = list(agents.items);
    if (items.length === 0) add("No helpers reported", "dim");
    for (const item of items) {
      const agent = record(item);
      add(`${word(agent.name)} (${word(agent.id)}) · ${word(agent.state)} · ${word(agent.step, "No step reported")}`);
    }
    sourceNotice(agents);
  }

  section("Jobs");
  const jobs = record(snapshot.jobs);
  if (snapshot.jobs == null) add("Jobs unavailable from producer", "dim");
  else {
    const running = list(jobs.running);
    const recent = list(jobs.recent);
    if (running.length + recent.length === 0) add("No jobs reported", "dim");
    for (const [entries, status] of [[running, "running"], [recent, undefined]] as const) {
      for (const item of entries) {
        const job = record(item);
        add(`${word(job.label)} (${word(job.id)}) · ${word(job.status, status)}`);
      }
    }
    sourceNotice(jobs);
  }

  section("Question");
  if (snapshot.pendingQuestion == null) add("No pending question reported", "dim");
  else {
    document.attention = "wait";
    const question = record(snapshot.pendingQuestion);
    const questions = list(question.questions);
    for (const item of questions.length ? questions : [question]) {
      const entry = record(item);
      if (typeof entry.header === "string" && entry.header) add(word(entry.header));
      add(word(entry.question));
      for (const option of list(entry.options)) {
        const choice = record(option);
        add(`${word(choice.label)}${choice.description ? ` — ${word(choice.description)}` : ""}`);
      }
      sourceNotice(entry);
    }
    add("Answer in the Gentle console", "dim");
    sourceNotice(question);
  }

  section("Changes");
  const changes = record(snapshot.changes);
  if (snapshot.changes == null) add("Changes unavailable from producer", "dim");
  else {
    const summary = record(changes.summary);
    add(`${count(summary.files)} files · +${count(summary.added)} / −${count(summary.deleted)}`);
    const files = list(changes.files);
    if (files.length === 0) add("No changes reported", "dim");
    const roots = [record(snapshot.identity).cwd, ...list(changes.worktrees).map(tree => record(tree).root)];
    for (const item of files) {
      const file = record(item);
      add(`${relativeLabel(file.path, roots)} · ${word(file.status)} · +${count(file.added)} / −${count(file.deleted)}`);
    }
    sourceNotice(changes);
  }
  section("Integrations");
  add(snapshot.integrations == null ? "Integrations unavailable from producer" : "Unsupported integrations source", "dim");

  const notice: PanelLine = { key: "gentle-clipped", text: "Panel clipped; more producer state is available in the Gentle console", style: "warn" };
  if (clipped) document.lines.push(notice);
  while (Buffer.byteLength(JSON.stringify(document)) > DOCUMENT_LIMIT) {
    if (document.lines.at(-1)?.key === notice.key) document.lines.pop();
    document.lines.pop();
    document.lines.push(notice);
  }
  return document;
}
