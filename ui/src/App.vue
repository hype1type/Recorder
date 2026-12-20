<script setup lang="ts">
/**
 * 主窗口（方案 B：横向录入条 + 双栏清单，CarRe 配色）。
 *
 * 结构：自绘标题栏 → 顶部白色录入卡（第 1 行基础字段，第 2 行日期 / 状态 / 进度 + 提交）
 * → 下方两栏清单（左「进行中」可拖到右栏，右「已完成」带时间范围快捷入口）。
 * 所有业务都走 store 与 api/*，本文件只做布局与交互绑定。
 */
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue'
import { ElMessageBox } from 'element-plus'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { open } from '@tauri-apps/plugin-dialog'
import type { FormInput, OcrResultPayload, RecordItem } from './api/types'
import * as sysApi from './api/system'
import * as recApi from './api/records'
import * as snipperApi from './api/snipper'
import { useAppStore } from './stores/app'
import { useUiSettingsStore } from './stores/settings'
import {
  DEFAULT_PROJECTS,
  OTHER,
  STATUS_ACTIVE,
  STATUS_FAILED,
  SUMMARY_RANGES,
  basenameOf,
  cloneRecord,
  effectiveTestName,
  formIsFilled,
  groupRecordsByProject,
  hasAbnormalLab,
  hasPendingLab,
  isProgressComplete,
  pendingLabsOf,
  progressText,
  recentProjectsOf,
  recordMatchesFilter,
  type QuickFilter,
  type RecordFilter,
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
import SettingsPage from './pages/SettingsPage.vue'

const store = useAppStore()
const uiSettings = useUiSettingsStore()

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

const drawerOpen = ref(false)
const saving = ref(false)
const hint = ref('')
let hintTimer: ReturnType<typeof setTimeout> | null = null
function showHint(text: string): void {
  hint.value = text
  if (hintTimer) clearTimeout(hintTimer)
  hintTimer = setTimeout(() => {
    hint.value = ''
  }, 2500)
}
function openDrawer(): void {
  closeCtx()
  closeProjectCtx()
  doneCal.value = null
  calOpen.value = null
  drawerOpen.value = true
}
function closeDrawer(): void {
  calOpen.value = null
  closeProjectCtx()
  drawerOpen.value = false
}

// ---------- 主界面搜索 / 快捷筛选（方案 2） ----------
const FILTER_ALL = '__all__'
const searchInput = ref<HTMLInputElement | null>(null)
const keyword = ref('')
const filterProject = ref(FILTER_ALL)
const filterStatus = ref(FILTER_ALL)
const quickFilter = ref<QuickFilter>('all')
const filterPayload = computed<RecordFilter>(() => ({
  keyword: keyword.value,
  project: filterProject.value === FILTER_ALL ? '' : filterProject.value,
  status: filterStatus.value === FILTER_ALL ? '' : filterStatus.value,
  quick: quickFilter.value,
}))
const hasFilter = computed(
  () =>
    !!keyword.value.trim() ||
    filterProject.value !== FILTER_ALL ||
    filterStatus.value !== FILTER_ALL ||
    quickFilter.value !== 'all',
)
const filteredProgress = computed(() =>
  store.panel.progress.filter((r) => recordMatchesFilter(r, filterPayload.value)),
)
const filteredDone = computed(() =>
  store.panel.done.filter((r) => recordMatchesFilter(r, filterPayload.value)),
)
const filteredTotal = computed(() => filteredProgress.value.length + filteredDone.value.length)
const allPanelRecords = computed(() => [...store.panel.progress, ...store.panel.done])
const projectFilterOptions = computed(() => {
  const seen = new Set<string>()
  for (const r of allPanelRecords.value) {
    const p = (r.project || '').trim()
    if (p) seen.add(p)
  }
  return [...seen].sort((a, b) => a.localeCompare(b, 'zh-CN'))
})
interface QuickFilterItem {
  key: QuickFilter
  label: string
  count: number
  title: string
}
const quickFilters = computed<QuickFilterItem[]>(() => {
  const rows = allPanelRecords.value
  return [
    { key: 'all', label: '全部', count: rows.length, title: '显示全部记录' },
    {
      key: 'pending',
      label: '待完成送测',
      count: rows.filter((r) => hasPendingLab(r)).length,
      title: '存在尚未完成的送测项',
    },
    {
      key: 'abnormal',
      label: '送测异常',
      count: rows.filter((r) => hasAbnormalLab(r)).length,
      title: '送测结果中存在异常项',
    },
    {
      key: 'failed',
      label: '失效',
      count: rows.filter((r) => r.status === STATUS_FAILED).length,
      title: '状态为失效的记录',
    },
    {
      key: 'manual',
      label: '手动完成',
      count: rows.filter((r) => !!r.manually_completed).length,
      title: '拖到已完成 / 手动标记完成的记录',
    },
  ]
})
function clearFilters(): void {
  keyword.value = ''
  filterProject.value = FILTER_ALL
  filterStatus.value = FILTER_ALL
  quickFilter.value = 'all'
}
function focusSearch(): void {
  searchInput.value?.focus()
  searchInput.value?.select()
}
async function openProjectFromSidebar(name: string): Promise<void> {
  filterProject.value = filterProject.value === name ? FILTER_ALL : name
  if (page.value !== 'main') setPage('main')
  await nextTick()
  focusSearch()
}
const recentProjects = computed(() => recentProjectsOf(store.records, 4))
const dataReady = computed(() => !!store.bootstrap)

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
  calOpen.value = null
  drawerOpen.value = false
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
    return
  }
  if (e.ctrlKey && (e.key === 'k' || e.key === 'K')) {
    e.preventDefault()
    if (drawerOpen.value) closeDrawer()
    if (page.value !== 'main') setPage('main')
    void nextTick(() => focusSearch())
    return
  }
  if (e.key === 'Escape') {
    if (ctx.value) closeCtx()
    else if (projectCtx.value) closeProjectCtx()
    else if (calOpen.value) calOpen.value = null
    else if (doneCal.value) doneCal.value = null
    else if (drawerOpen.value) closeDrawer()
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
  if (!filled.value || saving.value) return
  saving.value = true
  try {
    await recApi.formUpsert(buildForm())
    await store.refresh()
    drawerOpen.value = false
    showHint('已添加到进行中')
  } catch (e) {
    await ElMessageBox.alert(String(e), '添加失败', { type: 'error' })
  } finally {
    saving.value = false
  }
}

// ---------- 右侧面板：方案 B 项目分组 + 送测明细展开 ----------
const progressGroups = computed(() => groupRecordsByProject(filteredProgress.value))
const doneGroups = computed(() => groupRecordsByProject(filteredDone.value))

// 折叠 / 明细展开 / 已完成分组展开状态持久化（记住用户上次的界面状态）
const UI_STORAGE_KEYS = {
  collapsed: 'recorder.ui.collapsedGroups.v1',
  expanded: 'recorder.ui.expandedDetails.v1',
  expandedDone: 'recorder.ui.expandedDoneGroups.v1',
} as const
function loadStoredFlags(key: string): Record<string, boolean> {
  const out: Record<string, boolean> = {}
  try {
    const raw = localStorage.getItem(key)
    if (!raw) return out
    const parsed: unknown = JSON.parse(raw)
    if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) return out
    for (const [k, v] of Object.entries(parsed as Record<string, unknown>)) {
      if (v === true) out[k] = true
    }
  } catch {
    // 损坏或不可用的本地存储按空状态处理
  }
  return out
}
function saveStoredFlags(key: string, value: Record<string, boolean>): void {
  try {
    const slim: Record<string, boolean> = {}
    for (const [k, v] of Object.entries(value)) if (v) slim[k] = true
    localStorage.setItem(key, JSON.stringify(slim))
  } catch {
    // 忽略本地存储不可用
  }
}
const collapsedGroups = reactive<Record<string, boolean>>(loadStoredFlags(UI_STORAGE_KEYS.collapsed))
const expandedDetails = reactive<Record<string, boolean>>(loadStoredFlags(UI_STORAGE_KEYS.expanded))
const expandedDone = reactive<Record<string, boolean>>(loadStoredFlags(UI_STORAGE_KEYS.expandedDone))
watch(collapsedGroups, (v) => saveStoredFlags(UI_STORAGE_KEYS.collapsed, v), { deep: true })
watch(expandedDetails, (v) => saveStoredFlags(UI_STORAGE_KEYS.expanded, v), { deep: true })
watch(expandedDone, (v) => saveStoredFlags(UI_STORAGE_KEYS.expandedDone, v), { deep: true })

const DONE_GROUP_LIMIT = 6
function shownDoneRecords(g: { project: string; records: RecordItem[] }): RecordItem[] {
  if (expandedDone[g.project]) return g.records
  return g.records.slice(0, DONE_GROUP_LIMIT)
}
function toggleDoneExpand(project: string): void {
  expandedDone[project] = !expandedDone[project]
}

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

// 拖拽进行中 → 已完成（带明确投放提示与撤销）
const dragId = ref<string | null>(null)
const dragOverDone = ref(false)
const dragRecordLabel = computed(() => {
  const r = dragId.value ? store.records.find((x) => x.id === dragId.value) : null
  if (!r) return '这条记录'
  return r.display_name || r.part_no || '这条记录'
})
type UndoState = {
  message: string
  original: RecordItem
  timer: ReturnType<typeof setTimeout>
}
const undoState = ref<UndoState | null>(null)
function clearUndo(): void {
  if (undoState.value) clearTimeout(undoState.value.timer)
  undoState.value = null
}
function onDragStart(e: DragEvent, record: RecordItem): void {
  dragId.value = record.id
  dragOverDone.value = false
  closeCtx()
  closeProjectCtx()
  e.dataTransfer?.setData('text/plain', record.id)
  if (e.dataTransfer) e.dataTransfer.effectAllowed = 'move'
}
function onDragEnd(): void {
  dragOverDone.value = false
  dragId.value = null
}
async function onDropDone(e: DragEvent): Promise<void> {
  dragOverDone.value = false
  const id = dragId.value || e.dataTransfer?.getData('text/plain') || ''
  dragId.value = null
  if (!id) return
  const source =
    store.records.find((r) => r.id === id) ||
    store.panel.progress.find((r) => r.id === id) ||
    null
  const original = source ? cloneRecord(source) : null
  try {
    await recApi.recordMoveToDone(id)
    await store.refresh()
    if (original) {
      clearUndo()
      const timer = setTimeout(() => {
        if (undoState.value?.timer === timer) undoState.value = null
      }, 6000)
      undoState.value = {
        message: `已将「${original.display_name || original.part_no || '记录'}」标记为已完成`,
        original,
        timer,
      }
    } else {
      showHint('已标记为已完成')
    }
  } catch (err) {
    await ElMessageBox.alert(String(err), '操作失败', { type: 'error' })
  }
}
async function undoMoveDone(): Promise<void> {
  const s = undoState.value
  if (!s) return
  clearUndo()
  try {
    await recApi.recordRestore(s.original)
    await store.refresh()
    showHint('已撤销完成操作')
  } catch (e) {
    await ElMessageBox.alert(String(e), '撤销失败', { type: 'error' })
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
          drawerOpen.value = true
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
  clearUndo()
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
      @toggle-sidebar="toggleMini"
    />

    <div class="workspace">
      <AppSidebar
        :active="page"
        :mini="mini"
        :progress-count="store.panel.progress.length"
        :pending-count="pendingCount"
        :recent-projects="recentProjects"
        :active-project="page === 'main' && filterProject !== FILTER_ALL ? filterProject : ''"
        :record-count="store.records.length"
        :data-ready="dataReady"
        @navigate="setPage"
        @toggle="toggleMini"
        @open-project="openProjectFromSidebar"
      />

      <main class="main-area">
        <!-- 页面 1：主界面（主方案 B + 记录显示方案 B） -->
        <section v-show="page === 'main'" class="page-pane" data-page="main">
          <div class="page-head">
            <h1 class="page-title">主界面</h1>
            <span class="page-sub">搜索筛选 · 记录管理与状态跟踪</span>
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
      <!-- 顶部筛选条（方案 2）：搜索 + 项目/状态筛选 + 快捷筛选 + 新增记录 -->
      <section class="filter-bar card" data-testid="filter-bar">
        <div class="fb-search">
          <svg width="13" height="13" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round">
            <circle cx="6" cy="6" r="4.2" />
            <path d="m9.2 9.2 3.1 3.1" />
          </svg>
          <input
            ref="searchInput"
            v-model="keyword"
            class="fb-input"
            type="text"
            placeholder="搜索项目 / 件号 / 测试名 / 项目号 / 送测信息…"
            data-testid="search-input"
          />
          <button v-if="keyword" type="button" class="fb-clear" title="清空搜索" @click="keyword = ''">×</button>
          <kbd class="fb-kbd">Ctrl K</kbd>
        </div>
        <el-select v-model="filterProject" class="fb-select" style="width: 120px" data-testid="filter-project">
          <el-option label="全部项目" :value="FILTER_ALL" />
          <el-option v-for="p in projectFilterOptions" :key="p" :label="p" :value="p" />
        </el-select>
        <el-select v-model="filterStatus" class="fb-select" style="width: 110px" data-testid="filter-status">
          <el-option label="全部状态" :value="FILTER_ALL" />
          <el-option :label="STATUS_ACTIVE" :value="STATUS_ACTIVE" />
          <el-option :label="STATUS_FAILED" :value="STATUS_FAILED" />
        </el-select>
        <span class="sp"></span>
        <span v-if="hasFilter" class="fb-result" data-testid="filter-result">筛选出 {{ filteredTotal }} 条</span>
        <button v-if="hasFilter" type="button" class="c-btn sm soft" data-testid="filter-clear" @click="clearFilters">
          重置筛选
        </button>
        <button type="button" class="c-btn primary add-record-btn" data-testid="open-add" @click="openDrawer">
          ＋ 新增记录
        </button>
      </section>
      <div class="quick-row" data-testid="quick-filters">
        <button
          v-for="q in quickFilters"
          :key="q.key"
          type="button"
          class="qf-chip"
          :class="[q.key, { on: quickFilter === q.key }]"
          :title="q.title"
          :data-testid="'quick-' + q.key"
          @click="quickFilter = quickFilter === q.key ? 'all' : q.key"
        >
          <span class="qf-label">{{ q.label }}</span>
          <span class="qf-count">{{ q.count }}</span>
        </button>
        <span class="qr-tip">按真实状态字段统计 · Ctrl+K 聚焦搜索</span>
      </div>

      <!-- 新增记录抽屉（方案 1）：保留原录入卡全部字段与能力 -->
      <div v-show="drawerOpen" class="drawer-mask" data-testid="drawer-mask" @click="closeDrawer"></div>
      <aside v-show="drawerOpen" class="rec-drawer" data-testid="record-form" aria-label="新增记录">
        <div class="dr-head">
          <div class="dr-head-copy">
            <h2>新增记录</h2>
            <p>带 * 为必填项；修改样品类型、进度或日期会自动保存到进行中</p>
          </div>
          <button type="button" class="dr-close" title="关闭（Esc）" data-testid="drawer-close-btn" @click="closeDrawer">×</button>
        </div>
        <div class="dr-body">
          <div class="dr-sec-title">基本信息</div>
          <div class="mb-line mb-line1">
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

        <div class="dr-sec-title">状态与进度</div>
          <div class="mb-line mb-line2">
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
          </div>
        </div>

        <div class="dr-foot">
          <span class="hint-inline" :class="{ show: !!hint }" data-testid="hint">{{ hint }}</span>
          <span class="tb-spacer"></span>
          <button type="button" class="c-btn sm" data-testid="drawer-cancel" @click="closeDrawer">关闭</button>
          <button
            type="button"
            class="c-btn primary add-btn"
            :class="{ loading: saving }"
            :disabled="!filled || saving"
            data-testid="add-progress"
            @click="addToProgress"
          >
            <span v-if="saving" class="btn-spin"></span>{{ saving ? '添加中…' : '＋ 添加到进行中' }}
          </button>
        </div>
      </aside>

      <!-- 下方两栏清单（方案 B：按项目分组 + 完整字段信息带 + 可展开送测明细） -->
      <div class="mb-body">
        <section class="panel card left">
          <div class="p-head">
            <span class="p-title link" data-testid="progress-title" @click="openSendPending">
              进行中<span class="cnt">{{ filteredProgress.length }}</span>
            </span>
            <span class="p-hint">拖到右侧可完成</span>
            <span class="tb-spacer"></span>
            <button type="button" class="c-btn sm soft" data-testid="send-pending-btn" @click="openSendPending">
              送测中 →
            </button>
          </div>
          <div class="rec-list" data-testid="progress-list">
            <div v-if="filteredProgress.length === 0" class="rec-empty">
              {{ hasFilter ? '没有符合筛选条件的进行中记录' : '暂无进行中记录' }}
            </div>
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
                  :fields="uiSettings.cardFields"
                  @edit="openEdit(r)"
                  @toggle-detail="toggleDetail(r.id)"
                  @toggle-calendar="toggleDoneCal(r)"
                  @pick-date="(d: string) => pickDoneDate(r.id, d)"
                  @close-calendar="closeDoneCal"
                  @contextmenu.prevent="openRowCtx($event, r, false)"
                  @dragstart="onDragStart($event, r)"
                  @dragend="onDragEnd"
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
              已完成<span class="cnt green">{{ filteredDone.length }}</span>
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
          <div v-if="dragId || dragOverDone" class="drop-zone" :class="{ active: dragOverDone }" data-testid="drop-zone">
            <svg width="13" height="13" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round">
              <path d="M7 2v7M4 6l3 3 3-3M2.5 11.5h9" />
            </svg>
            <span>松开鼠标，将「{{ dragRecordLabel }}」标记为已完成</span>
          </div>
          <div class="rec-list" data-testid="done-list">
            <div v-if="filteredDone.length === 0" class="rec-empty">
              {{ hasFilter ? '没有符合筛选条件的已完成记录' : '暂无已完成记录' }}
            </div>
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
                  v-for="r in shownDoneRecords(g)"
                  :key="r.id"
                  :record="r"
                  :done="true"
                  :expanded="!!expandedDetails[r.id]"
                  :calendar-open="doneCal?.id === r.id"
                  :week="week"
                  :fields="uiSettings.cardFields"
                  @edit="openEdit(r)"
                  @toggle-detail="toggleDetail(r.id)"
                  @toggle-calendar="toggleDoneCal(r)"
                  @pick-date="(d: string) => pickDoneDate(r.id, d)"
                  @close-calendar="closeDoneCal"
                  @contextmenu.prevent="openRowCtx($event, r, true)"
                />
                <button
                  v-if="g.records.length > DONE_GROUP_LIMIT"
                  type="button"
                  class="rg-more"
                  :data-testid="'done-more-' + g.project"
                  @click.stop="toggleDoneExpand(g.project)"
                >
                  {{ expandedDone[g.project] ? '收起列表' : `展开其余 ${g.records.length - DONE_GROUP_LIMIT} 条` }}
                </button>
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

      <!-- 拖拽完成后撤销提示 -->
      <div v-if="undoState" class="undo-toast" data-testid="undo-toast">
        <span class="undo-dot"></span>
        <span class="undo-text">{{ undoState.message }}</span>
        <button type="button" class="undo-btn" data-testid="undo-done" @click="undoMoveDone">撤销</button>
        <button type="button" class="undo-close" title="关闭" @click="clearUndo">×</button>
      </div>

      <!-- 抽屉关闭时，页面上轻提示 -->
      <div v-if="hint && !drawerOpen" class="float-tip" data-testid="float-hint">{{ hint }}</div>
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

        <!-- 页面 4：设置（方案 A+B 融合：分类 + 字段开关 + 实时预览） -->
        <SettingsPage v-else-if="page === 'settings'" />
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

/* ---------- 顶部筛选条（方案 2） ---------- */
.filter-bar {
  flex: none;
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 7px 8px;
  padding: 8px 10px;
}
.filter-bar .sp {
  flex: 1 1 auto;
  min-width: 4px;
}
.fb-search {
  flex: 1 1 240px;
  min-width: 180px;
  height: 30px;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 0 8px 0 9px;
  border-radius: 8px;
  border: 1px solid var(--color-border);
  background: #fff;
  color: var(--color-text-faint);
  transition: border-color 0.12s ease, box-shadow 0.12s ease;
}
.fb-search:focus-within {
  border-color: var(--color-accent);
  box-shadow: var(--ring);
}
.fb-search svg {
  flex: none;
}
.fb-input {
  flex: 1;
  min-width: 0;
  height: 100%;
  border: none;
  outline: none;
  background: transparent;
  font-size: 12px;
  color: var(--color-text);
}
.fb-input::placeholder {
  color: var(--color-text-placeholder);
}
.fb-clear {
  width: 18px;
  height: 18px;
  padding: 0;
  border: none;
  border-radius: 50%;
  background: var(--color-surface-muted);
  color: var(--color-text-muted);
  cursor: pointer;
  line-height: 1;
  font-size: 13px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
}
.fb-clear:hover {
  background: var(--color-border-light);
  color: var(--color-text);
}
.fb-kbd {
  flex: none;
  padding: 0 4px;
  border-radius: 4px;
  border: 1px solid var(--color-border-light);
  background: var(--color-surface-muted);
  color: var(--color-text-faint);
  font-family: inherit;
  font-size: 9.5px;
  line-height: 15px;
}
.filter-bar :deep(.el-select__wrapper) {
  min-height: 30px;
  height: 30px;
  padding: 0 8px;
  border-radius: 8px;
  font-size: 12px;
  box-shadow: 0 0 0 1px var(--color-border) inset;
}
.filter-bar :deep(.el-select__wrapper.is-focused) {
  box-shadow: 0 0 0 1px var(--color-accent) inset, var(--ring);
}
.fb-result {
  font-size: 11px;
  font-weight: 600;
  color: var(--color-accent-deep);
  white-space: nowrap;
}
.add-record-btn {
  height: 30px;
  padding: 0 14px;
  font-size: 12px;
  flex: none;
}
.quick-row {
  flex: none;
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
  padding: 0 2px;
}
.qf-chip {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 26px;
  padding: 0 10px;
  border-radius: 999px;
  border: 1px solid var(--color-border-light);
  background: #fff;
  color: var(--color-text-muted);
  font-size: 11.5px;
  font-weight: 500;
  cursor: pointer;
  white-space: nowrap;
  transition: background-color 0.12s ease, border-color 0.12s ease, color 0.12s ease;
}
.qf-chip:hover {
  border-color: var(--color-accent-border);
  color: var(--color-accent-deep);
  background: var(--color-accent-soft-subtle);
}
.qf-chip.on {
  border-color: var(--color-accent-border);
  background: var(--color-accent-soft);
  color: var(--color-accent-deep);
  font-weight: 700;
}
.qf-chip.abnormal.on,
.qf-chip.failed.on {
  border-color: #f3c4c0;
  background: var(--color-danger-soft);
  color: var(--color-danger);
}
.qf-chip.pending.on,
.qf-chip.manual.on {
  border-color: #efd9a0;
  background: var(--color-warning-soft);
  color: var(--color-warning);
}
.qf-count {
  min-width: 16px;
  height: 17px;
  padding: 0 4px;
  border-radius: 999px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  background: var(--color-surface-muted);
  font-size: 10px;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
}
.qf-chip.on .qf-count {
  background: rgba(255, 255, 255, 0.72);
  color: inherit;
}
.qr-tip {
  margin-left: auto;
  font-size: 10.5px;
  color: var(--color-text-faint);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

/* ---------- 新增记录抽屉（方案 1） ---------- */
.drawer-mask {
  position: fixed;
  top: 44px;
  left: 0;
  right: 0;
  bottom: 26px;
  z-index: 900;
  background: rgba(24, 34, 48, 0.26);
}
.rec-drawer {
  position: fixed;
  top: 44px;
  right: 0;
  bottom: 26px;
  z-index: 901;
  width: min(480px, calc(100vw - 52px));
  display: flex;
  flex-direction: column;
  background: #fff;
  border-left: 1px solid var(--color-border-subtle);
  box-shadow: -12px 0 34px rgba(31, 36, 48, 0.14);
  animation: drawer-in 0.18s ease;
}
@keyframes drawer-in {
  from {
    transform: translateX(24px);
    opacity: 0;
  }
  to {
    transform: none;
    opacity: 1;
  }
}
.dr-head {
  flex: none;
  display: flex;
  align-items: flex-start;
  gap: 10px;
  padding: 14px 16px 12px;
  border-bottom: 1px solid var(--color-border-lighter);
  background: #fbfcfe;
}
.dr-head-copy {
  flex: 1;
  min-width: 0;
}
.dr-head h2 {
  margin: 0;
  font-size: 15px;
  line-height: 1.3;
  color: var(--color-text);
}
.dr-head p {
  margin: 3px 0 0;
  font-size: 11px;
  color: var(--color-text-faint);
  line-height: 1.45;
}
.dr-close {
  flex: none;
  width: 26px;
  height: 26px;
  padding: 0;
  border: none;
  border-radius: 7px;
  background: transparent;
  color: var(--color-text-muted);
  font-size: 18px;
  line-height: 1;
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  justify-content: center;
}
.dr-close:hover {
  background: var(--color-surface-muted);
  color: var(--color-text);
}
.dr-body {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 12px 16px 14px;
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.dr-sec-title {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 11.5px;
  font-weight: 700;
  color: var(--color-text-secondary);
  margin-top: 2px;
}
.dr-sec-title::before {
  content: '';
  width: 3px;
  height: 11px;
  border-radius: 2px;
  background: var(--color-accent);
}
.rec-drawer .mb-line {
  display: flex;
  flex-direction: column;
  align-items: stretch;
  gap: 8px;
}
.rec-drawer .mb-line1 {
  padding-right: 0;
}
.rec-drawer .mb-field {
  display: grid;
  grid-template-columns: 64px minmax(0, 1fr) auto;
  align-items: center;
  gap: 6px 8px;
  min-width: 0;
}
.rec-drawer .mb-field > label,
.rec-drawer .mb-prog > label {
  font-size: 11.5px;
  font-weight: 600;
  color: var(--color-text-muted);
  white-space: nowrap;
}
.rec-drawer .mb-field > .rec-input {
  width: 100% !important;
  min-width: 0;
  height: 29px;
  font-size: 12px;
}
.rec-drawer .mb-field > .mb-custom {
  width: 96px !important;
}
.rec-drawer .mb-line1 .mb-field:last-child > .rec-input {
  width: 118px !important;
}
.rec-drawer .mb-field .proj-wrap {
  width: 100%;
  min-width: 0;
  display: flex;
  align-items: center;
}
.rec-drawer .mb-field :deep(.el-select) {
  width: 100% !important;
  min-width: 0;
}
.rec-drawer .mb-field :deep(.el-select__wrapper) {
  min-height: 29px;
  height: 29px;
  padding: 0 8px;
  border-radius: 7px;
  font-size: 12px;
  box-shadow: 0 0 0 1px var(--color-border) inset;
}
.rec-drawer .mb-field :deep(.el-select__wrapper.is-focused) {
  box-shadow: 0 0 0 1px var(--color-accent) inset, var(--ring);
}
.rec-drawer .mb-prog {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px 10px;
  padding: 9px 10px;
  border: 1px solid var(--color-border-lighter);
  border-radius: 8px;
  background: var(--color-surface-subtle);
}
.rec-drawer .mb-prog > label:first-child {
  flex: 0 0 100%;
  font-size: 11.5px;
  font-weight: 600;
  color: var(--color-text-muted);
}
.ocr-btn {
  width: 29px;
  height: 29px;
  flex: none;
  padding: 0;
  border-radius: 7px;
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
.labs-inline {
  display: inline-flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 4px;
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
.rec-drawer .date-pick {
  height: 29px;
  padding: 0 12px;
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
.dr-foot {
  flex: none;
  display: flex;
  align-items: center;
  gap: 7px;
  padding: 11px 16px 13px;
  border-top: 1px solid var(--color-border-lighter);
  background: #fbfcfe;
}
.dr-foot .hint-inline {
  flex: 1 1 60px;
  min-width: 0;
  text-align: left;
}
.add-btn {
  height: 32px;
  min-height: 32px;
  padding: 0 16px;
  border-radius: 999px;
  font-size: 12px;
  flex: none;
}
.btn-spin {
  width: 12px;
  height: 12px;
  border: 2px solid rgba(255, 255, 255, 0.45);
  border-top-color: #fff;
  border-radius: 50%;
  animation: spin 0.7s linear infinite;
  flex: none;
}
@keyframes spin {
  to {
    transform: rotate(360deg);
  }
}

/* ---------- 浮动提示与拖拽撤销 ---------- */
.float-tip {
  position: fixed;
  left: 50%;
  bottom: 40px;
  transform: translateX(-50%);
  z-index: 1100;
  padding: 7px 13px;
  border-radius: 999px;
  background: var(--color-hud-bg);
  color: var(--color-hud-fg);
  font-size: 11.5px;
  box-shadow: var(--shadow-md);
  pointer-events: none;
  max-width: calc(100vw - 40px);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.undo-toast {
  position: fixed;
  left: 50%;
  bottom: 38px;
  transform: translateX(-50%);
  z-index: 1100;
  display: flex;
  align-items: center;
  gap: 8px;
  max-width: min(560px, calc(100vw - 32px));
  padding: 8px 10px 8px 12px;
  border-radius: 10px;
  background: var(--color-hud-bg);
  color: var(--color-hud-fg);
  box-shadow: var(--shadow-lg);
  font-size: 11.5px;
}
.undo-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--color-success);
  flex: none;
}
.undo-text {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.undo-btn {
  flex: none;
  height: 23px;
  padding: 0 9px;
  border-radius: 6px;
  border: 1px solid rgba(255, 255, 255, 0.28);
  background: rgba(255, 255, 255, 0.12);
  color: #fff;
  font-size: 11px;
  font-weight: 600;
  cursor: pointer;
}
.undo-btn:hover {
  background: rgba(255, 255, 255, 0.22);
}
.undo-close {
  flex: none;
  width: 20px;
  height: 20px;
  padding: 0;
  border: none;
  border-radius: 5px;
  background: transparent;
  color: rgba(255, 255, 255, 0.6);
  font-size: 14px;
  line-height: 1;
  cursor: pointer;
}
.undo-close:hover {
  background: rgba(255, 255, 255, 0.12);
  color: #fff;
}
.drop-zone {
  flex: none;
  margin: 0 8px 6px;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 7px 9px;
  border-radius: 8px;
  border: 1px dashed var(--color-accent-border);
  background: var(--color-accent-soft-subtle);
  color: var(--color-accent-deep);
  font-size: 11px;
  font-weight: 600;
  overflow: hidden;
  transition: background-color 0.12s ease, border-color 0.12s ease;
}
.drop-zone span {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.drop-zone.active {
  background: var(--color-accent-soft);
  border-style: solid;
  border-color: var(--color-accent);
  box-shadow: 0 0 0 2px rgba(74, 105, 189, 0.12);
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
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 6px;
}
.rg.closed .rg-body {
  display: none;
}
.rg-more {
  width: 100%;
  height: 25px;
  border: 1px dashed var(--color-accent-border);
  border-radius: 7px;
  background: var(--color-accent-soft-subtle);
  color: var(--color-accent-deep);
  font-family: inherit;
  font-size: 11px;
  font-weight: 600;
  cursor: pointer;
}
.rg-more:hover {
  background: var(--color-accent-soft);
  border-style: solid;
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
  .p-hint,
  .qr-tip {
    display: none;
  }
}
@media (max-width: 900px) {
  .main-area {
    padding: 8px 10px;
  }
  .filter-bar {
    padding: 7px 8px;
  }
  .rec-drawer {
    width: calc(100vw - 12px);
  }
  .rec-drawer .mb-field {
    grid-template-columns: 58px minmax(0, 1fr) auto;
  }
}
@media (max-height: 640px) {
  .filter-bar {
    padding: 6px 8px;
  }
}
</style>