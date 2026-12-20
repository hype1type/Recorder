import { invoke } from '@tauri-apps/api/core'
import type { LabHistory, MailData, WordRequestData } from './types'

export interface ProjectInfoArgs {
  project?: string
  projectNo?: string
  partNo?: string
}

export function mailBuild(
  labName: string,
  info: ProjectInfoArgs,
  testName: string,
  requirement: string,
): Promise<MailData> {
  return invoke('mail_build', {
    labName,
    project: info.project ?? null,
    projectNo: info.projectNo ?? null,
    partNo: info.partNo ?? null,
    testName,
    requirement,
  })
}

/** 复制用正文（LabDialog.build_content），不依赖邮件数据/历史。 */
export function mailContent(
  labName: string,
  info: ProjectInfoArgs,
  requirement: string,
): Promise<string> {
  return invoke('mail_content', {
    labName,
    project: info.project ?? null,
    projectNo: info.projectNo ?? null,
    partNo: info.partNo ?? null,
    requirement,
  })
}

export function mailHistoryGet(labName: string): Promise<LabHistory> {
  return invoke('mail_history_get', { labName })
}

export function mailHistoryPush(
  labName: string,
  key: 'to' | 'cc',
  value: string,
): Promise<void> {
  return invoke('mail_history_push', { labName, key, value })
}

export function mailHistoryDelete(
  labName: string,
  key: 'to' | 'cc',
  values: string[],
): Promise<void> {
  return invoke('mail_history_delete', { labName, key, values })
}

export function mailAttachmentGet(
  labName: string,
  project: string,
  partNo: string,
): Promise<string | null> {
  return invoke('mail_attachment_get', { labName, project, partNo })
}

export function mailAttachmentSave(
  labName: string,
  project: string,
  partNo: string,
  path: string,
): Promise<void> {
  return invoke('mail_attachment_save', { labName, project, partNo, path })
}

export function mailOpen(mail: MailData): Promise<void> {
  return invoke('mail_open', { mail })
}

export function msgReplyOpen(msgPath: string, replyContent: string): Promise<void> {
  return invoke('msg_reply_open', { msgPath, replyContent })
}

export function wordExport(data: WordRequestData, outPath: string): Promise<string> {
  return invoke('word_export', { data, outPath })
}

export function measurementOpen(content: string): Promise<void> {
  return invoke('measurement_open', { content })
}

export function qtestOpen(
  project: string,
  testName: string,
  partNo: string,
  date: string,
): Promise<void> {
  return invoke('qtest_open', { project, testName, partNo, date })
}