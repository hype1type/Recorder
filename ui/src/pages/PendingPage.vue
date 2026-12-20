<script setup lang="ts">
/**
 * 送测中页面（侧边栏多页面之一，方案 C：时间轴项目卡，宽屏两列）。
 *
 * 顶部「待完成 N」+ 筛选条（全部 / 待完成 / 分类），主体按项目分组渲染时间轴卡片；
 * 勾选「已取回」直接写回后端并用返回视图刷新；点记录打开编辑弹窗。
 * 数据读写全部经 api/labs.ts，编辑保存后 emit('changed') 让外壳刷新共享快照。
 */
import { computed, onMounted, ref } from 'vue'
import { ElMessageBox } from 'element-plus'
import type { RecordItem, SendPendingView } from '../api/types'
import { sendPendingQuery, sendPendingSetRetrieved } from '../api/labs'
import { useAppStore } from '../stores/app'
import { pendingLabsOf, pendingOverview } from '../ui/format'
import { todayStr } from '../ui/date'
import EditRecordDialog from '../components/EditRecordDialog.vue'
import PendingProjectCard from '../components/PendingProjectCard.vue'

const emit = defineEmits<{ (e: 'changed'): void }>()

const store = useAppStore()
const today = todayStr()
const DEFAULT_CATEGORIES = ['材料', '轴承', '线切割', '化学', '测量', '其他']

const categories = computed<string[]>(() =>
  store.bootstrap?.pendingCategories?.length ? store.bootstrap.pendingCategories : DEFAULT_CATEGORIES,
)
const pendingCount = computed(() => pendingLabsOf(store.records))

const pendingOnly = ref(false)
const category = ref<string | null>(null)
const view = ref<SendPendingView | null>(null)
const editRecord = ref<RecordItem | null>(null)
let loadSeq = 0

const overview = computed(() =>
  view.value ? pendingOverview(view.value) : { projects: 0, records: 0, labs: 0 },
)

async function load(): Promise<void> {
  const seq = ++loadSeq
  try {
    const res = await sendPendingQuery(pendingOnly.value, category.value)
    if (seq === loadSeq) view.value = res
  } catch (e) {
    if (seq === loadSeq) await ElMessageBox.alert(String(e), '加载失败', { type: 'error' })
  }
}

onMounted(() => {
  void load()
})

function showAll(): void {
  pendingOnly.value = false
  category.value = null
  void load()
}

function showPendingOnly(): void {
  pendingOnly.value = true
  category.value = null
  void load()
}

function pickCategory(c: string): void {
  pendingOnly.value = true
  category.value = category.value === c ? null : c
  void load()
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
  emit('changed')
}

async function onSilentSaved(): Promise<void> {
  await load()
  emit('changed')
  if (editRecord.value && view.value) {
    const id = editRecord.value.id
    for (const p of [...view.value.active, ...view.value.completed]) {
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
  <section class="page-pane" data-page="pending">
    <div class="page-head">
      <h1 class="page-title">送测中</h1>
      <span class="page-sub">按项目跟进实验室进度与异常处理</span>
      <span class="sp"></span>
      <span class="count-pill warn" data-testid="sp-head-count">待完成 {{ pendingCount }}</span>
    </div>

    <div class="card p-filterbar">
      <div class="p-tabs">
        <button
          type="button"
          class="p-tab"
          :class="{ on: !pendingOnly && !category }"
          data-testid="sp-all"
          @click="showAll"
        >
          全部
        </button>
        <button
          type="button"
          class="p-tab"
          :class="{ on: pendingOnly && !category }"
          data-testid="sp-pending-only"
          @click="showPendingOnly"
        >
          待完成
        </button>
      </div>
      <span class="p-sep"></span>
      <div class="p-cats">
        <button
          v-for="c in categories"
          :key="c"
          type="button"
          class="p-cat"
          :class="{ on: pendingOnly && category === c }"
          :data-testid="'sp-cat-' + c"
          @click="pickCategory(c)"
        >
          {{ c }}
        </button>
      </div>
      <span class="sp"></span>
      <span v-if="view" class="p-count" data-testid="sp-count">
        共 {{ overview.projects }} 个项目 · {{ overview.records }} 件 · {{ overview.labs }} 项
      </span>
    </div>

    <div class="p-body" data-testid="sp-body">
      <template v-if="view">
        <div v-if="isEmptyShown()" class="p-empty" data-testid="sp-empty">
          <span class="ic">
            <svg width="18" height="18" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round">
              <path d="M2.5 10.5 4.2 4a1.4 1.4 0 0 1 1.3-1h7a1.4 1.4 0 0 1 1.3 1l1.7 6.5v3a1.4 1.4 0 0 1-1.4 1.4H3.9a1.4 1.4 0 0 1-1.4-1.4z" />
              <path d="M2.5 10.5h3.4l.9 1.6h4.4l.9-1.6h3.4" />
            </svg>
          </span>
          <span>{{ pendingOnly ? '暂无待完成的送测项目' : '暂无送测记录' }}</span>
        </div>

        <template v-else>
          <div v-if="view.active.length" class="p-cols">
            <PendingProjectCard
              v-for="p in view.active"
              :key="'a-' + p.project"
              :project="p"
              :today="today"
              @edit="openEdit"
              @retrieved="onRetrievedChange"
            />
          </div>

          <template v-if="!pendingOnly && view.has_completed">
            <div class="p-done-sec" data-testid="sp-completed-title">
              <i class="sdot"></i>已完成项目 · {{ view.completed.length }}
            </div>
            <div v-if="view.completed.length" class="p-cols">
              <PendingProjectCard
                v-for="p in view.completed"
                :key="'c-' + p.project"
                :project="p"
                :today="today"
                @edit="openEdit"
                @retrieved="onRetrievedChange"
              />
            </div>
          </template>
        </template>
      </template>
    </div>

    <EditRecordDialog
      v-if="editRecord"
      :key="editRecord.id"
      :record="editRecord"
      @saved="onSaved"
      @silent-saved="onSilentSaved"
      @close="editRecord = null"
    />
  </section>
</template>

<style scoped>
.card {
  background: var(--color-surface);
  border: 1px solid var(--color-border-subtle);
  border-radius: 12px;
  box-shadow: var(--shadow-sm);
}
.p-filterbar {
  flex: none;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 7px 10px;
  min-width: 0;
  overflow: hidden;
}
.p-tabs {
  flex: none;
  display: inline-flex;
  align-items: center;
  background: var(--color-surface-muted);
  border-radius: 999px;
  padding: 2px;
  gap: 1px;
}
.p-tab {
  height: 23px;
  padding: 0 11px;
  border: none;
  border-radius: 999px;
  background: transparent;
  font-family: inherit;
  font-size: 11.5px;
  color: var(--color-text-muted);
  white-space: nowrap;
  cursor: pointer;
}
.p-tab:hover {
  color: var(--color-text);
}
.p-tab.on {
  background: #fff;
  color: var(--color-accent-deep);
  font-weight: 700;
  box-shadow: var(--shadow-sm);
}
.p-sep {
  width: 1px;
  height: 15px;
  flex: none;
  background: var(--color-border-light);
  margin: 0 2px;
}
.p-cats {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  flex-wrap: nowrap;
  min-width: 0;
  overflow: hidden;
}
.p-cat {
  height: 23px;
  padding: 0 8px;
  border: none;
  border-radius: 999px;
  background: transparent;
  font-family: inherit;
  font-size: 11.5px;
  color: var(--color-text-muted);
  white-space: nowrap;
  cursor: pointer;
}
.p-cat:hover {
  background: var(--color-surface-muted);
  color: var(--color-text);
}
.p-cat.on {
  background: var(--color-accent-soft-subtle);
  color: var(--color-accent-deep);
  font-weight: 700;
  box-shadow: inset 0 0 0 1px var(--color-accent-border);
}
.p-filterbar .sp {
  flex: 1;
  min-width: 4px;
}
.p-count {
  flex: none;
  font-size: 11px;
  color: var(--color-text-faint);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.p-body {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 1px 2px 6px 0;
}
/* 宽屏两列瀑布流（按卡片自然高度排布，避免高度差造成的整行空白）；窄窗单列，对齐 Demo。
   外层 p-body 负责纵向滚动，内层 .p-cols 高度自适应，多列不会产生横向溢出。 */
.p-cols {
  columns: 1;
  column-gap: 10px;
}
.p-cols :deep(.pc-card) {
  display: inline-block;
  width: 100%;
  vertical-align: top;
  break-inside: avoid;
  margin-bottom: 10px;
}
.p-cols :deep(.pc-card:last-child) {
  margin-bottom: 0;
}
@media (min-width: 1101px) {
  .p-cols {
    columns: 2;
  }
}
.p-done-sec {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 4px 2px 0;
  font-size: 12px;
  font-weight: 700;
  color: var(--color-success);
}
.p-done-sec .sdot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--color-success);
  flex: none;
}
.p-done-sec::after {
  content: '';
  flex: 1;
  height: 1px;
  background: #d5e9de;
  margin-left: 4px;
}
.p-empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 8px;
  padding: 52px 12px;
  border: 1px dashed var(--color-border);
  border-radius: 12px;
  background: var(--color-surface-subtle);
  color: var(--color-text-faint);
  font-size: 12px;
}
.p-empty .ic {
  width: 38px;
  height: 38px;
  border-radius: 50%;
  display: grid;
  place-items: center;
  background: var(--color-surface-muted);
  color: var(--color-text-faint);
}
</style>