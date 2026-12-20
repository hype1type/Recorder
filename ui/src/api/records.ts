import { invoke } from '@tauri-apps/api/core'
import type {
  ExportResult,
  FormInput,
  ImageAction,
  LabPrefill,
  RecordItem,
  UpsertOutcome,
} from './types'

export function recordGet(id: string): Promise<RecordItem> {
  return invoke('record_get', { id })
}

export function formUpsert(form: FormInput): Promise<UpsertOutcome | null> {
  return invoke('form_upsert', { form })
}

export function labPrefill(form: FormInput, labName: string): Promise<LabPrefill | null> {
  return invoke('lab_prefill', { form, labName })
}

export function labAddFromForm(
  form: FormInput,
  labName: string,
  requirement: string,
  date: string,
): Promise<boolean> {
  return invoke('lab_add_from_form', { form, labName, requirement, date })
}

export function recordSave(record: RecordItem, imageAction: ImageAction): Promise<RecordItem> {
  return invoke('record_save', { record, imageAction })
}

export function recordDelete(id: string): Promise<void> {
  return invoke('record_delete', { id })
}

export function recordSetReportDate(id: string, date: string): Promise<RecordItem> {
  return invoke('record_set_report_date', { id, date })
}

export function recordMoveToDone(id: string): Promise<RecordItem> {
  return invoke('record_move_to_done', { id })
}

/** 撤销拖拽完成：用拖拽前快照精确还原记录。 */
export function recordRestore(record: RecordItem): Promise<RecordItem> {
  return invoke('record_restore', { record })
}

/** 返回 `data:image/jpeg;base64,...`；无图返回 null。 */
export function failureImageGet(record: RecordItem): Promise<string | null> {
  return invoke('failure_image_get', { record })
}

export function recordExport(id: string, baseDir: string): Promise<ExportResult> {
  return invoke('record_export', { id, baseDir })
}

/** 将记录导出为 Excel（.xlsx，记录汇总 + 送测明细），返回实际保存路径。 */
export function recordExportExcel(ids: string[], outPath: string): Promise<string> {
  return invoke('record_export_excel', { ids, outPath })
}