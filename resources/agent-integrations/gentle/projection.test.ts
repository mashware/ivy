import test from "node:test";
import assert from "node:assert/strict";
import { projectSnapshot, SNAPSHOT_SCHEMA, DOCUMENT_LIMIT } from "./projection.ts";

import { fixture } from "./fixture.ts";
const date = new Date("2026-01-02T00:00:00Z");
test("projects literal human fields, source time and observation time without raw private fields", () => {
  const doc = projectSnapshot(fixture(), "native-one", date);
  const text = doc.lines.map(line => line.text).join("\n");
  for (const expected of ["Working with reviewer", "alien-state", "Validate invoices · in_progress", "2/3 done", "Auditor (helper-7) · reviewing · Checking totals", "Invoice suite (job-4) · running", "Previous suite (job-3) · interrupted", "Which invoices?", "All — Every invoice", "Answer in the Gentle console", "src/invoice.ts · modified · +5 / −2", "Producer truncated", "Integrations unavailable", "2026-01-01T00:00:00Z", date.toISOString()]) assert.ok(text.includes(expected), expected);
  assert.equal(doc.attention, "wait");
  assert.equal(doc.updated_at, date.toISOString());
  const taskLines = doc.lines.slice(doc.lines.findIndex(line => line.text === "Tasks"), doc.lines.findIndex(line => line.text === "Helpers"));
  const changeLines = doc.lines.slice(doc.lines.findIndex(line => line.text === "Changes"), doc.lines.findIndex(line => line.text === "Integrations"));
  assert.ok(!taskLines.some(line => line.text === "Producer truncated this section"));
  assert.ok(changeLines.some(line => line.text === "Producer truncated this section"));
  for (const forbidden of ["DO-NOT-EXPOSE", "/secret", "native-one", "spend", "tokens", '"actions"', '"link"', '"usage"']) assert.ok(!JSON.stringify(doc).includes(forbidden), forbidden);
  assert.deepEqual(Object.keys(doc).sort(), ["attention", "header", "lines", "phase", "stale_after_minutes", "updated_at", "v"]);
});
test("empty observations differ from unavailable and idle never declares done", () => {
  const source: Record<string, unknown> = fixture();
  source.pendingQuestion = null;
  source.activity = { label: "Idle", state: "idle" };
  source.agents = { items: [] };
  source.jobs = null;
  const doc = projectSnapshot(source, "native-one", date);
  const text = doc.lines.map(line => line.text).join("\n");
  assert.ok(text.includes("No helpers reported"));
  assert.ok(text.includes("Jobs unavailable from producer"));
  assert.equal(doc.attention, undefined);
  assert.ok(!doc.lines.some(line => "mark" in line));
});
test("rejects mismatching exact session and schema instead of displaying identity", () => {
  assert.throws(() => projectSnapshot(fixture(), "native-two", date));
  assert.throws(() => projectSnapshot({ ...fixture(), schema: "future" }, "native-one", date));
});
test("UTF8 row, count and serialized global caps reserve a visible clipping notice", () => {
  const source = fixture();
  source.todo.items = Array.from({ length: 300 }, () => ({ title: "🦊".repeat(2000), state: "queued" }));
  const doc = projectSnapshot(source, "native-one", date);
  assert.ok(doc.lines.length <= 128);
  assert.ok(Buffer.byteLength(JSON.stringify(doc)) <= DOCUMENT_LIMIT);
  assert.ok(doc.lines.every(line => Buffer.byteLength(line.text) <= 2048 && !line.text.includes("\ufffd")));
  assert.equal(doc.lines.at(-1)?.key, "gentle-clipped");
  assert.ok(doc.lines.some(line => line.text.endsWith("… [clipped]")));
});
test("Windows roots compare as Windows paths and unknown absolute roots expose basename only", () => {
  const source = fixture();
  source.changes.files[0].path = "C:\\PRIVATE\\WORK\\src\\invoice.ts";
  source.changes.worktrees[0].root = "c:\\private\\work";
  let text = JSON.stringify(projectSnapshot(source, "native-one", date));
  assert.ok(text.includes("src/invoice.ts"));
  assert.ok(!text.includes("PRIVATE"));
  source.changes.files[0].path = "/foreign/secret/name.ts";
  text = JSON.stringify(projectSnapshot(source, "native-one", date));
  assert.ok(text.includes("name.ts"));
  assert.ok(!text.includes("/foreign"));
});
test("ASCII questions reserve clipping notice inside native painter character ceiling", () => {
  const source = fixture(); source.pendingQuestion.question = "q".repeat(2000);
  const doc = projectSnapshot(source, "native-one", date);
  const question = doc.lines.find(line => line.text.startsWith("qqqq"));
  assert.ok(question);
  assert.ok([...question.text].length <= 512);
  assert.ok(question.text.endsWith("… [clipped]"));
  assert.ok(doc.lines.some(line => line.key === "gentle-clipped"));
});

test("nonempty producer sections emit only receiving-boundary line fields", () => {
  const doc = projectSnapshot(fixture(), "native-one", new Date("2026-01-02T00:00:00Z"));
  assert.ok(doc.lines.some(line => line.text.includes("Validate invoices")));
  assert.ok(doc.lines.some(line => line.text.includes("Which invoices?")));
  for (const line of doc.lines) {
    assert.ok(Object.keys(line).every(key => ["key", "text", "style", "mark"].includes(key)), JSON.stringify(line));
  }
});

test("UTF16 producer truncation cannot emit lone surrogates into native JSON", () => {
  const source = fixture();
  source.todo.items[0].title = "native title\uD83D tail";
  source.pendingQuestion.question = "native question\uDC00 tail";
  const doc = projectSnapshot(source, "native-one", new Date("2026-01-02T00:00:00Z"));
  assert.ok(doc.lines.some(line => line.text.includes("native title� tail")));
  assert.ok(doc.lines.some(line => line.text.includes("native question� tail")));
  for (const line of doc.lines) assert.ok(line.text.isWellFormed(), JSON.stringify(line));
});

for (const crowding of ["line count", "encoded bytes"]) test(`pending question survives routine producer limits by ${crowding}`, () => {
  const source = fixture();
  const text = crowding === "encoded bytes" ? "é🙂".repeat(160) : "Routine work";
  source.todo.items = Array.from({ length: 100 }, (_, i) => ({ title: `${i} ${text}`, state: "in_progress" }));
  source.agents.items = Array.from({ length: 50 }, (_, i) => ({ ...source.agents.items[0], id: `helper-${i}`, name: text, step: text }));
  source.pendingQuestion.question = "URGENT_OWNER_QUESTION";
  const doc = projectSnapshot(source, "native-one", new Date("2026-01-02T00:00:00Z"));
  const shown = doc.lines.map(line => line.text).join("\n");
  assert.equal(doc.attention, "wait");
  assert.ok(shown.includes("URGENT_OWNER_QUESTION"));
  assert.ok(shown.includes("All — Every invoice"));
  assert.ok(shown.includes("Answer in the Gentle console"));
  assert.ok(shown.includes("Panel clipped"));
});
