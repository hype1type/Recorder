<script setup lang="ts">
/**
 * 汇总统计独立窗口（label: summary-*，方案 B：项目侧栏 + 概览 + 卡片流）。
 *
 * 由主窗口「已完成」的时间范围按钮打开：读取 windowContext 取 days，按时间段统计并按项目分组。
 * 左侧栏可切换项目（只过滤右侧卡片）与时间范围（重新调用 summaryQuery），底部是总计小卡。
 */
import { computed, onMounted, ref } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { ElMessageBox } from 'element-plus'
import type { RecordCard, RecordItem, SummaryView } from '../api/types'
import { summaryQuery, windowContext } from '../api/labs'
import { STATUS_FAILED, filterSummaryGroups, summaryCounts } from '../ui/format'
import EditRecordDialog from '../components/EditRecordDialog.vue'
import TitleBar from '../components/TitleBar.vue'

const win = getCurrentWindow()
const label = win.label

const ctx = ref<{ label: string; days: number | null } | null>(null)
const view = ref<SummaryView | null>(null)
const pinned = ref(false)
const editRecord = ref<RecordItem | null>(null)
/** 左侧栏选中的项目；null = 全部项目。 */
const selectedProject = ref<string | null>(null)

const heading = computed(() => {
  if (!ctx.value) return ''
  return ctx.value.days ? `${ctx.value.label}汇总` : ctx.value.label
})
const rangeText = computed(() => {
  const v = view.value
  if (!v || !v.start) return ''
  return `${v.start} ~ ${v.end || ''}`
})
const counts = computed(() => summaryCounts(view.value ?? { groups: [] }))
const filteredGroups = computed(() => filterSummaryGroups(view.value?.groups ?? [], selectedProject.value))

/** 侧栏的时间范围快捷项：点击后重新查对应天数（null = 全部）。 */
const rangeOptions: { label: string; title: string; days: number | null }[] = [
  { label: '全部时间', title: '全部记录统计', days: null },
  { label: '最近一周', title: '最近一周', days: 7 },
  { label: '最近一月', title: '最近一月', days: 30 },
]

async function load(): Promise<void> {
  try {
    if (!ctx.value) {
      const c = await windowContext(label)
      if (c && c.kind === 'summary') ctx.value = { label: c.label, days: c.days }
    }
    view.value = await summaryQuery(ctx.value ? ctx.value.days : null)
    if (selectedProject.value && !view.value.groups.some((g) => g.project === selectedProject.value)) {
      selectedProject.value = null
    }
  } catch (e) {
    await ElMessageBox.alert(String(e), '加载失败', { type: 'error' })
  }
}

async function setRange(opt: { label: string; title: string; days: number | null }): Promise<void> {
  ctx.value = { label: opt.title, days: opt.days }
  await load()
}

onMounted(() => {
  void load()
})

async function togglePin(): Promise<void> {
  const next = !pinned.value
  try {
    await win.setAlwaysOnTop(next)
    pinned.value = next
  } catch {
    // ignore
  }
}

function openEdit(record: RecordItem): void {
  editRecord.value = record
}

async function onSaved(): Promise<void> {
  editRecord.value = null
  await load()
}

async function onSilentSaved(): Promise<void> {
  await load()
  if (editRecord.value && view.value) {
    const id = editRecord.value.id
    for (const g of view.value.groups) {
      for (const card of [...g.doing, ...g.done]) {
        if (card.record.id === id) editRecord.value = card.record
      }
    }
  }
}

function sourceCls(card: RecordCard): string {
  if (card.completion_source === 'report') return 'report'
  if (card.completion_source === 'lab') return 'lab'
  return 'empty'
}
function sourceTitle(card: RecordCard): string {
  if (card.completion_source === 'report') return '报告完成日期'
  if (card.completion_source === 'lab') return '送测完成日期'
  return ''
}
function isFailed(r: RecordItem): boolean {
  return r.status === STATUS_FAILED
}
</script>

<template>
  <div class="win-shell sum-win">
    <TitleBar :title="heading" title-testid="sum-title" :brand="false">
      <template #trailing>
        <span v-if="rangeText" class="sum-range" data-testid="sum-range">{{ rangeText }}</span>
      </template>
      <template #actions>
        <button
          type="button"
          class="c-btn sm pin-btn"
          :class="{ on: pinned }"
          data-testid="pin-btn"
          :title="pinned ? '取消置顶' : '窗口置顶'"
          @click="togglePin"
        >
          <svg viewBox="0 0 16 16" width="12" height="12" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M10 2l4 4-1.2.4-2 2 .4 3.2-1.2.4L7.6 9 4 12.6 3 13l.4-1L7 8.4 4.6 5.2l.4-1.2L8.2 4.4l2-2z" />
          </svg>
          <span>{{ pinned ? '已置顶' : '置顶' }}</span>
        </button>
      </template>
    </TitleBar>

    <main class="sb-body">
      <template v-if="view">
        <!-- 左侧栏：项目 / 时间范围 / 总计 -->
        <aside class="sb-side">
          <div class="sb-projects">
            <div class="sb-cap">项目</div>
            <button
              type="button"
              class="sb-item"
              :class="{ on: selectedProject === null }"
              data-testid="sum-proj-all"
              @click="selectedProject = null"
            >
              <span class="sb-item-name">全部项目</span>
              <span class="n">{{ view.total_records }}</span>
            </button>
            <button
              v-for="g in view.groups"
              :key="g.project"
              type="button"
              class="sb-item"
              :class="{ on: selectedProject === g.project }"
              :title="g.project"
              :data-testid="'sum-proj-' + g.project"
              @click="selectedProject = g.project"
            >
              <span class="sb-item-name">{{ g.project || '未填写' }}</span>
              <span class="n">{{ g.total }}</span>
            </button>
          </div>

          <div class="sb-sep"></div>
          <div class="sb-cap">时间范围</div>
          <button
            v-for="opt in rangeOptions"
            :key="opt.label"
            type="button"
            class="sb-item"
            :class="{ on: (ctx?.days ?? null) === opt.days }"
            @click="setRange(opt)"
          >
            <span class="sb-item-name">{{ opt.label }}</span>
          </button>

          <div class="sb-total" data-testid="sum-total">
            <div class="sb-total-main">
              <b>{{ view.total_records }}</b>
              <span>总记录</span>
            </div>
            <div class="sb-total-grid">
              <div class="sb-tcell"><b>{{ counts.doing }}</b><span>进行中</span></div>
              <div class="sb-tcell"><b>{{ counts.done }}</b><span>已完成</span></div>
              <div class="sb-tcell"><b>{{ view.lab_count }}</b><span>送测（次）</span></div>
              <div class="sb-tcell"><b>{{ view.report_count }}</b><span>报告</span></div>
            </div>
          </div>
        </aside>

        <!-- 右侧主区 -->
        <section class="sb-main">
          <div class="sb-scroll">
            <div class="ov" data-testid="sum-stats">
              <div class="ov-tile">
                <span class="ov-ico accent">时</span>
                <div><b>{{ counts.doing }}</b><span>进行中记录</span></div>
              </div>
              <div class="ov-tile">
                <span class="ov-ico green">✓</span>
                <div><b>{{ counts.done }}</b><span>已完成记录</span></div>
              </div>
              <div class="ov-tile">
                <span class="ov-ico">拍</span>
                <div><b>{{ view.photo_count }}</b><span>拍照（件）</span></div>
              </div>
              <div class="ov-tile">
                <span class="ov-ico amber">送</span>
                <div><b>{{ view.lab_count }}</b><span>送测（次）</span></div>
              </div>
            </div>

            <div v-if="view.groups.length === 0" class="sum-empty" data-testid="sum-empty">该时间段暂无记录</div>
            <template v-else>
              <div v-if="filteredGroups.length === 0" class="sum-empty">该项目在该时间段内暂无记录</div>
              <section v-for="g in filteredGroups" :key="g.project" class="group-card" data-testid="sum-group">
                <div class="g-head">
                  <span class="g-name">{{ g.project || '未填写' }}</span>
                  <span class="c-tag accent">{{ g.total }} 条</span>
                  <span class="g-stats">拍照 {{ g.photo_count }} 件 · 送测 {{ g.lab_count }} 次 · 报告 {{ g.report_count }} 件</span>
                </div>
                <div class="g-body">
                  <div class="sec-h warn"><i class="sdot"></i>进行中 · {{ g.doing.length }}</div>
                  <div v-if="g.doing.length === 0" class="sec-none">暂无进行中记录</div>
                  <div
                    v-for="card in g.doing"
                    :key="card.record.id"
                    class="s-chip"
                    :class="{ failed: isFailed(card.record) }"
                    data-testid="sum-chip"
                    @click="openEdit(card.record)"
                  >
                    <div class="s-chip-main">
                      <div class="s-name" :title="card.record.display_name">
                        {{ card.record.display_name }}<span v-if="card.record.lab_records.length" class="lab-n">[送测×{{ card.record.lab_records.length }}]</span>
                      </div>
                      <div v-if="isFailed(card.record) && card.record.failure_note" class="s-fail" :title="card.record.failure_note">
                        失效：{{ card.record.failure_note }}
                      </div>
                    </div>
                    <span class="s-date" :class="sourceCls(card)" :title="sourceTitle(card)">
                      {{ card.completion_date || '—' }}
                    </span>
                  </div>

                  <div class="sec-h ok"><i class="sdot"></i>已完成 · {{ g.done.length }}</div>
                  <div v-if="g.done.length === 0" class="sec-none">暂无已完成记录</div>
                  <div
                    v-for="card in g.done"
                    :key="card.record.id"
                    class="s-chip"
                    :class="{ failed: isFailed(card.record) }"
                    data-testid="sum-chip"
                    @click="openEdit(card.record)"
                  >
                    <div class="s-chip-main">
                      <div class="s-name" :title="card.record.display_name">
                        {{ card.record.display_name }}<span v-if="card.record.lab_records.length" class="lab-n">[送测×{{ card.record.lab_records.length }}]</span>
                      </div>
                      <div v-if="isFailed(card.record) && card.record.failure_note" class="s-fail" :title="card.record.failure_note">
                        失效：{{ card.record.failure_note }}
                      </div>
                    </div>
                    <span class="s-date" :class="sourceCls(card)" :title="sourceTitle(card)">
                      {{ card.completion_date || '—' }}
                    </span>
                  </div>
                </div>
              </section>
            </template>
          </div>
        </section>
      </template>
    </main>

    <EditRecordDialog
      v-if="editRecord"
      :key="editRecord.id"
      :record="editRecord"
      @saved="onSaved"
      @silent-saved="onSilentSaved"
      @close="editRecord = null"
    />
  </div>
</template>

<style scoped>
.sum-win {
  display: flex;
  flex-direction: column;
}
.sum-range {
  display: inline-flex;
  align-items: center;
  height: 22px;
  padding: 0 10px;
  border-radius: 999px;
  background: var(--color-surface-muted);
  color: var(--color-text-muted);
  font-size: 11px;
  font-weight: 600;
  white-space: nowrap;
}
.pin-btn {
  height: 25px;
  padding: 0 10px;
  border-radius: 999px;
  margin-right: 2px;
}
.pin-btn.on {
  background: var(--color-accent-soft);
  border-color: var(--color-accent-border);
  color: var(--color-accent-deep);
}

.sb-body {
  flex: 1;
  min-height: 0;
  display: flex;
  overflow: hidden;
}

/* ---------- 左侧栏 ---------- */
.sb-side {
  width: 170px;
  flex: none;
  display: flex;
  flex-direction: column;
  padding: 12px 9px 10px;
  background: var(--color-sidebar-bg);
  border-right: 1px solid var(--color-sidebar-sep);
  overflow: hidden;
}
.sb-projects {
  flex: 1 1 auto;
  min-height: 54px;
  display: flex;
  flex-direction: column;
  overflow-y: auto;
  margin-bottom: 6px;
  padding-right: 1px;
}
.sb-cap {
  padding: 0 8px 6px;
  font-size: 10.5px;
  font-weight: 700;
  letter-spacing: 0.6px;
  color: var(--color-sidebar-muted);
}
.sb-item {
  display: flex;
  align-items: center;
  gap: 6px;
  width: 100%;
  height: 28px;
  padding: 0 8px;
  margin-bottom: 2px;
  border: none;
  border-radius: 6px;
  background: transparent;
  color: var(--color-sidebar-fg);
  font-size: 12px;
  text-align: left;
  cursor: pointer;
  transition: background-color 0.12s ease, color 0.12s ease;
}
.sb-item:hover {
  background: var(--color-row-hover);
}
.sb-item.on {
  background: var(--color-sidebar-active-bg);
  color: var(--color-sidebar-active-fg);
  font-weight: 700;
  box-shadow: inset 2px 0 0 var(--color-accent);
}
.sb-item-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.sb-item .n {
  flex: none;
  font-size: 10.5px;
  font-weight: 600;
  color: var(--color-text-faint);
}
.sb-item.on .n {
  color: var(--color-accent-deep);
}
.sb-sep {
  height: 1px;
  margin: 8px 4px 10px;
  background: var(--color-sidebar-sep);
}
.sb-spacer {
  flex: 1 1 auto;
  min-height: 10px;
}

/* 底部总计小卡 */
.sb-total {
  border: 1px solid var(--color-border-light);
  border-radius: 9px;
  padding: 8px 9px 9px;
  background: #fff;
  box-shadow: var(--shadow-sm);
}
.sb-total-main {
  display: flex;
  align-items: baseline;
  gap: 6px;
  padding-bottom: 6px;
  margin-bottom: 6px;
  border-bottom: 1px solid var(--color-border-lighter);
}
.sb-total-main b {
  font-size: 20px;
  line-height: 1.1;
  font-weight: 800;
  color: var(--color-text);
  font-variant-numeric: tabular-nums;
}
.sb-total-main span {
  font-size: 10.5px;
  color: var(--color-text-faint);
}
.sb-total-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 6px 4px;
}
.sb-tcell {
  display: flex;
  flex-direction: column;
  gap: 1px;
  padding: 3px 5px;
  border-radius: 5px;
  background: var(--color-surface-subtle);
}
.sb-tcell b {
  font-size: 12.5px;
  font-weight: 700;
  color: var(--color-text);
  font-variant-numeric: tabular-nums;
}
.sb-tcell span {
  font-size: 10px;
  color: var(--color-text-faint);
  white-space: nowrap;
}

/* ---------- 右侧主区 ---------- */
.sb-main {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  padding: 8px;
  overflow: hidden;
}
.sb-scroll {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding-right: 2px;
}
.ov {
  flex: none;
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 8px;
}
.ov-tile {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 9px 10px;
  border: 1px solid var(--color-border-subtle);
  border-radius: 10px;
  background: #fff;
  box-shadow: var(--shadow-sm);
  min-width: 0;
}
.ov-ico {
  width: 28px;
  height: 28px;
  flex: none;
  border-radius: 8px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 12px;
  font-weight: 700;
  background: var(--color-surface-muted);
  color: var(--color-chip-text);
}
.ov-ico.accent {
  background: var(--color-accent-soft);
  color: var(--color-accent-deep);
}
.ov-ico.green {
  background: var(--color-success-soft);
  color: var(--color-success);
}
.ov-ico.amber {
  background: var(--color-warning-soft);
  color: var(--color-warning);
}
.ov-tile div {
  display: flex;
  flex-direction: column;
  min-width: 0;
}
.ov-tile b {
  font-size: 15px;
  line-height: 1.15;
  font-weight: 800;
  color: var(--color-text);
  font-variant-numeric: tabular-nums;
}
.ov-tile span {
  font-size: 10.5px;
  color: var(--color-text-faint);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.sum-empty {
  padding: 36px 12px;
  text-align: center;
  color: var(--color-text-faint);
  font-size: 12.5px;
  background: #fff;
  border: 1px dashed var(--color-border);
  border-radius: 10px;
}

/* 项目分组卡片 */
.group-card {
  flex: none;
  background: #fff;
  border: 1px solid var(--color-border-subtle);
  border-radius: 10px;
  box-shadow: var(--shadow-sm);
  overflow: hidden;
}
.g-head {
  display: flex;
  align-items: center;
  gap: 7px;
  padding: 9px 12px 8px;
  border-bottom: 1px solid var(--color-border-lighter);
  background: var(--color-surface-subtle);
}
.g-name {
  font-size: 13px;
  font-weight: 800;
  color: var(--color-text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  max-width: 40%;
}
.g-stats {
  margin-left: auto;
  font-size: 10.5px;
  color: var(--color-text-muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.g-body {
  padding: 8px 10px 10px;
  display: flex;
  flex-direction: column;
  gap: 5px;
}
.sec-h {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 3px 2px 2px;
  font-size: 11px;
  font-weight: 700;
}
.sec-h.warn {
  color: var(--color-warning);
}
.sec-h.ok {
  color: var(--color-success);
}
.sec-h .sdot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: currentColor;
  flex: none;
}
.sec-none {
  padding: 2px 10px 3px;
  font-size: 11.5px;
  color: var(--color-text-faint);
}
.s-chip {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
  padding: 6px 8px 6px 10px;
  border: 1px solid var(--color-border-light);
  border-radius: 8px;
  background: #fff;
  cursor: pointer;
  transition: border-color 0.12s ease, background-color 0.12s ease;
}
.s-chip:hover {
  border-color: var(--color-accent-border);
  background: var(--color-accent-soft-subtle);
}
.s-chip.failed {
  border-color: #f3c4c0;
  background: var(--color-danger-soft);
}
.s-chip-main {
  flex: 1;
  min-width: 0;
}
.s-name {
  font-size: 12px;
  color: var(--color-text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.s-chip.failed .s-name {
  color: var(--color-danger-deep);
}
.lab-n {
  margin-left: 6px;
  font-size: 10.5px;
  font-weight: 600;
  color: var(--color-accent-deep);
}
.s-chip.failed .lab-n {
  color: var(--color-danger);
}
.s-fail {
  margin-top: 1px;
  font-size: 11px;
  color: var(--color-danger);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.s-date {
  flex: none;
  padding: 2px 8px;
  border-radius: 999px;
  font-size: 10.5px;
  font-weight: 600;
  white-space: nowrap;
}
.s-date.report {
  background: var(--color-success-soft);
  color: var(--color-success);
}
.s-date.lab {
  background: var(--color-accent-soft-subtle);
  color: var(--color-accent-deep);
}
.s-date.empty {
  background: var(--color-chip-bg);
  color: var(--color-text-faint);
}
</style>