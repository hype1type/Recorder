import { invoke } from '@tauri-apps/api/core'
import type {
  PanelView,
  SendPendingView,
  SummaryView,
  WindowContext,
} from './types'

export function panelQuery(sortMode: 'time' | 'project'): Promise<PanelView> {
  return invoke('panel_query', { sortMode })
}

export function summaryQuery(days: number | null): Promise<SummaryView> {
  return invoke('summary_query', { days })
}

export function sendPendingQuery(
  pendingOnly: boolean,
  category: string | null,
): Promise<SendPendingView> {
  return invoke('send_pending_query', { pendingOnly, category })
}

export function sendPendingSetRetrieved(
  recordId: string,
  labIndex: number,
  retrieved: boolean,
  pendingOnly: boolean,
  category: string | null,
): Promise<SendPendingView> {
  return invoke('send_pending_set_retrieved', {
    recordId,
    labIndex,
    retrieved,
    pendingOnly,
    category,
  })
}

/**
 * 打开独立窗口。kind='summary' 时 label 为 '全部记录统计'/'一个月'/…，days 为 null/30/14/7/1；
 * kind='send-pending' 单例窗口。返回新窗口 label。
 */
export function openWindow(
  kind: 'summary' | 'send-pending',
  label: string,
  days: number | null = null,
): Promise<string> {
  return invoke('open_window', { kind, label, days })
}

export function windowContext(label: string): Promise<WindowContext | null> {
  return invoke('window_context', { label })
}