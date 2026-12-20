<script setup lang="ts">
/**
 * "送测中"独立窗口（label: send-pending，单例，方案 C：时间轴进度）。
 *
 * 顶部筛选胶囊：全部 / 待完成 / 按实验室分类；标题栏右侧「待完成 N」。
 * 主体按项目分组渲染时间轴卡片（PendingProjectCard），底部单独列出已完成项目。
 */
import { computed, onMounted, ref } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { ElMessageBox } from 'element-plus'
import type { RecordItem, SendPendingView } from '../api/types'
import { sendPendingQuery, sendPendingSetRetrieved, windowContext } from '../api/labs'
import { getBootstrap } from '../stores/bootstrap'
import { countPendingLabs, pendingOverview } from '../ui/format'
import { todayStr } from '../ui/date'
import EditRecordDialog from '../components/EditRecordDialog.vue'
import PendingProjectCard from '../components/PendingProjectCard.vue'
import TitleBar from '../components/TitleBar.vue'

const win = getCurrentWindow()
const label = win.label
const today = todayStr()

const categories = ref<string[]>(['材料', '轴承', '线切割', '化学', '测量', '其他'])
const pendingOnly = ref(false)
const category = ref<string | null>(null)
const view = ref<SendPendingView | null>(null)
const editRecord = ref<RecordItem | null>(null)

const ctxReady = ref(false)

const pendingCount = computed(() => (view.value ? countPendingLabs(view.value) : 0))
const overview = computed(() => pendingOverview(view.value ?? { active: [] }))

async function load(): Promise<void> {
  try {
    if (!ctxReady.value) {
      await windowContext(label)
      ctxReady.value = true
    }
    view.value = await sendPendingQuery(pendingOnly.value, category.value)
  } catch (e) {
    await ElMessageBox.alert(String(e), '加载失败', { type: 'error' })
  }
}

onMounted(async () => {
  try {
    const b = await getBootstrap()
    if (b.pendingCategories?.length) categories.value = b.pendingCategories
  } catch {
    // 使用默认分类
  }
  await load()
})

async function showAll(): Promise<void> {
  pendingOnly.value = false
  category.value = null
  await load()
}

async function togglePendingOnly(): Promise<void> {
  pendingOnly.value = !pendingOnly.value
  category.value = null
  await load()
}

async function pickCategory(c: string): Promise<void> {
  pendingOnly.value = true
  category.value = c
  await load()
}

async function onRetrievedChange(recordId: string, labIndex: number, checked: boolean): Promise<void> {
  try {
    view.value = await sendPendingSetRetrieved(
      recordId,
      labIndex,
      checked,
      pendingOnly.value,
      category.value,
    )
  } catch (e) {
    await ElMessageBox.alert(String(e), '保存失败', { type: 'error' })
  }
}

function openEdit(record: RecordItem): void {
  editRecord.value = record
}

async function onSaved(): Promise<void> {
  editRecord.value = null
  await load()
}

async function onSilentSaved(): Promise<void> {
  await load()
  if (editRecord.value && view.value) {
    const id = editRecord.value.id
    const all = [...view.value.active, ...view.value.completed]
    for (const p of all) {
      for (const pr of p.records) {
        if (pr.record.id === id) editRecord.value = pr.record
      }
    }
  }
}

function isEmptyShown(): boolean {
  const v = view.value
  if (!v) return false
  return v.active.length === 0 && (pendingOnly.value || !v.has_completed)
}
</script>

<template>
  <div class="win-shell sp-win">
    <TitleBar title="送测中" :brand="false">
      <template #actions>
        <span v-if="pendingCount > 0" class="tb-pill on">待完成 {{ pendingCount }}</span>
      </template>
    </TitleBar>

    <header class="p-filters">
      <button
        type="button"
        class="p-tab soft"
        :class="{ on: !pendingOnly && !category }"
        data-testid="sp-all"
        @click="showAll"
      >
        全部
      </button>
      <button
        type="button"
        class="p-tab soft"
        :class="{ on: pendingOnly && !category }"
        data-testid="sp-pending-only"
        @click="togglePendingOnly"
      >
        待完成
      </button>
      <span class="p-sep"></span>
      <button
        v-for="c in categories"
        :key="c"
        type="button"
        class="p-tab soft"
        :class="{ on: pendingOnly && category === c }"
        :data-testid="'sp-cat-' + c"
        @click="pickCategory(c)"
      >
        {{ c }}
      </button>
      <span class="tb-spacer"></span>
      <span v-if="view" class="p-count" data-testid="sp-count">
        共 {{ overview.projects }} 个项目 · {{ overview.records }} 件 · {{ overview.labs }} 项
      </span>
    </header>

    <main class="p-body" data-testid="sp-body">
      <template v-if="view">
        <div v-if="isEmptyShown()" class="sp-empty" data-testid="sp-empty">
          {{ pendingOnly ? '暂无待完成的送测项目' : '暂无送测记录' }}
        </div>

        <template v-else>
          <PendingProjectCard
            v-for="p in view.active"
            :key="'a-' + p.project"
            :project="p"
            :today="today"
            @edit="openEdit"
            @retrieved="onRetrievedChange"
          />

          <template v-if="!pendingOnly && view.has_completed">
            <div class="done-sec" data-testid="sp-completed-title">
              <i class="bar"></i>已完成项目<span class="done-n">{{ view.completed.length }}</span>
            </div>
            <PendingProjectCard
              v-for="p in view.completed"
              :key="'c-' + p.project"
              :project="p"
              :today="today"
              @edit="openEdit"
              @retrieved="onRetrievedChange"
            />
          </template>
        </template>
      </template>
    </main>

    <EditRecordDialog
      v-if="editRecord"
      :key="editRecord.id"
      :record="editRecord"
      @saved="onSaved"
      @silent-saved="onSilentSaved"
      @close="editRecord = null"
    />
  </div>
</template>

<style scoped>
.sp-win {
  display: flex;
  flex-direction: column;
}
.tb-pill {
  display: inline-flex;
  align-items: center;
  height: 22px;
  padding: 0 10px;
  margin-right: 6px;
  border-radius: 999px;
  font-size: 11px;
  font-weight: 700;
  white-space: nowrap;
  background: var(--color-surface-muted);
  color: var(--color-text-muted);
}
.tb-pill.on {
  background: var(--color-warning-soft);
  color: var(--color-warning);
  box-shadow: inset 0 0 0 1px #efd9a0;
}
.p-filters {
  flex: none;
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 4px;
  padding: 8px 12px 4px;
}
.p-tab {
  height: 24px;
  padding: 0 11px;
  border-radius: 999px;
  border: 1px solid transparent;
  background: var(--color-accent-soft-subtle);
  color: var(--color-accent-deep);
  font-size: 11.5px;
  font-weight: 600;
  cursor: pointer;
  white-space: nowrap;
  transition: background-color 0.12s ease, box-shadow 0.12s ease;
}
.p-tab:hover {
  background: var(--color-accent-soft);
}
.p-tab.on {
  background: var(--color-accent-soft);
  color: var(--color-accent-deep);
  box-shadow: inset 0 0 0 1px var(--color-accent-border);
}
.p-sep {
  width: 1px;
  height: 14px;
  margin: 0 4px;
  background: var(--color-border);
  flex: none;
}
.tb-spacer {
  flex: 1 1 auto;
  min-width: 0;
}
.p-count {
  margin-left: auto;
  font-size: 11px;
  color: var(--color-text-faint);
  white-space: nowrap;
}
.p-body {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 9px;
  padding: 4px 12px 12px;
}
.p-body > * {
  flex-shrink: 0;
}
.sp-empty {
  padding: 36px 12px;
  text-align: center;
  color: var(--color-text-faint);
  font-size: 12.5px;
  background: #fff;
  border: 1px dashed var(--color-border);
  border-radius: 10px;
}
.done-sec {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 6px 2px 0;
  font-size: 11.5px;
  font-weight: 700;
  color: var(--color-success);
}
.done-sec .bar {
  width: 3px;
  height: 12px;
  border-radius: 2px;
  background: var(--color-success);
  flex: none;
}
.done-sec .done-n {
  min-width: 18px;
  height: 18px;
  padding: 0 6px;
  border-radius: 999px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  background: var(--color-success-soft);
  color: var(--color-success);
  font-size: 10.5px;
  font-weight: 700;
}
</style>