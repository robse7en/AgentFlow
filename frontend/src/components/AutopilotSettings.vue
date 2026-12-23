<script lang="ts" setup>
import { onMounted, ref } from 'vue';
import { api } from '@/api/client';
import { useConfigStore } from '@/stores/config';
import { STATUS_LABELS } from '@/taskPresentation';
import AutopilotPreview from '@/components/AutopilotPreview.vue';
import type { AutopilotStatus } from '@/api/types';

const store = useConfigStore();
const status = ref<AutopilotStatus | null>(null);
const busy = ref(false);
const error = ref('');

const run = async (work: () => Promise<AutopilotStatus>): Promise<void> => {
    busy.value = true;
    error.value = '';
    try {
        status.value = await work();
    } catch (cause) {
        error.value = cause instanceof Error ? cause.message : String(cause);
    } finally { busy.value = false; }
};

const flip = (event: Event, setting: 'enabled' | 'draftPullRequests' | 'askReporter'): Promise<void> => {
    const box = event.target as HTMLInputElement;
    const wanted = box.checked;
    // The box shows the saved state until the change is saved.
    box.checked = !wanted;
    return run(() => api.setAutopilot({ [setting]: wanted }));
};

const outcome = (ticket: AutopilotStatus['tickets'][number]): string => {
    if (ticket.problem) return ticket.problem;
    if (ticket.state === 'STARTING') return 'Creating the task…';
    return ticket.tasks.length ? '' : 'Its task was deleted';
};

onMounted(() => run(api.autopilotStatus));
</script>

<template>
    <div v-if="store.config?.jira.enabled" class="panel">
        <h3>Jira autopilot</h3>
        <p class="small muted">While the desktop app is open, autopilot starts tasks for the matching bugs in your
            current sprint<template v-if="status">, up to {{ status.limit }} at a time</template>. Nobody
            reviews the requirements: the Architect asks you in AgentFlow when something is unclear, then the work
            continues. Its agents have no Jira, Confluence or other connected services.</p>
        <label class="choice"><input type="checkbox" :checked="status?.enabled" :disabled="busy || !status"
            @change="flip($event, 'enabled')" /> Start matching tickets automatically</label>
        <label class="choice"><input type="checkbox" :checked="status?.askReporter" :disabled="busy || !status"
            @change="flip($event, 'askReporter')" /> Ask the reporter on Jira</label>
        <p class="small muted">With this on, questions only the reporter can answer are posted on their ticket as one
            comment, in your name. The task waits, and continues when the reporter or you reply. Nothing is posted on
            tickets you reported yourself. With it off, every question comes to you.</p>
        <label class="choice"><input type="checkbox" :checked="status?.draftPullRequests" :disabled="busy || !status"
            @change="flip($event, 'draftPullRequests')" /> Give the final approval too, and open a draft pull request</label>
        <p class="small muted">With this on, autopilot pushes the branch and opens the draft without asking you. It stops
            for new test failures, high risk, open questions and blocking findings, and lists smaller doubts in the pull
            request. Your ticket moves on when you mark the draft ready for review. With it off, final approval is
            yours.</p>
        <p v-if="error" class="alert error" role="alert">{{ error }}</p>
        <p v-if="status?.enabled && status.problem" class="alert warn">Last check failed: {{ status.problem }}</p>
        <p v-if="status?.draftPullRequests && status.draftsProblem" class="alert warn">No drafts are opened: {{ status.draftsProblem }}</p>
        <table v-if="status?.tickets.length">
            <thead><tr><th>Ticket</th><th>Tasks</th><th></th></tr></thead>
            <tbody>
                <tr v-for="ticket in status.tickets" :key="ticket.key">
                    <td>{{ ticket.key }}</td>
                    <td>
                        <div v-for="task in ticket.tasks" :key="task.jiraKey">
                            <RouterLink :to="{ name: 'task', params: { jiraKey: task.jiraKey } }">{{ task.jiraKey }}</RouterLink>
                            <span class="small muted">{{ ' ' + STATUS_LABELS[task.status] }}{{ task.active ? '' : ' · handed back to you' }}</span>
                        </div>
                        {{ outcome(ticket) }}
                    </td>
                    <td><button v-if="!ticket.tasks.length && ticket.state !== 'STARTING'" type="button" :disabled="busy"
                        @click="run(() => api.forgetAutopilotTicket(ticket.key))">Allow again</button></td>
                </tr>
            </tbody>
        </table>
        <AutopilotPreview />
    </div>
</template>

<style scoped>
.choice { display: flex; align-items: center; gap: 0.5rem; margin-bottom: 0.9rem; }
.choice input { width: auto; }
table { margin-bottom: 1.2rem; }
td { vertical-align: top; }
</style>
