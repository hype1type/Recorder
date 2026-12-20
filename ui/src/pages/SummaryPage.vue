<script setup lang="ts">
/**
 * 全部记录统计页面（侧边栏多页面之一，方案 B：项目筛选 + 概览磁贴 + 分组卡片流）。
 *
 * 顶部右侧 5 档时间范围（全部 / 一个月 / 两周 / 一周 / 昨天），通过 props.range 与外壳双向绑定；
 * 左侧项目列表只过滤右侧卡片；顶部 5 个概览磁贴随所选项目实时汇总；点记录打开编辑弹窗。
 */
import { computed, onMounted, reactive, ref, watch } from 'vue'
import { ElMessageBox } from 'element-plus'
import { save } from '@tauri-apps/plugin-dialog'
import type { RecordItem, SummaryView } from '../api/types'
import { summaryQuery } from '../api/labs'
import * as recApi from '../api/records'
import { useAppStore } from '../stores/app'
import { useUiSettingsStore } from '../stores/settings'
import { todayStr } from '../ui/date'
import {
  SUMMARY_RANGES,
  filterSummaryGroups,
  summarizeSummaryGroups,
  summaryDaysOfRange,
} from '../ui/format'
import EditRecordDialog from '../components/EditRecordDialog.vue'
import RecordRow from '../components/RecordRow.vue'

const props = defineProps<{ range: string }>()
const emit = defineEmits<{
  (e: 'update:range', range: string): void
  (e: 'changed'): void
}>()

const store = useAppStore()
const uiSettings = useUiSettingsStore()
const week = computed(() => store.bootstrap?.week || ['日', '一', '二', '三', '四', '五', '六'])
const view = ref<SummaryView | null>(null)
const editRecord = ref<RecordItem | null>(null)
/** 左侧栏选中的项目；null = 全部项目。 */
const selectedProject = ref<string | null>(null)
/** 记录行复用主界面 RecordRow 的「明细」展开态（按 record.id 记忆，切页后重建）。 */
const expandedDetails = reactive<Record<string, boolean>>({})
/** 当前打开完成日历的记录 id（仅已完成记录可点日期改 report_date）。 */
const calendarOpenId = ref<string | null>(null)
let loadSeq = 0

const days = computed(() => summaryDaysOfRange(props.range))
const globalTotals = computed(() => summarizeSummaryGroups(view.value?.groups ?? []))
const visibleGroups = computed(() => filterSummaryGroups(view.value?.groups ?? [], selectedProject.value))
const totals = computed(() => summarizeSummaryGroups(visibleGroups.value))
const visibleRecords = computed<RecordItem[]>(() =>
  visibleGroups.value.flatMap((g) => [...g.doing, ...g.done].map((card) => card.record)),
)
const exporting = ref(false)
const subText = computed(() => {
  const prefix = selectedProject.value ? `${selectedProject.value} · ` : '全部项目 · '
  return `${prefix}共 ${totals.value.total} 条记录`
})

async function load(): Promise<void> {
  const seq = ++loadSeq
  try {
    const res = await summaryQuery(days.value)
    if (seq !== loadSeq) return
    view.value = res
    if (selectedProject.value && !res.groups.some((g) => g.project === selectedProject.value)) {
      selectedProject.value = null
    }
  } catch (e) {
    if (seq === loadSeq) await ElMessageBox.alert(String(e), '加载失败', { type: 'error' })
  }
}

watch(
  () => props.range,
  () => {
    calendarOpenId.value = null
    void load()
  },
)

onMounted(() => {
  void load()
})

function toggleDetail(id: string): void {
  expandedDetails[id] = !expandedDetails[id]
}

function toggleCalendar(id: string): void {
  calendarOpenId.value = calendarOpenId.value === id ? null : id
}

function closeCalendar(): void {
  calendarOpenId.value = null
}

async function pickDoneDate(id: string, d: string): Promise<void> {
  calendarOpenId.value = null
  try {
    await recApi.recordSetReportDate(id, d)
    await load()
    emit('changed')
  } catch (e) {
    await ElMessageBox.alert(String(e), '修改失败', { type: 'error' })
  }
}

function openEdit(record: RecordItem): void {
  editRecord.value = record
}

async function exportExcel(): Promise<void> {
  if (exporting.value) return
  const records = visibleRecords.value
  if (!records.length) {
    await ElMessageBox.alert('当前筛选条件下没有可导出的记录。', '导出提示', {
      type: 'info',
      confirmButtonText: '确定',
    })
    return
  }
  let outPath: string | null = null
  try {
    const chosen = await save({
      title: '导出 Excel 表格',
      defaultPath: `工作记录_${todayStr()}.xlsx`,
      filters: [{ name: 'Excel 工作簿', extensions: ['xlsx'] }],
    })
    if (!chosen || Array.isArray(chosen)) return
    outPath = chosen
  } catch (e) {
    await ElMessageBox.alert(String(e), '导出失败', { type: 'error', confirmButtonText: '确定' })
    return
  }
  exporting.value = true
  try {
    const savedPath = await recApi.recordExportExcel(
      records.map((r) => r.id),
      outPath,
    )
    await ElMessageBox.alert(
      `已导出 ${records.length} 条记录：\n${savedPath}\n\n工作簿包含「记录汇总」和「送测明细」两个工作表。`,
      '导出成功',
      { confirmButtonText: '确定' },
    )
  } catch (e) {
    await ElMessageBox.alert(String(e), '导出失败', { type: 'error', confirmButtonText: '确定' })
  } finally {
    exporting.value = false
  }
}

async function onSaved(): Promise<void> {
  editRecord.value = null
  await load()
  emit('changed')
}

async function onSilentSaved(): Promise<void> {
  await load()
  emit('changed')
  if (editRecord.value && view.value) {
    const id = editRecord.value.id
    for (const g of view.value.groups) {
      for (const card of [...g.doing, ...g.done]) {
        if (card.record.id === id) editRecord.value = card.record
      }
    }
  }
}
</script>

<template>
  <section class="page-pane" data-page="summary">
    <div class="page-head">
      <h1 class="page-title">全部记录统计</h1>
      <span class="page-sub" data-testid="sum-sub">{{ subText }}</span>
      <span class="sp"></span>
      <button
        type="button"
        class="export-btn"
        :disabled="exporting || visibleRecords.length === 0"
        data-testid="sum-export-excel"
        :title="selectedProject ? `导出「${selectedProject}」当前筛选结果` : '导出当前筛选结果'"
        @click="exportExcel"
      >
        <svg
          width="12"
          height="12"
          viewBox="0 0 12 12"
          fill="none"
          stroke="currentColor"
          stroke-width="1.2"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <path d="M6 1.5v6.2M3.8 5.5 6 7.7l2.2-2.2M2 9.8h8" />
        </svg>
        {{ exporting ? '导出中…' : '导出 Excel' }}
      </button>
      <div class="sum-head-seg" title="时间范围" data-testid="sum-range-seg">
        <button
          v-for="opt in SUMMARY_RANGES"
          :key="opt.label"
          type="button"
          :class="{ on: range === opt.label }"
          :data-testid="'sum-range-' + opt.label"
          @click="emit('update:range', opt.label)"
        >
          {{ opt.label }}
        </button>
      </div>
    </div>

    <div v-if="view" class="sum-body">
      <aside class="card sum-side">
        <div class="sum-cap">项目</div>
        <div class="sum-proj-list">
          <button
            type="button"
            class="sb-item"
            :class="{ on: selectedProject === null }"
            data-testid="sum-proj-all"
            @click="selectedProject = null"
          >
            <span class="sb-name">全部项目</span>
            <span class="n">{{ globalTotals.total }}</span>
          </button>
          <button
            v-for="g in view.groups"
            :key="g.project"
            type="button"
            class="sb-item"
            :class="{ on: selectedProject === g.project }"
            :title="g.project || '未填写'"
            :data-testid="'sum-proj-' + (g.project || '未填写')"
            @click="selectedProject = g.project"
          >
            <span class="sb-name">{{ g.project || '未填写' }}</span>
            <span class="n">{{ g.total }}</span>
          </button>
        </div>
        <div class="sum-side-foot">共 {{ view.groups.length }} 个项目</div>
      </aside>

      <section class="sum-main">
        <div class="ov" aria-label="概览统计" data-testid="sum-stats">
          <div class="ov-tile">
            <span class="ov-ico a">时</span>
            <div class="ov-txt"><b>{{ totals.doing }}</b><span>进行中记录</span></div>
          </div>
          <div class="ov-tile">
            <span class="ov-ico g">✓</span>
            <div class="ov-txt"><b>{{ totals.done }}</b><span>已完成记录</span></div>
          </div>
          <div class="ov-tile">
            <span class="ov-ico w">拍</span>
            <div class="ov-txt"><b>{{ totals.photo }}</b><span>拍照（件）</span></div>
          </div>
          <div class="ov-tile">
            <span class="ov-ico a">送</span>
            <div class="ov-txt"><b>{{ totals.labs }}</b><span>送测（次）</span></div>
          </div>
          <div class="ov-tile">
            <span class="ov-ico g">报</span>
            <div class="ov-txt"><b>{{ totals.reports }}</b><span>报告（件）</span></div>
          </div>
        </div>

        <div class="sum-scroll">
          <div v-if="view.groups.length === 0" class="sum-empty" data-testid="sum-empty">该时间段暂无记录</div>
          <div v-else-if="visibleGroups.length === 0" class="sum-empty">该项目在该时间段内暂无记录</div>
          <template v-else>
            <section v-for="g in visibleGroups" :key="g.project" class="card group-card" data-testid="sum-group">
              <div class="g-head">
                <span class="g-name">{{ g.project || '未填写' }}<span class="g-tag">{{ g.total }} 条</span></span>
                <span class="g-stats">拍照 {{ g.photo_count }} 件 · 送测 {{ g.lab_count }} 次 · 报告 {{ g.report_count }} 件</span>
              </div>
              <div class="g-body">
                <div class="sec-h warn"><i class="sdot"></i>进行中 · {{ g.doing.length }}</div>
                <div v-if="g.doing.length === 0" class="sec-none">暂无进行中记录</div>
                <div v-else class="g-rows" data-testid="sum-record-list">
                  <RecordRow
                    v-for="card in g.doing"
                    :key="card.record.id"
                    :record="card.record"
                    :done="false"
                    :expanded="!!expandedDetails[card.record.id]"
                    :calendar-open="false"
                    :week="week"
                    :fields="uiSettings.cardFields"
                    @edit="openEdit(card.record)"
                    @toggle-detail="toggleDetail(card.record.id)"
                  />
                </div>

                <div class="sec-h ok"><i class="sdot"></i>已完成 · {{ g.done.length }}</div>
                <div v-if="g.done.length === 0" class="sec-none">暂无已完成记录</div>
                <div v-else class="g-rows" data-testid="sum-record-list">
                  <RecordRow
                    v-for="card in g.done"
                    :key="card.record.id"
                    :record="card.record"
                    :done="true"
                    :expanded="!!expandedDetails[card.record.id]"
                    :calendar-open="calendarOpenId === card.record.id"
                    :week="week"
                    :fields="uiSettings.cardFields"
                    @edit="openEdit(card.record)"
                    @toggle-detail="toggleDetail(card.record.id)"
                    @toggle-calendar="toggleCalendar(card.record.id)"
                    @pick-date="(d: string) => pickDoneDate(card.record.id, d)"
                    @close-calendar="closeCalendar"
                  />
                </div>
              </div>
            </section>
          </template>
        </div>
      </section>
    </div>

    <EditRecordDialog
      v-if="editRecord"
      :key="editRecord.id"
      :record="editRecord"
      @saved="onSaved"
      @silent-saved="onSilentSaved"
      @close="editRecord = null"
    />
  </section>
</template>

<style scoped>
.card {
  background: var(--color-surface);
  border: 1px solid var(--color-border-subtle);
  border-radius: 12px;
  box-shadow: var(--shadow-sm);
}
.export-btn {
  flex: none;
  height: 25px;
  padding: 0 10px;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  border-radius: 7px;
  border: 1px solid var(--color-accent-border);
  background: #fff;
  color: var(--color-accent-deep);
  font-family: inherit;
  font-size: 11.5px;
  font-weight: 700;
  white-space: nowrap;
  cursor: pointer;
  transition: background 0.12s ease, border-color 0.12s ease;
}
.export-btn:hover:not(:disabled) {
  background: var(--color-accent-soft);
  border-color: var(--color-accent);
}
.export-btn:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}
.sum-head-seg {
  display: inline-flex;
  align-items: center;
  background: var(--color-surface-muted);
  border-radius: 999px;
  padding: 2px;
  gap: 1px;
  flex: none;
}
.sum-head-seg button {
  height: 23px;
  padding: 0 11px;
  border: none;
  border-radius: 999px;
  background: transparent;
  font-family: inherit;
  font-size: 11.5px;
  color: var(--color-text-muted);
  white-space: nowrap;
  cursor: pointer;
}
.sum-head-seg button:hover {
  color: var(--color-text);
}
.sum-head-seg button.on {
  background: #fff;
  color: var(--color-text);
  font-weight: 700;
  box-shadow: var(--shadow-sm);
}
.sum-body {
  flex: 1;
  min-height: 0;
  display: flex;
  gap: 8px;
  overflow: hidden;
}
.sum-side {
  width: 182px;
  flex: none;
  min-height: 0;
  display: flex;
  flex-direction: column;
  padding: 9px 7px 7px;
  overflow: hidden;
}
.sum-cap {
  flex: none;
  padding: 0 8px 6px;
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.8px;
  color: var(--color-text-faint);
}
.sum-proj-list {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 1px;
  padding-right: 1px;
}
.sb-item {
  flex: none;
  display: flex;
  align-items: center;
  gap: 7px;
  width: 100%;
  height: 29px;
  padding: 0 8px;
  border: none;
  border-radius: 7px;
  background: transparent;
  font-family: inherit;
  font-size: 12px;
  color: var(--color-sidebar-fg);
  white-space: nowrap;
  text-align: left;
  cursor: pointer;
}
.sb-item:hover {
  background: var(--color-surface-hover);
}
.sb-item.on {
  background: var(--color-sidebar-active-bg);
  color: var(--color-sidebar-active-fg);
  font-weight: 700;
}
.sb-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
}
.sb-item .n {
  flex: none;
  font-size: 11px;
  font-weight: 500;
  color: var(--color-sidebar-muted);
  font-variant-numeric: tabular-nums;
}
.sb-item.on .n {
  color: var(--color-sidebar-mark);
  font-weight: 700;
}
.sum-side-foot {
  flex: none;
  margin-top: 6px;
  padding: 7px 8px 0;
  border-top: 1px solid var(--color-border-lighter);
  font-size: 10.5px;
  color: var(--color-text-faint);
  white-space: nowrap;
}
.sum-main {
  flex: 1;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: 8px;
  overflow: hidden;
}
.ov {
  flex: none;
  display: grid;
  grid-template-columns: repeat(5, minmax(0, 1fr));
  gap: 8px;
}
.ov-tile {
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 9px;
  padding: 9px 11px;
  border-radius: 10px;
  background: #fff;
  border: 1px solid var(--color-border-subtle);
  box-shadow: var(--shadow-sm);
}
.ov-ico {
  width: 30px;
  height: 30px;
  flex: none;
  border-radius: 8px;
  display: grid;
  place-items: center;
  font-size: 11px;
  font-weight: 700;
}
.ov-ico.a {
  background: var(--color-accent-soft);
  color: var(--color-accent-deep);
}
.ov-ico.w {
  background: var(--color-warning-soft);
  color: var(--color-warning);
}
.ov-ico.g {
  background: var(--color-success-soft);
  color: var(--color-success);
}
.ov-txt {
  min-width: 0;
}
.ov-txt b {
  display: block;
  font-size: 17px;
  line-height: 1.2;
  font-weight: 800;
  color: var(--color-text);
  font-variant-numeric: tabular-nums;
}
.ov-txt span {
  display: block;
  font-size: 10.5px;
  color: var(--color-text-muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.sum-scroll {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 0 2px 6px 0;
}
.group-card {
  flex: none;
  overflow: hidden;
}
.g-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 8px 12px;
  background: var(--color-accent-soft-subtle);
  border-bottom: 1px solid var(--color-accent-border);
  min-width: 0;
}
.g-name {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 13px;
  font-weight: 800;
  color: var(--color-accent-deep);
  white-space: nowrap;
}
.g-tag {
  display: inline-flex;
  align-items: center;
  height: 19px;
  padding: 0 7px;
  border-radius: 999px;
  background: #fff;
  border: 1px solid var(--color-accent-border);
  color: var(--color-accent-deep);
  font-size: 10.5px;
  font-weight: 700;
}
.g-stats {
  font-size: 11px;
  color: var(--color-text-muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.g-body {
  padding: 5px 10px 10px;
}
.sec-h {
  display: flex;
  align-items: center;
  gap: 6px;
  margin: 8px 2px 5px;
  font-size: 11.5px;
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
  flex: none;
  border-radius: 50%;
  background: currentColor;
}
.sec-none {
  padding: 2px 12px 5px;
  font-size: 11.5px;
  color: var(--color-text-faint);
}
/* 记录行直接复用主界面 RecordRow.vue（同一套字段 / 信息带 / 明细展开 / 完成日期日历），
   这里只负责把它包进项目分组卡片里的白色圆角列表容器。 */
.g-rows {
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.sum-empty {
  padding: 48px 12px;
  text-align: center;
  border: 1px dashed var(--color-border);
  border-radius: 12px;
  background: var(--color-surface-subtle);
  color: var(--color-text-faint);
  font-size: 12px;
}
@media (max-width: 900px) {
  .ov {
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }
  .sum-side {
    width: 166px;
  }
}
@media (max-height: 640px) {
  .ov-tile {
    padding: 7px 9px;
  }
  .ov-txt b {
    font-size: 15px;
  }
}
</style>