// Exercise the actual Vue component with server time independent of this machine's clock.
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';

const require = createRequire(new URL('../frontend/package.json', import.meta.url));
const { createServer } = require('vite');
const root = fileURLToPath(new URL('../frontend', import.meta.url));
// The component reads the activity store, which needs a Pinia installed in the app that renders it.
// Rendering happens in a module Vite loads, so `vue` and `pinia` resolve to the same copies the
// component gets; a Vue or Pinia required from this script would be separate copies it never sees.
const RENDER = 'virtual:render-heartbeat';
const renderModule = {
    name: 'render-heartbeat',
    resolveId: (id) => (id === RENDER ? `\0${RENDER}` : null),
    load: (id) => (id === `\0${RENDER}` ? `
        import { createSSRApp } from 'vue';
        import { renderToString } from 'vue/server-renderer';
        import { createPinia } from 'pinia';
        import Heartbeat from '/src/components/AgentHeartbeat.vue';
        export const render = (node) =>
            renderToString(createSSRApp(Heartbeat, { node, taskKey: 'UI-1' }).use(createPinia()));
    ` : null),
};
const server = await createServer({
    root, server: { middlewareMode: true }, appType: 'custom',
    optimizeDeps: { noDiscovery: true, entries: [] }, plugins: [renderModule],
});
try {
    const { render } = await server.ssrLoadModule(RENDER);
    const snapshot = (age, state = 'RUNNING', received = true) => ({
        state,
        lastRun: {
            state,
            startedAt: '2020-01-01T00:00:00Z',
            heartbeat: {
                observedAt: `2020-01-01T00:${age}:00Z`,
                warningSince: '2020-01-01T00:00:00Z',
                receivedAt: received ? '2020-01-01T00:00:00Z' : null,
                phase: 'testing',
                warningSeconds: 600,
            },
        },
    });
    assert.match(await render(snapshot('09')), /Agent reported.*9m ago/);
    assert.match(await render(snapshot('10')), /Signal overdue/);
    assert.match(await render(snapshot('10', 'RUNNING', false)), /Signal overdue.*started 10m ago/);
    assert.match(await render(snapshot('02', 'RUNNING', false)), /Awaiting first agent signal/);
    assert.match(await render(snapshot('30', 'WAITING_FOR_USER')), /warnings paused/);
    assert.doesNotMatch(await render(snapshot('30', 'INTERRUPTED')), /Signal overdue/);
    assert.doesNotMatch(await render(snapshot('30', 'COMPLETED')), /Signal overdue/);
    assert.doesNotMatch(await render({ state: 'RUNNING' }), /Agent reported|Signal overdue/);
    const resumed = snapshot('30');
    resumed.lastRun.heartbeat.warningSince = '2020-01-01T00:29:00Z';
    assert.doesNotMatch(await render(resumed), /Signal overdue/);
    const unsafe = snapshot('01');
    unsafe.lastRun.heartbeat.phase = '<script>alert(1)</script>';
    assert.match(await render(unsafe), /&lt;script&gt;/);
    console.log('Heartbeat UI checks passed: threshold, no-signal, waits, recovery grace, clock skew, escaping.');
} finally {
    await server.close();
}
// Only reached when every check passed (a failed assertion throws past this). Server rendering never
// unmounts the component, so the shared clock's interval (useNow) would keep Node running forever.
process.exit(0);
