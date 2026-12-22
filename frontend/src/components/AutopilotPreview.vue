<script lang="ts" setup>
import { ref } from 'vue';
import { api, jiraTicketUrl } from '@/api/client';
import { useConfigStore } from '@/stores/config';
import type { AutopilotPreview, AutopilotTarget } from '@/api/types';

const store = useConfigStore();
const preview = ref<AutopilotPreview | null>(null);
const busy = ref(false);
const error = ref('');

const check = async (): Promise<void> => {
    busy.value = true;
    error.value = '';
    try {
        preview.value = await api.autopilotPreview();
    } catch (cause) {
        preview.value = null;
        error.value = cause instanceof Error ? cause.message : String(cause);
    } finally { busy.value = false; }
};

const place = (target: AutopilotTarget): string => target.project ?? target.repository;
const SOURCE = { ticket: 'named in the ticket', rule: 'from the rule', project: "the project's default" };
</script>

<template>
    <div v-if="store.config?.jira.enabled" class="panel">
        <h3>Jira autopilot <span class="hint">dry run</span></h3>
        <p class="small muted">Lists the tickets autopilot would pick up, and where it would do the work. It only reads:
            no task is created and nothing changes in Jira. Set the statuses, ticket types and rules in
            <span class="mono">jira.autopilot</span> in config.json, then reload the configuration.</p>
        <button type="button" :disabled="busy" @click="check">{{ busy ? 'Checking Jira…' : 'Check now' }}</button>
        <p v-if="error" class="alert error" role="alert">{{ error }}</p>
        <div v-if="preview" class="result" role="status">
            <p v-if="!preview.tickets.length" class="small">No tickets match right now.</p>
            <table v-else>
                <thead><tr><th>Ticket</th><th>Epic</th><th>Where the work would go</th></tr></thead>
                <tbody>
                    <tr v-for="ticket in preview.tickets" :key="ticket.key">
                        <td><a :href="jiraTicketUrl(store.config.jiraBaseUrl, ticket.key) ?? undefined" target="_blank"
                            rel="noreferrer">{{ ticket.key }}</a> {{ ticket.summary }}
                            <div class="small muted">{{ ticket.issueType }} · {{ ticket.status }}<template
                                v-if="ticket.hasTask"> · already has a task</template></div></td>
                        <td>{{ ticket.epic ?? 'None' }}</td>
                        <td v-if="ticket.problem"><strong>Would ask first.</strong> {{ ticket.problem }}.</td>
                        <td v-else>
                            <div v-for="(target, index) in ticket.targets" :key="index" :title="target.repository">
                                <span v-if="index" class="muted">May also change </span>{{ place(target) }} on
                                <span class="mono">{{ target.baseBranch }}</span>
                                <span class="small muted"> ({{ SOURCE[target.branchFrom] }})</span>
                            </div>
                        </td>
                    </tr>
                </tbody>
            </table>
            <p v-if="preview.more" class="small muted">Jira has more matching tickets than are listed here.</p>
            <details class="small"><summary>Jira search used</summary><code>{{ preview.jql }}</code></details>
        </div>
    </div>
</template>

<style scoped>
.result { margin-top: 0.9rem; }
.result td { vertical-align: top; }
.result details { margin-top: 0.7rem; }
.result code { overflow-wrap: anywhere; }
</style>
