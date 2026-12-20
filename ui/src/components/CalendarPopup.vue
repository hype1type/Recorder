<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { buildMonth, parseYmd, shiftMonth, todayStr, yesterdayStr } from '../ui/date'

/**
 * 日历弹层（对应原版 CalendarPopup）：周日开头、只显示本月日期、左下"昨天"按钮。
 * 由父组件放在 position:relative 容器内，绝对定位显示在触发按钮下方。
 */
const props = withDefaults(
  defineProps<{
    modelValue?: string | null
    week?: string[]
  }>(),
  { modelValue: null, week: () => ['日', '一', '二', '三', '四', '五', '六'] },
)

const emit = defineEmits<{
  (e: 'pick', date: string): void
  (e: 'close'): void
}>()

const today = todayStr()
const selected = computed(() => props.modelValue || today)
const base = parseYmd(selected.value) ?? parseYmd(today)!
const viewYear = ref(base.getFullYear())
const viewMonth0 = ref(base.getMonth()) // 0-based

const title = computed(() => `${viewYear.value}年${viewMonth0.value + 1}月`)
const weeks = computed(() => buildMonth(viewYear.value, viewMonth0.value))

function prevMonth(): void {
  ;[viewYear.value, viewMonth0.value] = shiftMonth(viewYear.value, viewMonth0.value, -1)
}
function nextMonth(): void {
  ;[viewYear.value, viewMonth0.value] = shiftMonth(viewYear.value, viewMonth0.value, 1)
}
function pick(d: string): void {
  emit('pick', d)
}

const root = ref<HTMLElement | null>(null)
function onDocMouseDown(e: MouseEvent): void {
  if (root.value && !root.value.contains(e.target as Node)) {
    emit('close')
  }
}
function onKey(e: KeyboardEvent): void {
  if (e.key === 'Escape') emit('close')
}
onMounted(() => {
  document.addEventListener('mousedown', onDocMouseDown, true)
  document.addEventListener('keydown', onKey, true)
})
onBeforeUnmount(() => {
  document.removeEventListener('mousedown', onDocMouseDown, true)
  document.removeEventListener('keydown', onKey, true)
})
</script>

<template>
  <div ref="root" class="cal-pop" @mousedown.stop>
    <div class="cal-head">
      <button class="cal-nav" type="button" @click="prevMonth">‹</button>
      <span class="cal-title">{{ title }}</span>
      <button class="cal-nav" type="button" @click="nextMonth">›</button>
    </div>
    <div class="cal-week">
      <span v-for="(w, i) in props.week" :key="i">{{ w }}</span>
    </div>
    <div class="cal-grid">
      <template v-for="(week, wi) in weeks" :key="wi">
        <template v-for="(cell, ci) in week" :key="`${wi}-${ci}`">
          <button
            v-if="cell"
            type="button"
            class="cal-cell"
            :class="{ today: cell.date === today, selected: cell.date === selected }"
            @click="pick(cell.date)"
          >
            {{ cell.day }}
          </button>
          <span v-else></span>
        </template>
      </template>
    </div>
    <div class="cal-foot">
      <button type="button" @click="pick(yesterdayStr())">昨天</button>
      <button type="button" @click="pick(today)">今天</button>
    </div>
  </div>
</template>