<script setup lang="ts">
import { computed, ref } from 'vue'
import { ElMessageBox } from 'element-plus'
import { writeText } from '@tauri-apps/plugin-clipboard-manager'
import { open } from '@tauri-apps/plugin-dialog'
import type { MailData } from '../api/types'
import * as mailApi from '../api/mail'
import { pathExists } from '../api/system'
import { resolveProjectInfo } from '../ui/format'
import { todayStr } from '../ui/date'
import CalendarPopup from './CalendarPopup.vue'
import EmailPreviewDialog from './EmailPreviewDialog.vue'
import WordRequestDialog from './WordRequestDialog.vue'

/**
 * 送测申请弹窗（对应原版 LabDialog；CarRe 浅色弹窗语言，对齐编辑记录弹窗方案 B）。
 *
 * 结构：自绘头部（标题 + 实验室标签 + 关闭）→ 项目/项目号/件号/送测日期摘要条
 *      → 需求卡片（检测需求 textarea + 操作提示）→ 底部操作条（左：邮件/填表，右：复制/保存）。
 * 行为不变：邮件左键直接发、右键预览；填表（材料/油品→Word；测量→复制+Excel）；
 * 保存/复制；直接点 × 或 Esc 时若需求非空自动保存；Ctrl+Enter 保存。
 */
const props = defineProps<{
  labName: string
  project?: string | null
  projectNo?: string | null
  partNo?: string | null
  testName?: string
  initialReq?: string
  initialDate?: string
}>()

const emit = defineEmits<{
  (e: 'save', payload: { labName: string; requirement: string; date: string }): void
  (e: 'close'): void
}>()

const requirement = ref(props.initialReq || '')
const date = ref(props.initialDate || todayStr())
const calOpen = ref(false)
const copied = ref(false)
let copiedTimer: ReturnType<typeof setTimeout> | null = null

const showWord = ref(false)
const previewOpen = ref(false)
const previewMail = ref<MailData | null>(null)

const info = computed(() => resolveProjectInfo(props.project, props.projectNo, props.partNo))
const [rProject, rNo, rPart] = info.value

const hasWordForm = computed(() => props.labName === '材料实验室' || props.labName === '油品实验室')
const hasMeasureForm = computed(() => props.labName === '测量实验室')
const reqLength = computed(() => requirement.value.trim().length)

function projectArgs() {
  return { project: props.project ?? undefined, projectNo: props.projectNo ?? undefined, partNo: props.partNo ?? undefined }
}

function onDialogClose(): void {
  if (requirement.value.trim()) {
    doSave()
  } else {
    emit('close')
  }
}

function doSave(): void {
  emit('save', {
    labName: props.labName,
    requirement: requirement.value.trim(),
    date: date.value || todayStr(),
  })
}

async function copyContent(): Promise<void> {
  try {
    const content = await mailApi.mailContent(props.labName, projectArgs(), requirement.value.trim())
    await writeText(content)
    copied.value = true
    if (copiedTimer) clearTimeout(copiedTimer)
    copiedTimer = setTimeout(() => {
      copied.value = false
    }, 2000)
  } catch (e) {
    await ElMessageBox.alert(String(e), '复制失败', { type: 'error' })
  }
}

/** 左键"邮件"：组装默认邮件数据后调起 Outlook / 默认邮件程序。 */
async function exportOutlook(): Promise<void> {
  try {
    const mail = await mailApi.mailBuild(
      props.labName,
      projectArgs(),
      props.testName || '',
      requirement.value.trim(),
    )
    if (hasWordForm.value) {
      const [p, , part] = info.value
      let att = mail.attachment
      if (!att || !(await pathExists(att))) {
        const chosen = await open({
          title: '选择已编辑好的 Word 申请单',
          multiple: false,
          filters: [{ name: 'Word 文档', extensions: ['docx'] }],
        })
        if (!chosen || Array.isArray(chosen)) return
        att = chosen
        await mailApi.mailAttachmentSave(props.labName, p, part, att)
      }
      mail.attachment = att
    }
    await mailApi.mailOpen(mail)
  } catch (e) {
    const title = hasWordForm.value ? '无法添加附件' : '打开邮件失败'
    await ElMessageBox.alert(String(e), title, { type: 'error', confirmButtonText: '确定' })
  }
}

/** 右键"邮件"：打开可编辑的邮件预览。 */
async function openPreview(): Promise<void> {
  try {
    previewMail.value = await mailApi.mailBuild(
      props.labName,
      projectArgs(),
      props.testName || '',
      requirement.value.trim(),
    )
    previewOpen.value = true
  } catch (e) {
    await ElMessageBox.alert(String(e), '生成邮件失败', { type: 'error' })
  }
}

/** 填表：测量实验室 → 复制固定文本到剪贴板并打开 Excel 申请表。 */
async function openMeasurement(): Promise<void> {
  const content = `样品名称：${rProject} ${rPart}\n项目号：${rNo}\n检测项目及要求：${requirement.value.trim()}`
  try {
    await mailApi.measurementOpen(content)
  } catch (e) {
    const msg = String(e)
    const title = msg.startsWith('未找到测量实验室申请表') ? '申请表不存在' : '无法打开申请表'
    await ElMessageBox.alert(msg, title, { type: 'error', confirmButtonText: '确定' })
  }
}
</script>

<template>
  <el-dialog
    class="lab-dialog"
    width="700px"
    top="6vh"
    :model-value="true"
    :show-close="false"
    :close-on-click-modal="false"
    append-to-body
    @update:model-value="(v: boolean) => { if (!v) onDialogClose() }"
  >
    <template #header>
      <div class="ld-head">
        <span class="h-bar"></span>
        <span class="ld-title">送测申请</span>
        <span class="ld-lab-tag">{{ props.labName }}</span>
        <span class="ld-sp"></span>
        <button
          type="button"
          class="ld-close"
          title="保存并关闭（若已填写需求会自动保存）"
          data-testid="lab-close"
          @click="onDialogClose"
        >
          <svg width="13" height="13" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round">
            <path d="M2.8 2.8 11.2 11.2M11.2 2.8 2.8 11.2" />
          </svg>
        </button>
      </div>
    </template>

    <!-- 摘要条：项目 / 项目号 / 件号 / 可修改的送测日期 -->
    <div class="ld-strip" data-testid="lab-head">
      <span class="ld-st">
        <span class="k">项目</span>
        <b :title="rProject">{{ rProject }}</b>
      </span>
      <span class="vsep"></span>
      <span class="ld-st">
        <span class="k">项目号</span>
        <b class="mono" :title="rNo">{{ rNo }}</b>
      </span>
      <span class="vsep"></span>
      <span class="ld-st">
        <span class="k">件号</span>
        <b class="mono" :title="rPart">{{ rPart }}</b>
      </span>
      <span class="ld-sp"></span>
      <div class="date-anchor">
        <button
          type="button"
          class="ld-date-btn"
          :class="{ open: calOpen }"
          title="点击修改送测日期"
          data-testid="lab-date"
          @click="calOpen = !calOpen"
        >
          <svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.15" stroke-linecap="round">
            <rect x="1.6" y="2.4" width="8.8" height="8" rx="1.4" />
            <path d="M1.6 4.8h8.8M4 1.4v2M8 1.4v2" />
          </svg>
          <span class="k">送测日期</span>
          <b>{{ date }}</b>
          <svg class="chev" width="9" height="9" viewBox="0 0 10 10" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round">
            <path d="M2.4 3.8 5 6.4l2.6-2.6" />
          </svg>
        </button>
        <CalendarPopup
          v-if="calOpen"
          :model-value="date"
          @pick="(d: string) => { date = d; calOpen = false }"
          @close="calOpen = false"
        />
      </div>
    </div>

    <div class="ld-body">
      <div class="ld-card">
        <div class="ld-sec-head">
          <span class="ld-sec-title"><i></i>检测需求</span>
          <span class="ld-count">{{ reqLength }} 字</span>
        </div>
        <textarea
          v-model="requirement"
          class="ld-textarea"
          rows="7"
          placeholder="填写检测项目、条件与要求…"
          spellcheck="false"
          data-testid="lab-requirement"
          @keydown.ctrl.enter.prevent="doSave"
        ></textarea>
        <div class="ld-tip">
          <svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.15" stroke-linecap="round" stroke-linejoin="round">
            <circle cx="6" cy="6" r="4.7" />
            <path d="M6 5.4v2.7M6 3.6v.1" />
          </svg>
          <span>右键「邮件」可预览并编辑收件人 / 抄送 / 主题 / 正文；直接点 × 或按 Esc 时，若已填写需求会自动保存。Ctrl+Enter 保存。</span>
        </div>
      </div>
    </div>

    <template #footer>
      <div class="ld-foot">
        <div class="ld-actions">
          <button
            type="button"
            class="ld-btn mail"
            title="左键直接写邮件；右键先预览编辑"
            data-testid="lab-mail"
            @click="exportOutlook"
            @contextmenu.prevent="openPreview"
          >
            <svg width="13" height="13" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round">
              <rect x="1.8" y="3" width="10.4" height="8" rx="1.4" />
              <path d="m2.2 3.8 4.8 3.7 4.8-3.7" />
            </svg>
            邮件
          </button>
          <button
            v-if="hasWordForm"
            type="button"
            class="ld-btn form"
            title="填写 Word 申请单"
            data-testid="lab-word"
            @click="showWord = true"
          >
            <svg width="13" height="13" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round">
              <path d="M3.2 2.1h5.2l2.4 2.4v7.4H3.2z" />
              <path d="M5.2 6.4h3.6M5.2 8.6h3.6" />
            </svg>
            填表
          </button>
          <button
            v-if="hasMeasureForm"
            type="button"
            class="ld-btn form"
            title="复制申请文本并打开 Excel 申请表"
            data-testid="lab-measure"
            @click="openMeasurement"
          >
            <svg width="13" height="13" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round">
              <path d="M3.2 2.1h5.2l2.4 2.4v7.4H3.2z" />
              <path d="M5.2 6.4h3.6M5.2 8.6h3.6" />
            </svg>
            填表
          </button>
        </div>
        <span class="ld-sp"></span>
        <div class="ld-actions">
          <button
            type="button"
            class="ld-btn copy"
            :class="{ copied }"
            :title="copied ? '已复制到剪贴板' : '复制邮件正文到剪贴板'"
            data-testid="lab-copy"
            @click="copyContent"
          >
            <svg v-if="!copied" width="13" height="13" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round">
              <rect x="5" y="5" width="7" height="7" rx="1.2" />
              <path d="M9 5V3.2a1 1 0 0 0-1-1H3.2a1 1 0 0 0-1 1V9a1 1 0 0 0 1 1H5" />
            </svg>
            <svg v-else width="13" height="13" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
              <path d="m2.8 7.4 2.8 2.8 5.6-5.8" />
            </svg>
            {{ copied ? '已复制' : '复制' }}
          </button>
          <button type="button" class="ld-btn primary" data-testid="lab-save" @click="doSave">保存</button>
        </div>
      </div>
    </template>

    <WordRequestDialog
      v-if="showWord"
      :lab-name="props.labName"
      :project="rProject"
      :project-no="rNo"
      :part-no="rPart"
      :test-name="props.testName || ''"
      :requirement="requirement.trim()"
      @close="showWord = false"
    />
    <EmailPreviewDialog v-if="previewOpen && previewMail" :mail-data="previewMail" @close="previewOpen = false" />
  </el-dialog>
</template>

<style scoped>
:global(.lab-dialog) {
  --el-dialog-padding-primary: 0px;
  padding: 0;
  border-radius: 12px;
  overflow: hidden;
  background: #fff;
  max-width: calc(100vw - 32px);
  box-shadow: 0 18px 48px rgba(20, 24, 32, 0.22), 0 2px 10px rgba(20, 24, 32, 0.08);
}
:global(.lab-dialog .el-dialog__header) {
  padding: 0;
  margin: 0;
}
:global(.lab-dialog .el-dialog__body) {
  padding: 0;
}
:global(.lab-dialog .el-dialog__footer) {
  padding: 0;
}

/* ---------- 头部 ---------- */
.ld-head {
  height: 52px;
  display: flex;
  align-items: center;
  gap: 9px;
  padding: 0 14px 0 16px;
  background: var(--color-titlebar-bg);
  border-bottom: 1px solid var(--color-border-subtle);
  user-select: none;
}
.ld-head .h-bar {
  width: 3px;
  height: 16px;
  border-radius: 999px;
  background: var(--color-accent);
  flex: none;
}
.ld-title {
  font-size: 15px;
  font-weight: 700;
  color: var(--color-text);
  letter-spacing: 0.2px;
}
.ld-lab-tag {
  display: inline-flex;
  align-items: center;
  height: 21px;
  padding: 0 9px;
  border-radius: 999px;
  background: var(--color-accent-soft-subtle);
  border: 1px solid var(--color-accent-border);
  color: var(--color-accent-deep);
  font-size: 11px;
  font-weight: 600;
  white-space: nowrap;
}
.ld-sp {
  flex: 1 1 auto;
  min-width: 0;
}
.ld-close {
  flex: none;
  width: 28px;
  height: 28px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border: none;
  border-radius: 8px;
  background: transparent;
  color: var(--color-text-muted);
  cursor: pointer;
  transition: background-color 0.12s ease, color 0.12s ease;
}
.ld-close:hover {
  background: var(--color-surface-muted);
  color: var(--color-text);
}

/* ---------- 摘要条 ---------- */
.ld-strip {
  height: 40px;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 0 14px;
  background: #fff;
  border-bottom: 1px solid var(--color-border-subtle);
  white-space: nowrap;
  min-width: 0;
}
.ld-st {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  min-width: 0;
  max-width: 220px;
  font-size: 11px;
  color: var(--color-text-muted);
}
.ld-st .k {
  flex: none;
  color: var(--color-text-faint);
}
.ld-st b {
  min-width: 0;
  font-weight: 700;
  color: var(--color-text);
  overflow: hidden;
  text-overflow: ellipsis;
}
.ld-st b.mono {
  font-family: var(--font-mono);
  font-size: 11px;
  font-weight: 600;
  color: var(--color-text-secondary);
}
.vsep {
  flex: none;
  width: 1px;
  height: 13px;
  background: var(--color-border-light);
}
.date-anchor {
  position: relative;
  flex: none;
}
.ld-date-btn {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 26px;
  padding: 0 8px;
  border: 1px solid var(--color-accent-border);
  border-radius: 7px;
  background: var(--color-accent-soft-subtle);
  color: var(--color-accent-deep);
  font-family: inherit;
  font-size: 11px;
  white-space: nowrap;
  cursor: pointer;
  transition: background-color 0.12s ease, border-color 0.12s ease;
}
.ld-date-btn .k {
  font-size: 10px;
  font-weight: 500;
  opacity: 0.75;
}
.ld-date-btn b {
  font-size: 11.5px;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
}
.ld-date-btn svg {
  flex: none;
}
.ld-date-btn .chev {
  transition: transform 0.15s ease;
}
.ld-date-btn:hover,
.ld-date-btn.open {
  background: var(--color-accent-soft);
  border-color: #b6c7ec;
}
.ld-date-btn.open .chev {
  transform: rotate(180deg);
}
.date-anchor :deep(.cal-pop) {
  top: calc(100% + 6px);
  right: 0;
}

/* ---------- 主体：需求卡片 ---------- */
.ld-body {
  padding: 10px 12px 12px;
  background: #f3f5f8;
}
.ld-card {
  background: #fff;
  border: 1px solid var(--color-border-subtle);
  border-radius: 10px;
  box-shadow: var(--shadow-sm);
  padding: 11px 13px 12px;
}
.ld-sec-head {
  display: flex;
  align-items: center;
  gap: 7px;
  margin-bottom: 8px;
}
.ld-sec-title {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 12.5px;
  font-weight: 700;
  color: var(--color-text);
}
.ld-sec-title i {
  width: 3px;
  height: 13px;
  border-radius: 999px;
  background: var(--color-accent);
  flex: none;
}
.ld-count {
  margin-left: auto;
  font-size: 10.5px;
  color: var(--color-text-faint);
  font-variant-numeric: tabular-nums;
}
.ld-textarea {
  display: block;
  width: 100%;
  box-sizing: border-box;
  min-height: 156px;
  padding: 10px 11px;
  border: 1px solid var(--color-border-light);
  border-radius: 8px;
  background: #fff;
  color: var(--color-text);
  font-family: inherit;
  font-size: 13px;
  line-height: 1.65;
  resize: vertical;
  outline: none;
  transition: border-color 0.15s ease, box-shadow 0.15s ease;
}
.ld-textarea::placeholder {
  color: var(--color-text-placeholder);
}
.ld-textarea:hover {
  border-color: var(--color-border-strong);
}
.ld-textarea:focus {
  border-color: var(--color-accent);
  box-shadow: 0 0 0 3px rgba(74, 105, 189, 0.12);
}
.ld-tip {
  display: flex;
  align-items: flex-start;
  gap: 5px;
  margin-top: 8px;
  padding-top: 8px;
  border-top: 1px dashed var(--color-border-lighter);
  font-size: 11px;
  line-height: 1.5;
  color: var(--color-text-faint);
}
.ld-tip svg {
  flex: none;
  margin-top: 1px;
  color: var(--color-sidebar-mark);
}

/* ---------- 底部操作条 ---------- */
.ld-foot {
  height: 58px;
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 0 14px;
  background: #fff;
  border-top: 1px solid var(--color-border-subtle);
}
.ld-actions {
  display: flex;
  align-items: center;
  gap: 7px;
}
.ld-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 5px;
  height: 30px;
  padding: 0 12px;
  border: 1px solid var(--color-border-light);
  border-radius: 8px;
  background: #fff;
  color: var(--color-text-secondary);
  font-family: inherit;
  font-size: 12.5px;
  font-weight: 500;
  white-space: nowrap;
  cursor: pointer;
  box-shadow: 0 1px 2px rgba(20, 24, 32, 0.03);
  transition: background-color 0.12s ease, border-color 0.12s ease, color 0.12s ease, transform 0.06s ease;
}
.ld-btn svg {
  flex: none;
}
.ld-btn:hover {
  background: var(--color-surface-muted);
  border-color: var(--color-border);
}
.ld-btn:active {
  transform: translateY(1px);
}
.ld-btn.mail {
  background: #fff7e8;
  border-color: #f3e3c2;
  color: #9a6700;
  font-weight: 600;
}
.ld-btn.mail:hover {
  background: #fdf1da;
  border-color: #ecd6a8;
}
.ld-btn.form {
  background: #f1f0fb;
  border-color: #ddd9f5;
  color: #5b4bb7;
  font-weight: 600;
}
.ld-btn.form:hover {
  background: #eae8f7;
  border-color: #cfc9ee;
}
.ld-btn.copied {
  background: var(--color-success-soft);
  border-color: #bfe3cf;
  color: var(--color-success);
  font-weight: 600;
}
.ld-btn.primary {
  padding: 0 18px;
  background: var(--color-accent);
  border-color: var(--color-accent);
  color: #fff;
  font-weight: 600;
  box-shadow: 0 1px 3px rgba(74, 105, 189, 0.28);
}
.ld-btn.primary:hover {
  background: var(--color-accent-deep);
  border-color: var(--color-accent-deep);
}
</style>