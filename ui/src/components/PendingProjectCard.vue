<script setup lang="ts">
/**
 * 送测中 · 单个项目卡片（方案 C 时间轴卡片，对齐侧边栏 Demo 的宽屏两列卡片）。
 *
 * 左侧竖向时间轴，右侧每条记录：记录名 → 各送测项（状态 / 实验室 / 需求 / 已取回 / 日期）→ 异常说明；
 * 卡片头显示项目名、件数/送测项数与整体完成进度。纯展示 + 事件上抛，数据与写操作由页面负责。
 */
import { computed } from 'vue'
import type { PendingProject, RecordItem } from '../api/types'
import { STATUS_FAILED } from '../ui/format'

const props = defineProps<{ project: PendingProject; today: string }>()

const emit = defineEmits<{
  (e: 'edit', record: RecordItem): void
  (e: 'retrieved', recordId: string, labIndex: number, checked: boolean): void
}>()

const totalLabs = computed(() => {
  let n = 0
  for (const pr of props.project.records) n += pr.labs.length
  return n
})
const doneLabs = computed(() => {
  let n = 0
  for (const pr of props.project.records) {
    for (const pl of pr.labs) if (pl.lab.done === true) n += 1
  }
  return n
})
const pct = computed(() => (totalLabs.value ? Math.round((doneLabs.value / totalLabs.value) * 100) : 0))

function onRetrieved(e: Event, recordId: string, labIndex: number): void {
  emit('retrieved', recordId, labIndex, (e.target as HTMLInputElement).checked)
}
</script>

<template>
  <section class="pc-card" :class="{ done: project.completed }" data-testid="sp-project">
    <div class="pc-head" :class="{ done: project.completed }">
      <i class="bar"></i>
      <b class="pc-proj">{{ project.project || '未填写' }}</b>
      <span class="pc-meta">{{ project.record_count }} 件 · {{ project.lab_count }} 项送测</span>
      <span class="pc-prog">
        <span v-if="project.completed" class="pc-done-tag">✓ 已完成</span>
        <template v-else>
          <span class="track"><i class="fill" :style="{ width: pct + '%' }"></i></span>
          <span>{{ doneLabs }}/{{ totalLabs }}</span>
        </template>
      </span>
    </div>

    <div class="pc-body">
      <div
        v-for="pr in project.records"
        :key="pr.record.id"
        class="pc-rec"
        :class="{ failed: pr.record.status === STATUS_FAILED }"
      >
        <div class="pc-rail"><span class="node"></span><span class="line"></span></div>
        <div class="pc-main" @click="emit('edit', pr.record)">
          <div class="pc-rec-name" :title="pr.record.display_name">{{ pr.record.display_name || '(未命名)' }}</div>
          <div v-for="pl in pr.labs" :key="pl.index" class="pc-lab-wrap">
            <div class="pc-lab">
              <i class="st" :class="pl.lab.done === true ? 'ok' : 'wait'">{{ pl.lab.done === true ? '✓' : '…' }}</i>
              <span class="lt">{{ pl.lab.lab_name }}</span>
              <span class="req" :title="pl.lab.requirement">{{ pl.lab.requirement }}</span>
              <label v-if="pl.lab.done === true" class="p-check" :class="{ on: !!pl.lab.retrieved }" @click.stop>
                <input
                  type="checkbox"
                  :checked="!!pl.lab.retrieved"
                  data-testid="sp-retrieved"
                  @change="onRetrieved($event, pr.record.id, pl.index)"
                />
                <i class="box"></i><span>已取回</span>
              </label>
              <span class="dt" :class="pl.lab.done === true ? 'ok' : 'wait'">
                {{ pl.lab.done === true ? '完成' : '预计' }} {{ pl.lab.done_date || today }}
              </span>
            </div>
            <div
              v-if="pl.lab.done === true && pl.lab.result === 'abnormal' && pl.lab.problem"
              class="pc-prob"
            >
              异常：{{ pl.lab.problem }}
            </div>
          </div>
        </div>
      </div>
    </div>
  </section>
</template>

<style scoped>
.pc-card {
  flex-shrink: 0;
  min-width: 0;
  background: #fff;
  border: 1px solid var(--color-border-subtle);
  border-radius: 12px;
  box-shadow: var(--shadow-sm);
  overflow: hidden;
  transition: box-shadow 0.14s ease;
}
.pc-card:hover {
  box-shadow: 0 3px 12px rgba(31, 36, 48, 0.08);
}
.pc-head {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 9px 12px;
  background: #fffdf8;
  border-bottom: 1px solid #f2ead8;
  min-width: 0;
}
.pc-head .bar {
  width: 3px;
  height: 15px;
  border-radius: 99px;
  background: var(--color-warning);
  flex: none;
}
.pc-head b.pc-proj {
  font-size: 13px;
  font-weight: 800;
  color: var(--color-text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.pc-meta {
  font-size: 11px;
  color: var(--color-text-muted);
  white-space: nowrap;
}
.pc-prog {
  margin-left: auto;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 10.5px;
  color: var(--color-text-muted);
  white-space: nowrap;
  flex: none;
  font-variant-numeric: tabular-nums;
}
.pc-prog .track {
  width: 54px;
  height: 4px;
  border-radius: 99px;
  background: var(--color-surface-muted);
  overflow: hidden;
  display: inline-block;
}
.pc-prog .fill {
  display: block;
  height: 100%;
  border-radius: 99px;
  background: var(--color-success);
}
.pc-head.done {
  background: var(--color-success-soft);
  border-bottom-color: #d3e9dc;
}
.pc-head.done .bar {
  background: var(--color-success);
}
.pc-done-tag {
  display: inline-flex;
  align-items: center;
  height: 19px;
  padding: 0 8px;
  border-radius: 999px;
  background: #fff;
  border: 1px solid #cfe6d9;
  color: var(--color-success);
  font-size: 10.5px;
  font-weight: 700;
}

.pc-body {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 9px 12px 11px;
}
.pc-rec {
  display: flex;
  gap: 9px;
  min-width: 0;
}
.pc-rail {
  width: 12px;
  flex: none;
  display: flex;
  flex-direction: column;
  align-items: center;
  padding-top: 4px;
}
.pc-rail .node {
  width: 8px;
  height: 8px;
  flex: none;
  border-radius: 50%;
  background: var(--color-accent);
  box-shadow: 0 0 0 3px var(--color-accent-soft);
}
.pc-rec.failed .pc-rail .node {
  background: var(--color-danger);
  box-shadow: 0 0 0 3px var(--color-danger-soft);
}
.pc-card.done .pc-rail .node {
  background: var(--color-success);
  box-shadow: 0 0 0 3px var(--color-success-soft);
}
.pc-main {
  flex: 1;
  min-width: 0;
  cursor: pointer;
}
.pc-rec.failed .pc-main .pc-rec-name {
  color: var(--color-danger-deep);
}
.pc-rec-name {
  font-size: 12.5px;
  font-weight: 700;
  color: var(--color-text);
  margin-bottom: 4px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.pc-main:hover .pc-rec-name {
  color: var(--color-accent-deep);
}
.pc-rec.failed .pc-main:hover .pc-rec-name {
  color: var(--color-danger-deep);
}

.pc-lab-wrap + .pc-lab-wrap {
  margin-top: 4px;
}
.pc-lab {
  display: flex;
  align-items: center;
  gap: 7px;
  font-size: 11.5px;
  padding: 3px 0;
  min-width: 0;
}
.pc-lab .st {
  width: 16px;
  height: 16px;
  flex: none;
  border-radius: 50%;
  display: grid;
  place-items: center;
  font-size: 10px;
  font-weight: 700;
  font-style: normal;
  line-height: 1;
}
.pc-lab .st.ok {
  background: var(--color-success-soft);
  color: var(--color-success);
}
.pc-lab .st.wait {
  background: var(--color-warning-soft);
  color: var(--color-warning);
}
.pc-lab .lt {
  flex: none;
  font-weight: 600;
  color: var(--color-text-secondary);
  white-space: nowrap;
}
.pc-lab .req {
  flex: 1;
  min-width: 0;
  color: var(--color-text-muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.p-check {
  flex: none;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 20px;
  padding: 0 7px;
  border-radius: 999px;
  border: 1px solid var(--color-border-light);
  background: #fff;
  color: var(--color-text-muted);
  font-size: 10.5px;
  white-space: nowrap;
  cursor: pointer;
  user-select: none;
  position: relative;
}
.p-check input {
  position: absolute;
  opacity: 0;
  width: 0;
  height: 0;
  pointer-events: none;
}
.p-check .box {
  width: 10px;
  height: 10px;
  flex: none;
  border: 1px solid #bfc8d5;
  border-radius: 3px;
  display: inline-block;
  position: relative;
  background: #fff;
}
.p-check.on {
  background: var(--color-accent-soft-subtle);
  border-color: var(--color-accent-border);
  color: var(--color-accent-deep);
  font-weight: 600;
}
.p-check.on .box {
  background: var(--color-accent);
  border-color: var(--color-accent);
}
.p-check.on .box::after {
  content: '';
  position: absolute;
  left: 2px;
  top: 0.2px;
  width: 2.6px;
  height: 5px;
  border: solid #fff;
  border-width: 0 1.4px 1.4px 0;
  transform: rotate(45deg);
}
.pc-lab .dt {
  flex: none;
  font-size: 10.5px;
  white-space: nowrap;
  font-weight: 600;
}
.pc-lab .dt.ok {
  color: var(--color-success);
}
.pc-lab .dt.wait {
  color: var(--color-warning);
}
.pc-prob {
  margin: 3px 0 1px;
  padding: 3px 8px 3px 22px;
  border-radius: 5px;
  background: var(--color-danger-soft);
  color: var(--color-danger-deep);
  font-size: 11px;
  line-height: 1.5;
  position: relative;
}
.pc-prob::before {
  content: '⚠';
  position: absolute;
  left: 7px;
  top: 3px;
  font-size: 10px;
}
</style>