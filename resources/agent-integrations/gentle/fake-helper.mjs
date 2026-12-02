#!/usr/bin/env node
import { createInterface } from 'node:readline';
import { appendFileSync } from 'node:fs';
const mode = process.env.IVY_TEST_MODE ?? 'normal';
let finishAfterWatch = false;
let stdinClosed = false;
const log = value => { if (process.env.IVY_TEST_LOG) appendFileSync(process.env.IVY_TEST_LOG, JSON.stringify(value) + '\n'); };
const write = value => {
  if (value.event) log({ event: 'output', kind: 'watch', reason: value.reason });
  else if (value.sequence !== undefined) log({ event: 'output', kind: 'ack', sequence: value.sequence });
  process.stdout.write(JSON.stringify(value) + '\n');
};
log({ event: 'launch', args: process.argv.slice(2), tokenInherited: Boolean(process.env.IVY_GENTLE_ATTACH_TOKEN), pid: process.pid });
const reader = createInterface({ input: process.stdin });
reader.on('line', line => {
  const request = JSON.parse(line);
  log({ tool: request.tool, session: request.session, sequence: request.sequence, outcome: request.outcome, document: request.document, tokenSent: typeof request.token === 'string', rpcEnvelope: 'id' in request || 'jsonrpc' in request });
  if (request.tool === 'gentle_attach') {
    if (mode === 'silence') return;
    if (['array-generation', 'array-next_token', 'array-watch_token'].includes(mode)) {
      const reply = { ok: true, generation: 'a'.repeat(64), next_token: 'b'.repeat(64), watch_token: 'c'.repeat(64) };
      const key = mode.slice('array-'.length); reply[key] = [reply[key]]; write(reply); return;
    }
    if (mode.startsWith('bad-error-')) {
      write(mode === 'bad-error-terminal' ? { ok: false, error: 'refused', terminal: false } :
        mode === 'bad-error-extra' ? { ok: false, error: 'refused', terminal: true, extra: 1 } :
        { ok: false, error: 7, terminal: true }); return;
    }
    if (mode === 'max-reply' || mode === 'over-reply') {
      const encoded = JSON.stringify({ ok: true, generation: 'a'.repeat(64), next_token: 'b'.repeat(64), watch_token: 'c'.repeat(64) });
      process.stdout.write(encoded + ' '.repeat(65536 - Buffer.byteLength(encoded) + (mode === 'over-reply' ? 1 : 0)) + '\n'); return;
    }
    if (mode === 'malformed') { write({ ok: true, generation: 'bad', next_token: 'b'.repeat(64), watch_token: 'c'.repeat(64) }); return; }
    if (mode === 'huge') { process.stdout.write('x'.repeat(65537)); return; }
    write({ ok: true, generation: 'a'.repeat(64), next_token: 'b'.repeat(64), watch_token: 'c'.repeat(64) });
  } else {
    if (mode === 'array-watch-reason') { write({ ok: true, event: 'revoked', reason: ['disabled'] }); return; }
    if (mode === 'replaced-outside') { write({ ok: true, event: 'revoked', reason: 'replaced' }); return; }
    if (request.outcome === 'detach' && mode.startsWith('detach-')) {
      const event = { ok: true, event: 'revoked', reason: ['disabled', 'failed', 'closed'].find(reason => mode.includes(reason)) ?? 'replaced' };
      const ack = { ok: true, sequence: request.sequence };
      if (mode.endsWith('-after')) {
        if (mode === 'detach-fragment-after') {
          finishAfterWatch = true;
          log({ event: 'output', kind: 'ack', sequence: ack.sequence });
          log({ event: 'output', kind: 'watch', reason: event.reason });
          const encoded = JSON.stringify(event) + '\n';
          process.stdout.write(JSON.stringify(ack) + '\n' + encoded.slice(0, 20));
          setTimeout(() => { process.stdout.write(encoded.slice(20)); finishAfterWatch = false; if (stdinClosed) setImmediate(() => process.exit(0)); }, 25);
          return;
        }
        if (mode === 'detach-disabled-late-after') {
          finishAfterWatch = true;
          write(ack);
          setTimeout(() => { write(event); finishAfterWatch = false; if (stdinClosed) setImmediate(() => process.exit(0)); }, 25);
          return;
        }
        write(ack); write(event);
        if (mode === 'detach-eof-after') setImmediate(() => process.exit(0));
        return;
      }
      write(event);
      if (mode === 'detach-eof') { process.exit(0); }
      if (mode === 'detach-hold') return;
      if (mode === 'detach-error') { write({ ok: false, error: 'detach refused', terminal: true }); return; }
      if (mode === 'detach-malformed') { write({ ok: true, sequence: request.sequence + 1 }); return; }
      setTimeout(() => write(ack), mode === 'detach-disabled' ? 0 : 25);
      return;
    }
    if (request.outcome === 'ended' && mode.startsWith('ended-')) {
      const event = { ok: true, event: 'revoked', reason: 'failed' };
      const ack = { ok: true, sequence: request.sequence };
      if (mode === 'ended-after') { write(ack); write(event); }
      else { write(event); write(ack); }
      return;
    }
    if (mode === 'revoke') { write({ ok: true, event: 'revoked', reason: 'disabled' }); return; }
    if (mode === 'eof') { process.exit(0); }
    if (mode === 'hold') return;
    if (mode === 'badseq') { write({ ok: true, sequence: request.sequence + 1 }); return; }
    setTimeout(() => write({ ok: true, sequence: request.sequence }), mode === 'delay' ? 100 : 0);
  }
});
reader.on('close', () => { stdinClosed = true; if (!finishAfterWatch && mode !== 'stubborn' && mode !== 'ignore-term') process.exit(0); });
if (mode === 'ignore-term') {
  process.on('SIGTERM', () => log({ event: 'ignored-term' }));
  setTimeout(() => process.exit(0), 2000);
}
if (mode === 'stubborn' || mode === 'ignore-term') setInterval(() => {}, 1000);
