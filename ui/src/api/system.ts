import { invoke } from '@tauri-apps/api/core'
import type { Bootstrap, FormInput, Snapshot, UpsertOutcome } from './types'

/** 全局启动数据：常量列表、项目、项目号记忆、数据目录等。 */
export function appBootstrap(): Promise<Bootstrap> {
  return invoke('app_bootstrap')
}

export function snapshot(): Promise<Snapshot> {
  return invoke('snapshot')
}

export function projectNoRemember(project: string, value: string): Promise<boolean> {
  return invoke('project_no_remember', { project, value })
}

export function projectCustomAdd(name: string): Promise<Snapshot> {
  return invoke('project_custom_add', { name })
}

export function projectCustomRemove(name: string): Promise<Snapshot> {
  return invoke('project_custom_remove', { name })
}

export function failureNoteGet(form: FormInput): Promise<string> {
  return invoke('failure_note_get', { form })
}

export function formSetFailure(
  form: FormInput,
  note: string,
): Promise<UpsertOutcome | null> {
  return invoke('form_set_failure', { form, note })
}

export function pathExists(path: string): Promise<boolean> {
  return invoke('path_exists', { path })
}

export function openPath(path: string): Promise<void> {
  return invoke('open_path', { path })
}

export function wordDefaultName(
  isOil: boolean,
  project: string,
  firstTestItem: string,
  receiveDate: string,
): Promise<string> {
  return invoke('word_default_name', { isOil, project, firstTestItem, receiveDate })
}