<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue'

/**
 * 可输入 + 历史下拉的组合框（对应原版 EmailPreviewDialog 的 ttk.Combobox）：
 * 下拉项右键可"删除该地址"（emit delete）。
 */
const props = withDefaults(
  defineProps<{
    modelValue: string
    options: string[]
    placeholder?: string
    testid?: string
  }>(),
  { placeholder: '', testid: undefined },
)

const emit = defineEmits<{
  (e: 'update:modelValue', value: string): void
  (e: 'delete', value: string): void
}>()

const open = ref(false)
const ctx = ref<{ x: number; y: number; value: string } | null>(null)
const root = ref<HTMLElement | null>(null)

function onFocus(): void {
  open.value = true
}
function onInput(e: Event): void {
  emit('update:modelValue', (e.target as HTMLInputElement).value)
  open.value = true
}
function choose(v: string): void {
  emit('update:modelValue', v)
  open.value = false
}
function onItemContext(e: MouseEvent, v: string): void {
  e.preventDefault()
  ctx.value = { x: e.clientX, y: e.clientY, value: v }
}
function deleteCtx(): void {
  if (ctx.value) emit('delete', ctx.value.value)
  ctx.value = null
}
function onDocDown(e: MouseEvent): void {
  if (root.value && !root.value.contains(e.target as Node)) {
    open.value = false
    ctx.value = null
  }
}
onMounted(() => document.addEventListener('mousedown', onDocDown, true))
onBeforeUnmount(() => document.removeEventListener('mousedown', onDocDown, true))
</script>

<template>
  <div ref="root" class="combo-wrap">
    <div class="combo-input-row">
      <input
        class="rec-input combo-input"
        :data-testid="props.testid"
        :value="props.modelValue"
        :placeholder="props.placeholder"
        @focus="onFocus"
        @input="onInput"
      />
      <button type="button" class="combo-arrow" title="历史地址" @mousedown.prevent="open = !open">
        ▾
      </button>
    </div>
    <div v-if="open" class="combo-list">
      <div v-if="props.options.length === 0" class="combo-empty">（暂无历史记录）</div>
      <div
        v-for="opt in props.options"
        :key="opt"
        class="combo-item"
        :title="opt + '（右键可删除）'"
        @mousedown.prevent="choose(opt)"
        @contextmenu.prevent="onItemContext($event, opt)"
      >
        {{ opt }}
      </div>
    </div>
    <div
      v-if="ctx"
      class="ctx-menu"
      :style="{ left: ctx.x + 'px', top: ctx.y + 'px' }"
      @mousedown.stop
    >
      <div class="ctx-item danger" @click="deleteCtx">删除该地址</div>
    </div>
  </div>
</template>

<style scoped>
.combo-input-row {
  display: flex;
  align-items: stretch;
}
.combo-input {
  flex: 1;
  min-width: 0;
  border-top-right-radius: 0;
  border-bottom-right-radius: 0;
}
.combo-arrow {
  border: 1px solid #d5dbe7;
  border-left: none;
  background: #f8fafc;
  color: #475569;
  border-radius: 0 6px 6px 0;
  width: 28px;
  cursor: pointer;
  font-size: 12px;
}
.combo-arrow:hover {
  background: var(--blue-soft);
  color: var(--blue);
}
</style>