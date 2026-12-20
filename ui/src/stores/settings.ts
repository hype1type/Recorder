import { defineStore } from 'pinia'
import { reactive } from 'vue'
import {
  CARD_FIELDS_STORAGE_KEY,
  DEFAULT_CARD_FIELDS,
  normalizeCardFields,
  sameCardFields,
  type RecordCardFields,
} from '../ui/settings'

function loadCardFields(): RecordCardFields {
  try {
    const raw = localStorage.getItem(CARD_FIELDS_STORAGE_KEY)
    if (!raw) return { ...DEFAULT_CARD_FIELDS }
    return normalizeCardFields(JSON.parse(raw))
  } catch {
    return { ...DEFAULT_CARD_FIELDS }
  }
}

function persistCardFields(fields: RecordCardFields): void {
  try {
    localStorage.setItem(CARD_FIELDS_STORAGE_KEY, JSON.stringify(normalizeCardFields(fields)))
  } catch {
    // 本地存储不可用时保持内存生效，不影响本次使用
  }
}

/**
 * 界面偏好设置（仅本地 localStorage，不进入 memory.json）。
 * 当前包含「记录卡片显示字段」：RecordRow 通过 props.fields 读取。
 */
export const useUiSettingsStore = defineStore('uiSettings', () => {
  const cardFields = reactive<RecordCardFields>(loadCardFields())

  /** 保存一组完整字段；返回是否发生了实际变化。 */
  function saveCardFields(next: RecordCardFields): boolean {
    const normalized = normalizeCardFields(next)
    if (sameCardFields(cardFields, normalized)) return false
    Object.assign(cardFields, normalized)
    persistCardFields(cardFields)
    return true
  }

  /** 恢复全部字段显示。 */
  function resetCardFields(): void {
    saveCardFields({ ...DEFAULT_CARD_FIELDS })
  }

  return { cardFields, saveCardFields, resetCardFields }
})