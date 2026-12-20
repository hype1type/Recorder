<script setup lang="ts">
/**
 * 主窗口（方案 B：横向录入条 + 双栏清单，CarRe 配色）。
 *
 * 结构：自绘标题栏 → 顶部白色录入卡（第 1 行基础字段，第 2 行日期 / 状态 / 进度 + 提交）
 * → 下方两栏清单（左「进行中」可拖到右栏，右「已完成」带时间范围快捷入口）。
 * 所有业务都走 store 与 api/*，本文件只做布局与交互绑定。
 */
import { computed, onBeforeUnmount, onMounted, reactive, ref } from 'vue'
import { ElMessageBox } from 'element-plus'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { open } from '@tauri-apps/plugin-dialog'
import type { FormInput, OcrResultPayload, RecordItem } from './api/types'
import * as sysApi from './api/system'
import * as recApi from './api/records'
import * as snipperApi from './api/snipper'
import { useAppStore } from './stores/app'
import {
  DEFAULT_PROJECTS,
  OTHER,
  STATUS_ACTIVE,
  STATUS_FAILED,
  SUMMARY_RANGES,
  basenameOf,
  effectiveTestName,
  formIsFilled,
  groupRecordsByProject,
  isProgressComplete,
  pendingLabsOf,
  progressText,
} from './ui/format'
import { PAGE_TITLES, type AppPage } from './ui/nav'
import { addDaysStr, todayStr } from './ui/date'
import CalendarPopup from './components/CalendarPopup.vue'
import TitleBar from './components/TitleBar.vue'
import AppSidebar from './components/AppSidebar.vue'
import RecordRow from './components/RecordRow.vue'
import EditRecordDialog from './components/EditRecordDialog.vue'
import FailureDialog from './components/FailureDialog.vue'
import LabDialog from './components/LabDialog.vue'
import PendingPage from './pages/PendingPage.vue'
import SummaryPage from './pages/SummaryPage.vue'

const store = useAppStore()

const today = todayStr()
const f = reactive({
  project: '',
  customProject: '',
  sampleType: '内部',
  testName: '',
  customTestName: '',
  projectNo: '',
  partNo: '',
  status: STATUS_ACTIVE,
  photo: false,
  send: false,
  report: false,
  reportDate: today,
  date: today,
})

const collapsed = ref(false)
const hint = ref('')
let hintTimer: ReturnType<typeof setTimeout> | null = null
function showHint(text: string): void {
  hint.value = text
  if (hintTimer) clearTimeout(hintTimer)
  hintTimer = setTimeout(() => {
    hint.value = ''
  }, 2500)
}

// ---------- 侧边栏多页面外壳 ----------
const page = ref<AppPage>('main')
const mini = ref(false)
const pageName = computed(() => PAGE_TITLES[page.value])
/** 主界面已完成栏与「全部记录统计」页共用同一时间范围选择。 */
const summaryRange = ref('全部')
const pendingCount = computed(() => pendingLabsOf(store.records))
const week = computed(() => store.bootstrap?.week || ['日', '一', '二', '三', '四', '五', '六'])
const todayWeek = computed(() => '周' + (week.value[new Date().getDay()] || ''))
const dataDirLabel = computed(() => {
  const dir = (store.bootstrap?.dataDir || '').replace(/[\\/]+$/, '')
  return dir ? basenameOf(dir) + '/' : 'data/'
})

function setPage(next: AppPage): void {
  if (page.value === next) return
  closeCtx()
  closeProjectCtx()
  doneCal.value = null
  page.value = next
  if (next === 'main') {
    void store.refresh().catch((e) => console.error('refresh main failed', e))
  }
}
function toggleMini(): void {
  mini.value = !mini.value
}
function onKeydown(e: KeyboardEvent): void {
  if (e.ctrlKey && e.key === '\\') {
    e.preventDefault()
    toggleMini()
  }
}
async function onPageChanged(): Promise<void> {
  try {
    await store.refresh()
  } catch (e) {
    console.error('refresh after page change failed', e)
  }
}
const sampleTypes = computed(() => store.bootstrap?.sampleTypes || ['客户返回件', 'VAVE', '内部'])
const testNames = computed(() => store.bootstrap?.testNames || ['3in1耐久', '整车耐久', '单减速箱耐久', '静扭', 'HCF', 'LCF', '其他'])
const labButtons = computed<[string, string][]>(
  () =>
    store.bootstrap?.labShortButtons || [
      ['材料', '材料实验室'],
      ['测量', '测量实验室'],
      ['切割', '线切割'],
      ['轴承', '轴承实验室'],
      ['油品', '油品实验室'],
    ],
)

const effectiveProject = computed(() => (f.project === OTHER ? f.customProject.trim() : f.project))
const effectiveTest = computed(() => effectiveTestName(f.testName, f.customTestName))
const filled = computed(() => formIsFilled(buildForm()))

function buildForm(): FormInput {
  return {
    project: effectiveProject.value,
    part_no: f.partNo.trim(),
    sample_type: f.sampleType.trim(),
    test_name: effectiveTest.value,
    date: f.date.trim(),
    project_no: f.projectNo.trim(),
    status: f.status,
    photo: !!f.photo,
    send: !!f.send,
    report: !!f.report,
    report_date: f.report ? f.reportDate || null : null,
  }
}

// ---------- 主表单：项目 / 项目号记忆 ----------
const projectOptions = computed(() => store.projects)

const projectCtx = ref<{ x: number; y: number } | null>(null)
function openProjectCtx(e: MouseEvent): void {
  projectCtx.value = { x: e.clientX, y: e.clientY }
}
function closeProjectCtx(): void {
  projectCtx.value = null
}
const customProjects = computed(() =>
  store.projects.filter((p) => !DEFAULT_PROJECTS.includes(p) && p !== OTHER),
)
async function removeCustomProject(name: string): Promise<void> {
  closeProjectCtx()
  try {
    const s = await sysApi.projectCustomRemove(name)
    if (f.project === name) f.project = ''
    await store.applySnapshot(s)
  } catch (e) {
    showHint(String(e))
  }
}

async function applyProjectMemory(showTip: boolean): Promise<void> {
  const key = f.project === OTHER ? f.customProject.trim() : f.project
  if (!key) return
  const val = store.projectNumbers[key] || ''
  f.projectNo = val
  if (val && showTip) showHint('已自动填入上次的项目号')
}
function onProjectChange(): void {
  void applyProjectMemory(true)
}
async function commitCustomProject(): Promise<void> {
  const name = f.customProject.trim()
  if (!name) return
  try {
    const s = await sysApi.projectCustomAdd(name)
    await store.applySnapshot(s)
  } catch (e) {
    showHint(String(e))
  }
  await applyProjectMemory(false)
}
async function rememberProjectNo(): Promise<void> {
  const key = effectiveProject.value.trim()
  if (!key) return
  try {
    const ok = await sysApi.projectNoRemember(key, f.projectNo.trim())
    if (ok) {
      showHint('项目号已记忆')
      await store.refresh()
    }
  } catch (e) {
    showHint(String(e))
  }
}

// ---------- 自动保存进度 ----------
let upsertSeq = 0
async function refreshProgress(): Promise<void> {
  const seq = ++upsertSeq
  try {
    await recApi.formUpsert(buildForm())
    if (seq === upsertSeq) await store.refresh()
  } catch (e) {
    console.error('form_upsert failed', e)
  }
}

function onSampleTypeChange(): void {
  void refreshProgress()
}
function onProgressChange(): void {
  void refreshProgress()
}

// ---------- 日期 / 日历 ----------
const calOpen = ref<'date' | 'report' | null>(null)
function pickMainDate(d: string): void {
  if (calOpen.value === 'date') f.date = d
  else if (calOpen.value === 'report') f.reportDate = d
  calOpen.value = null
  void refreshProgress()
}

// ---------- 状态（失效说明） ----------
const failureDialog = ref<{ initial: string } | null>(null)
async function setStatus(val: string): Promise<void> {
  if (f.status === val) return
  f.status = val
  if (val === STATUS_FAILED) {
    let initial = ''
    try {
      initial = await sysApi.failureNoteGet(buildForm())
    } catch {
      initial = ''
    }
    failureDialog.value = { initial }
  } else if (filled.value) {
    void refreshProgress()
  }
}
async function onFailureOk(note: string): Promise<void> {
  failureDialog.value = null
  if (!note) {
    f.status = STATUS_ACTIVE
    return
  }
  try {
    await sysApi.formSetFailure(buildForm(), note)
    await store.refresh()
    showHint('失效说明已保存')
  } catch (e) {
    await ElMessageBox.alert(String(e), '保存失败', { type: 'error' })
  }
}
function onFailureCancel(): void {
  failureDialog.value = null
  f.status = STATUS_ACTIVE
}

// ---------- OCR 截图识别件号 ----------
let unlisten: UnlistenFn[] = []
async function onPartOcr(): Promise<void> {
  try {
    await snipperApi.snipperCapture()
  } catch (e) {
    showHint(String(e))
  }
}

// ---------- 送测快捷按钮 ----------
const activeLab = ref<{
  labName: string
  initialReq: string
  initialDate: string
} | null>(null)

async function onLabShort(fullName: string): Promise<void> {
  if (!filled.value) {
    showHint('请先填写完整必填项')
    return
  }
  const form = buildForm()
  let req = ''
  let date = ''
  try {
    const pre = await recApi.labPrefill(form, fullName)
    if (pre) {
      req = pre.requirement
      date = pre.date
    }
  } catch {
    // ignore
  }
  await recApi.formUpsert(form)
  activeLab.value = { labName: fullName, initialReq: req, initialDate: date }
}

async function onLabSaved(payload: { labName: string; requirement: string; date: string }): Promise<void> {
  const labName = payload.labName
  activeLab.value = null
  try {
    await recApi.labAddFromForm(buildForm(), labName, payload.requirement, payload.date)
    await store.refresh()
    showHint(`${labName} 送测已保存`)
  } catch (e) {
    await ElMessageBox.alert(String(e), '保存失败', { type: 'error' })
  }
}

async function addToProgress(): Promise<void> {
  if (!filled.value) return
  await recApi.formUpsert(buildForm())
  await store.refresh()
  showHint('已添加到进行中')
}

// ---------- 右侧面板：方案 B 项目分组 + 送测明细展开 ----------
const progressGroups = computed(() => groupRecordsByProject(store.panel.progress))
const doneGroups = computed(() => groupRecordsByProject(store.panel.done))
const collapsedGroups = reactive<Record<string, boolean>>({})
const expandedDetails = reactive<Record<string, boolean>>({})

function groupKey(kind: 'progress' | 'done', project: string): string {
  return `${kind}:${project}`
}
function isGroupClosed(kind: 'progress' | 'done', project: string): boolean {
  return !!collapsedGroups[groupKey(kind, project)]
}
function toggleGroup(kind: 'progress' | 'done', project: string): void {
  const k = groupKey(kind, project)
  collapsedGroups[k] = !collapsedGroups[k]
}
function toggleDetail(id: string): void {
  expandedDetails[id] = !expandedDetails[id]
}

function openSendPending(): void {
  setPage('pending')
}

/** 主界面已完成栏的时间范围胶囊：切到「全部记录统计」页并带上所选范围。 */
function openSummary(label: string): void {
  summaryRange.value = label
  setPage('summary')
}

// 右键菜单 / 日历 / 拖拽 / 编辑弹窗
type CtxState = { x: number; y: number; record: RecordItem; done: boolean }
const ctx = ref<CtxState | null>(null)
const doneCal = ref<{ id: string } | null>(null)
const editTarget = ref<RecordItem | null>(null)

function closeCtx(): void {
  ctx.value = null
}
function openRowCtx(e: MouseEvent, record: RecordItem, done: boolean): void {
  ctx.value = { x: e.clientX, y: e.clientY, record, done }
}
function ctxEdit(): void {
  const c = ctx.value
  closeCtx()
  if (c) editTarget.value = c.record
}
function ctxExport(): void {
  const c = ctx.value
  closeCtx()
  if (c) void onExport(c.record.id)
}
function ctxSort(mode: 'time' | 'project'): void {
  closeCtx()
  void store.setSort(mode)
}
async function ctxDelete(): Promise<void> {
  const c = ctx.value
  closeCtx()
  if (!c) return
  try {
    await ElMessageBox.confirm(`确定删除这条记录吗？\n\n${c.record.display_name}`, '确认删除', {
      confirmButtonText: '删除',
      cancelButtonText: '取消',
      type: 'warning',
    })
  } catch {
    return
  }
  try {
    await recApi.recordDelete(c.record.id)
    await store.refresh()
  } catch (e) {
    await ElMessageBox.alert(String(e), '删除失败', { type: 'error' })
  }
}

function openEdit(record: RecordItem): void {
  editTarget.value = record
}
async function onEditSaved(): Promise<void> {
  editTarget.value = null
  await store.refresh()
}
async function onEditSilentSaved(): Promise<void> {
  await store.refresh()
  if (editTarget.value) {
    const fresh = store.records.find((r) => r.id === editTarget.value?.id)
    if (fresh) editTarget.value = fresh
  }
}
function onEditClose(): void {
  editTarget.value = null
}

async function onExport(id: string): Promise<void> {
  let dir: string | null = null
  try {
    const chosen = await open({ directory: true, title: '选择导出路径', multiple: false })
    if (!chosen || Array.isArray(chosen)) return
    dir = chosen
  } catch (e) {
    await ElMessageBox.alert(String(e), '导出失败', { type: 'error' })
    return
  }
  try {
    const res = await recApi.recordExport(id, dir)
    let msg = `文件夹已创建：\n${res.folder}\n\npic 子文件夹已建立，可直接往 pic 里放照片。`
    if (res.lab_folders.length) {
      msg += `\n\n送测记录子文件夹（${res.lab_folders.length} 个）：`
      for (const lf of res.lab_folders) msg += `\n  - ${basenameOf(lf)}`
    }
    await ElMessageBox.alert(msg, '导出成功', { confirmButtonText: '确定' })
  } catch (e) {
    await ElMessageBox.alert(String(e), '导出失败', { type: 'error', confirmButtonText: '确定' })
  }
}

// 已完成日期格日历（点击「完成日期 / 选日期」修改 report_date）
function toggleDoneCal(record: RecordItem): void {
  doneCal.value = doneCal.value?.id === record.id ? null : { id: record.id }
}
function closeDoneCal(): void {
  doneCal.value = null
}
async function pickDoneDate(id: string, d: string): Promise<void> {
  doneCal.value = null
  try {
    await recApi.recordSetReportDate(id, d)
    await store.refresh()
  } catch (e) {
    await ElMessageBox.alert(String(e), '修改失败', { type: 'error' })
  }
}

// 拖拽进行中 → 已完成
const dragId = ref<string | null>(null)
const dragOverDone = ref(false)
function onDragStart(e: DragEvent, record: RecordItem): void {
  dragId.value = record.id
  e.dataTransfer?.setData('text/plain', record.id)
  if (e.dataTransfer) e.dataTransfer.effectAllowed = 'move'
}
async function onDropDone(e: DragEvent): Promise<void> {
  dragOverDone.value = false
  const id = dragId.value || e.dataTransfer?.getData('text/plain') || ''
  dragId.value = null
  if (!id) return
  try {
    await recApi.recordMoveToDone(id)
    await store.refresh()
  } catch (err) {
    await ElMessageBox.alert(String(err), '操作失败', { type: 'error' })
  }
}

function onDocDown(): void {
  closeCtx()
  closeProjectCtx()
  doneCal.value = null
}
void addDaysStr

onMounted(async () => {
  document.addEventListener('mousedown', onDocDown)
  window.addEventListener('keydown', onKeydown)
  if (window.innerWidth < 900) mini.value = true
  await store.init()
  const types = store.bootstrap?.sampleTypes || []
  if (types.length && !types.includes(f.sampleType)) f.sampleType = types[0]
  try {
    unlisten.push(
      await listen<OcrResultPayload>('part-ocr-start', () => {
        showHint('正在识别截图文字…')
      }),
    )
    unlisten.push(
      await listen<OcrResultPayload>('part-ocr-result', (ev) => {
        const text = (ev.payload?.text ?? '').trim()
        if (text) {
          f.partNo = text
          showHint(`已识别：${text}`)
        } else {
          showHint('未识别到文字，请重新框选')
        }
      }),
    )
  } catch {
    // 非 Tauri 环境（如单测）忽略
  }
})

onBeforeUnmount(() => {
  document.removeEventListener('mousedown', onDocDown)
  window.removeEventListener('keydown', onKeydown)
  if (hintTimer) clearTimeout(hintTimer)
  for (const fn of unlisten) fn()
  unlisten = []
})
</script>

<template>
  <div class="win-shell">
    <TitleBar
      :burger="true"
      breadcrumb-root="每日工作记录"
      :breadcrumb-page="pageName"
      title-testid="tb-page"
      subtitle="测试记录 · 送测跟踪 · 汇总统计"
      @toggle-sidebar="toggleMini"
    />

    <div class="workspace">
      <AppSidebar
        :active="page"
        :mini="mini"
        :progress-count="store.panel.progress.length"
        :pending-count="pendingCount"
        @navigate="setPage"
        @toggle="toggleMini"
      />

      <main class="main-area">
        <!-- 页面 1：主界面（主方案 B + 记录显示方案 B） -->
        <section v-show="page === 'main'" class="page-pane" data-page="main">
          <div class="page-head">
            <h1 class="page-title">主界面</h1>
            <span class="page-sub">快速录入 · 进行中 / 已完成一览</span>
            <span class="sp"></span>
            <span class="date-chip">
              <svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.15" stroke-linecap="round">
                <rect x="1.6" y="2.4" width="8.8" height="8" rx="1.4" />
                <path d="M1.6 4.8h8.8M4 1.4v2M8 1.4v2" />
              </svg>
              今天 · {{ today }} {{ todayWeek }}
            </span>
          </div>

          <div class="app-root">
      <!-- 顶部横向录入卡 -->
      <section class="mb-top card" :class="{ collapsed }" data-testid="record-form">
        <div v-show="!collapsed" class="mb-line mb-line1">
          <div class="mb-field">
            <label>项目</label>
            <div class="proj-wrap" @contextmenu.prevent="openProjectCtx">
              <el-select v-model="f.project" style="width: 104px" data-testid="project-select" @change="onProjectChange">
                <el-option v-for="p in projectOptions" :key="p" :label="p" :value="p" />
              </el-select>
            </div>
            <input
              v-if="f.project === OTHER"
              v-model="f.customProject"
              class="rec-input mb-custom"
              style="width: 110px"
              placeholder="自定义项目"
              data-testid="custom-project"
              @blur="commitCustomProject"
              @keyup.enter="commitCustomProject"
            />
          </div>

          <div class="mb-field">
            <label>件号</label>
            <input
              v-model="f.partNo"
              class="rec-input part-input"
              style="width: 128px"
              placeholder="件号"
              data-testid="part-no"
            />
            <button
              type="button"
              class="ocr-btn"
              title="截图识别件号（字母与数字）"
              data-testid="ocr-btn"
              @click="onPartOcr"
            >
              +
            </button>
          </div>

          <div class="mb-field">
            <label>项目号</label>
            <input
              v-model="f.projectNo"
              class="rec-input"
              style="width: 152px"
              placeholder="项目号"
              data-testid="project-no"
              @blur="rememberProjectNo"
              @keyup.enter="rememberProjectNo"
            />
          </div>

          <div class="mb-field">
            <label>样品类型</label>
            <el-select v-model="f.sampleType" style="width: 96px" @change="onSampleTypeChange">
              <el-option v-for="t in sampleTypes" :key="t" :label="t" :value="t" />
            </el-select>
          </div>

          <div class="mb-field">
            <label>测试名称</label>
            <el-select v-model="f.testName" style="width: 168px">
              <el-option v-for="t in testNames" :key="t" :label="t" :value="t" />
            </el-select>
            <input
              v-if="f.testName === OTHER"
              v-model="f.customTestName"
              class="rec-input"
              style="width: 130px"
              placeholder="自定义测试名称"
              data-testid="custom-test"
            />
          </div>
        </div>

        <div v-show="!collapsed" class="mb-line mb-line2">
          <div class="mb-field">
            <label>日期</label>
            <div class="date-anchor">
              <button
                type="button"
                class="date-pick"
                data-testid="date-btn"
                @click="calOpen = calOpen === 'date' ? null : 'date'"
              >
                {{ f.date }}
              </button>
              <CalendarPopup
                v-if="calOpen === 'date'"
                :model-value="f.date"
                :week="week"
                @pick="pickMainDate"
                @close="calOpen = null"
              />
            </div>
          </div>

          <div class="mb-field">
            <label>状态</label>
            <div class="seg">
              <button
                type="button"
                :class="{ on: f.status === STATUS_ACTIVE }"
                data-testid="status-active"
                @click="setStatus(STATUS_ACTIVE)"
              >
                未失效
              </button>
              <button
                type="button"
                :class="{ on: f.status === STATUS_FAILED, bad: f.status === STATUS_FAILED }"
                data-testid="status-failed"
                @click="setStatus(STATUS_FAILED)"
              >
                失效
              </button>
            </div>
          </div>

          <div class="mb-prog">
            <label>进度</label>
            <label class="c-check" :class="{ on: f.photo }">
              <input v-model="f.photo" type="checkbox" data-testid="chk-photo" @change="onProgressChange" />
              <i class="c-box"></i>拍照
            </label>
            <label class="c-check" :class="{ on: f.send }">
              <input v-model="f.send" type="checkbox" data-testid="chk-send" @change="onProgressChange" />
              <i class="c-box"></i>送测
            </label>
            <span v-if="f.send" class="labs-inline">
              <button
                v-for="[short, full] in labButtons"
                :key="full"
                type="button"
                class="lab-chip"
                :data-testid="'lab-short-' + full"
                @click="onLabShort(full)"
              >
                {{ short }}
              </button>
            </span>
            <label class="c-check" :class="{ on: f.report }">
              <input v-model="f.report" type="checkbox" data-testid="chk-report" @change="onProgressChange" />
              <i class="c-box"></i>报告
            </label>
            <div v-if="f.report" class="date-anchor">
              <button
                type="button"
                class="report-date-btn"
                data-testid="report-date-btn"
                @click="calOpen = calOpen === 'report' ? null : 'report'"
              >
                {{ f.reportDate }}
              </button>
              <CalendarPopup
                v-if="calOpen === 'report'"
                :model-value="f.reportDate"
                :week="week"
                @pick="pickMainDate"
                @close="calOpen = null"
              />
            </div>
            <span class="m-pill" :class="{ complete: isProgressComplete(f) }" data-testid="progress-pill">
              {{ progressText(f) }}
            </span>
          </div>

          <span class="tb-spacer"></span>
          <span class="hint-inline" :class="{ show: !!hint }" data-testid="hint">{{ hint }}</span>
          <button
            type="button"
            class="primary-btn add-btn"
            :disabled="!filled"
            data-testid="add-progress"
            @click="addToProgress"
          >
            ＋ 添加到进行中
          </button>
        </div>

        <div v-show="collapsed" class="mb-collapsed-bar">
          <span class="h-bar"></span>
          <span class="mb-title">每日工作记录</span>
          <span class="mb-sub">录入区已折叠，点击右侧 − 展开</span>
        </div>

        <button
          type="button"
          class="collapse-btn"
          data-testid="collapse-btn"
          :title="collapsed ? '展开记录栏' : '折叠记录栏'"
          @click="collapsed = !collapsed"
        >
          {{ collapsed ? '+' : '−' }}
        </button>
      </section>

      <!-- 下方两栏清单（方案 B：按项目分组 + 完整字段信息带 + 可展开送测明细） -->
      <div class="mb-body">
        <section class="panel card left">
          <div class="p-head">
            <span class="p-title link" data-testid="progress-title" @click="openSendPending">
              进行中<span class="cnt">{{ store.panel.progress.length }}</span>
            </span>
            <span class="p-hint">拖到右侧可完成</span>
            <span class="tb-spacer"></span>
            <button type="button" class="c-btn sm soft" data-testid="send-pending-btn" @click="openSendPending">
              送测中 →
            </button>
          </div>
          <div class="rec-list" data-testid="progress-list">
            <div v-if="store.panel.progress.length === 0" class="rec-empty">暂无进行中记录</div>
            <section
              v-for="g in progressGroups"
              :key="'proj:' + g.project"
              class="rg"
              :class="{ closed: isGroupClosed('progress', g.project) }"
            >
              <button
                type="button"
                class="rg-head"
                :title="`点击折叠 / 展开「${g.project || '未填项目'}」`"
                @click="toggleGroup('progress', g.project)"
              >
                <span class="rg-chev">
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
                </span>
                <span class="rg-dot"></span>
                <b class="rg-name">{{ g.project || '未填项目' }}</b>
                <span class="rg-count">{{ g.records.length }} 条</span>
                <span v-if="g.failedCount" class="rg-fail">{{ g.failedCount }} 条失效</span>
              </button>
              <div class="rg-body">
                <RecordRow
                  v-for="r in g.records"
                  :key="r.id"
                  :record="r"
                  :done="false"
                  :expanded="!!expandedDetails[r.id]"
                  :calendar-open="false"
                  :week="week"
                  @edit="openEdit(r)"
                  @toggle-detail="toggleDetail(r.id)"
                  @toggle-calendar="toggleDoneCal(r)"
                  @pick-date="(d: string) => pickDoneDate(r.id, d)"
                  @close-calendar="closeDoneCal"
                  @contextmenu.prevent="openRowCtx($event, r, false)"
                  @dragstart="onDragStart($event, r)"
                  @dragend="dragOverDone = false"
                />
              </div>
            </section>
          </div>
        </section>

        <section
          class="panel card right"
          :class="{ 'drag-over': dragOverDone }"
          @dragover.prevent="dragOverDone = true"
          @dragleave.self="dragOverDone = false"
          @drop.prevent="onDropDone"
        >
          <div class="p-head">
            <span class="p-title green" data-testid="done-title">
              已完成<span class="cnt green">{{ store.panel.done.length }}</span>
            </span>
            <span class="tb-spacer"></span>
            <button
              type="button"
              class="sort-pill"
              data-testid="done-sort"
              title="点击切换排序：时间优先 / 项目优先"
              @click="store.setSort(store.sortMode === 'time' ? 'project' : 'time')"
            >
              {{ store.sortMode === 'project' ? '项目优先' : '时间优先' }}
            </button>
            <div class="range-row">
              <button
                v-for="opt in SUMMARY_RANGES"
                :key="opt.label"
                type="button"
                class="range-pill"
                :class="{ on: summaryRange === opt.label }"
                :data-testid="'summary-' + (opt.label === '全部' ? '全部记录统计' : opt.label)"
                :title="`打开「全部记录统计」· ${opt.label}`"
                @click="openSummary(opt.label)"
              >
                {{ opt.label }}
              </button>
            </div>
          </div>
          <div class="rec-list" data-testid="done-list">
            <div v-if="store.panel.done.length === 0" class="rec-empty">暂无已完成记录</div>
            <section
              v-for="g in doneGroups"
              :key="'proj:' + g.project"
              class="rg"
              :class="{ closed: isGroupClosed('done', g.project) }"
            >
              <button
                type="button"
                class="rg-head"
                :title="`点击折叠 / 展开「${g.project || '未填项目'}」`"
                @click="toggleGroup('done', g.project)"
              >
                <span class="rg-chev">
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
                </span>
                <span class="rg-dot"></span>
                <b class="rg-name">{{ g.project || '未填项目' }}</b>
                <span class="rg-count">{{ g.records.length }} 条</span>
                <span v-if="g.failedCount" class="rg-fail">{{ g.failedCount }} 条失效</span>
              </button>
              <div class="rg-body">
                <RecordRow
                  v-for="r in g.records"
                  :key="r.id"
                  :record="r"
                  :done="true"
                  :expanded="!!expandedDetails[r.id]"
                  :calendar-open="doneCal?.id === r.id"
                  :week="week"
                  @edit="openEdit(r)"
                  @toggle-detail="toggleDetail(r.id)"
                  @toggle-calendar="toggleDoneCal(r)"
                  @pick-date="(d: string) => pickDoneDate(r.id, d)"
                  @close-calendar="closeDoneCal"
                  @contextmenu.prevent="openRowCtx($event, r, true)"
                />
              </div>
            </section>
          </div>
        </section>
      </div>

      <!-- 失效说明弹窗 -->
      <FailureDialog
        v-if="failureDialog"
        :initial="failureDialog.initial"
        @ok="onFailureOk"
        @cancel="onFailureCancel"
      />

      <!-- 主表单送测申请弹窗 -->
      <LabDialog
        v-if="activeLab"
        :lab-name="activeLab.labName"
        :project="effectiveProject"
        :project-no="f.projectNo"
        :part-no="f.partNo"
        :test-name="effectiveTest"
        :initial-req="activeLab.initialReq"
        :initial-date="activeLab.initialDate"
        @save="onLabSaved"
        @close="activeLab = null"
      />

      <!-- 编辑记录弹窗 -->
      <EditRecordDialog
        v-if="editTarget"
        :key="editTarget.id"
        :record="editTarget"
        @saved="onEditSaved"
        @silent-saved="onEditSilentSaved"
        @close="onEditClose"
      />

      <!-- 右键：记录行菜单 -->
      <div v-if="ctx" class="ctx-menu" :style="{ left: ctx.x + 'px', top: ctx.y + 'px' }" @mousedown.stop>
        <div class="ctx-item" data-testid="ctx-export" @click="ctxExport">导出</div>
        <div class="ctx-item" data-testid="ctx-edit" @click="ctxEdit">编辑</div>
        <template v-if="ctx.done">
          <div class="ctx-sep"></div>
          <div
            class="ctx-item"
            :class="{ disabled: store.sortMode === 'project' }"
            data-testid="ctx-sort-project"
            @click="ctxSort('project')"
          >
            按项目排序
          </div>
          <div
            class="ctx-item"
            :class="{ disabled: store.sortMode === 'time' }"
            data-testid="ctx-sort-time"
            @click="ctxSort('time')"
          >
            按时间排序
          </div>
        </template>
        <div class="ctx-sep"></div>
        <div class="ctx-item danger" data-testid="ctx-delete" @click="ctxDelete">删除</div>
      </div>

      <!-- 右键：项目下拉（删除自定义项目） -->
      <div
        v-if="projectCtx"
        class="ctx-menu"
        :style="{ left: projectCtx.x + 'px', top: projectCtx.y + 'px' }"
        @mousedown.stop
      >
        <div class="ctx-item disabled">默认项目不可删除</div>
        <div v-if="customProjects.length" class="ctx-sep"></div>
        <div
          v-for="name in customProjects"
          :key="name"
          class="ctx-item danger"
          :data-testid="'remove-project-' + name"
          @click="removeCustomProject(name)"
        >
          删除自定义项目 "{{ name }}"
        </div>
      </div>
          </div>
        </section>

        <!-- 页面 2：送测中（方案 C） -->
        <PendingPage v-if="page === 'pending'" @changed="onPageChanged" />

        <!-- 页面 3：全部记录统计（方案 B） -->
        <SummaryPage
          v-else-if="page === 'summary'"
          :range="summaryRange"
          @update:range="summaryRange = $event"
          @changed="onPageChanged"
        />
      </main>
    </div>

    <footer class="statusbar" data-testid="statusbar">
      <span class="st-item"><i class="st-dot"></i>本地数据已就绪 · {{ dataDirLabel }}</span>
      <span class="st-item">共 {{ store.records.length }} 条记录</span>
      <span class="sp"></span>
      <span class="st-item">待完成送测 {{ pendingCount }} 项</span>
      <span class="st-item">{{ today }} {{ todayWeek }}</span>
    </footer>
  </div>
</template>

<style scoped>
/* ---------- 侧边栏页面外壳 ---------- */
.workspace {
  flex: 1;
  min-height: 0;
  display: flex;
  overflow: hidden;
}
.main-area {
  flex: 1;
  min-width: 0;
  min-height: 0;
  display: flex;
  padding: 10px 12px;
  background: #f3f5f8;
  overflow: hidden;
}
.app-root {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: 8px;
  overflow: hidden;
}
.card {
  background: var(--color-surface);
  border: 1px solid var(--color-border-subtle);
  border-radius: 10px;
  box-shadow: var(--shadow-sm);
}
.statusbar {
  height: 26px;
  flex: none;
  display: flex;
  align-items: center;
  gap: 14px;
  padding: 0 12px;
  background: var(--color-statusbar-bg);
  border-top: 1px solid var(--color-sidebar-sep);
  font-size: 11px;
  color: var(--color-text-muted);
  white-space: nowrap;
  overflow: hidden;
}
.statusbar .st-item {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  flex: none;
}
.statusbar .st-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--color-success);
  flex: none;
}
.statusbar .sp {
  flex: 1;
  min-width: 0;
}

/* ---------- 顶部录入卡 ---------- */
.mb-top {
  flex: none;
  position: relative;
  padding: 9px 12px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.mb-line {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px 10px;
}
.mb-line1 {
  padding-right: 26px;
}
.mb-field {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}
.mb-field > label,
.mb-prog > label {
  font-size: 11.5px;
  font-weight: 600;
  color: var(--color-text-muted);
  white-space: nowrap;
}
.mb-field .rec-input {
  height: 27px;
  padding: 0 8px;
  border-radius: 6px;
  border-color: var(--color-border);
  font-size: 12px;
}
.mb-field :deep(.el-select__wrapper) {
  min-height: 27px;
  height: 27px;
  padding: 0 8px;
  border-radius: 6px;
  font-size: 12px;
  box-shadow: 0 0 0 1px var(--color-border) inset;
}
.mb-field :deep(.el-select__wrapper.is-focused) {
  box-shadow: 0 0 0 1px var(--color-accent) inset, var(--ring);
}
.proj-wrap {
  display: flex;
  align-items: center;
}
.ocr-btn {
  width: 27px;
  height: 27px;
  flex: none;
  padding: 0;
  border-radius: 6px;
  border: 1px solid var(--color-accent-border);
  background: var(--color-accent-soft);
  color: var(--color-accent-deep);
  font-size: 15px;
  line-height: 1;
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  transition: background-color 0.12s ease;
}
.ocr-btn:hover {
  background: #dde5f7;
}
.mb-prog {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px 9px;
}
.labs-inline {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding-left: 2px;
}
.lab-chip {
  height: 22px;
  padding: 0 8px;
  border-radius: 999px;
  border: 1px solid var(--color-accent-border);
  background: var(--color-accent-soft-subtle);
  color: var(--color-accent-deep);
  font-size: 11px;
  font-weight: 600;
  cursor: pointer;
  white-space: nowrap;
  transition: background-color 0.12s ease;
}
.lab-chip:hover {
  background: var(--color-accent-soft);
}
.date-anchor {
  position: relative;
  display: inline-flex;
}
.report-date-btn {
  height: 23px;
  padding: 0 9px;
  border-radius: 7px;
  border: 1px solid #d7e2fb;
  background: var(--color-accent-soft-subtle);
  color: var(--color-accent-deep);
  font-size: 11.5px;
  font-weight: 600;
  white-space: nowrap;
  cursor: pointer;
}
.report-date-btn:hover {
  background: var(--color-accent-soft);
  border-color: var(--color-accent-border);
}
.m-pill {
  display: inline-flex;
  align-items: center;
  height: 20px;
  padding: 0 8px;
  border-radius: 999px;
  background: var(--color-chip-bg);
  color: var(--color-chip-text);
  font-size: 11px;
  font-weight: 700;
  white-space: nowrap;
}
.m-pill.complete {
  background: var(--color-success-soft);
  color: var(--color-success);
}
.tb-spacer {
  flex: 1 1 auto;
  min-width: 0;
}
.mb-line2 .hint-inline {
  flex: 1 1 40px;
  min-width: 0;
  text-align: right;
}
.hint-inline {
  font-size: 11.5px;
  color: var(--color-accent-deep);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  opacity: 0;
  transition: opacity 0.15s ease;
}
.hint-inline.show {
  opacity: 1;
}
.add-btn {
  height: 28px;
  min-height: 28px;
  padding: 0 15px;
  border-radius: 999px;
  font-size: 12px;
  flex: none;
}
.collapse-btn {
  position: absolute;
  top: 8px;
  right: 9px;
  width: 22px;
  height: 22px;
  padding: 0;
  border-radius: 6px;
  border: 1px solid transparent;
  background: transparent;
  color: var(--color-text-faint);
  font-size: 15px;
  line-height: 1;
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  justify-content: center;
}
.collapse-btn:hover {
  background: var(--color-surface-muted);
  color: var(--color-text-secondary);
}
.mb-top.collapsed .collapse-btn {
  top: 50%;
  transform: translateY(-50%);
}
.mb-collapsed-bar {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 28px;
  padding-right: 30px;
}
.mb-title {
  font-size: 12.5px;
  font-weight: 700;
  color: var(--color-text);
}
.mb-sub {
  font-size: 11.5px;
  color: var(--color-text-faint);
}

/* ---------- 双栏清单 ---------- */
.mb-body {
  flex: 1;
  min-height: 0;
  display: flex;
  gap: 8px;
}
.panel {
  flex: 1 1 0;
  min-width: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}
.panel.left {
  flex: 0 0 42%;
}
.panel.right {
  transition: background-color 0.12s ease, border-color 0.12s ease, box-shadow 0.12s ease;
}
.panel.right.drag-over {
  background: var(--color-accent-soft-subtle);
  border-color: var(--color-accent-border);
  box-shadow: inset 0 0 0 1px var(--color-accent-border);
}
.p-head {
  flex: none;
  display: flex;
  align-items: center;
  gap: 7px;
  padding: 9px 12px 6px;
  min-height: 37px;
}
.p-title {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 12.5px;
  font-weight: 700;
  color: var(--color-text);
  white-space: nowrap;
}
.p-title::before {
  content: '';
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--color-accent);
  flex: none;
}
.p-title.green::before {
  background: var(--color-success);
}
.p-title.link {
  cursor: pointer;
}
.p-title.link:hover {
  color: var(--color-accent-deep);
}
.cnt {
  min-width: 18px;
  height: 18px;
  padding: 0 6px;
  border-radius: 999px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 10.5px;
  font-weight: 700;
  background: var(--color-accent-soft);
  color: var(--color-accent-deep);
}
.cnt.green {
  background: var(--color-success-soft);
  color: var(--color-success);
}
.p-hint {
  font-size: 10.5px;
  color: var(--color-text-faint);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  min-width: 0;
}
.sort-pill {
  flex: none;
  height: 21px;
  padding: 0 8px;
  border-radius: 999px;
  border: 1px solid var(--color-border-light);
  background: var(--color-surface-subtle);
  color: var(--color-text-muted);
  font-size: 10.5px;
  font-weight: 600;
  cursor: pointer;
  white-space: nowrap;
  transition: background-color 0.12s ease, color 0.12s ease, border-color 0.12s ease;
}
.sort-pill:hover {
  background: var(--color-accent-soft-subtle);
  border-color: var(--color-accent-border);
  color: var(--color-accent-deep);
}
.range-row {
  display: flex;
  align-items: center;
  gap: 2px;
  flex-wrap: wrap;
  justify-content: flex-end;
}
.range-pill {
  height: 21px;
  padding: 0 8px;
  border-radius: 999px;
  border: none;
  background: transparent;
  color: var(--color-text-muted);
  font-size: 11px;
  font-weight: 500;
  cursor: pointer;
  white-space: nowrap;
  transition: background-color 0.12s ease, color 0.12s ease;
}
.range-pill:hover {
  background: var(--color-surface-muted);
  color: var(--color-text);
}
.range-pill.on {
  background: var(--color-accent-soft-subtle);
  color: var(--color-accent-deep);
  font-weight: 700;
  box-shadow: inset 0 0 0 1px var(--color-accent-border);
}
.rec-list {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 4px 8px 8px;
}
.rec-empty {
  padding: 28px 8px;
  text-align: center;
  color: var(--color-text-faint);
  font-size: 12px;
}

/* ---------- 方案 B：项目分组 ---------- */
.rg {
  border: 1px solid var(--color-border-subtle);
  border-radius: 10px;
  overflow: hidden;
  background: #fff;
}
.rg + .rg {
  margin-top: 8px;
}
.rg-head {
  width: 100%;
  height: 31px;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 0 9px;
  border: none;
  background: #f8fafc;
  border-bottom: 1px solid var(--color-border-lighter);
  color: var(--color-text-secondary);
  text-align: left;
  cursor: pointer;
  font-family: inherit;
}
.rg-head:hover {
  background: var(--color-row-hover);
}
.rg.closed .rg-head {
  border-bottom-color: transparent;
}
.rg-chev {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 14px;
  height: 14px;
  color: var(--color-text-faint);
  flex: none;
}
.rg-chev svg {
  transform: rotate(90deg);
  transition: transform 0.15s ease;
}
.rg.closed .rg-chev svg {
  transform: none;
}
.rg-dot {
  width: 6px;
  height: 6px;
  flex: none;
  border-radius: 50%;
  background: var(--color-accent);
}
.done-list .rg-dot {
  background: var(--color-success);
}
.panel.right .rg-dot {
  background: var(--color-success);
}
.rg-name {
  font-size: 12px;
  font-weight: 700;
  color: var(--color-text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  max-width: 120px;
}
.rg-count {
  font-size: 10.5px;
  color: var(--color-text-faint);
  white-space: nowrap;
}
.rg-fail {
  margin-left: auto;
  font-size: 10px;
  font-weight: 600;
  color: var(--color-danger);
  background: var(--color-danger-soft);
  border-radius: 4px;
  padding: 1px 5px;
  white-space: nowrap;
}
.rg-body {
  padding: 0 1px;
}
.rg.closed .rg-body {
  display: none;
}

/* 窄窗（含侧栏后内容区不足）：左右面板上下堆叠，避免信息带被挤扁 */
@media (max-width: 1120px) {
  .mb-body {
    flex-direction: column;
    gap: 8px;
  }
  .panel.left {
    flex: 1 1 46%;
  }
  .panel.right {
    flex: 1 1 54%;
  }
  .p-hint {
    display: none;
  }
}
@media (max-width: 900px) {
  .main-area {
    padding: 8px 10px;
  }
}
@media (max-height: 640px) {
  .mb-top {
    padding: 7px 10px;
    gap: 6px;
  }
}
</style>