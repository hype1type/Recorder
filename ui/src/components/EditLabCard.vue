<script setup lang="ts">
/**
 * 编辑记录弹窗 · 送测记录卡片（方案 B 单张卡）。
 *
 * 顶部行：实验室软标签 → 已完成勾选 → 完成/预计 + 日期 → 送测日期 → 结果标签 → 编辑/删除；
 * 第二行：需求（最多两行，悬停看全文）；第三行（已完成时）：结果描述 + 邮件胶囊 + .msg 文件名。
 * 只负责展示与上抛事件，写操作全部由 EditRecordDialog 处理。
 */
import type { LabRecord } from '../api/types'
import { basenameOf, labDescription, resultTag, shortMsgName } from '../ui/format'
import CalendarPopup from './CalendarPopup.vue'

const props = defineProps<{
  lab: LabRecord
  idx: number
  today: string
  calOpen: boolean
  msgExists: boolean
  canResult: boolean
}>()

const emit = defineEmits<{
  (e: 'toggle-done', idx: number, checked: boolean): void
  (e: 'toggle-cal', idx: number): void
  (e: 'pick-date', idx: number, d: string): void
  (e: 'close-cal'): void
  (e: 'edit-result', idx: number): void
  (e: 'edit', idx: number): void
  (e: 'remove', idx: number): void
  (e: 'reply', idx: number): void
  (e: 'lab-ctx', ev: MouseEvent, idx: number): void
  (e: 'mail-ctx', ev: MouseEvent, idx: number): void
}>()

void props

function cardCls(lab: LabRecord): string {
  if (!lab.done) return 'is-wait'
  if (lab.result === 'abnormal') return 'is-bad'
  if (lab.result === 'normal') return 'is-ok'
  return 'is-done'
}
function tagCls(lab: LabRecord): string {
  if (lab.result === 'abnormal') return 'bad'
  if (lab.result === 'normal') return 'good'
  return 'empty'
}
function descCls(lab: LabRecord): string {
  if (lab.result === 'abnormal') return 'bad'
  if (lab.result === 'normal') return 'good'
  return 'neutral'
}
function onDoneChange(e: Event, idx: number): void {
  emit('toggle-done', idx, (e.target as HTMLInputElement).checked)
}
function labTitle(lab: LabRecord): string {
  return basenameOf(lab.msg_path || '')
    ? `已记忆邮件：\n${lab.msg_path}\n\n单击直接打开回复，右键可重新选择`
    : '单击从 邮件msg 目录中选择并记忆邮件，自动生成回复内容'
}
function msgLabel(lab: LabRecord): string {
  return shortMsgName(basenameOf(lab.msg_path || ''))
}
</script>

<template>
  <div class="eb-card" :class="cardCls(lab)" data-testid="lab-card" @contextmenu.prevent.stop="emit('lab-ctx', $event, idx)">
    <div class="eb-card-top">
      <span class="c-tag accent lab-tag">{{ lab.lab_name }}</span>
      <label class="c-check" :class="{ on: !!lab.done }">
        <input
          type="checkbox"
          :checked="!!lab.done"
          data-testid="lab-done"
          @change="onDoneChange($event, idx)"
        />
        <i class="c-box"></i><span>已完成</span>
      </label>
      <span class="lab-k">{{ lab.done ? '完成' : '预计' }}</span>
      <span class="date-anchor">
        <button
          type="button"
          class="lab-date"
          :class="lab.done ? 'done' : 'pending'"
          data-testid="lab-done-date"
          @click.stop="emit('toggle-cal', idx)"
        >
          {{ lab.done_date || today }}
        </button>
        <CalendarPopup
          v-if="calOpen"
          :model-value="lab.done_date || today"
          @pick="(d: string) => emit('pick-date', idx, d)"
          @close="emit('close-cal')"
        />
      </span>
      <span class="lab-send">送测 {{ lab.date || '—' }}</span>
      <button
        v-if="lab.done && canResult"
        type="button"
        class="tag-res"
        :class="tagCls(lab)"
        data-testid="lab-result-tag"
        @click.stop="emit('edit-result', idx)"
      >
        {{ resultTag(lab).text }}
      </button>
      <span class="ed-sp"></span>
      <button type="button" class="ed-link" @click.stop="emit('edit', idx)">编辑</button>
      <button type="button" class="ed-link red" @click.stop="emit('remove', idx)">删除</button>
    </div>

    <div class="eb-req" :title="lab.requirement">{{ lab.requirement }}</div>

    <div v-if="lab.done" class="eb-desc" :class="descCls(lab)">
      <span
        class="eb-desc-text"
        title="点击修改送测结果及描述文字"
        @click.stop="emit('edit-result', idx)"
      >{{ labDescription(lab).prefix }}{{ labDescription(lab).content }}</span>
      <span class="ed-sp"></span>
      <button
        type="button"
        class="mail-pill"
        :class="{ attached: msgExists }"
        :title="labTitle(lab)"
        data-testid="lab-mail-btn"
        @click.stop="emit('reply', idx)"
        @contextmenu.prevent.stop="emit('mail-ctx', $event, idx)"
      >
        ✉ 邮件
      </button>
      <span
        v-if="msgExists"
        class="msg-name"
        :title="`已记忆邮件：\n${lab.msg_path}\n\n单击直接打开回复，右键可重新选择`"
        data-testid="lab-msg-name"
        @click.stop="emit('reply', idx)"
        @contextmenu.prevent.stop="emit('mail-ctx', $event, idx)"
      >({{ msgLabel(lab) }})</span>
    </div>
  </div>
</template>

<style scoped>
.eb-card {
  flex-shrink: 0;
  padding: 7px 9px 8px 9px;
  border: 1px solid var(--color-border-subtle);
  border-left: 3px solid var(--color-border);
  border-radius: 8px;
  background: #fff;
  box-shadow: var(--shadow-sm);
  transition: box-shadow 0.12s ease;
}
.eb-card:hover {
  box-shadow: 0 2px 8px rgba(31, 36, 48, 0.08);
}
.eb-card.is-wait {
  border-color: #dbe4f7;
  border-left-color: var(--color-accent);
  background: #fbfcff;
}
.eb-card.is-bad {
  border-color: #f6d5d2;
  border-left-color: var(--color-danger);
  background: #fffafa;
}
.eb-card.is-ok {
  border-color: #d3ecdd;
  border-left-color: var(--color-success);
  background: #fbfefc;
}
.eb-card.is-done {
  border-left-color: var(--color-text-faint);
}
.eb-card-top {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}
.lab-tag {
  flex: none;
  max-width: 120px;
  overflow: hidden;
  text-overflow: ellipsis;
}
.eb-card-top .c-check {
  flex: none;
  font-size: 11px;
  font-weight: 600;
}
.eb-card-top .c-box {
  width: 14px;
  height: 14px;
}
.lab-k {
  flex: none;
  font-size: 11px;
  color: var(--color-text-muted);
  white-space: nowrap;
}
.date-anchor {
  position: relative;
  display: inline-flex;
  flex: none;
}
.lab-date {
  height: 22px;
  padding: 0 8px;
  border-radius: 999px;
  border: 1px solid var(--color-accent-border);
  background: var(--color-accent-soft-subtle);
  color: var(--color-accent-deep);
  font-size: 10.5px;
  font-weight: 600;
  white-space: nowrap;
  cursor: pointer;
}
.lab-date.done {
  border-color: #bfe3cf;
  background: var(--color-success-soft);
  color: var(--color-success);
}
.lab-date.pending {
  border-color: #efd9a0;
  background: var(--color-warning-soft);
  color: var(--color-warning);
}
.lab-send {
  flex: none;
  font-size: 11px;
  color: var(--color-text-faint);
  white-space: nowrap;
}
.tag-res {
  flex: none;
  padding: 2px 8px;
  border-radius: 999px;
  border: 1px solid var(--color-border-light);
  background: var(--color-chip-bg);
  color: var(--color-text-muted);
  font-size: 10.5px;
  font-weight: 700;
  white-space: nowrap;
  cursor: pointer;
}
.tag-res.bad {
  border-color: #f3c4c0;
  background: var(--color-danger-soft);
  color: var(--color-danger);
}
.tag-res.good {
  border-color: #bfe3cf;
  background: var(--color-success-soft);
  color: var(--color-success);
}
.ed-sp {
  flex: 1 1 auto;
  min-width: 4px;
}
.ed-link {
  flex: none;
  padding: 0 2px;
  border: none;
  background: transparent;
  color: var(--color-accent-deep);
  font-size: 11px;
  font-weight: 600;
  cursor: pointer;
  white-space: nowrap;
}
.ed-link:hover {
  text-decoration: underline;
}
.ed-link.red {
  color: var(--color-danger);
}
.eb-req {
  margin-top: 5px;
  color: var(--color-text-secondary);
  font-size: 11.5px;
  line-height: 1.5;
  overflow: hidden;
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  word-break: break-word;
}
.eb-desc {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
  margin-top: 5px;
  padding: 4px 6px 4px 8px;
  border-radius: 6px;
  font-size: 11.5px;
  font-weight: 600;
}
.eb-desc.bad {
  background: var(--color-danger-soft);
  color: var(--color-danger);
}
.eb-desc.good {
  background: var(--color-success-soft);
  color: var(--color-success);
}
.eb-desc.neutral {
  background: var(--color-surface-muted);
  color: var(--color-chip-text);
}
.eb-desc-text {
  flex: 0 1 auto;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  cursor: pointer;
}
.eb-desc-text:hover {
  text-decoration: underline;
}
.mail-pill {
  flex: none;
  height: 21px;
  padding: 0 8px;
  border-radius: 999px;
  border: 1px solid var(--color-accent-border);
  background: var(--color-accent-soft-subtle);
  color: var(--color-accent-deep);
  font-size: 10.5px;
  font-weight: 600;
  white-space: nowrap;
  cursor: pointer;
}
.mail-pill:hover {
  background: var(--color-accent-soft);
}
.mail-pill.attached {
  border-color: #bfe3cf;
  background: var(--color-success-soft);
  color: var(--color-success);
}
.msg-name {
  flex: 0 1 auto;
  min-width: 0;
  max-width: 140px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--color-text-muted);
  font-size: 10.5px;
  cursor: pointer;
}
.msg-name:hover {
  color: var(--color-accent-deep);
  text-decoration: underline;
}
</style>