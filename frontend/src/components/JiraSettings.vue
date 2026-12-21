<script lang="ts" setup>
import { computed, reactive, ref, watch } from 'vue';
import { api } from '@/api/client';
import { useConfigStore } from '@/stores/config';

const store = useConfigStore();
const form = reactive({ enabled: false, deployment: 'cloud', baseUrl: '', email: '', apiToken: '',
    autoTransitionStatus: '', autoTransitionFrom: '', prCreatedStatus: '', prCreatedFrom: '' });
const busy = ref<'save' | 'test' | null>(null);
const error = ref('');
const message = ref('');
const saved = computed(() => store.config?.jira);
const cloud = computed(() => form.deployment === 'cloud');

// One status per line: status names can contain commas.
const lines = (text: string): string[] => text.split('\n').map((line) => line.trim()).filter(Boolean);

// By value: saving another panel also replaces store.config, and must not discard edits made here.
watch(() => JSON.stringify(saved.value), () => {
    const jira = saved.value;
    if (!jira) return;
    form.enabled = jira.enabled;
    // A site without an email signs in with a personal access token (Server / Data Center).
    form.deployment = jira.baseUrl && !jira.email ? 'server' : 'cloud';
    form.baseUrl = jira.baseUrl ?? '';
    form.email = jira.email ?? '';
    form.autoTransitionStatus = jira.autoTransitionStatus ?? '';
    form.autoTransitionFrom = jira.autoTransitionFromStatuses.join('\n');
    form.prCreatedStatus = jira.prCreatedTransitionStatus ?? '';
    form.prCreatedFrom = jira.prCreatedTransitionFromStatuses.join('\n');
}, { immediate: true });

const tokenHint = computed(() => {
    if (saved.value?.tokenLocation === 'credentialStore') return 'saved in Windows Credential Manager';
    if (saved.value?.tokenLocation !== 'configFile') return '';
    return saved.value.credentialStoreAvailable
        ? 'saved in config.json as plain text; Save moves it to Windows Credential Manager'
        : 'saved in config.json';
});

const connection = () => ({
    baseUrl: form.baseUrl.trim() || null,
    email: cloud.value ? form.email.trim() || null : null,
    apiToken: form.apiToken.trim() || null,
});

const run = async (action: 'save' | 'test', work: () => Promise<string>): Promise<void> => {
    busy.value = action;
    error.value = '';
    message.value = '';
    try {
        message.value = await work();
    } catch (cause) {
        error.value = cause instanceof Error ? cause.message : String(cause);
    } finally { busy.value = null; }
};

const save = () => run('save', async () => {
    await store.setJira({ ...connection(), enabled: form.enabled,
        autoTransitionStatus: form.autoTransitionStatus.trim() || null,
        autoTransitionFromStatuses: lines(form.autoTransitionFrom),
        prCreatedTransitionStatus: form.prCreatedStatus.trim() || null,
        prCreatedTransitionFromStatuses: lines(form.prCreatedFrom),
    });
    form.apiToken = '';
    return 'Jira settings saved.';
});

const test = () => run('test', async () => `Signed in as ${(await api.testJira(connection())).account}.`);
</script>

<template>
    <form v-if="saved" class="panel" @submit.prevent="save">
        <h3>Jira</h3>
        <p class="small muted">Lets AgentFlow search tickets, copy a ticket's details and attachments for the
            Architect, and move its status. Without it, you can still create tasks from a prompt.</p>
        <label class="choice"><input v-model="form.enabled" type="checkbox" /> Connect AgentFlow to Jira</label>
        <div class="grid-2">
            <label class="field"><span>Deployment</span>
                <select v-model="form.deployment">
                    <option value="cloud">Jira Cloud</option>
                    <option value="server">Server / Data Center</option>
                </select></label>
            <label class="field"><span>Site URL</span>
                <input v-model="form.baseUrl" type="url" :required="form.enabled" autocomplete="off"
                    placeholder="https://yourcompany.atlassian.net" /></label>
            <label v-if="cloud" class="field"><span>Email <span class="hint">of your Atlassian account</span></span>
                <input v-model="form.email" type="text" inputmode="email" :required="form.enabled"
                    autocomplete="off" placeholder="you@yourcompany.com" /></label>
            <label class="field"><span>{{ cloud ? 'API token' : 'Personal access token' }}
                <span v-if="tokenHint" class="hint">{{ tokenHint }}</span></span>
                <input v-model="form.apiToken" type="password" autocomplete="new-password"
                    :required="form.enabled && !saved.tokenLocation"
                    :placeholder="saved.tokenLocation ? 'Leave blank to keep the saved token' : 'Paste your token'" /></label>
        </div>
        <p v-if="cloud" class="small muted">Create a token at
            <a href="https://id.atlassian.com/manage-profile/security/api-tokens" target="_blank"
                rel="noreferrer">id.atlassian.com ↗</a>. A saved token is only used with the site it was saved for.</p>
        <h4>Move the ticket</h4>
        <div class="grid-2">
            <div>
                <label class="field"><span>When the Architect starts <span class="hint">blank: don't move it</span></span>
                    <input v-model="form.autoTransitionStatus" type="text" placeholder="In Progress" /></label>
                <label class="field"><span>Only from <span class="hint">one status per line; * is any</span></span>
                    <textarea v-model="form.autoTransitionFrom" class="statuses" rows="2" /></label>
            </div>
            <div>
                <label class="field"><span>When its pull request is created <span class="hint">blank: don't move it</span></span>
                    <input v-model="form.prCreatedStatus" type="text" placeholder="In Code Review" /></label>
                <label class="field"><span>Only from <span class="hint">one status per line; * is any</span></span>
                    <textarea v-model="form.prCreatedFrom" class="statuses" rows="2" /></label>
            </div>
        </div>
        <p v-if="error" class="alert error" role="alert">{{ error }}</p>
        <p v-if="message" class="alert ok" role="status">{{ message }}</p>
        <div class="row">
            <button class="primary" :disabled="busy !== null">{{ busy === 'save' ? 'Saving…' : 'Save Jira settings' }}</button>
            <button type="button" :disabled="busy !== null || !form.baseUrl.trim()" @click="test">
                {{ busy === 'test' ? 'Signing in…' : 'Test connection' }}</button>
        </div>
    </form>
</template>

<style scoped>
.choice { display: flex; align-items: center; gap: 0.5rem; margin-bottom: 0.9rem; }
.choice input { width: auto; }
.statuses { min-height: 0; }
</style>
