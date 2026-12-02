import test from "node:test";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { helperBinary } from "./fixture.ts";
// The executable fixture uses a POSIX shebang; owner and projection tests remain portable.
const nativeTest = process.platform === "win32" ? test.skip : test;
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { HelperTransport } from "./transport.ts";
const root = mkdtempSync(join(tmpdir(), "ivy-gentle-transport-"));
const binary = process.platform === "win32" ? process.execPath : helperBinary(root);
const token = "d".repeat(64);
const transports: HelperTransport[] = [];
function helper(mode = "normal", executable = binary) {
  const failures: string[] = [];
  const log = `${root}/${transports.length}.jsonl`;
  const transport = new HelperTransport(executable, { ...process.env, IVY_GENTLE_ATTACH_TOKEN: token, IVY_TEST_MODE: mode, IVY_TEST_LOG: log }, reason => failures.push(reason));
  transports.push(transport);
  return { transport, failures, receipts: () => readFileSync(log, "utf8").trim().split("\n").map(line => JSON.parse(line)) };
}
test.after(async () => { await Promise.all(transports.map(transport => transport.close())); rmSync(root, { recursive: true, force: true }); });
nativeTest("actual helper receives literal gentle argument, stdin token and no token environment/RPC envelope", async () => {
  const { transport, receipts } = helper();
  const reply = await transport.attach(token, "native-session");
  assert.equal(reply.next_token, "b".repeat(64));
  await transport.update(reply.generation, 1, "snapshot", { lines: [{ text: "Actual state" }] });
  const rows = receipts();
  assert.deepEqual(rows[0], { event: "launch", args: ["gentle"], tokenInherited: false, pid: rows[0].pid });
  assert.ok(Number.isInteger(rows[0].pid));
  assert.equal(rows[1].tokenSent, true);
  assert.equal(rows[1].rpcEnvelope, false);
  assert.equal(rows[1].session, "native-session");
  assert.equal(rows[2].document.lines[0].text, "Actual state");
  await transport.close();
});
for (const order of ["before", "after", "eof-after"]) nativeTest(`expected detach replaced watch ${order} ack preserves valid ordinary acknowledgment`, async () => {
  const { transport, failures, receipts } = helper(`detach-${order}`);
  const reply = await transport.attach(token, "session");
  let acknowledged = false;
  const pending = transport.update(reply.generation, 1, "detach").then(() => { acknowledged = true; });
  if (order === "before") {
    const deadline = Date.now() + 1000;
    while (!receipts().some(row => row.kind === "watch") && Date.now() < deadline) await new Promise(resolve => setTimeout(resolve, 1));
    assert.ok(receipts().some(row => row.kind === "watch"));
    assert.equal(acknowledged, false, "Watch notification alone cannot acknowledge parking");
  }
  await pending;
  assert.equal(acknowledged, true);
  await new Promise(resolve => setTimeout(resolve, 10));
  assert.deepEqual(failures, []);
  assert.deepEqual(receipts().filter(row => row.event === "output").map(row => row.kind), order === "before" ? ["watch", "ack"] : ["ack", "watch"]);
  await assert.rejects(transport.update(reply.generation, 2, "unavailable"), /detached/);
  await transport.close();
});
for (const mode of ["detach-disabled", "detach-failed", "detach-closed", "detach-error", "detach-malformed", "detach-hold", "detach-eof"]) nativeTest(`${mode} cannot park on replaced notification without valid detach ack`, async () => {
  const { transport, failures, receipts } = helper(mode);
  const reply = await transport.attach(token, "session");
  await assert.rejects(transport.update(reply.generation, 1, "detach", undefined, Date.now() + 120));
  assert.equal(failures.length, 1);
  await assert.rejects(transport.update(reply.generation, 2, "detach"), /closed/);
  assert.equal(receipts().filter(row => row.tool === "gentle_update").length, 1);
});
nativeTest("disabled watch following valid detach ack still revokes successor authority", async () => {
  const { transport, failures } = helper("detach-disabled-after");
  const reply = await transport.attach(token, "session");
  await transport.update(reply.generation, 1, "detach");
  await new Promise(resolve => setTimeout(resolve, 10));
  assert.equal(failures.length, 1);
  await assert.rejects(transport.update(reply.generation, 2, "unavailable"), /closed/);
});
nativeTest("closing acknowledged helper drains separately delivered disabled watch before releasing ownership", async () => {
  const { transport, failures, receipts } = helper("detach-disabled-late-after");
  const reply = await transport.attach(token, "session");
  await transport.update(reply.generation, 1, "detach");
  await transport.close();
  assert.equal(failures.length, 1);
  assert.deepEqual(receipts().filter(row => row.event === "output").map(row => row.kind), ["ack", "watch"]);
});
nativeTest("closing acknowledged helper preserves partial replaced watch frame across teardown", async () => {
  const { transport, failures } = helper("detach-fragment-after");
  const reply = await transport.attach(token, "session");
  await transport.update(reply.generation, 1, "detach");
  await transport.close();
  assert.deepEqual(failures, []);
});
nativeTest("replaced notification without own detach remains terminal", async () => {
  const { transport, failures } = helper("replaced-outside");
  const reply = await transport.attach(token, "session");
  await assert.rejects(transport.update(reply.generation, 1, "snapshot", {}), /revoked/);
  assert.equal(failures.length, 1);
});
nativeTest("close kills only owned helper decisively after grace even when it ignores TERM", async () => {
  const { transport, receipts } = helper("ignore-term");
  await transport.attach(token, "session");
  const pid = receipts()[0].pid;
  const exists = () => { try { process.kill(pid, 0); return true; } catch { return false; } };
  assert.ok(exists());
  const started = Date.now(); await transport.close();
  const deadline = Date.now() + 500;
  while (exists() && Date.now() < deadline) await new Promise(resolve => setTimeout(resolve, 10));
  assert.equal(exists(), false, "Owned helper must actually exit after close grace");
  assert.ok(Date.now() - started < 900);
  assert.equal(process.kill(process.pid, 0), true);
});
nativeTest("distinct revocation interrupts pending publication with no ordinary reply", async () => {
  const { transport, failures } = helper("revoke");
  const reply = await transport.attach(token, "session");
  await assert.rejects(transport.update(reply.generation, 1, "unavailable"), /revoked/);
  assert.equal(failures.length, 1);
  await assert.rejects(transport.update(reply.generation, 2, "unavailable"), /closed/);
});
nativeTest("uncertain ack deadline is terminal and does not retry stdin request", async () => {
  const { transport, failures, receipts } = helper("silence");
  const started = Date.now();
  await assert.rejects(transport.attach(token, "session", Date.now() + 150), /deadline/);
  assert.ok(Date.now() - started < 700, "End-to-end helper deadline must not gain a separate pipe budget");
  assert.equal(failures.length, 1);
  await assert.rejects(transport.attach(token, "session"), /closed/);
  assert.equal(receipts().filter(row => row.tool === "gentle_attach").length, 1);
});
for (const mode of ["malformed", "huge"]) nativeTest(`${mode} acknowledgment terminates actual helper`, async () => {
  const { transport, failures } = helper(mode);
  await assert.rejects(transport.attach(token, "session"), mode === "huge" ? /too large/ : /Malformed/);
  assert.equal(failures.length, 1);
});
for (const mode of ["badseq", "eof"]) nativeTest(`${mode} during publication is terminal`, async () => {
  const { transport, failures } = helper(mode);
  const reply = await transport.attach(token, "session");
  await assert.rejects(transport.update(reply.generation, 1, "ended"));
  assert.equal(failures.length, 1);
});
nativeTest("owned stubborn helper closes within grace without signaling parent", async () => {
  const { transport } = helper("stubborn");
  await transport.attach(token, "session");
  const start = Date.now();
  await transport.close();
  assert.ok(Date.now() - start < 1000);
  assert.equal(process.kill(process.pid, 0), true);
});
nativeTest("document bytes, positive safe sequence and outcome shape reject locally before helper effects", async () => {
  const { transport, receipts } = helper();
  const reply = await transport.attach(token, "session");
  await assert.rejects(transport.update(reply.generation, 1, "snapshot", { text: "a".repeat(48 * 1024) }), /Invalid update/);
  await assert.rejects(transport.update(reply.generation, 1, "snapshot"), /Invalid update/);
  await assert.rejects(transport.update(reply.generation, 1, "ended", {}), /Invalid update/);
  await assert.rejects(transport.update(reply.generation, 0, "ended"), /Invalid update/);
  await assert.rejects(transport.update(reply.generation, 9007199254740992, "ended"), /Invalid update/);
  assert.equal(receipts().filter(row => row.tool === "gentle_update").length, 0);
  await transport.close();
});

for (const mode of ["bad-error-terminal", "bad-error-extra", "bad-error-text"]) nativeTest(`${mode} is a malformed terminal refusal and cannot resume`, async () => {
  const { transport, failures, receipts } = helper(mode);
  await assert.rejects(transport.attach(token, "session"), /Malformed helper refusal/);
  assert.equal(failures.length, 1);
  await assert.rejects(transport.attach(token, "session"), /closed/);
  assert.equal(receipts().filter(row => row.tool === "gentle_attach").length, 1);
});
nativeTest("JSON reply byte ceiling excludes newline and rejects one additional content byte", async () => {
  const exact = helper("max-reply");
  assert.equal((await exact.transport.attach(token, "session")).generation, "a".repeat(64));
  assert.deepEqual(exact.failures, []);
  await exact.transport.close();
  const over = helper("over-reply");
  await assert.rejects(over.transport.attach(token, "session"), /too large/);
  assert.equal(over.failures.length, 1);
});

for (const mode of ["array-generation", "array-next_token", "array-watch_token"]) nativeTest(`${mode} cannot coerce a credential into an admitted string`, async () => {
  const { transport, failures } = helper(mode);
  await assert.rejects(transport.attach(token, "session"), /Malformed helper acknowledgment/);
  assert.equal(failures.length, 1);
  await assert.rejects(transport.attach(token, "session"), /closed/);
});
nativeTest("watch reason arrays are malformed rather than coerced into lifecycle reasons", async () => {
  const { transport, failures } = helper("array-watch-reason");
  const reply = await transport.attach(token, "session");
  await assert.rejects(transport.update(reply.generation, 1, "unavailable"), /Malformed helper notification/);
  assert.equal(failures.length, 1);
});
nativeTest("exact helper engine starts and exits from spaced and quoted temporary paths", async () => {
  const spaced = mkdtempSync(join(tmpdir(), "ivy helper ' $(literal)-"));
  const { transport, receipts } = helper("stubborn", helperBinary(spaced));
  try {
    await transport.attach(token, "session");
    const pid = receipts()[0].pid;
    await transport.close();
    const exited = () => { try { process.kill(pid, 0); return false; } catch { return true; } };
    const deadline = Date.now() + 500;
    while (!exited() && Date.now() < deadline) await new Promise(resolve => setTimeout(resolve, 2));
    assert.ok(exited(), "Exact engine must actually exit after close grace");
  } finally { await transport.close(); rmSync(spaced, { recursive: true, force: true }); }
});
