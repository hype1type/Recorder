/** 日期工具：纯前端展示用（业务规则在 Rust recorder-core，不在此重复）。 */

export function pad2(n: number): string {
  return n < 10 ? `0${n}` : `${n}`
}

export function fmtYmd(d: Date): string {
  return `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())}`
}

export function todayStr(): string {
  return fmtYmd(new Date())
}

export function addDaysStr(dateStr: string, days: number): string {
  const d = parseYmd(dateStr)
  if (!d) return dateStr
  d.setDate(d.getDate() + days)
  return fmtYmd(d)
}

/** 解析 YYYY-MM-DD 为本地日期（非法返回 null）。 */
export function parseYmd(s: string | null | undefined): Date | null {
  if (!s) return null
  const m = /^(\d{4})-(\d{1,2})-(\d{1,2})$/.exec(s.trim())
  if (!m) return null
  const y = Number(m[1])
  const mo = Number(m[2]) - 1
  const d = Number(m[3])
  const dt = new Date(y, mo, d)
  if (dt.getFullYear() !== y || dt.getMonth() !== mo || dt.getDate() !== d) return null
  return dt
}

export interface DayCell {
  /** YYYY-MM-DD */
  date: string
  /** 月内第几天 1..31 */
  day: number
  /** 从 1 开始的行内/网格序号（用于判断日格是否在一周首列，仅样式用途） */
  col: number
}

/**
 * 生成某月的日历网格（对应原版 CalendarPopup.render_days）：
 * 周日开头，仅显示本月日期，月初不足的位置用 null 占位，行数按需（4~6 行）。
 */
export function buildMonth(year: number, month0: number): (DayCell | null)[][] {
  const first = new Date(year, month0, 1)
  const offset = first.getDay() // 0=周日
  const daysInMonth = new Date(year, month0 + 1, 0).getDate()
  const cells: (DayCell | null)[] = []
  for (let i = 0; i < offset; i++) cells.push(null)
  for (let d = 1; d <= daysInMonth; d++) {
    const date = `${year}-${pad2(month0 + 1)}-${pad2(d)}`
    cells.push({ date, day: d, col: (offset + d - 1) % 7 })
  }
  while (cells.length % 7 !== 0) cells.push(null)
  const weeks: (DayCell | null)[][] = []
  for (let i = 0; i < cells.length; i += 7) weeks.push(cells.slice(i, i + 7))
  return weeks
}

export function shiftMonth(year: number, month0: number, delta: number): [number, number] {
  const d = new Date(year, month0 + delta, 1)
  return [d.getFullYear(), d.getMonth()]
}

export function yesterdayStr(): string {
  return addDaysStr(todayStr(), -1)
}