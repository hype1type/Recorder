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

/** 返回 `data:image/jpeg;base64,...`；无图返回 null。 */
export function failureImageGet(record: RecordItem): Promise<string | null> {
  return invoke('failure_image_get', { record })
}

export function recordExport(id: string, baseDir: string): Promise<ExportResult> {
  return invoke('record_export', { id, baseDir })
}