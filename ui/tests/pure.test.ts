import { describe, expect, it } from 'vitest'
import { addDaysStr, buildMonth, fmtYmd, pad2, parseYmd, shiftMonth, yesterdayStr } from '../src/ui/date'
import {
  CATEGORY_DONE,
  LAB_RESULT_LABS,
  OTHER,
  STATUS_ACTIVE,
  STATUS_FAILED,
  SUMMARY_RANGES,
  basenameOf,
  cloneRecord,
  completionDateOf,
  countPendingLabs,
  effectiveTestName,
  failureKeyOfParts,
  filterSummaryGroups,
  formIsFilled,
  groupRecordsByProject,
  isProgressComplete,
  hasAbnormalLab,
  hasPendingLab,
  labDescription,
  labStatsOf,
  pendingLabsOf,
  pendingOverview,
  progressBadgesOf,
  progressText,
  recentProjectsOf,
  recordKeyOfForm,
  recordMatchesFilter,
  recordMatchesKeyword,
  recordMatchesQuickFilter,
  replyContentOf,
  resolveProjectInfo,
  resultTag,
  sampleTypeClass,
  shortMsgName,
  summarizeSummaryGroups,
  summaryCounts,
  summaryDaysOfRange,
} from '../src/ui/format'
import type {
  FormInput,
  LabRecord,
  PendingLab,
  PendingProject,
  RecordCard,
  RecordItem,
  SummaryGroup,
} from '../src/api/types'
import {
  CARD_FIELD_GROUPS,
  COMPACT_CARD_FIELDS,
  DEFAULT_CARD_FIELDS,
  RECORD_CARD_FIELDS,
  countEnabledCardFields,
  normalizeCardFields,
  sameCardFields,
} from '../src/ui/settings'

const baseForm: FormInput = {
  project: 'P600',
  part_no: '12345',
  sample_type: '内部',
  test_name: '静扭',
  date: '2026-12-20',
  project_no: 'PN-1',
  status: '未失效',
  photo: false,
  send: false,
  report: false,
  report_date: null,
}

describe('date 工具', () => {
  it('pad2 / fmtYmd', () => {
    expect(pad2(3)).toBe('03')
    expect(pad2(12)).toBe('12')
    expect(fmtYmd(new Date(2026, 11, 20))).toBe('2026-12-20')
  })

  it('parseYmd 合法与非法', () => {
    expect(parseYmd('2026-01-05')?.getDate()).toBe(5)
    expect(parseYmd('2026-02-30')).toBeNull()
    expect(parseYmd('')).toBeNull()
    expect(parseYmd(null)).toBeNull()
  })

  it('addDaysStr 跨月 / 跨年', () => {
    expect(addDaysStr('2026-12-30', 3)).toBe('2027-01-02')
    expect(addDaysStr('2026-03-01', -1)).toBe('2026-02-28')
    expect(addDaysStr('bad', 3)).toBe('bad')
  })

  it('yesterdayStr 为今天减一天', () => {
    expect(addDaysStr(yesterdayStr(), 1)).toBe(fmtYmd(new Date()))
  })

  it('buildMonth：2026-12 从周二开始，共 31 天，5 行', () => {
    const weeks = buildMonth(2026, 11)
    expect(weeks.every((w) => w.length === 7)).toBe(true)
    expect(weeks[0][0]).toBeNull()
    expect(weeks[0][2]?.date).toBe('2026-12-01')
    const days = weeks.flat().filter((c) => c !== null)
    expect(days.length).toBe(31)
    expect(days[days.length - 1]?.date).toBe('2026-12-31')
  })

  it('buildMonth：2024-02 闰年 29 天', () => {
    const days = buildMonth(2024, 1).flat().filter((c) => c !== null)
    expect(days.length).toBe(29)
  })

  it('shiftMonth 跨年', () => {
    expect(shiftMonth(2026, 0, -1)).toEqual([2025, 11])
    expect(shiftMonth(2026, 11, 1)).toEqual([2027, 0])
  })
})

describe('format 展示辅助', () => {
  it('effectiveTestName：其他取自定义，空回退其他', () => {
    expect(effectiveTestName(OTHER, '  ')).toBe(OTHER)
    expect(effectiveTestName(OTHER, ' 自定义 ')).toBe('自定义')
    expect(effectiveTestName('静扭', '忽略')).toBe('静扭')
  })

  it('formIsFilled：任一必填为空即 false', () => {
    expect(formIsFilled(baseForm)).toBe(true)
    for (const k of ['project', 'part_no', 'sample_type', 'test_name', 'date', 'project_no', 'status'] as const) {
      expect(formIsFilled({ ...baseForm, [k]: '  ' })).toBe(false)
    }
  })

  it('recordKeyOfForm / failureKeyOfParts', () => {
    expect(recordKeyOfForm(baseForm)).toBe('P600_12345_内部_静扭')
    expect(failureKeyOfParts(' P600 ', ' PN ', ' 123 ')).toBe('P600|PN|123')
  })

  it('progressText / isProgressComplete', () => {
    expect(progressText({ photo: false, send: false, report: false })).toBe('0/3')
    expect(progressText({ photo: true, send: false, report: false })).toBe('1/3')
    expect(progressText({ photo: true, send: false, report: true })).toBe('已完成')
    expect(progressText({ photo: true, send: true, report: true })).toBe('已完成')
    expect(progressText({ photo: false, send: true, report: true })).toBe('2/3')
    expect(isProgressComplete({ photo: true, send: false, report: true })).toBe(true)
    expect(isProgressComplete({ photo: false, send: true, report: true })).toBe(false)
  })

  it('basenameOf / shortMsgName', () => {
    expect(basenameOf('C:\\a\\b\\mail.msg')).toBe('mail.msg')
    expect(basenameOf('/tmp/x/')).toBe('x')
    expect(basenameOf('a')).toBe('a')
    expect(shortMsgName('short.msg')).toBe('short.msg')
    expect(shortMsgName('1234567890abcdef.msg')).toBe('1234567890abcd…')
    expect(shortMsgName('1234567890123456')).toBe('1234567890123456')
    expect(shortMsgName('12345678901234567')).toBe('12345678901234…')
  })

  it('resolveProjectInfo 占位符', () => {
    expect(resolveProjectInfo('', '', '')).toEqual(['未选择', '未填写', '未填写'])
    expect(resolveProjectInfo(' P600 ', ' PN ', ' 11 ')).toEqual(['P600', 'PN', '11'])
    expect(resolveProjectInfo(undefined, null, undefined)).toEqual(['未选择', '未填写', '未填写'])
  })

  it('labDescription / resultTag / replyContentOf', () => {
    const mk = (l: Partial<LabRecord>): LabRecord => ({ lab_name: '材料实验室', requirement: '', date: '', time: '', ...l })
    expect(labDescription(mk({ result: 'abnormal', problem: '裂纹' }))).toEqual({
      prefix: '⚠ 异常描述：',
      content: '裂纹',
      color: '#dc2626',
    })
    expect(labDescription(mk({ result: 'abnormal', problem: '' })).content).toBe('未填写具体异常描述')
    expect(labDescription(mk({ result: 'normal', problem: '' })).content).toBe('正常')
    expect(labDescription(mk({ result: null, problem: '' })).content).toBe('未记录结果')
    expect(resultTag(mk({ result: 'abnormal' }))).toEqual({ text: '⚠ 异常', cls: 'res-abnormal' })
    expect(resultTag(mk({ result: 'normal' }))).toEqual({ text: '✓ 正常', cls: 'res-normal' })
    expect(resultTag(mk({ result: null }))).toEqual({ text: '结果待填', cls: 'res-empty' })
    expect(replyContentOf(mk({ result: 'abnormal', problem: ' 裂纹 ' }))).toBe('裂纹')
    expect(replyContentOf(mk({ result: 'abnormal', problem: '' }))).toBe('送测结果：异常')
    expect(replyContentOf(mk({ result: 'normal', problem: '' }))).toBe('送测结果：正常')
  })

  it('常量与 cloneRecord 深拷贝', () => {
    expect(LAB_RESULT_LABS).toEqual(['材料实验室', '测量实验室', '轴承实验室', '油品实验室'])
    expect([STATUS_ACTIVE, STATUS_FAILED, CATEGORY_DONE]).toEqual(['未失效', '失效', '已完成'])
    const src = { a: 1, list: [{ b: 2 }] }
    const copy = cloneRecord(src)
    copy.list[0].b = 9
    expect(src.list[0].b).toBe(2)
  })
})

describe('窗口统计辅助（汇总 B / 送测中 C）', () => {
  it('summaryCounts / filterSummaryGroups', () => {
    const card = {} as RecordCard
    const g1: SummaryGroup = {
      project: 'P600',
      total: 3,
      photo_count: 1,
      lab_count: 2,
      report_count: 1,
      doing: [card, card],
      done: [card],
    }
    const g2: SummaryGroup = {
      project: 'P700',
      total: 1,
      photo_count: 0,
      lab_count: 0,
      report_count: 0,
      doing: [],
      done: [card],
    }
    const groups = [g1, g2]
    expect(summaryCounts({ groups })).toEqual({ doing: 2, done: 2 })
    expect(summaryCounts({ groups: [] })).toEqual({ doing: 0, done: 0 })
    expect(filterSummaryGroups(groups, null)).toBe(groups)
    expect(filterSummaryGroups(groups, 'P600')).toEqual([g1])
    expect(filterSummaryGroups(groups, '不存在')).toEqual([])
  })

  it('countPendingLabs 只统计 done !== true 的送测项 / pendingOverview', () => {
    const lab = (done?: boolean | null): PendingLab => ({
      index: 0,
      lab: { lab_name: '材料实验室', requirement: '', date: '', time: '', done },
    })
    const active: PendingProject[] = [
      {
        project: 'P600',
        completed: false,
        record_count: 2,
        lab_count: 3,
        records: [
          { record: {} as never, labs: [lab(true), lab(false)] },
          { record: {} as never, labs: [lab(undefined)] },
        ],
      },
      {
        project: 'P700',
        completed: false,
        record_count: 1,
        lab_count: 1,
        records: [{ record: {} as never, labs: [lab(null)] }],
      },
    ]
    expect(countPendingLabs({ active })).toBe(3)
    expect(countPendingLabs({ active: [] })).toBe(0)
    expect(pendingOverview({ active })).toEqual({ projects: 2, records: 3, labs: 4 })
    expect(pendingOverview({ active: [] })).toEqual({ projects: 0, records: 0, labs: 0 })
    const completed: PendingProject[] = [
      {
        project: 'P700',
        completed: true,
        record_count: 1,
        lab_count: 2,
        records: [],
      },
    ]
    expect(pendingOverview({ active, completed })).toEqual({ projects: 3, records: 4, labs: 6 })
  })

  it('summarizeSummaryGroups 汇总所选项目/全部项目的概览数据', () => {
    const g1: SummaryGroup = {
      project: 'P600',
      total: 3,
      photo_count: 1,
      lab_count: 2,
      report_count: 1,
      doing: [{} as RecordCard, {} as RecordCard],
      done: [{} as RecordCard],
    }
    const g2: SummaryGroup = {
      project: 'P700',
      total: 2,
      photo_count: 2,
      lab_count: 4,
      report_count: 2,
      doing: [],
      done: [{} as RecordCard, {} as RecordCard],
    }
    expect(summarizeSummaryGroups([g1, g2])).toEqual({
      total: 5,
      doing: 2,
      done: 3,
      photo: 3,
      labs: 6,
      reports: 3,
    })
    expect(summarizeSummaryGroups([])).toEqual({ total: 0, doing: 0, done: 0, photo: 0, labs: 0, reports: 0 })
  })

  it('SUMMARY_RANGES / summaryDaysOfRange 与主界面、统计页共用时间范围', () => {
    expect(SUMMARY_RANGES.map((r) => r.label)).toEqual(['全部', '一个月', '两周', '一周', '昨天'])
    expect(summaryDaysOfRange('全部')).toBeNull()
    expect(summaryDaysOfRange('一个月')).toBe(30)
    expect(summaryDaysOfRange('两周')).toBe(14)
    expect(summaryDaysOfRange('一周')).toBe(7)
    expect(summaryDaysOfRange('昨天')).toBe(1)
    expect(summaryDaysOfRange('不存在')).toBeNull()
  })
})

describe('侧边栏角标：pendingLabsOf 统计全部记录里未完成送测项', () => {
  const lab = (done?: boolean | null): LabRecord => ({
    lab_name: '材料实验室',
    requirement: '',
    date: '',
    time: '',
    done,
  })
  it('done === true 以外的送测项都计入', () => {
    const records = [
      { lab_records: [lab(true), lab(false)] },
      { lab_records: [lab(undefined), lab(null)] },
      { lab_records: [] },
    ]
    expect(pendingLabsOf(records)).toBe(3)
    expect(pendingLabsOf([])).toBe(0)
  })
})

describe('记录显示方案 B（项目分组 + 送测摘要 + 明细）', () => {
  const lab = (l: Partial<LabRecord>): LabRecord => ({
    lab_name: '材料实验室',
    requirement: '',
    date: '',
    time: '',
    ...l,
  })
  const rec = (r: Partial<RecordItem>): RecordItem => ({
    project: '重汽',
    part_no: 'NR001',
    sample_type: '内部',
    test_name: '整车耐久',
    date: '2026-12-01',
    project_no: 'P-1',
    status: '未失效',
    photo: false,
    send: false,
    report: false,
    lab_records: [],
    id: 'id-' + Math.random(),
    category: '进行中',
    display_name: '重汽 NR001 整车耐久',
    ...r,
  })

  it('sampleTypeClass 三类样品标签', () => {
    expect(sampleTypeClass('内部')).toBe('int')
    expect(sampleTypeClass('客户返回件')).toBe('ret')
    expect(sampleTypeClass('VAVE')).toBe('vave')
    expect(sampleTypeClass('其他类型')).toBe('int')
  })

  it('labStatsOf 统计总数 / 完成 / 待完成 / 异常 / 最晚完成日期', () => {
    expect(labStatsOf(undefined)).toEqual({ total: 0, done: 0, pending: 0, abnormal: 0, latest: '' })
    const labs = [
      lab({ done: true, done_date: '2026-09-05', result: 'abnormal', problem: '电腐蚀' }),
      lab({ done: true, done_date: '2026-09-08', result: 'normal' }),
      lab({ done: false, done_date: '2026-09-30', result: 'abnormal' }),
      lab({ done: true, done_date: '', result: null }),
    ]
    expect(labStatsOf(labs)).toEqual({ total: 4, done: 3, pending: 1, abnormal: 1, latest: '2026-09-08' })
  })

  it('completionDateOf 优先 report_date，否则取送测最晚完成日期', () => {
    const labs = [
      lab({ done: true, done_date: '2026-09-04' }),
      lab({ done: true, done_date: '2026-09-08' }),
      lab({ done: false, done_date: '2026-09-30' }),
    ]
    expect(completionDateOf({ report_date: '2026-09-01', lab_records: labs })).toBe('2026-09-01')
    expect(completionDateOf({ report_date: '  ', lab_records: labs })).toBe('2026-09-08')
    expect(completionDateOf({ report_date: null, lab_records: [] })).toBe('')
  })

  it('groupRecordsByProject 保持项目首次出现顺序与组内顺序，并统计失效条数', () => {
    const a = rec({ id: 'a', project: '重汽', status: '失效' })
    const b = rec({ id: 'b', project: '岚图' })
    const c = rec({ id: 'c', project: '重汽' })
    const d = rec({ id: 'd', project: '  ', status: '失效' })
    const groups = groupRecordsByProject([a, b, c, d])
    expect(groups.map((g) => g.project)).toEqual(['重汽', '岚图', ''])
    expect(groups[0].records.map((r) => r.id)).toEqual(['a', 'c'])
    expect(groups[0].failedCount).toBe(1)
    expect(groups[1].failedCount).toBe(0)
    expect(groups[2].failedCount).toBe(1)
    expect(groupRecordsByProject([])).toEqual([])
  })
})
describe('主界面筛选与状态徽章辅助', () => {
  const makeRecord = (over: Partial<RecordItem> = {}): RecordItem => ({
    project: 'NDE36',
    part_no: 'PN-100',
    sample_type: '内部',
    test_name: '盐雾试验',
    date: '2026-12-10',
    project_no: 'P-001',
    status: STATUS_ACTIVE,
    photo: true,
    send: true,
    report: true,
    lab_records: [],
    id: 'rec-1',
    category: CATEGORY_DONE,
    display_name: 'NDE36 PN-100 盐雾试验',
    ...over,
  })

  it('progressBadgesOf 返回带状态的文字', () => {
    const badges = progressBadgesOf({ photo: true, send: false, report: false })
    expect(badges.map((b) => b.text)).toEqual(['已拍照', '待送测', '待报告'])
    expect(badges.map((b) => b.on)).toEqual([true, false, false])
  })

  it('recordMatchesKeyword 覆盖件号、项目号与送测信息', () => {
    const r = makeRecord({
      lab_records: [{ lab_name: '材料实验室', requirement: '盐雾 480h', date: '2026-12-11', time: '09:00' }],
    })
    expect(recordMatchesKeyword(r, 'pn-100')).toBe(true)
    expect(recordMatchesKeyword(r, 'P-001')).toBe(true)
    expect(recordMatchesKeyword(r, '480h')).toBe(true)
    expect(recordMatchesKeyword(r, '不存在')).toBe(false)
    expect(recordMatchesKeyword(r, '   ')).toBe(true)
  })

  it('recordMatchesQuickFilter 使用真实数据字段', () => {
    const pending = makeRecord({ lab_records: [{ lab_name: 'A', requirement: '', date: '', time: '', done: false }] })
    const abnormal = makeRecord({ lab_records: [{ lab_name: 'B', requirement: '', date: '', time: '', done: true, result: 'abnormal' }] })
    expect(hasPendingLab(pending)).toBe(true)
    expect(hasAbnormalLab(abnormal)).toBe(true)
    expect(recordMatchesQuickFilter(pending, 'pending')).toBe(true)
    expect(recordMatchesQuickFilter(pending, 'abnormal')).toBe(false)
    expect(recordMatchesQuickFilter(abnormal, 'abnormal')).toBe(true)
    expect(recordMatchesQuickFilter(makeRecord({ status: STATUS_FAILED }), 'failed')).toBe(true)
    expect(recordMatchesQuickFilter(makeRecord({ manually_completed: true }), 'manual')).toBe(true)
    expect(recordMatchesQuickFilter(makeRecord(), 'all')).toBe(true)
  })

  it('recordMatchesFilter 组合项目/状态/关键词/快捷筛选', () => {
    const r = makeRecord({ status: STATUS_FAILED })
    expect(recordMatchesFilter(r, { project: 'NDE36', status: STATUS_FAILED, keyword: '盐雾', quick: 'failed' })).toBe(true)
    expect(recordMatchesFilter(r, { project: 'P600' })).toBe(false)
    expect(recordMatchesFilter(r, { status: STATUS_ACTIVE })).toBe(false)
  })

  it('recentProjectsOf 按日期倒序去重并限制数量', () => {
    const rows = [
      makeRecord({ id: '1', project: 'A', date: '2026-12-01' }),
      makeRecord({ id: '2', project: 'B', date: '2026-12-05' }),
      makeRecord({ id: '3', project: 'A', date: '2026-12-08' }),
      makeRecord({ id: '4', project: 'C', date: '2026-12-03' }),
      makeRecord({ id: '5', project: 'D', date: '2026-12-02' }),
      makeRecord({ id: '6', project: 'E', date: '2026-11-30' }),
    ]
    expect(recentProjectsOf(rows, 3)).toEqual(['A', 'B', 'C'])
  })
})

describe('记录卡片显示设置', () => {
  it('默认全部开启，精简模式关闭次要字段', () => {
    expect(countEnabledCardFields(DEFAULT_CARD_FIELDS)).toBe(RECORD_CARD_FIELDS.length)
    expect(COMPACT_CARD_FIELDS.sampleType).toBe(false)
    expect(COMPACT_CARD_FIELDS.projectNo).toBe(false)
    expect(COMPACT_CARD_FIELDS.detailToggle).toBe(false)
    expect(COMPACT_CARD_FIELDS.date).toBe(true)
    expect(countEnabledCardFields(COMPACT_CARD_FIELDS)).toBeLessThan(RECORD_CARD_FIELDS.length)
  })

  it('分组覆盖所有可配置字段且不重复', () => {
    const keys = CARD_FIELD_GROUPS.flatMap((g) => g.fields.map((f) => f.key))
    expect(new Set(keys).size).toBe(keys.length)
    expect([...keys].sort()).toEqual([...RECORD_CARD_FIELDS].sort())
  })

  it('normalizeCardFields 对损坏输入回退默认，仅接受布尔值', () => {
    expect(normalizeCardFields(null)).toEqual(DEFAULT_CARD_FIELDS)
    expect(normalizeCardFields([])).toEqual(DEFAULT_CARD_FIELDS)
    expect(normalizeCardFields({ report: false, manual: 'no', unknown: false })).toEqual({
      ...DEFAULT_CARD_FIELDS,
      report: false,
    })
  })

  it('sameCardFields 比较完整字段表', () => {
    expect(sameCardFields(DEFAULT_CARD_FIELDS, { ...DEFAULT_CARD_FIELDS })).toBe(true)
    expect(sameCardFields(DEFAULT_CARD_FIELDS, COMPACT_CARD_FIELDS)).toBe(false)
  })
})
