<script setup lang="ts">
/**
 * 主窗口记录行（方案 B：项目分组内的单条记录）。
 *
 * 展示层级（与 ui-demos/record-display-demo.html 方案 B 一致）：
 *   1. 测试名称 + 失效标签；右侧完成日期（可点开日历）/ 登记日期
 *   2. 件号 + 样品类型 + 项目号 + 三步进度
 *   3. 失效原因（仅失效记录）
 *   4. 信息带：送测摘要（待完成 / 异常 / 最晚完成）+ 报告日期 + 手动完成 + 「明细」开关
 *   5. 可展开的送测明细：实验室 / 完成日期 / 结果 / 取回状态 / 需求
 *
 * 纯展示组件：不直接 invoke，不读写 store；交互通过事件交给 App.vue。
 */
import { computed } from 'vue'
import type { LabRecord, RecordItem } from '../api/types'
import {
  STATUS_FAILED,
  completionDateOf,
  labStatsOf,
  progressBadgesOf,
  sampleTypeClass,
} from '../ui/format'
import { DEFAULT_CARD_FIELDS, type RecordCardFields } from '../ui/settings'
import CalendarPopup from './CalendarPopup.vue'

const props = withDefaults(
  defineProps<{
    record: RecordItem
    done: boolean
    expanded: boolean
    calendarOpen: boolean
    week: string[]
    /** 卡片显示字段（来自设置页「记录卡片显示」，默认全部显示）。 */
    fields?: RecordCardFields
  }>(),
  { fields: () => ({ ...DEFAULT_CARD_FIELDS }) },
)

const emit = defineEmits<{
  (e: 'edit'): void
  (e: 'toggle-detail'): void
  (e: 'toggle-calendar'): void
  (e: 'pick-date', date: string): void
  (e: 'close-calendar'): void
}>()

const failed = computed(() => props.record.status === STATUS_FAILED)
const sampleCls = computed(() => sampleTypeClass(props.record.sample_type || ''))
const stats = computed(() => labStatsOf(props.record.lab_records))
const doneDate = computed(() => completionDateOf(props.record))
const labs = computed<LabRecord[]>(() => props.record.lab_records || [])
const titleText = computed(() => props.record.test_name || props.record.display_name || '—')

const badges = computed(() => progressBadgesOf(props.record))
const stepsTitle = computed(() =>
  badges.value.map((s) => `${s.label} ${s.on ? '已完成' : '未完成'}`).join(' · '),
)
const showLatest = computed(
  () => !!stats.value.latest && (!props.done || stats.value.latest !== doneDate.value),
)
/** 第二行是否还有任意一个可见字段（全关时整行不占位）。 */
const showMeta = computed(
  () =>
    props.fields.partNo ||
    props.fields.sampleType ||
    props.fields.projectNo ||
    props.fields.progress,
)
/** 信息带是否还有任意一个可见字段（全关时整行不占位）。 */
const showInfoRow = computed(
  () =>
    props.fields.labSummary ||
    (props.fields.abnormal && stats.value.abnormal > 0) ||
    (props.fields.report && !!props.record.report) ||
    (props.fields.manual && !!props.record.manually_completed) ||
    (props.fields.detailToggle && stats.value.total > 0),
)
const showDetail = computed(() => props.fields.detailToggle && stats.value.total > 0)

function labStateText(l: LabRecord): string {
  if (l.done !== true) return '待完成'
  return l.done_date ? `完成 ${l.done_date}` : '已完成'
}

function labResultText(l: LabRecord): string {
  if (!l.done) return ''
  const problem = (l.problem || '').trim()
  if (l.result === 'abnormal') return `异常${problem ? ' · ' + problem : ''}`
  if (l.result === 'normal') return `正常${problem ? ' · ' + problem : ''}`
  return '结果待填'
}

function labResultClass(l: LabRecord): string {
  if (l.result === 'abnormal') return 'abnormal'
  if (l.result === 'normal') return 'normal'
  return 'empty'
}

function labResultTitle(l: LabRecord): string {
  if (l.result === 'abnormal') return (l.problem || '').trim() || '异常'
  if (l.result === 'normal') return (l.problem || '').trim() || '正常'
  return '结果待填'
}
</script>

<template>
  <div
    class="rec-b"
    :class="{ failed }"
    :draggable="!done"
    :data-testid="done ? 'done-row' : 'progress-row'"
    @click="emit('edit')"
  >
    <!-- 第 1 行：测试名称 + 失效标签 + 日期 -->
    <div class="rec-b-top">
      <span class="rec-b-title">
        <span class="tt" :title="titleText">{{ titleText }}</span>
        <span v-if="failed && fields.failure" class="fail-tag">失效</span>
      </span>

      <div v-if="fields.date && done" class="rec-b-dates">
        <span class="rec-b-date-line">
          <span class="d-k">完成</span>
          <span
            role="button"
            tabindex="0"
            class="rec-b-date-val"
            :class="doneDate ? 'ok' : 'empty'"
            data-testid="done-date"
            :title="doneDate ? '点击修改完成日期' : '选择完成日期'"
            @click.stop="emit('toggle-calendar')"
            @keydown.enter.prevent.stop="emit('toggle-calendar')"
          >
            {{ doneDate || '选日期' }}
            <span v-if="calendarOpen" @click.stop>
              <CalendarPopup
                :model-value="doneDate"
                :week="week"
                @pick="(d: string) => emit('pick-date', d)"
                @close="emit('close-calendar')"
              />
            </span>
          </span>
        </span>
        <span class="rec-b-date-sub">登记 {{ record.date || '—' }}</span>
      </div>

      <div v-else-if="fields.date" class="rec-b-dates">
        <span class="rec-b-date-line">
          <span class="d-k">登记</span>
          <b>{{ record.date || '—' }}</b>
        </span>
      </div>
    </div>

    <!-- 第 2 行：件号 + 样品类型 + 项目号 + 三步进度 -->
    <div v-if="showMeta" class="rec-b-meta">
      <span v-if="fields.partNo" class="part-chip" :title="'件号 ' + (record.part_no || '—')">
        <span>{{ record.part_no || '—' }}</span>
      </span>
      <span v-if="fields.sampleType" class="tag-sample" :class="sampleCls">
        {{ record.sample_type || '—' }}
      </span>
      <span v-if="fields.projectNo && record.project_no" class="projno-chip" :title="'项目号 ' + record.project_no">
        <span class="k">项目号</span>
        <span class="v">{{ record.project_no }}</span>
      </span>
      <span v-if="fields.progress" class="steps" :title="stepsTitle">
        <span
          v-for="step in badges"
          :key="step.key"
          class="status-badge"
          :class="[step.key, { on: step.on }]"
        >
          <span class="sb-ico" aria-hidden="true">{{ step.on ? '✓' : '○' }}</span>{{ step.text }}
        </span>
      </span>
    </div>

    <!-- 失效原因（仅失效记录，且设置中开启） -->
    <div v-if="failed && fields.failure && record.failure_note" class="rc-fail">
      <svg
        class="fail-warn"
        width="12"
        height="12"
        viewBox="0 0 12 12"
        fill="none"
        stroke="currentColor"
        stroke-width="1.2"
        stroke-linecap="round"
        stroke-linejoin="round"
      >
        <path d="M6 1.6 11 10H1z" />
        <path d="M6 4.7v2.5M6 8.6v.1" />
      </svg>
      <span>失效原因：{{ record.failure_note }}</span>
    </div>

    <!-- 第 3 行：信息带（送测摘要 / 异常 / 报告 / 手动完成 / 明细） -->
    <div v-if="showInfoRow" class="rec-b-info">
      <span v-if="fields.labSummary && stats.total === 0" class="lab-sum none">未送测</span>
      <span v-else-if="fields.labSummary" class="lab-sum">
        <svg
          width="11"
          height="11"
          viewBox="0 0 12 12"
          fill="none"
          stroke="currentColor"
          stroke-width="1.15"
          stroke-linecap="round"
          stroke-linejoin="round"
        >
          <path
            d="M4.4 1.8h3.2M5 1.8v3L2.2 9.4a.8.8 0 0 0 .7 1.2h6.2a.8.8 0 0 0 .7-1.2L7 4.8v-3"
          />
          <path d="M3.6 7.6h4.8" />
        </svg>
        <span>送测 {{ stats.total }} 项</span>
        <span class="sep">·</span>
        <template v-if="stats.pending > 0">
          <span>已完成 {{ stats.done }}</span>
          <span class="sep">·</span>
          <span class="warn">待完成 {{ stats.pending }}</span>
        </template>
        <template v-else>
          <span class="ok">全部完成</span>
          <template v-if="showLatest">
            <span class="sep">·</span>
            <span>最晚 {{ stats.latest }}</span>
          </template>
        </template>
      </span>
      <span
        v-if="fields.abnormal && stats.abnormal > 0"
        class="info-flag danger"
        :title="`有 ${stats.abnormal} 项送测结果为异常`"
      >
        异常 {{ stats.abnormal }}
      </span>
      <span v-if="fields.report && record.report" class="info-chip report" title="报告日期">
        {{ record.report_date ? `报告 ${record.report_date}` : '报告已完成' }}
      </span>
      <span
        v-if="fields.manual && record.manually_completed"
        class="info-chip manual"
        title="拖到已完成 / 手动标记完成"
      >
        手动完成
      </span>
      <span class="rec-b-sp"></span>
      <button
        v-if="showDetail"
        type="button"
        class="detail-toggle"
        :class="{ open: expanded }"
        :aria-expanded="expanded"
        data-testid="detail-toggle"
        title="展开 / 收起送测明细"
        @click.stop="emit('toggle-detail')"
      >
        <span>{{ expanded ? '收起' : '明细' }}</span>
        <svg width="10" height="10" viewBox="0 0 10 10">
          <path
            d="M3.4 2l3 3-3 3"
            fill="none"
            stroke="currentColor"
            stroke-width="1.2"
            stroke-linecap="round"
            stroke-linejoin="round"
          />
        </svg>
      </button>
    </div>

    <!-- 展开：送测明细（可由设置关闭入口或仅保留入口） -->
    <div
      v-if="showDetail"
      v-show="expanded"
      class="rec-b-detail"
      data-testid="lab-detail"
      @click.stop
      @contextmenu.stop
    >
      <template v-if="fields.detailPanel">
        <div class="lab-detail-head">
          <span>送测明细</span>
          <span class="lab-detail-sub">{{ stats.total }} 项 · 实验室 / 完成日期 / 结果 / 取回状态</span>
        </div>
        <div class="lab-items">
          <div
            v-for="(l, i) in labs"
            :key="i"
            class="lab-item"
            :class="{ abnormal: l.result === 'abnormal' }"
          >
            <div class="lab-line">
              <span class="lab-idx">{{ i + 1 }}</span>
              <b class="lab-name">{{ l.lab_name || '未填实验室' }}</b>
              <span class="lab-state" :class="l.done === true ? 'done' : 'pending'">
                {{ labStateText(l) }}
              </span>
              <span v-if="l.done === true && l.retrieved === false" class="lab-ret">未取回</span>
              <span v-else-if="l.done === true && l.retrieved === true" class="lab-ret ok">
                已取回
              </span>
              <span class="lab-sp"></span>
              <span
                v-if="l.done === true"
                class="lab-res"
                :class="labResultClass(l)"
                :title="labResultTitle(l)"
              >
                {{ labResultText(l) }}
              </span>
            </div>
            <div v-if="l.requirement" class="lab-req" :title="l.requirement">
              需求：{{ l.requirement }}
            </div>
          </div>
        </div>
      </template>
      <div v-else class="detail-hidden-note">送测明细内容已在设置中隐藏</div>
    </div>
  </div>
</template>

<style scoped>
/* ============================================================
   方案 B 单条记录（与 record-display-demo.html 方案 B 保持一致）
   ============================================================ */
.rec-b {
  position: relative;
  padding: 8px 10px;
  border: 1px solid var(--color-border-subtle);
  border-radius: 9px;
  background: #fff;
  cursor: pointer;
  transition: background-color 0.14s ease, border-color 0.14s ease, box-shadow 0.14s ease;
}
.rec-b:hover {
  background: var(--color-row-hover);
  border-color: var(--color-accent-border);
  box-shadow: 0 2px 8px rgba(31, 36, 48, 0.06);
}
.rec-b.failed {
  background: #fef8f7;
  border-color: #f3c4c0;
  box-shadow: inset 3px 0 0 var(--color-danger);
}
.rec-b.failed:hover {
  background: #fdf3f2;
  border-color: #e9aaa4;
}

.rec-b-top {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}
.rec-b-title {
  flex: 1;
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 12.5px;
  font-weight: 700;
  color: var(--color-text);
}
.rec-b-title .tt {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.rec-b.failed .rec-b-title .tt {
  color: var(--color-danger-deep);
}
.fail-tag {
  display: inline-flex;
  align-items: center;
  height: 18px;
  padding: 0 6px;
  border-radius: 4px;
  background: var(--color-danger);
  color: #fff;
  font-size: 10px;
  font-weight: 700;
  flex: none;
  white-space: nowrap;
}

/* 日期块 */
.rec-b-dates {
  flex: none;
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  justify-content: center;
  gap: 1px;
  margin-left: 4px;
}
.rec-b-date-line {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  font-size: 11px;
  line-height: 1.45;
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}
.rec-b-date-line .d-k {
  font-size: 10px;
  color: var(--color-text-faint);
  font-weight: 500;
}
.rec-b-date-line b {
  font-weight: 700;
  color: var(--color-text-secondary);
}
.rec-b-date-sub {
  font-size: 10px;
  line-height: 1.35;
  color: var(--color-text-faint);
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}
.rec-b-date-val {
  position: relative;
  display: inline-flex;
  align-items: center;
  font-weight: 700;
  color: var(--color-text-secondary);
  cursor: pointer;
  border-radius: 5px;
  transition: background-color 0.12s ease;
}
.rec-b-date-val.ok {
  color: var(--color-success);
  padding: 0 3px;
  margin: 0 -3px;
}
.rec-b.failed .rec-b-date-val.ok {
  color: var(--color-danger-deep);
}
.rec-b-date-val.empty {
  height: 19px;
  padding: 0 6px;
  border: 1px dashed var(--color-border);
  border-radius: 999px;
  color: var(--color-text-faint);
  font-weight: 500;
  font-size: 10px;
  background: #fff;
}
.rec-b-date-val:hover {
  background: var(--color-accent-soft-subtle);
  color: var(--color-accent-deep);
}
.rec-b.failed .rec-b-date-val:hover {
  background: var(--color-danger-soft);
  color: var(--color-danger-deep);
}
.rec-b-date-val :deep(.cal-pop) {
  top: calc(100% + 5px);
  right: 0;
}

/* 第 2 行：件号 / 样品类型 / 项目号 / 进度 */
.rec-b-meta {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 5px 7px;
  margin-top: 4px;
  min-width: 0;
}
.part-chip {
  display: inline-flex;
  align-items: center;
  height: 21px;
  max-width: 148px;
  padding: 0 6px;
  border-radius: 5px;
  background: #fff;
  border: 1px solid var(--color-border-light);
  color: var(--color-text-secondary);
  font-family: var(--font-mono);
  font-size: 10.5px;
  font-weight: 600;
  white-space: nowrap;
  overflow: hidden;
  flex: 0 1 auto;
  min-width: 54px;
  letter-spacing: 0.1px;
}
.part-chip > span {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.tag-sample {
  display: inline-flex;
  align-items: center;
  height: 19px;
  padding: 0 6px;
  border-radius: 5px;
  font-size: 10.5px;
  white-space: nowrap;
  flex: none;
}
.tag-sample.int {
  background: #f1f4f8;
  color: #5b6776;
}
.tag-sample.ret {
  background: #fff7e8;
  color: #9a6700;
  box-shadow: inset 0 0 0 1px #f3e3c2;
}
.tag-sample.vave {
  background: #f1f0fb;
  color: #5b4bb7;
  box-shadow: inset 0 0 0 1px #ddd9f5;
}
.projno-chip {
  display: inline-flex;
  align-items: center;
  flex: 0 1 auto;
  min-width: 96px;
  max-width: 180px;
  height: 21px;
  padding: 0 6px;
  border-radius: 5px;
  background: var(--color-surface-muted);
  border: 1px solid var(--color-border-lighter);
  white-space: nowrap;
  overflow: hidden;
}
.projno-chip .k {
  flex: none;
  font-size: 9.5px;
  color: var(--color-text-faint);
  margin-right: 4px;
}
.projno-chip .v {
  min-width: 0;
  font-family: var(--font-mono);
  font-size: 10px;
  font-weight: 600;
  color: var(--color-text-secondary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.steps {
  display: inline-flex;
  align-items: center;
  flex-wrap: wrap;
  justify-content: flex-end;
  gap: 4px;
  margin-left: auto;
  white-space: nowrap;
  flex: 0 1 auto;
}
.status-badge {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  height: 19px;
  padding: 0 5px;
  border-radius: 5px;
  border: 1px dashed var(--color-border);
  background: transparent;
  color: var(--color-text-faint);
  font-size: 9.5px;
  font-weight: 600;
  line-height: 1;
  white-space: nowrap;
}
.status-badge .sb-ico {
  font-size: 9px;
  line-height: 1;
}
.status-badge.on {
  border-style: solid;
  border-color: var(--color-accent-border);
  background: var(--color-accent-soft-subtle);
  color: var(--color-accent-deep);
}
.status-badge.send.on,
.status-badge.report.on {
  border-color: #bfe3cf;
  background: var(--color-success-soft);
  color: var(--color-success);
}

/* 失效原因行 */
.rc-fail {
  display: flex;
  align-items: center;
  gap: 4px;
  margin-top: 4px;
  min-width: 0;
  font-size: 11px;
  color: var(--color-danger-deep);
}
.rc-fail > span {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.fail-warn {
  width: 12px;
  height: 12px;
  flex: none;
  display: inline-flex;
  color: var(--color-danger);
}

/* 第 3 行：信息带 */
.rec-b-info {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-top: 5px;
  min-width: 0;
  overflow: hidden;
}
.lab-sum {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  min-width: 0;
  flex: 0 1 auto;
  overflow: hidden;
  font-size: 10.5px;
  color: var(--color-text-muted);
  white-space: nowrap;
}
.lab-sum > svg {
  flex: none;
  color: var(--color-sidebar-mark);
}
.lab-sum > span {
  flex: none;
  white-space: nowrap;
}
.lab-sum.none {
  color: var(--color-text-faint);
}
.lab-sum .sep {
  color: var(--color-border-strong);
}
.lab-sum .warn {
  color: var(--color-warning);
  font-weight: 600;
}
.lab-sum .ok {
  color: var(--color-success);
  font-weight: 600;
}
.info-flag {
  display: inline-flex;
  align-items: center;
  flex: none;
  height: 18px;
  padding: 0 5px;
  border-radius: 4px;
  font-size: 10px;
  font-weight: 700;
  white-space: nowrap;
}
.info-flag.danger {
  background: var(--color-danger-soft);
  color: var(--color-danger);
  box-shadow: inset 0 0 0 1px #f2c9c5;
}
.info-chip {
  display: inline-flex;
  align-items: center;
  flex: none;
  height: 18px;
  padding: 0 5px;
  border-radius: 4px;
  font-size: 10px;
  white-space: nowrap;
  background: var(--color-surface-muted);
  color: var(--color-text-muted);
}
.info-chip.report {
  background: var(--color-success-soft);
  color: var(--color-success);
  box-shadow: inset 0 0 0 1px #bfe3cf;
}
.info-chip.manual {
  background: #fff7e8;
  color: #9a6700;
  box-shadow: inset 0 0 0 1px #f3e3c2;
}
.rec-b-sp {
  flex: 1;
  min-width: 0;
}
.detail-toggle {
  flex: none;
  display: inline-flex;
  align-items: center;
  gap: 2px;
  height: 20px;
  padding: 0 5px;
  border: none;
  border-radius: 5px;
  background: transparent;
  color: var(--color-accent-deep);
  font-size: 10.5px;
  font-weight: 600;
  white-space: nowrap;
  cursor: pointer;
  font-family: inherit;
}
.detail-toggle:hover {
  background: var(--color-accent-soft-subtle);
}
.detail-toggle svg {
  transition: transform 0.15s ease;
}
.detail-toggle.open svg {
  transform: rotate(90deg);
}

/* 送测明细面板 */
.rec-b-detail {
  margin-top: 8px;
  padding: 7px 8px 5px;
  border-radius: 8px;
  background: #f8fafc;
  border: 1px solid var(--color-border-lighter);
  cursor: default;
}
.rec-b.failed .rec-b-detail {
  background: #fff;
  border-color: #f1cfcc;
}
.lab-detail-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  margin-bottom: 2px;
  font-size: 10.5px;
  font-weight: 700;
  color: var(--color-text-secondary);
}
.lab-detail-sub {
  font-weight: 400;
  color: var(--color-text-faint);
  font-size: 10px;
}
.lab-item {
  padding: 5px 0;
  border-top: 1px dashed var(--color-border-lighter);
}
.lab-item:first-child {
  border-top: none;
}
.lab-item.abnormal .lab-name {
  color: var(--color-danger-deep);
}
.lab-line {
  display: flex;
  align-items: center;
  gap: 5px;
  min-width: 0;
  flex-wrap: wrap;
  row-gap: 3px;
}
.lab-idx {
  width: 15px;
  height: 15px;
  flex: none;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border-radius: 4px;
  background: var(--color-surface-muted);
  color: var(--color-text-muted);
  font-size: 9px;
  font-weight: 700;
}
.lab-name {
  font-size: 11px;
  font-weight: 700;
  color: var(--color-text);
  white-space: nowrap;
}
.lab-state {
  display: inline-flex;
  align-items: center;
  height: 17px;
  padding: 0 5px;
  border-radius: 4px;
  font-size: 9.5px;
  font-weight: 600;
  white-space: nowrap;
  flex: none;
}
.lab-state.done {
  background: var(--color-success-soft);
  color: var(--color-success);
}
.lab-state.pending {
  background: var(--color-warning-soft);
  color: var(--color-warning);
  box-shadow: inset 0 0 0 1px #f0e2bd;
}
.lab-ret {
  font-size: 9.5px;
  color: var(--color-text-faint);
  white-space: nowrap;
  flex: none;
}
.lab-ret.ok {
  color: var(--color-success);
}
.lab-sp {
  flex: 1;
  min-width: 4px;
}
.lab-res {
  font-size: 10px;
  font-weight: 600;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  max-width: 230px;
  flex: 0 1 auto;
}
.lab-res.normal {
  color: var(--color-success);
}
.lab-res.abnormal {
  color: var(--color-danger);
}
.lab-res.empty {
  color: var(--color-text-faint);
  font-weight: 400;
}
.lab-req {
  margin-top: 3px;
  padding-left: 20px;
  font-size: 10.5px;
  color: var(--color-text-muted);
  line-height: 1.5;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.detail-hidden-note {
  padding: 8px 4px;
  font-size: 10.5px;
  color: var(--color-text-faint);
  text-align: center;
}
</style>