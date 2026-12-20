/**
 * 与后端 JSON 一一对应的类型定义。
 * 数据字段（memory.json / email_history.json 相关）一律 snake_case，与原版 Python 文件格式一致；
 * 命令入参/出参由 Rust 显式 rename，具体见各命令。
 */

export interface LabRecord {
  lab_name: string
  requirement: string
  date: string
  time: string
  done?: boolean | null
  done_date?: string | null
  retrieved?: boolean | null
  result?: string | null
  problem?: string | null
  msg_path?: string | null
  [k: string]: unknown
}

export interface RecordItem {
  project: string
  part_no: string
  sample_type: string
  test_name: string
  date: string
  project_no: string
  status: string
  failure_note?: string | null
  photo: boolean
  send: boolean
  report: boolean
  report_date?: string | null
  lab_records: LabRecord[]
  id: string
  category: string
  display_name: string
  manually_completed?: boolean | null
  [k: string]: unknown
}

export interface FormInput {
  project: string
  part_no: string
  sample_type: string
  test_name: string
  date: string
  project_no: string
  status: string
  photo: boolean
  send: boolean
  report: boolean
  report_date: string | null
}

export interface UpsertOutcome {
  record: RecordItem
  created: boolean
}

export interface LabPrefill {
  requirement: string
  date: string
}

export interface Snapshot {
  records: RecordItem[]
  projects: string[]
  projectNumbers: Record<string, string>
}

export interface Bootstrap {
  dataDir: string
  msgDir: string
  projects: string[]
  projectNumbers: Record<string, string>
  testNames: string[]
  sampleTypes: string[]
  labNames: string[]
  /** [[短名, 全名], ...] */
  labShortButtons: [string, string][]
  resultLabs: string[]
  statuses: string[]
  pendingCategories: string[]
  reportTypes: string[]
  sampleConditions: string[]
  wordMaxSamples: number
  emailHistoryMax: number
  week: string[]
}

export interface PanelView {
  progress: RecordItem[]
  done: RecordItem[]
}

export interface MailData {
  lab_name: string
  to: string
  cc: string
  subject: string
  body: string
  attachment: string | null
}

export interface LabHistory {
  to: string[]
  cc: string[]
}

export interface WordSample {
  sampleName: string
  quantity: string
  material: string
  condition: string
  testItem: string
  criterion: string
  additional: string
}

export interface WordRequestData {
  isOil: boolean
  projectNo: string
  reportType: string
  background: string
  samples: WordSample[]
  receiveDate: string
  expectedDate: string
}

export interface ExportResult {
  folder: string
  pic_folder: string
  lab_folders: string[]
}

export type ImageAction =
  | { mode: 'keep' }
  | { mode: 'clear' }
  | { mode: 'set'; dataBase64: string }

// ---------- 汇总 / 送测中视图（字段由 core::rules 序列化，snake_case） ----------

export interface RecordCard {
  record: RecordItem
  completion_date: string
  completion_source: 'report' | 'lab' | ''
}

export interface SummaryGroup {
  project: string
  total: number
  photo_count: number
  lab_count: number
  report_count: number
  doing: RecordCard[]
  done: RecordCard[]
}

export interface SummaryView {
  total_records: number
  photo_count: number
  lab_count: number
  report_count: number
  groups: SummaryGroup[]
  start: string | null
  end: string | null
}

export interface PendingLab {
  index: number
  lab: LabRecord
}

export interface PendingRecord {
  record: RecordItem
  labs: PendingLab[]
}

export interface PendingProject {
  project: string
  completed: boolean
  record_count: number
  lab_count: number
  records: PendingRecord[]
}

export interface SendPendingView {
  pending_only: boolean
  selected_category: string | null
  active: PendingProject[]
  completed: PendingProject[]
  has_completed: boolean
}

export type WindowContext =
  | { kind: 'summary'; label: string; days: number | null }
  | { kind: 'sendPending' }

export interface OcrResultPayload {
  text: string
}