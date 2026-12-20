<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, reactive, ref } from 'vue'
import { ElMessageBox } from 'element-plus'
import { readImage } from '@tauri-apps/plugin-clipboard-manager'
import { writeText } from '@tauri-apps/plugin-clipboard-manager'
import { open } from '@tauri-apps/plugin-dialog'
import type { ImageAction, LabRecord, RecordItem } from '../api/types'
import * as recApi from '../api/records'
import * as sysApi from '../api/system'
import * as mailApi from '../api/mail'
import { getBootstrap } from '../stores/bootstrap'
import {
  CATEGORY_DONE,
  DEFAULT_PROJECTS,
  LAB_RESULT_LABS,
  OTHER,
  cloneRecord,
  effectiveTestName,
  replyContentOf,
} from '../ui/format'
import { todayStr } from '../ui/date'
import CalendarPopup from './CalendarPopup.vue'
import FailureImageBox from './FailureImageBox.vue'
import LabDialog from './LabDialog.vue'
import LabResultDialog from './LabResultDialog.vue'
import EditLabCard from './EditLabCard.vue'

/**
 * 编辑记录弹窗（对应原版 EditDialog）：
 * 左列：项目/样品类型/项目号/件号/测试名称/日期/状态 + 进度 + 失效说明 + 失效图片；
 * 右列：送测记录卡片（完成勾选 + 结果弹窗 + 日期/送测日期 + 结果标签 + 编辑/删除 + 描述/邮件按钮）。
 * 点 × 等同保存；取消不保存。
 */
const props = withDefaults(
  defineProps<{
    record: RecordItem
    /** .msg 选择默认目录（不传则取 bootstrap.msgDir） */
    msgDir?: string
  }>(),
  { msgDir: '' },
)

const emit = defineEmits<{
  (e: 'saved', record: RecordItem): void
  (e: 'silent-saved'): void
  (e: 'close'): void
}>()

const r0 = props.record
const today = todayStr()

const baseTestNames = ['3in1耐久', '整车耐久', '单减速箱耐久', '静扭', 'HCF', 'LCF', '其他']
const testNames = ref<string[]>([...baseTestNames])
const resultLabs = ref<string[]>([...LAB_RESULT_LABS])
const labNames = ref<string[]>(['材料实验室', '测量实验室', '线切割', '轴承实验室', '油品实验室'])
const projects = ref<string[]>([...DEFAULT_PROJECTS, OTHER])
const msgDir = ref(props.msgDir)

// ---------- 左列表单 ----------
const vars = reactive({
  project: r0.project,
  sample_type: r0.sample_type || '内部',
  project_no: r0.project_no,
  part_no: r0.part_no,
  test_name: r0.test_name || '其他',
  date: r0.date,
  status: r0.status || '未失效',
  photo: !!r0.photo,
  send: !!r0.send,
  report: !!r0.report,
})
const customTest = ref('')
const reportDate = ref(r0.report_date || today)
const failNote = ref(r0.failure_note || '')
const failImgSrc = ref<string | null>(null)
const failImgAction = ref<ImageAction>({ mode: 'keep' })
const fullViewer = ref(false)

const showFailure = computed(() => vars.status === '失效')
const showCustomTest = computed(() => vars.test_name === OTHER)

const projectOptions = computed(() => {
  const list = [...projects.value]
  const cur = r0.project
  if (cur && !list.includes(cur)) {
    const idx = list.indexOf(OTHER)
    if (idx >= 0) list.splice(idx, 0, cur)
    else list.push(cur)
  }
  return list
})
const testOptions = computed(() => {
  const list = [...testNames.value]
  const cur = r0.test_name
  if (cur && !list.includes(cur)) list.push(cur)
  return list
})

const calKey = ref<string | null>(null)
function toggleCal(key: string): void {
  calKey.value = calKey.value === key ? null : key
}
function pickDate(key: string, d: string): void {
  if (key === 'main') vars.date = d
  else if (key === 'report') reportDate.value = d
  else if (key.startsWith('lab-')) {
    const i = Number(key.slice(4))
    if (labs.value[i]) labs.value[i].done_date = d
  }
  calKey.value = null
}

// ---------- 右列送测记录 ----------
const labs = ref<LabRecord[]>(cloneRecord(r0.lab_records || []))
const msgExists = ref<Record<number, boolean>>({})

async function refreshMsgExists(): Promise<void> {
  const map: Record<number, boolean> = {}
  for (let i = 0; i < labs.value.length; i++) {
    const p = (labs.value[i].msg_path || '').trim()
    map[i] = p ? await sysApi.pathExists(p).catch(() => false) : false
  }
  msgExists.value = map
}

const labCtx = ref<{ x: number; y: number; index: number } | null>(null)
const mailCtx = ref<{ x: number; y: number; index: number } | null>(null)

function closeMenus(): void {
  labCtx.value = null
  mailCtx.value = null
}
function onDocDown(): void {
  closeMenus()
}
document.addEventListener('mousedown', onDocDown)

function openLabCtx(e: MouseEvent, index: number): void {
  labCtx.value = { x: e.clientX, y: e.clientY, index }
  mailCtx.value = null
}
function openMailCtx(e: MouseEvent, index: number): void {
  mailCtx.value = { x: e.clientX, y: e.clientY, index }
  labCtx.value = null
}
function ctxEditLab(): void {
  const i = labCtx.value?.index
  closeMenus()
  if (i !== undefined) openEditLab(i)
}
function ctxDeleteLab(): void {
  const i = labCtx.value?.index
  closeMenus()
  if (i !== undefined) deleteLab(i)
}

// ---------- 初始化 ----------
onMounted(async () => {
  window.addEventListener('keydown', onPasteKey)
  try {
    const b = await getBootstrap()
    testNames.value = b.testNames
    resultLabs.value = b.resultLabs
    labNames.value = b.labNames
    if (!props.msgDir) msgDir.value = b.msgDir
  } catch {
    // 使用内置默认值
  }
  try {
    const s = await sysApi.snapshot()
    projects.value = s.projects
  } catch {
    // ignore
  }
  try {
    const img = await recApi.failureImageGet(r0)
    if (img) failImgSrc.value = img
  } catch {
    // ignore
  }
  await refreshMsgExists()
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onPasteKey)
  document.removeEventListener('mousedown', onDocDown)
})

// ---------- 失效图片 ----------
function onPasteKey(e: KeyboardEvent): void {
  if (!(e.ctrlKey && e.key.toLowerCase() === 'v')) return
  const t = e.target as HTMLElement | null
  if (t && (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA')) return
  if (!showFailure.value) return
  e.preventDefault()
  void pasteFailImg()
}

function rgbaToPngDataUrl(bytes: Uint8Array, width: number, height: number): string {
  const src = document.createElement('canvas')
  src.width = width
  src.height = height
  const sctx = src.getContext('2d')!
  const imgData = sctx.createImageData(width, height)
  imgData.data.set(bytes.subarray(0, width * height * 4))
  sctx.putImageData(imgData, 0, 0)
  // 限制最长边 ≤ 640（与原版 thumbnail((640,640)) 一致，后端还会转 JPEG q70）
  const scale = Math.min(1, 640 / Math.max(width, height))
  const cw = Math.max(1, Math.round(width * scale))
  const ch = Math.max(1, Math.round(height * scale))
  const dst = document.createElement('canvas')
  dst.width = cw
  dst.height = ch
  const dctx = dst.getContext('2d')!
  dctx.drawImage(src, 0, 0, cw, ch)
  return dst.toDataURL('image/png')
}

async function pasteFailImg(): Promise<void> {
  try {
    const img = await readImage()
    const rgba = await img.rgba()
    const size = await img.size()
    const bytes = rgba instanceof Uint8Array ? rgba : new Uint8Array((rgba as unknown as { data?: ArrayLike<number> }).data ?? (rgba as unknown as ArrayLike<number>))
    const dataUrl = rgbaToPngDataUrl(bytes, size.width, size.height)
    failImgSrc.value = dataUrl
    failImgAction.value = { mode: 'set', dataBase64: dataUrl }
  } catch {
    await ElMessageBox.alert('剪贴板里没有图片。请先截图（Win+Shift+S）再粘贴。', '粘贴图片', {
      confirmButtonText: '确定',
    })
  }
}

function clearFailImg(): void {
  if (!failImgSrc.value) return
  failImgSrc.value = null
  failImgAction.value = { mode: 'clear' }
}

function viewFailImg(): void {
  if (failImgSrc.value) fullViewer.value = true
}

// ---------- 送测记录：结果弹窗 ----------
const resultDialog = ref<{
  index: number
  labName: string
  initialResult: string | null
  initialProblem: string
  cancelUnchecks: boolean
} | null>(null)

function openResultDialog(index: number, cancelUnchecks: boolean): void {
  const lab = labs.value[index]
  if (!lab) return
  resultDialog.value = {
    index,
    labName: lab.lab_name,
    initialResult: lab.result ?? null,
    initialProblem: lab.problem || '',
    cancelUnchecks,
  }
}

function onResultOk(result: 'normal' | 'abnormal', problem: string): void {
  const dlg = resultDialog.value
  resultDialog.value = null
  if (!dlg) return
  const lab = labs.value[dlg.index]
  if (!lab) return
  lab.result = result
  lab.problem = problem
}

function onResultCancel(): void {
  const dlg = resultDialog.value
  resultDialog.value = null
  if (dlg && dlg.cancelUnchecks) {
    const lab = labs.value[dlg.index]
    if (lab) lab.done = false
  }
}

function toggleDone(index: number, checked: boolean): void {
  const lab = labs.value[index]
  if (!lab) return
  if (checked) {
    lab.done = true
    lab.done_date = todayStr()
    if (resultLabs.value.includes(lab.lab_name)) {
      openResultDialog(index, true)
    }
  } else {
    lab.done = false
  }
}

function editLabResult(index: number): void {
  const lab = labs.value[index]
  if (!lab || !lab.done || !resultLabs.value.includes(lab.lab_name)) return
  openResultDialog(index, false)
}

// ---------- 送测记录：增删改 ----------
const labDialog = ref<{
  mode: 'add' | 'edit'
  index?: number
  labName: string
  initialReq: string
  initialDate: string
} | null>(null)

async function openAddLab(labName: string): Promise<void> {
  let initialReq = ''
  let initialDate = ''
  for (let i = labs.value.length - 1; i >= 0; i--) {
    if (labs.value[i].lab_name === labName) {
      initialReq = labs.value[i].requirement || ''
      initialDate = labs.value[i].date || ''
      break
    }
  }
  labDialog.value = { mode: 'add', labName, initialReq, initialDate }
}

async function addLabOther(): Promise<void> {
  try {
    const { value } = await ElMessageBox.prompt('请输入实验室名称：', '其他实验室', {
      confirmButtonText: '确定',
      cancelButtonText: '取消',
    })
    const name = (value || '').trim()
    if (name) await openAddLab(name)
  } catch {
    // 取消
  }
}

function openEditLab(index: number): void {
  const lab = labs.value[index]
  if (!lab) return
  labDialog.value = {
    mode: 'edit',
    index,
    labName: lab.lab_name,
    initialReq: lab.requirement || '',
    initialDate: lab.date || '',
  }
}

function deleteLab(index: number): void {
  if (index >= 0 && index < labs.value.length) labs.value.splice(index, 1)
}

function onLabSave(payload: { labName: string; requirement: string; date: string }): void {
  const dlg = labDialog.value
  labDialog.value = null
  if (!dlg) return
  const time = todayStr()
  if (dlg.mode === 'add') {
    labs.value.push({
      lab_name: payload.labName,
      requirement: payload.requirement,
      date: payload.date || time,
      time,
    })
  } else if (dlg.index !== undefined) {
    const old = labs.value[dlg.index]
    if (!old) return
    labs.value[dlg.index] = {
      ...old,
      lab_name: payload.labName,
      requirement: payload.requirement,
      date: payload.date || time,
      time,
      done: !!old.done,
      done_date: old.done_date ?? null,
      retrieved: old.retrieved ?? false,
      result: old.result ?? null,
      problem: old.problem || '',
      msg_path: old.msg_path || '',
    }
  }
  void refreshMsgExists()
}

/** 构造待保存的完整记录（保留 id 与扩展字段）。 */
function buildRecord(): RecordItem {
  const out: RecordItem = {
    ...cloneRecord(r0),
    project: vars.project.trim(),
    sample_type: vars.sample_type.trim(),
    project_no: vars.project_no.trim(),
    part_no: vars.part_no.trim(),
    test_name: effectiveTestName(vars.test_name, customTest.value),
    date: vars.date.trim(),
    status: vars.status.trim(),
    failure_note: failNote.value.trim() || null,
    photo: vars.photo,
    send: vars.send,
    report: vars.report,
    report_date: vars.report ? reportDate.value || null : null,
    lab_records: cloneRecord(labs.value),
  }
  return out
}

/** 静默保存（选择/清除关联邮件时用，不关闭弹窗）。 */
async function silentSave(): Promise<void> {
  try {
    await recApi.recordSave(buildRecord(), { mode: 'keep' })
    emit('silent-saved')
  } catch (e) {
    await ElMessageBox.alert(String(e), '保存失败', { type: 'error' })
  }
}

let saving = false
async function onSaveFull(): Promise<void> {
  if (saving) return
  saving = true
  try {
    const saved = await recApi.recordSave(buildRecord(), failImgAction.value)
    emit('saved', saved)
  } catch (e) {
    await ElMessageBox.alert(String(e), '保存失败', { type: 'error' })
  } finally {
    saving = false
  }
}

// ---------- 邮件关联 ----------
async function chooseLabMsg(index: number): Promise<string | null> {
  const lab = labs.value[index]
  if (!lab) return null
  const chosen = await open({
    title: '选择对应送测邮件 (.msg)',
    defaultPath: msgDir.value || undefined,
    multiple: false,
    filters: [
      { name: 'Outlook 邮件', extensions: ['msg'] },
      { name: '所有文件', extensions: ['*'] },
    ],
  })
  if (!chosen || Array.isArray(chosen)) return null
  lab.msg_path = chosen
  await silentSave()
  await refreshMsgExists()
  return chosen
}

async function clearLabMsg(index: number): Promise<void> {
  const lab = labs.value[index]
  if (!lab) return
  delete lab.msg_path
  await silentSave()
  await refreshMsgExists()
}

async function openLabReply(index: number): Promise<void> {
  const lab = labs.value[index]
  if (!lab) return
  let msgPath = (lab.msg_path || '').trim()
  const ok = msgPath ? await sysApi.pathExists(msgPath).catch(() => false) : false
  if (!ok) {
    const chosen = await chooseLabMsg(index)
    if (!chosen) return
    msgPath = chosen
  }
  const content = replyContentOf(lab)
  try {
    await mailApi.msgReplyOpen(msgPath, content)
  } catch {
    // 回退：剪贴板 + 默认程序打开 .msg + 提示
    try {
      await writeText(content)
      await sysApi.openPath(msgPath)
      await ElMessageBox.alert(
        '已打开邮件文件。\n回复内容已自动复制到剪贴板，可直接在邮件中粘贴回复：\n\n' + content,
        '提示',
        { confirmButtonText: '确定' },
      )
    } catch (e2) {
      await ElMessageBox.alert('无法打开邮件：\n' + String(e2), '打开邮件失败', {
        type: 'error',
      })
    }
  }
}

// ---------- 右键邮件菜单动作 ----------
function ctxReselectMsg(): void {
  const i = mailCtx.value?.index
  closeMenus()
  if (i !== undefined) void chooseLabMsg(i)
}
function ctxClearMsg(): void {
  const i = mailCtx.value?.index
  closeMenus()
  if (i !== undefined) void clearLabMsg(i)
}

// ---------- QTest ----------
async function openQtest(): Promise<void> {
  try {
    await mailApi.qtestOpen(
      vars.project.trim(),
      effectiveTestName(vars.test_name, customTest.value),
      vars.part_no.trim(),
      vars.date.trim() || todayStr(),
    )
  } catch (e) {
    const msg = String(e)
    await ElMessageBox.alert(msg, msg.startsWith('未找到 QTest') ? 'QTest 不存在' : '无法打开 QTest', {
      type: 'error',
    })
  }
}

// ---------- 弹窗关闭（X / Esc 等同保存） ----------
function onDialogClose(): void {
  void onSaveFull()
}
function onCancel(): void {
  emit('close')
}

const doneCount = computed(() => labs.value.filter((l) => l.done).length)
void CATEGORY_DONE

// ---------- 右列分组（方案 B：待完成 / 已完成） ----------
const labGroups = computed(() => {
  const pending: { lab: LabRecord; idx: number }[] = []
  const done: { lab: LabRecord; idx: number }[] = []
  labs.value.forEach((lab, idx) => {
    if (lab.done) done.push({ lab, idx })
    else pending.push({ lab, idx })
  })
  return [
    { key: 'pending', title: '待完成', items: pending },
    { key: 'done', title: '已完成', items: done },
  ]
})

function toggleLabCal(idx: number): void {
  toggleCal('lab-' + idx)
}
function pickLabDate(idx: number, d: string): void {
  pickDate('lab-' + idx, d)
}
</script>

<template>
  <el-dialog
    class="edit-dialog"
    width="1080px"
    top="4vh"
    :model-value="true"
    :show-close="false"
    :close-on-click-modal="false"
    append-to-body
    @update:model-value="(v: boolean) => { if (!v) onDialogClose() }"
  >
    <template #header>
      <div class="ed-head">
        <span class="h-bar"></span>
        <span class="ed-title">编辑记录</span>
        <button type="button" class="ed-close" title="保存并关闭" data-testid="edit-close" @click="onDialogClose">✕</button>
      </div>
    </template>

    <!-- 常驻摘要条：跟着表单实时更新 -->
    <div class="eb-strip">
      <span class="eb-st">项目 <b>{{ vars.project || '—' }}</b></span>
      <span class="vsep"></span>
      <span class="eb-st">件号 <b>{{ vars.part_no || '—' }}</b></span>
      <span class="vsep"></span>
      <span class="eb-st">项目号 <b>{{ vars.project_no || '—' }}</b></span>
      <span class="vsep"></span>
      <span class="eb-st">日期 <b>{{ vars.date || '—' }}</b></span>
      <span class="vsep"></span>
      <span class="eb-st">状态 <span class="c-tag" :class="showFailure ? 'danger' : 'success'">{{ vars.status }}</span></span>
      <span class="vsep"></span>
      <span class="eb-st eb-prog-tags">
        进度
        <span class="c-tag" :class="{ accent: vars.photo }">拍照{{ vars.photo ? ' ✓' : '' }}</span>
        <span class="c-tag" :class="{ accent: vars.send }">送测{{ vars.send ? ' ✓' : '' }}</span>
        <span class="c-tag" :class="{ accent: vars.report }">报告{{ vars.report ? ' ✓' : '' }}</span>
      </span>
      <span class="ed-sp"></span>
      <span class="ed-count">送测 {{ doneCount }} / {{ labs.length }} 已完成</span>
    </div>

    <div class="eb-body">
      <!-- 左侧：网格表单 + 进度 + 失效态 -->
      <aside class="eb-left">
        <div class="eb-grid">
          <div class="eb-f">
            <label>项目</label>
            <el-select v-model="vars.project" filterable style="width: 100%">
              <el-option v-for="p in projectOptions" :key="p" :label="p" :value="p" />
            </el-select>
          </div>
          <div class="eb-f">
            <label>样品类型</label>
            <el-select v-model="vars.sample_type" style="width: 100%">
              <el-option v-for="t in ['客户返回件', 'VAVE', '内部']" :key="t" :label="t" :value="t" />
            </el-select>
          </div>
          <div class="eb-f full">
            <label>项目号</label>
            <input v-model="vars.project_no" class="rec-input" data-testid="edit-project-no" />
          </div>
          <div class="eb-f full">
            <label>件号</label>
            <input v-model="vars.part_no" class="rec-input" data-testid="edit-part-no" />
          </div>
          <div class="eb-f full">
            <label>测试名称</label>
            <el-select v-model="vars.test_name" style="width: 100%">
              <el-option v-for="t in testOptions" :key="t" :label="t" :value="t" />
            </el-select>
            <input
              v-if="showCustomTest"
              v-model="customTest"
              class="rec-input eb-custom"
              placeholder="请输入自定义测试名称"
            />
          </div>
          <div class="eb-f">
            <label>日期</label>
            <span class="date-anchor eb-wide">
              <button type="button" class="date-pick eb-date-btn" @click="toggleCal('main')">
                {{ vars.date || '选择日期' }}
              </button>
              <CalendarPopup
                v-if="calKey === 'main'"
                :model-value="vars.date"
                @pick="(d: string) => pickDate('main', d)"
                @close="calKey = null"
              />
            </span>
          </div>
          <div class="eb-f">
            <label>状态</label>
            <div class="seg eb-seg">
              <button
                type="button"
                :class="{ on: vars.status === '未失效' }"
                data-testid="edit-status-active"
                @click="vars.status = '未失效'"
              >
                未失效
              </button>
              <button
                type="button"
                :class="{ on: vars.status === '失效', bad: vars.status === '失效' }"
                data-testid="edit-status-failed"
                @click="vars.status = '失效'"
              >
                失效
              </button>
            </div>
          </div>
        </div>

        <div class="eb-prog">
          <label>进度</label>
          <div class="mc-inline">
            <label class="c-check" :class="{ on: vars.photo }">
              <input v-model="vars.photo" type="checkbox" /><i class="c-box"></i>拍照
            </label>
            <label class="c-check" :class="{ on: vars.send }">
              <input v-model="vars.send" type="checkbox" /><i class="c-box"></i>送测
            </label>
            <span class="report-wrap" title="右键打开 QTest" @contextmenu.prevent.stop="openQtest">
              <label class="c-check" :class="{ on: vars.report }">
                <input v-model="vars.report" type="checkbox" /><i class="c-box"></i>报告
              </label>
            </span>
            <span v-if="vars.report" class="date-anchor">
              <button type="button" class="report-date" @click="toggleCal('report')">
                {{ reportDate }}
              </button>
              <CalendarPopup
                v-if="calKey === 'report'"
                :model-value="reportDate"
                @pick="(d: string) => pickDate('report', d)"
                @close="calKey = null"
              />
            </span>
          </div>
        </div>

        <div v-if="showFailure" class="eb-fail">
          <label>失效说明</label>
          <textarea v-model="failNote" class="eb-note-input" rows="3" data-testid="edit-fail-note"></textarea>
          <label style="margin-top: 6px">失效图片</label>
          <FailureImageBox
            :src="failImgSrc"
            @paste="pasteFailImg"
            @clear="clearFailImg"
            @view="viewFailImg"
          />
          <div class="eb-img-btns">
            <button type="button" class="c-btn sm soft" data-testid="paste-img" @click="pasteFailImg">粘贴截图</button>
            <button type="button" class="c-btn sm" data-testid="clear-img" @click="clearFailImg">删除图片</button>
            <span>滚轮缩放 · 双击放大</span>
          </div>
        </div>
        <div v-else class="eb-hint">右键「报告」可打开 QTest；状态切换为「失效」后可填写失效说明与图片。</div>
      </aside>

      <!-- 右侧：送测记录（待完成 / 已完成分组） -->
      <section class="eb-right">
        <div class="eb-right-head">
          <span class="eb-sec-title"><span class="h-bar"></span>送测记录</span>
          <span class="ed-count">{{ doneCount }} / {{ labs.length }} 已完成</span>
          <span class="ed-sp"></span>
          <span class="eb-right-hint">点实验室名称添加 · 右键卡片编辑 / 删除</span>
        </div>
        <div class="eb-addrow">
          <button
            v-for="ln in labNames"
            :key="ln"
            type="button"
            class="eb-add"
            :data-testid="'add-lab-' + ln"
            @click="openAddLab(ln)"
          >
            {{ ln }}
          </button>
          <button type="button" class="eb-add other" data-testid="add-lab-other" @click="addLabOther">＋ 其他</button>
        </div>
        <div class="eb-cards">
          <div v-if="labs.length === 0" class="eb-empty">暂无送测记录，点击上方实验室名称添加</div>
          <template v-for="group in labGroups" :key="group.key">
            <template v-if="group.items.length">
              <div class="eb-sec" :class="group.key">
                <i class="sdot"></i>{{ group.title }} · {{ group.items.length }}
              </div>
              <EditLabCard
                v-for="it in group.items"
                :key="it.idx"
                :lab="it.lab"
                :idx="it.idx"
                :today="today"
                :cal-open="calKey === 'lab-' + it.idx"
                :msg-exists="!!msgExists[it.idx]"
                :can-result="resultLabs.includes(it.lab.lab_name)"
                @toggle-done="toggleDone"
                @toggle-cal="toggleLabCal"
                @pick-date="pickLabDate"
                @close-cal="calKey = null"
                @edit-result="editLabResult"
                @edit="openEditLab"
                @remove="deleteLab"
                @reply="openLabReply"
                @lab-ctx="openLabCtx"
                @mail-ctx="openMailCtx"
              />
            </template>
          </template>
        </div>
      </section>
    </div>

    <template #footer>
      <div class="ed-foot">
        <span class="ed-hint">点击 × 等同保存；取消不保存</span>
        <div class="ed-actions">
          <button type="button" class="c-btn" data-testid="edit-cancel" @click="onCancel">取消</button>
          <button type="button" class="c-btn primary" data-testid="edit-save" @click="onSaveFull">保存</button>
        </div>
      </div>
    </template>

    <!-- 送测结果弹窗 -->
    <LabResultDialog
      v-if="resultDialog"
      :key="resultDialog.index + '-' + (resultDialog.initialResult || 'none') + '-' + resultDialog.cancelUnchecks"
      :lab-name="resultDialog.labName"
      :initial-result="resultDialog.initialResult"
      :initial-problem="resultDialog.initialProblem"
      @ok="onResultOk"
      @cancel="onResultCancel"
    />

    <!-- 送测申请弹窗（新增/编辑送测） -->
    <LabDialog
      v-if="labDialog"
      :lab-name="labDialog.labName"
      :project="vars.project.trim()"
      :project-no="vars.project_no.trim()"
      :part-no="vars.part_no.trim()"
      :test-name="effectiveTestName(vars.test_name, customTest)"
      :initial-req="labDialog.initialReq"
      :initial-date="labDialog.initialDate"
      @save="onLabSave"
      @close="labDialog = null"
    />

    <!-- 右键：送测卡片菜单 -->
    <div
      v-if="labCtx"
      class="ctx-menu"
      :style="{ left: labCtx.x + 'px', top: labCtx.y + 'px' }"
      @mousedown.stop
    >
      <div class="ctx-item" @click="ctxEditLab">编辑</div>
      <div class="ctx-item danger" @click="ctxDeleteLab">删除</div>
    </div>

    <!-- 右键：邮件按钮菜单 -->
    <div
      v-if="mailCtx"
      class="ctx-menu"
      :style="{ left: mailCtx.x + 'px', top: mailCtx.y + 'px' }"
      @mousedown.stop
    >
      <div class="ctx-item" data-testid="msg-reselect" @click="ctxReselectMsg">重新选择关联邮件 (.msg)</div>
      <div class="ctx-item" data-testid="msg-clear" @click="ctxClearMsg">清除关联邮件</div>
    </div>

    <!-- 放大查看失效图片 -->
    <Teleport to="body">
      <div v-if="fullViewer && failImgSrc" class="img-full-overlay" @click="fullViewer = false">
        <img :src="failImgSrc" alt="失效图片放大" />
      </div>
    </Teleport>
  </el-dialog>
</template>

<style scoped src="../styles/edit-dialog.css"></style>
