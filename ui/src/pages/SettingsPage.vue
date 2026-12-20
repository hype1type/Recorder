<script setup lang="ts">
/**
 * 设置页（方案 A+B 融合）：左侧设置分类（A） + 中间分组字段开关（A） + 右侧常驻实时预览（B）。
 *
 * 当前功能：记录卡片显示字段配置。
 * - draft 为设置页内的草稿，点击开关只改草稿，右侧预览即时反映（包括未保存的更改）；
 * - 「保存设置」写入 Pinia uiSettings（localStorage），主界面 / 全部记录统计的 RecordRow 立即生效；
 * - 预览直接复用 RecordRow 组件与真实记录数据，保证预览与真实卡片样式完全一致。
 */
import { computed, onBeforeUnmount, reactive, ref } from 'vue'
import type { RecordItem } from '../api/types'
import { STATUS_FAILED } from '../ui/format'
import {
  CARD_FIELD_GROUPS,
  COMPACT_CARD_FIELDS,
  DEFAULT_CARD_FIELDS,
  RECORD_CARD_FIELDS,
  countEnabledCardFields,
  sameCardFields,
  type RecordCardField,
  type RecordCardFields,
} from '../ui/settings'
import { useAppStore } from '../stores/app'
import { useUiSettingsStore } from '../stores/settings'
import RecordRow from '../components/RecordRow.vue'

type PreviewType = 'progress' | 'done' | 'failed'

const PREVIEW_TYPES: { key: PreviewType; label: string }[] = [
  { key: 'progress', label: '进行中' },
  { key: 'done', label: '已完成' },
  { key: 'failed', label: '失效' },
]

const store = useAppStore()
const uiSettings = useUiSettingsStore()

/** 草稿：初始值与已保存值一致；保存成功后随 store 更新，dirty 自动变 false。 */
const draft = reactive<RecordCardFields>({ ...uiSettings.cardFields })
const dirty = computed(() => !sameCardFields(draft, uiSettings.cardFields))
const enabledCount = computed(() => countEnabledCardFields(draft))

const previewType = ref<PreviewType>('progress')
const previewExpanded = ref(false)
const week = computed(() => store.bootstrap?.week || ['日', '一', '二', '三', '四', '五', '六'])

function previewRecordOf(type: PreviewType): RecordItem | null {
  const p = store.panel
  const all = store.records
  if (type === 'progress') return p.progress[0] || all[0] || null
  if (type === 'failed') {
    return p.done.find((r) => r.status === STATUS_FAILED) || all.find((r) => r.status === STATUS_FAILED) || null
  }
  return p.done.find((r) => r.status !== STATUS_FAILED) || p.done[0] || all[0] || null
}
const previewRecord = computed(() => previewRecordOf(previewType.value))
const previewDone = computed(() => previewType.value !== 'progress')
const previewTypeLabel = computed(
  () => PREVIEW_TYPES.find((t) => t.key === previewType.value)?.label || '',
)

function setPreviewType(type: PreviewType): void {
  if (previewType.value === type) return
  previewType.value = type
  previewExpanded.value = false
}

let noticeTimer: ReturnType<typeof setTimeout> | null = null
const notice = ref('')
function showNotice(text: string): void {
  notice.value = text
  if (noticeTimer) clearTimeout(noticeTimer)
  noticeTimer = setTimeout(() => {
    notice.value = ''
  }, 2200)
}

function toggleField(key: RecordCardField): void {
  draft[key] = !draft[key]
}
function applyCompact(): void {
  Object.assign(draft, COMPACT_CARD_FIELDS)
  showNotice('已应用「精简模式」，可继续微调字段后保存')
}
function applyReset(): void {
  Object.assign(draft, DEFAULT_CARD_FIELDS)
  showNotice('已恢复默认（全部字段显示），保存后生效')
}
function saveSettings(): void {
  const changed = uiSettings.saveCardFields(draft)
  showNotice(changed ? '设置已保存，记录卡片将按新配置显示' : '当前设置已是最新，无需保存')
}
function onPlanned(label: string): void {
  showNotice(`「${label}」为后续设置分类占位，当前聚焦「记录卡片显示」`)
}

onBeforeUnmount(() => {
  if (noticeTimer) clearTimeout(noticeTimer)
})
</script>

<template>
  <section class="page-pane settings-page" data-page="settings">
    <div class="page-head">
      <h1 class="page-title">设置</h1>
      <span class="page-sub">管理应用偏好与记录卡片展示内容 · 修改后可在右侧实时预览</span>
      <span class="sp"></span>
      <span class="count-chip" data-testid="settings-count">
        已开启 <b>{{ enabledCount }}</b> / {{ RECORD_CARD_FIELDS.length }} 项
      </span>
      <button type="button" class="set-head-btn" data-testid="settings-compact" @click="applyCompact">
        精简模式
      </button>
      <button type="button" class="set-head-btn" data-testid="settings-reset" @click="applyReset">
        恢复默认
      </button>
    </div>

    <div class="set-scroll">
      <div class="ab-layout">
        <!-- 左：方案 A 的设置分类栏 -->
        <aside class="ab-nav" aria-label="设置分类">
          <div class="ab-nav-cap">设置分类</div>
          <button type="button" class="ab-nav-item on" data-testid="settings-nav-card">
            <span class="ico">
              <svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round">
                <rect x="2.5" y="3" width="11" height="10.5" rx="1.8" />
                <path d="M2.5 6.6h11M5.5 8.7h5M5.5 11h3.2" />
              </svg>
            </span>
            <span>记录卡片</span>
          </button>
          <button type="button" class="ab-nav-item" @click="onPlanned('界面与交互')">
            <span class="ico">
              <svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round">
                <rect x="2" y="2.5" width="12" height="11" rx="2" />
                <path d="M6 2.5v11" />
              </svg>
            </span>
            <span>界面与交互</span><span class="soon">规划中</span>
          </button>
          <button type="button" class="ab-nav-item" @click="onPlanned('数据与存储')">
            <span class="ico">
              <svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round">
                <ellipse cx="8" cy="3.6" rx="5" ry="2" />
                <path d="M3 3.6v4.4c0 1.1 2.2 2 5 2s5-.9 5-2V3.6M3 8v4.4c0 1.1 2.2 2 5 2s5-.9 5-2V8" />
              </svg>
            </span>
            <span>数据与存储</span><span class="soon">规划中</span>
          </button>
          <button type="button" class="ab-nav-item" @click="onPlanned('关于')">
            <span class="ico">
              <svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round">
                <circle cx="8" cy="8" r="5.8" />
                <path d="M8 7.2v3.4M8 5.1v.1" />
              </svg>
            </span>
            <span>关于</span><span class="soon">规划中</span>
          </button>
          <div class="ab-nav-tip">
            <b>先选分类</b>
            左侧沿用设置中心的分类导航，后续「界面与交互」「数据与存储」等设置项可直接加在这里。
          </div>
        </aside>

        <!-- 中：方案 A 的分组开关 + 保存栏 -->
        <section class="ab-config" aria-label="记录卡片显示设置">
          <div class="ab-banner">
            <span class="ico">
              <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round">
                <rect x="2.5" y="3" width="11" height="10.5" rx="1.8" />
                <path d="M2.5 6.6h11M5.5 8.7h5M5.5 11h3.2" />
              </svg>
            </span>
            <div>
              <div class="ab-banner-title">记录卡片显示</div>
              <div class="ab-banner-sub">选择记录卡片上需要展示的信息，隐藏不常用的字段可以让列表更清爽。</div>
            </div>
            <span class="meta">{{ enabledCount }}/{{ RECORD_CARD_FIELDS.length }} 开启</span>
          </div>

          <section
            v-for="g in CARD_FIELD_GROUPS"
            :key="g.id"
            class="set-card"
            :data-testid="'settings-group-' + g.id"
          >
            <div class="sc-head">
              <span class="sc-ico">
                <svg v-if="g.id === 'base'" width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round">
                  <rect x="2.2" y="3" width="11.6" height="10.2" rx="1.8" />
                  <path d="M2.2 6.4h11.6M5.2 1.8v2.4M10.8 1.8v2.4" />
                </svg>
                <svg v-else-if="g.id === 'ident'" width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round">
                  <path d="M2.5 4.3h11M2.5 8h11M2.5 11.7h7" />
                </svg>
                <svg v-else-if="g.id === 'lab'" width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round">
                  <path d="M6 2.2h4M6.8 2.2v4.1L3 12.3a1 1 0 0 0 .9 1.5h8.2a1 1 0 0 0 .9-1.5L9.2 6.3V2.2" />
                  <path d="M4.9 10h6.2" />
                </svg>
                <svg v-else width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round">
                  <rect x="2.5" y="2.2" width="11" height="11.6" rx="1.8" />
                  <path d="M5.2 6h5.6M5.2 8.6h5.6M5.2 11.2h3.4" />
                </svg>
              </span>
              <div>
                <div class="sc-title">{{ g.title }}</div>
                <div class="sc-sub">{{ g.sub }}</div>
              </div>
              <span class="sc-count">
                {{ g.fields.filter((x) => draft[x.key]).length }}/{{ g.fields.length }}
              </span>
            </div>
            <div v-for="field in g.fields" :key="field.key" class="set-row">
              <div class="sr-text">
                <div class="sr-name">{{ field.name }}</div>
                <div class="sr-desc">{{ field.desc }}</div>
              </div>
              <button
                type="button"
                class="set-switch"
                :class="{ on: draft[field.key] }"
                role="switch"
                :aria-checked="draft[field.key]"
                :aria-label="field.name"
                :title="draft[field.key] ? '点击隐藏' : '点击显示'"
                :data-testid="'field-toggle-' + field.key"
                @click="toggleField(field.key)"
              ></button>
            </div>
          </section>
        </section>

        <!-- 右：方案 B 的常驻实时预览（复用真实 RecordRow） + 保存栏 -->
        <div class="ab-preview-col">
          <aside class="ab-preview" aria-label="实时预览" data-testid="card-preview">
          <div class="bp-head">
            <div class="bp-title">实时预览 <span class="bp-live">LIVE</span></div>
            <div class="seg">
              <button
                v-for="t in PREVIEW_TYPES"
                :key="t.key"
                type="button"
                :class="{ on: previewType === t.key }"
                :data-testid="'preview-type-' + t.key"
                @click="setPreviewType(t.key)"
              >
                {{ t.label }}
              </button>
            </div>
          </div>
          <div class="bp-stage">
            <div v-if="previewRecord" class="group-shell">
              <RecordRow
                :key="previewRecord.id + ':' + previewType"
                :record="previewRecord"
                :done="previewDone"
                :expanded="previewExpanded"
                :calendar-open="false"
                :week="week"
                :fields="draft"
                @toggle-detail="previewExpanded = !previewExpanded"
              />
            </div>
            <div v-else class="preview-empty">暂无「{{ previewTypeLabel }}」记录可预览</div>
          </div>
          <div class="bp-expand-row">
            <label>
              <input v-model="previewExpanded" type="checkbox" data-testid="preview-expand" />
              预览展开送测明细
            </label>
            <span class="mini-count">字段 {{ enabledCount }}/{{ RECORD_CARD_FIELDS.length }}</span>
          </div>
          <div class="bp-hint">
            <svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round">
              <circle cx="8" cy="8" r="5.8" />
              <path d="M8 7.2v3.4M8 5.1v.1" />
            </svg>
            <span>标题「测试名称」始终显示；失效原因仅在失效记录上出现。预览卡片上的「明细」按钮也可以点击展开。</span>
          </div>
          <div class="bp-note"><i></i><span>预览会即时反映当前开关（包括未保存的更改）</span></div>
          </aside>

          <div class="ab-savebar">
            <div class="save-state" :class="{ dirty }" data-testid="settings-save-state">
              <span class="dot"></span>
              <span>{{ dirty ? '有未保存的更改 · 预览已实时生效' : '所有更改已保存' }}</span>
            </div>
            <div class="save-actions">
              <button type="button" class="set-btn ghost" data-testid="settings-reset-bottom" @click="applyReset">
                恢复默认
              </button>
              <button type="button" class="set-btn primary" data-testid="settings-save" @click="saveSettings">
                保存设置
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>

    <div v-if="notice" class="settings-toast" data-testid="settings-toast">{{ notice }}</div>
  </section>
</template>

<style scoped>
.settings-page {
  position: relative;
}
.count-chip {
  flex: none;
  height: 24px;
  padding: 0 10px;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  border-radius: 999px;
  background: #fff;
  border: 1px solid var(--color-border-subtle);
  font-size: 10.5px;
  color: var(--color-text-muted);
  white-space: nowrap;
}
.count-chip b {
  color: var(--color-accent-deep);
  font-variant-numeric: tabular-nums;
}
.set-head-btn {
  flex: none;
  height: 26px;
  padding: 0 10px;
  border-radius: 7px;
  border: 1px solid var(--color-border);
  background: #fff;
  color: var(--color-text-secondary);
  font-family: inherit;
  font-size: 11px;
  font-weight: 600;
  white-space: nowrap;
  cursor: pointer;
  transition: background-color 0.12s ease, border-color 0.12s ease, color 0.12s ease;
}
.set-head-btn:hover {
  background: var(--color-accent-soft-subtle);
  border-color: var(--color-accent-border);
  color: var(--color-accent-deep);
}

.set-scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 1px 2px 12px;
}
.ab-layout {
  display: grid;
  grid-template-columns: 162px minmax(330px, 1fr) minmax(310px, 385px);
  gap: 12px;
  align-items: start;
}

/* 左：设置分类 */
.ab-nav {
  position: sticky;
  top: 0;
  background: #fff;
  border: 1px solid var(--color-border-subtle);
  border-radius: 12px;
  padding: 7px;
  box-shadow: var(--shadow-sm);
}
.ab-nav-cap {
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.7px;
  color: var(--color-text-faint);
  padding: 5px 8px 5px;
}
.ab-nav-item {
  width: 100%;
  display: flex;
  align-items: center;
  gap: 8px;
  height: 34px;
  padding: 0 8px;
  border: none;
  border-radius: 8px;
  background: transparent;
  color: var(--color-text-muted);
  font-family: inherit;
  font-size: 11.5px;
  text-align: left;
  margin-bottom: 2px;
  white-space: nowrap;
  cursor: pointer;
}
.ab-nav-item > span:not(.ico):not(.soon) {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
}
.ab-nav-item:hover {
  background: var(--color-surface-muted);
  color: var(--color-text-secondary);
}
.ab-nav-item.on {
  background: var(--color-accent-soft);
  color: var(--color-accent-deep);
  font-weight: 700;
}
.ab-nav-item .ico {
  width: 16px;
  height: 16px;
  display: grid;
  place-items: center;
  flex: none;
}
.ab-nav-item .soon {
  margin-left: auto;
  font-size: 9px;
  color: var(--color-text-faint);
  background: var(--color-surface-muted);
  border-radius: 4px;
  padding: 0 4px;
  font-weight: 500;
}
.ab-nav-tip {
  margin: 8px 3px 3px;
  padding: 9px 8px;
  border-radius: 9px;
  background: var(--color-surface-subtle);
  border: 1px dashed var(--color-border-subtle);
  font-size: 10px;
  color: var(--color-text-faint);
  line-height: 1.55;
}
.ab-nav-tip b {
  display: flex;
  align-items: center;
  gap: 4px;
  color: var(--color-sidebar-mark);
  font-size: 10.5px;
  margin-bottom: 2px;
}
.ab-nav-tip b::before {
  content: '';
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: var(--color-accent);
  flex: none;
}

/* 中：字段设置 */
.ab-config {
  min-width: 0;
}
.ab-banner {
  display: flex;
  align-items: center;
  gap: 10px;
  background: #fff;
  border: 1px solid var(--color-border-subtle);
  border-radius: 12px;
  padding: 10px 12px;
  margin-bottom: 10px;
  box-shadow: var(--shadow-sm);
}
.ab-banner .ico {
  width: 30px;
  height: 30px;
  flex: none;
  display: grid;
  place-items: center;
  border-radius: 8px;
  background: var(--color-accent-soft-subtle);
  color: var(--color-accent-deep);
}
.ab-banner-title {
  font-size: 12.5px;
  font-weight: 700;
  color: var(--color-text);
}
.ab-banner-sub {
  font-size: 10.5px;
  color: var(--color-text-muted);
  margin-top: 1px;
  line-height: 1.45;
}
.ab-banner .meta {
  margin-left: auto;
  flex: none;
  font-size: 10px;
  font-weight: 600;
  color: var(--color-text-faint);
  background: var(--color-surface-muted);
  border-radius: 999px;
  padding: 2px 8px;
  font-variant-numeric: tabular-nums;
}
.set-card {
  background: #fff;
  border: 1px solid var(--color-border-subtle);
  border-radius: 12px;
  box-shadow: var(--shadow-sm);
  overflow: hidden;
}
.set-card + .set-card {
  margin-top: 10px;
}
.sc-head {
  display: flex;
  align-items: center;
  gap: 9px;
  padding: 10px 12px 8px;
  border-bottom: 1px solid var(--color-border-lighter);
}
.sc-ico {
  width: 27px;
  height: 27px;
  flex: none;
  display: grid;
  place-items: center;
  border-radius: 8px;
  background: var(--color-accent-soft-subtle);
  color: var(--color-accent-deep);
}
.sc-title {
  font-size: 12.5px;
  font-weight: 700;
  color: var(--color-text);
  line-height: 1.3;
}
.sc-sub {
  font-size: 10.5px;
  color: var(--color-text-faint);
  margin-top: 1px;
}
.sc-count {
  margin-left: auto;
  flex: none;
  font-size: 10px;
  font-weight: 600;
  color: var(--color-text-faint);
  background: var(--color-surface-muted);
  border-radius: 999px;
  padding: 2px 7px;
  font-variant-numeric: tabular-nums;
}
.set-row {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 8px 12px;
  border-top: 1px solid var(--color-border-lighter);
}
.sc-head + .set-row {
  border-top: none;
}
.sr-text {
  flex: 1;
  min-width: 0;
}
.sr-name {
  font-size: 12px;
  font-weight: 600;
  color: var(--color-text-secondary);
  line-height: 1.4;
}
.sr-desc {
  font-size: 10.5px;
  color: var(--color-text-faint);
  margin-top: 1px;
  line-height: 1.45;
}
.set-switch {
  position: relative;
  width: 34px;
  height: 20px;
  flex: none;
  border: none;
  border-radius: 999px;
  background: #cbd5e1;
  padding: 0;
  cursor: pointer;
}
.set-switch::after {
  content: '';
  position: absolute;
  left: 2px;
  top: 2px;
  width: 16px;
  height: 16px;
  border-radius: 50%;
  background: #fff;
  box-shadow: 0 1px 3px rgba(15, 23, 42, 0.25);
  transition: transform 0.16s ease;
}
.set-switch:hover {
  filter: brightness(0.97);
}
.set-switch.on {
  background: var(--color-accent);
}
.set-switch.on::after {
  transform: translateX(14px);
}
.ab-savebar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 9px 10px 9px 12px;
  background: #fff;
  border: 1px solid var(--color-border-subtle);
  border-radius: 11px;
  box-shadow: var(--shadow-sm);
}
.save-state {
  display: flex;
  align-items: center;
  gap: 7px;
  font-size: 11px;
  color: var(--color-text-muted);
  min-width: 0;
}
.save-state .dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--color-success);
  flex: none;
}
.save-state.dirty {
  color: #8a6508;
}
.save-state.dirty .dot {
  background: var(--color-warning);
}
.save-actions {
  display: flex;
  align-items: center;
  gap: 7px;
  flex: none;
}
.set-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  height: 27px;
  padding: 0 10px;
  border-radius: 7px;
  border: 1px solid var(--color-border);
  background: #fff;
  color: var(--color-text-secondary);
  font-family: inherit;
  font-size: 11px;
  font-weight: 600;
  white-space: nowrap;
  cursor: pointer;
  transition: background-color 0.12s ease, border-color 0.12s ease, color 0.12s ease;
}
.set-btn:hover {
  background: var(--color-accent-soft-subtle);
  border-color: var(--color-accent-border);
  color: var(--color-accent-deep);
}
.set-btn.primary {
  background: var(--color-accent);
  border-color: var(--color-accent);
  color: #fff;
  box-shadow: 0 1px 3px rgba(74, 105, 189, 0.25);
}
.set-btn.primary:hover {
  background: var(--color-accent-deep);
  border-color: var(--color-accent-deep);
  color: #fff;
}
.set-btn.ghost {
  background: transparent;
  border-color: transparent;
  color: var(--color-text-muted);
}
.set-btn.ghost:hover {
  background: var(--color-surface-muted);
  color: var(--color-text-secondary);
}

/* 右：实时预览 + 保存栏 */
.ab-preview-col {
  position: sticky;
  top: 0;
  display: flex;
  flex-direction: column;
  gap: 10px;
  min-width: 0;
}
.ab-preview {
  background: #fff;
  border: 1px solid var(--color-border-subtle);
  border-radius: 12px;
  box-shadow: var(--shadow-sm);
  overflow: hidden;
}
.bp-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 10px 12px 8px;
  border-bottom: 1px solid var(--color-border-lighter);
}
.bp-title {
  font-size: 12.5px;
  font-weight: 700;
  display: flex;
  align-items: center;
  gap: 6px;
  white-space: nowrap;
}
.bp-live {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-size: 9.5px;
  font-weight: 700;
  color: var(--color-success);
  background: var(--color-success-soft);
  border-radius: 999px;
  padding: 1px 6px;
}
.bp-live::before {
  content: '';
  width: 4px;
  height: 4px;
  border-radius: 50%;
  background: var(--color-success);
}
.seg {
  display: inline-flex;
  background: var(--color-surface-muted);
  padding: 2px;
  border-radius: 7px;
  gap: 1px;
  flex: none;
}
.seg button {
  border: none;
  background: transparent;
  border-radius: 5px;
  height: 23px;
  padding: 0 8px;
  font-family: inherit;
  font-size: 10.5px;
  font-weight: 600;
  color: var(--color-text-muted);
  white-space: nowrap;
  cursor: pointer;
}
.seg button:hover {
  color: var(--color-text-secondary);
}
.seg button.on {
  background: #fff;
  color: var(--color-accent-deep);
  box-shadow: 0 1px 3px rgba(31, 36, 48, 0.12);
}
.bp-stage {
  padding: 14px 12px 13px;
  background: linear-gradient(180deg, #f7f9fc 0%, #f1f4f9 100%);
}
.group-shell {
  background: #fff;
  border: 1px solid var(--color-border-subtle);
  border-radius: 11px;
  padding: 8px 9px;
  box-shadow: 0 2px 8px rgba(31, 36, 48, 0.05);
}
.preview-empty {
  padding: 26px 0;
  text-align: center;
  font-size: 11px;
  color: var(--color-text-faint);
}
.bp-expand-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 9px 12px 0;
  font-size: 10.5px;
  color: var(--color-text-muted);
}
.bp-expand-row label {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  cursor: pointer;
}
.bp-expand-row input {
  accent-color: var(--color-accent);
  width: 13px;
  height: 13px;
  margin: 0;
}
.mini-count {
  font-size: 10px;
  color: var(--color-text-faint);
  font-variant-numeric: tabular-nums;
}
.bp-hint {
  display: flex;
  align-items: flex-start;
  gap: 6px;
  padding: 9px 12px 10px;
  margin-top: 8px;
  border-top: 1px solid var(--color-border-lighter);
  font-size: 10.5px;
  color: var(--color-text-faint);
  line-height: 1.5;
}
.bp-hint svg {
  flex: none;
  margin-top: 1px;
  color: var(--color-sidebar-mark);
}
.bp-note {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 7px 12px;
  border-top: 1px solid var(--color-border-lighter);
  background: var(--color-surface-subtle);
  font-size: 10px;
  color: var(--color-text-faint);
}
.bp-note i {
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: var(--color-accent);
  flex: none;
}

.settings-toast {
  position: absolute;
  left: 50%;
  bottom: 14px;
  transform: translateX(-50%);
  z-index: 20;
  padding: 8px 14px;
  border-radius: 9px;
  background: #1f2430;
  color: #fff;
  font-size: 11.5px;
  box-shadow: 0 8px 24px rgba(15, 23, 42, 0.24);
  white-space: nowrap;
  pointer-events: none;
}

/* 响应式：窄窗口时设置分类折叠为顶部横条，配置与预览并排；更窄时上下堆叠 */
@media (max-width: 1180px) {
  .ab-layout {
    grid-template-columns: minmax(310px, 1fr) minmax(310px, 360px);
  }
  .ab-nav {
    grid-column: 1 / -1;
    position: static;
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 5px 6px;
  }
  .ab-nav-cap,
  .ab-nav-tip,
  .ab-nav-item .soon {
    display: none;
  }
  .ab-nav-item {
    width: auto;
    margin-bottom: 0;
    padding: 0 11px;
    flex: none;
  }
  .ab-nav-item .ico {
    display: none;
  }
}
@media (max-width: 900px) {
  .ab-layout {
    grid-template-columns: 1fr;
  }
  .ab-preview-col {
    position: static;
  }
  .page-sub {
    display: none;
  }
  .ab-layout .ab-nav {
    grid-column: auto;
  }
}
</style>