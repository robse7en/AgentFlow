// The activity line that stands in for heartbeats. Agents whose transcripts AgentFlow reads are not
// asked for heartbeats, so a recent transcript write has to read as "working", never as a missing
// signal, while a quiet transcript still has to read as silence.
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';

const require = createRequire(new URL('../frontend/package.json', import.meta.url));
const { createServer } = require('vite');
const root = fileURLToPath(new URL('../frontend', import.meta.url));
const server = await createServer({
    root, server: { middlewareMode: true }, appType: 'custom',
    optimizeDeps: { noDiscovery: true, entries: [] },
});
try {
    const { pulseLine } = await server.ssrLoadModule('/src/activity/runs.ts');
    const now = Date.parse('2026-12-09T10:00:00Z');
    const run = ({ lastWriteAt = null, entries = [], available = true, ended = false } = {}) => ({
        entries, summary: { available, ended, lastWriteAt },
    });

    const recent = pulseLine([run({ lastWriteAt: '2026-12-09T09:59:48Z' })], now);
    assert.deepEqual(recent, { text: 'Working · transcript written 12s ago', silentMs: 0 });

    const quiet = pulseLine([run({ lastWriteAt: '2026-12-09T09:54:00Z' })], now);
    assert.deepEqual(quiet, { text: 'No transcript writes for 6m', silentMs: 6 * 60_000 });

    const call = { status: 'run', station: 'shell', label: 'cargo test', startedAt: '2026-12-09T09:57:00Z' };
    assert.equal(pulseLine([run({ lastWriteAt: '2026-12-09T09:57:00Z', entries: [call] })], now).silentMs, 0);

    // No transcript data (Python backend, a generic CLI) or no write yet: the heartbeat path decides.
    assert.equal(pulseLine([run({ available: false, lastWriteAt: '2026-12-09T09:59:48Z' })], now), null);
    assert.equal(pulseLine([run()], now), null);
    assert.equal(pulseLine([run({ ended: true, lastWriteAt: '2026-12-09T09:59:48Z' })], now), null);
    console.log('Pulse line checks passed: recent writes, silence, running call, no data.');
} finally {
    await server.close();
}
