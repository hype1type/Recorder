import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import type { Bootstrap, PanelView, Snapshot } from '../api/types'
import * as systemApi from '../api/system'
import * as labsApi from '../api/labs'

/** 主窗口共享状态：启动常量 + 记录快照 + 右侧两块列表。 */
export const useAppStore = defineStore('app', () => {
  const bootstrap = ref<Bootstrap | null>(null)
  const snap = ref<Snapshot>({ records: [], projects: [], projectNumbers: {} })
  const panel = ref<PanelView>({ progress: [], done: [] })
  const sortMode = ref<'time' | 'project'>('time')
  const ready = ref(false)

  const projects = computed(() => snap.value.projects)
  const projectNumbers = computed(() => snap.value.projectNumbers)
  const records = computed(() => snap.value.records)

  async function refreshPanel(): Promise<void> {
    panel.value = await labsApi.panelQuery(sortMode.value)
  }

  /** 重新拉取快照与列表（任何写操作之后调用）。 */
  async function refresh(): Promise<void> {
    snap.value = await systemApi.snapshot()
    await refreshPanel()
  }

  /** 直接用命令返回的快照更新（project_custom_add/remove）。 */
  async function applySnapshot(s: Snapshot): Promise<void> {
    snap.value = s
    await refreshPanel()
  }

  async function setSort(mode: 'time' | 'project'): Promise<void> {
    sortMode.value = mode
    await refreshPanel()
  }

  async function init(): Promise<void> {
    if (ready.value) return
    bootstrap.value = await systemApi.appBootstrap()
    await refresh()
    ready.value = true
  }

  return {
    bootstrap,
    snap,
    panel,
    sortMode,
    ready,
    projects,
    projectNumbers,
    records,
    init,
    refresh,
    refreshPanel,
    applySnapshot,
    setSort,
  }
})