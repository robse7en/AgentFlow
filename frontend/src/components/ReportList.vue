<script setup lang="ts">
// Problems agents reported with `flowctl report`: a missing file, a rejected credential, a tool that
// failed without an error. They are for whoever maintains the setup and never change the task's runs.
// Report text is agent output, so it is only ever shown as plain text (never Markdown or HTML).
import { computed } from 'vue'
import type { Report } from '@/api/types'

const props = defineProps<{ reports: Report[] }>()

const newestFirst = computed(() => [...props.reports].reverse())
</script>

<template>
  <div class="reports">
    <p class="muted small">
      Agents report problems with their task or environment with <span class="mono">flowctl report</span>, even when
      they worked around them. Nothing here changes this task's runs; fix the setup so later runs don't hit them.
    </p>
    <p v-if="!reports.length" class="muted small">No problems reported.</p>
    <div v-for="report in newestFirst" :key="report.uid" class="report card small">
      <div class="muted">
        <span class="badge">{{ report.kind }}</span>
        {{ report.nodeLabel }}, run #{{ report.runNumber }} · {{ new Date(report.createdAt).toLocaleString() }}
      </div>
      <div class="text">{{ report.text }}</div>
    </div>
  </div>
</template>

<style scoped>
.report { margin: 0.5rem 0; padding: 0.5rem; display: grid; gap: 0.35rem; }
.text { overflow-wrap: anywhere; }
</style>
