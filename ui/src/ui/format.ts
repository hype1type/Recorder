/** 前端纯展示辅助（与 recorder-core/src/model.rs、rules.rs 的常量一一对应）。 */
import type { FormInput, LabRecord, RecordItem, SendPendingView, SummaryView } from '../api/types'

export const DEFAULT_PROJECTS = ['NDE36', 'P600', '一汽', '长安', '比亚迪', '小鹏', '岚图']
export const OTHER = '其他'
export const STATUS_ACTIVE = '未失效'
export const STATUS_FAILED = '失效'
export const CATEGORY_DONE = '已完成'
export const LAB_RESULT_LABS = ['材料实验室', '测量实验室', '轴承实验室', '油品实验室']

/** 侧边栏页面与主界面共用的时间范围选项（key 同时用于按钮高亮与查询天数换算）。 */
export const SUMMARY_RANGES: { label: string; days: number | null }[] = [
  { label: '全部', days: null },
  { label: '一个月', days: 30 },
  { label: '两周', days: 14 },
  { label: '一周', days: 7 },
  { label: '昨天', days: 1 },
]

export function summaryDaysOfRange(label: string): number | null {
  const hit = SUMMARY_RANGES.find((r) => r.label === label)
  return hit ? hit.days : null
}

export function effectiveTestName(testName: string, customTest: string): string {
  const t = testName.trim()
  if (t === OTHER) return customTest.trim() || OTHER
  return t
}

/** 必填项全部非空（对应原版 `_form_filled`）。 */
export function formIsFilled(f: Pick<FormInput, 'project' | 'part_no' | 'sample_type' | 'test_name' | 'date' | 'project_no' | 'status'>): boolean {
  return Boolean(
    f.project.trim() &&
      f.part_no.trim() &&
      f.sample_type.trim() &&
      f.test_name.trim() &&
      f.date.trim() &&
      f.project_no.trim() &&
      f.status.trim(),
  )
}

export function recordKeyOfForm(f: Pick<FormInput, 'project' | 'part_no' | 'sample_type' | 'test_name'>): string {
  return `${f.project.trim()}_${f.part_no.trim()}_${f.sample_type.trim()}_${f.test_name.trim()}`
}

export function failureKeyOfParts(project: string, projectNo: string, partNo: string): string {
  return `${project.trim()}|${projectNo.trim()}|${partNo.trim()}`
}

/** 进度胶囊文案：拍照+送测+报告 或 拍照+报告 → 已完成，否则 n/3。 */
export function progressText(r: Pick<RecordItem, 'photo' | 'send' | 'report'>): string {
  const n = Number(r.photo) + Number(r.send) + Number(r.report)
  if ((r.photo && r.send && r.report) || (r.photo && r.report)) return '已完成'
  return `${n}/3`
}

/** 进度胶囊是否高亮（已完成态）。 */
export function isProgressComplete(r: Pick<RecordItem, 'photo' | 'send' | 'report'>): boolean {
  return (r.photo && r.send && r.report) || (r.photo && r.report)
}

export interface ProgressBadge {
  key: 'photo' | 'send' | 'report'
  label: string
  on: boolean
  text: string
}

/** 主界面/统计页记录卡片的三步状态徽章（形状 + 文案双重编码）。 */
export function progressBadgesOf(
  r: Pick<RecordItem, 'photo' | 'send' | 'report'>,
): ProgressBadge[] {
  return [
    { key: 'photo', label: '拍照', on: !!r.photo, text: r.photo ? '已拍照' : '待拍照' },
    { key: 'send', label: '送测', on: !!r.send, text: r.send ? '已送测' : '待送测' },
    { key: 'report', label: '报告', on: !!r.report, text: r.report ? '已报告' : '待报告' },
  ]
}

export type QuickFilter = 'all' | 'pending' | 'abnormal' | 'failed' | 'manual'

export interface RecordFilter {
  keyword?: string
  project?: string
  status?: string
  quick?: QuickFilter
}

/** 主界面全局搜索：匹配项目 / 件号 / 测试名 / 项目号 / 日期 / 失效说明 / 送测项。 */
export function recordMatchesKeyword(record: RecordItem, keyword: string): boolean {
  const q = keyword.trim().toLowerCase()
  if (!q) return true
  const parts: string[] = [
    record.project,
    record.part_no,
    record.sample_type,
    record.test_name,
    record.display_name,
    record.project_no,
    record.date,
    record.report_date || '',
    record.failure_note || '',
  ]
  for (const l of record.lab_records || []) {
    parts.push(l.lab_name || '', l.requirement || '', l.date || '', l.done_date || '', l.problem || '')
  }
  return parts.join(' ').toLowerCase().includes(q)
}

export function hasPendingLab(record: Pick<RecordItem, 'lab_records'>): boolean {
  return (record.lab_records || []).some((l) => l.done !== true)
}

export function hasAbnormalLab(record: Pick<RecordItem, 'lab_records'>): boolean {
  return (record.lab_records || []).some((l) => l.result === 'abnormal')
}

export function recordMatchesQuickFilter(
  record: RecordItem,
  quick: QuickFilter | undefined,
): boolean {
  switch (quick || 'all') {
    case 'pending':
      return hasPendingLab(record)
    case 'abnormal':
      return hasAbnormalLab(record)
    case 'failed':
      return record.status === STATUS_FAILED
    case 'manual':
      return !!record.manually_completed
    default:
      return true
  }
}

export function recordMatchesFilter(record: RecordItem, filter: RecordFilter): boolean {
  const project = (filter.project || '').trim()
  if (project && (record.project || '').trim() !== project) return false
  const status = (filter.status || '').trim()
  if (status && (record.status || '').trim() !== status) return false
  if (!recordMatchesKeyword(record, filter.keyword || '')) return false
  return recordMatchesQuickFilter(record, filter.quick)
}

/** 侧边栏「最近项目」：按记录日期倒序去重，最多 limit 个。 */
export function recentProjectsOf(records: RecordItem[], limit = 4): string[] {
  const sorted = [...records].sort((a, b) => (b.date || '').localeCompare(a.date || ''))
  const out: string[] = []
  for (const r of sorted) {
    const p = (r.project || '').trim()
    if (p && !out.includes(p)) out.push(p)
    if (out.length >= limit) break
  }
  return out
}

/** 样品类型标签样式键（内部 / 客户返回件 / VAVE）。 */
export function sampleTypeClass(sample: string): 'ret' | 'vave' | 'int' {
  if (sample === '客户返回件') return 'ret'
  if (sample === 'VAVE') return 'vave'
  return 'int'
}

export interface LabStats {
  total: number
  done: number
  pending: number
  abnormal: number
  /** 已完成送测项里最晚的 done_date（无则空串） */
  latest: string
}

/** 汇总一条记录的送测进度（主界面方案 B 信息带与明细面板使用）。 */
export function labStatsOf(labs?: LabRecord[] | null): LabStats {
  const list = labs || []
  let done = 0
  let abnormal = 0
  let latest = ''
  for (const l of list) {
    if (l.done !== true) continue
    done += 1
    if (l.result === 'abnormal') abnormal += 1
    const d = (l.done_date || '').trim()
    if (d && d > latest) latest = d
  }
  return { total: list.length, done, pending: list.length - done, abnormal, latest }
}

/**
 * 已完成记录显示的完成日期：优先 report_date（含手动完成写入的日期），
 * 否则回退到已完成送测项里最晚的 done_date，空则为空串（界面显示「选日期」）。
 */
export function completionDateOf(r: Pick<RecordItem, 'report_date' | 'lab_records'>): string {
  const rd = (r.report_date || '').trim()
  if (rd) return rd
  return labStatsOf(r.lab_records).latest
}

/** 全部记录里尚未完成的送测项数量（侧边栏角标 / 送测中页头）。 */
export function pendingLabsOf(records: Pick<RecordItem, 'lab_records'>[]): number {
  let n = 0
  for (const r of records) {
    for (const l of r.lab_records || []) {
      if (l.done !== true) n += 1
    }
  }
  return n
}

export interface RecordProjectGroup {
  project: string
  records: RecordItem[]
  failedCount: number
}

/** 主界面方案 B：按项目名分组，保持记录列表原有先后顺序（不改变组内顺序）。 */
export function groupRecordsByProject(records: RecordItem[]): RecordProjectGroup[] {
  const map = new Map<string, RecordProjectGroup>()
  for (const r of records) {
    const key = (r.project || '').trim()
    let g = map.get(key)
    if (!g) {
      g = { project: key, records: [], failedCount: 0 }
      map.set(key, g)
    }
    g.records.push(r)
    if (r.status === STATUS_FAILED) g.failedCount += 1
  }
  return [...map.values()]
}

export function basenameOf(p: string): string {
  const s = p.replace(/[\\/]+$/, '')
  const idx = Math.max(s.lastIndexOf('\\'), s.lastIndexOf('/'))
  return idx >= 0 ? s.slice(idx + 1) : s
}

/** 邮件按钮旁文件名显示：超过 16 个字符截成前 14 个 + … */
export function shortMsgName(fileName: string): string {
  return fileName.length > 16 ? fileName.slice(0, 14) + '…' : fileName
}

/** LabDialog 头部占位符（对应 `_get_project_info`）。 */
export function resolveProjectInfo(
  project?: string | null,
  projectNo?: string | null,
  partNo?: string | null,
): [string, string, string] {
  const p = (project ?? '').trim()
  const n = (projectNo ?? '').trim()
  const part = (partNo ?? '').trim()
  return [p || '未选择', n || '未填写', part || '未填写']
}

export interface LabDesc {
  prefix: string
  content: string
  color: string
}

/** 送测卡片第 3 行描述（done 时展示）。 */
export function labDescription(lab: LabRecord): LabDesc {
  const prob = (lab.problem ?? '').trim()
  if (lab.result === 'abnormal') {
    return { prefix: '⚠ 异常描述：', content: prob || '未填写具体异常描述', color: '#dc2626' }
  }
  if (lab.result === 'normal') {
    return { prefix: '✓ 结果描述：', content: prob || '正常', color: '#166534' }
  }
  return { prefix: '送测结果：', content: prob || '未记录结果', color: '#64748b' }
}

/** 送测结果标签文案/样式键。 */
export function resultTag(lab: LabRecord): { text: string; cls: string } {
  if (lab.result === 'abnormal') return { text: '⚠ 异常', cls: 'res-abnormal' }
  if (lab.result === 'normal') return { text: '✓ 正常', cls: 'res-normal' }
  return { text: '结果待填', cls: 'res-empty' }
}

/** 回邮件时的正文内容（有 problem 用 problem，否则按异常/正常）。 */
export function replyContentOf(lab: LabRecord): string {
  const prob = (lab.problem ?? '').trim()
  if (prob) return prob
  return lab.result === 'abnormal' ? '送测结果：异常' : '送测结果：正常'
}

/** 深拷贝一条记录（编辑弹窗内不直接改列表数据）。 */
export function cloneRecord<T>(v: T): T {
  return JSON.parse(JSON.stringify(v)) as T
}

export interface SummaryTotals {
  total: number
  doing: number
  done: number
  photo: number
  labs: number
  reports: number
}

/** 全部记录统计页：把一组项目分组合计成顶部概览磁贴数据（与所选项目联动）。 */
export function summarizeSummaryGroups(groups: SummaryView['groups']): SummaryTotals {
  const t: SummaryTotals = { total: 0, doing: 0, done: 0, photo: 0, labs: 0, reports: 0 }
  for (const g of groups) {
    t.total += g.total
    t.doing += g.doing.length
    t.done += g.done.length
    t.photo += g.photo_count
    t.labs += g.lab_count
    t.reports += g.report_count
  }
  return t
}

/** 汇总窗口：按项目分组统计进行中 / 已完成记录数（对应规则层 `summary_view` 的分组口径）。 */
export function summaryCounts(view: Pick<SummaryView, 'groups'>): { doing: number; done: number } {
  let doing = 0
  let done = 0
  for (const g of view.groups) {
    doing += g.doing.length
    done += g.done.length
  }
  return { doing, done }
}

/** 送测中窗口：活跃项目里未完成送测项的数量（与 core `is_done = done === true` 一致）。 */
export function countPendingLabs(view: Pick<SendPendingView, 'active'>): number {
  let n = 0
  for (const p of view.active) {
    for (const r of p.records) {
      for (const l of r.labs) {
        if (l.lab.done !== true) n += 1
      }
    }
  }
  return n
}

/** 送测中页面筛选条右上角的摘要：`N 个项目 · M 件 · K 项`（含已完成项目，与页面实际展示的卡片一致）。 */
export function pendingOverview(
  view: Pick<SendPendingView, 'active'> & { completed?: SendPendingView['completed'] },
): { projects: number; records: number; labs: number } {
  let projects = 0
  let records = 0
  let labs = 0
  for (const p of [...view.active, ...(view.completed ?? [])]) {
    projects += 1
    records += p.record_count
    labs += p.lab_count
  }
  return { projects, records, labs }
}

/** 汇总窗口：按项目名过滤分组；project 为 null 时返回全部。 */
export function filterSummaryGroups(groups: SummaryView['groups'], project: string | null): SummaryView['groups'] {
  return project ? groups.filter((g) => g.project === project) : groups
}