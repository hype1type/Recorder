/**
 * 记录卡片显示设置（纯数据与纯函数，供设置页、Pinia store、单测复用）。
 *
 * 设置项只控制「卡片上哪些信息显示」，不修改记录数据本身；
 * 新增可配置字段时：在 RECORD_CARD_FIELDS / DEFAULT_CARD_FIELDS /
 * CARD_FIELD_GROUPS 中补一项，并在 RecordRow.vue 中用 fields.<key> 控制即可。
 */
export const RECORD_CARD_FIELDS = [
  'date',
  'failure',
  'partNo',
  'sampleType',
  'projectNo',
  'progress',
  'labSummary',
  'abnormal',
  'report',
  'manual',
  'detailToggle',
  'detailPanel',
] as const

export type RecordCardField = (typeof RECORD_CARD_FIELDS)[number]
export type RecordCardFields = Record<RecordCardField, boolean>

/** 默认全部显示，保持与既有卡片完全一致。 */
export const DEFAULT_CARD_FIELDS: RecordCardFields = Object.fromEntries(
  RECORD_CARD_FIELDS.map((k) => [k, true]),
) as RecordCardFields

/** 精简模式：隐藏样品类型、项目号、报告、手动完成与送测明细。 */
export const COMPACT_CARD_FIELDS: RecordCardFields = {
  ...DEFAULT_CARD_FIELDS,
  sampleType: false,
  projectNo: false,
  report: false,
  manual: false,
  detailToggle: false,
  detailPanel: false,
}

export interface CardFieldMeta {
  key: RecordCardField
  name: string
  desc: string
}

export interface CardFieldGroup {
  id: string
  title: string
  sub: string
  fields: CardFieldMeta[]
}

/** 设置页分组（与设计稿 A+B 融合方案一致）。 */
export const CARD_FIELD_GROUPS: CardFieldGroup[] = [
  {
    id: 'base',
    title: '标题与日期',
    sub: '卡片第一行：名称与时间信息',
    fields: [
      { key: 'date', name: '登记 / 完成日期', desc: '进行中显示登记日期，已完成显示完成日期与登记日期' },
      { key: 'failure', name: '失效状态与原因', desc: '失效记录显示红色「失效」标签与失效原因' },
    ],
  },
  {
    id: 'ident',
    title: '标识与进度',
    sub: '识别样品与当前所处阶段',
    fields: [
      { key: 'partNo', name: '件号', desc: '样品件号标签，如 NR001' },
      { key: 'sampleType', name: '样品类型', desc: '内部 / 客户返回件 / 供应商件等' },
      { key: 'projectNo', name: '项目号', desc: '关联的项目号，如 P-191622-09-14-03' },
      { key: 'progress', name: '三步进度徽章', desc: '拍照 / 送测 / 报告 完成状态' },
    ],
  },
  {
    id: 'lab',
    title: '送测与提示',
    sub: '信息带：送测进展与提醒标签',
    fields: [
      { key: 'labSummary', name: '送测摘要', desc: '送测项数、已完成 / 待完成、最晚完成日期' },
      { key: 'abnormal', name: '异常标记', desc: '送测结果存在异常时显示「异常 N」' },
      { key: 'report', name: '报告日期', desc: '报告完成日期或「报告已完成」' },
      { key: 'manual', name: '手动完成标签', desc: '拖入已完成或手动标记时显示' },
    ],
  },
  {
    id: 'detail',
    title: '送测明细',
    sub: '卡片底部可展开的明细区域',
    fields: [
      { key: 'detailToggle', name: '明细展开按钮', desc: '信息带右侧的「明细 / 收起」入口' },
      { key: 'detailPanel', name: '送测明细内容', desc: '展开后的实验室、完成日期、结果、取回状态与需求' },
    ],
  },
]

/** localStorage 持久化 key（仅前端界面偏好，不写入 memory.json）。 */
export const CARD_FIELDS_STORAGE_KEY = 'recorder.ui.cardFields.v1'

/** 把任意本地存储/外部输入归一化为完整字段表：布尔值按原值，缺失或非法回退默认 true。 */
export function normalizeCardFields(raw: unknown): RecordCardFields {
  const out: RecordCardFields = { ...DEFAULT_CARD_FIELDS }
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) return out
  const obj = raw as Record<string, unknown>
  for (const key of RECORD_CARD_FIELDS) {
    if (typeof obj[key] === 'boolean') out[key] = obj[key] as boolean
  }
  return out
}

export function countEnabledCardFields(fields: RecordCardFields): number {
  return RECORD_CARD_FIELDS.filter((k) => fields[k]).length
}

/** 比较两份字段表是否一致（用于设置页「有未保存更改」提示）。 */
export function sameCardFields(a: RecordCardFields, b: RecordCardFields): boolean {
  return RECORD_CARD_FIELDS.every((k) => a[k] === b[k])
}