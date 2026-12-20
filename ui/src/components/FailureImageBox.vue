<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'

/**
 * 失效图片框（对应原版 ZoomImageBox）：固定 220×150，
 * 滚轮缩放、按住拖拽、双击放大；右键菜单：粘贴截图 / 放大查看 / 删除图片。
 */
const props = defineProps<{ src: string | null }>()

const emit = defineEmits<{
  (e: 'paste'): void
  (e: 'clear'): void
  (e: 'view'): void
}>()

const scale = ref(1)
const tx = ref(0)
const ty = ref(0)
const dragging = ref(false)
let startX = 0
let startY = 0
let baseTx = 0
let baseTy = 0

const ctx = ref<{ x: number; y: number } | null>(null)

watch(
  () => props.src,
  () => {
    scale.value = 1
    tx.value = 0
    ty.value = 0
  },
)

function clamp(v: number, lo: number, hi: number): number {
  return Math.min(hi, Math.max(lo, v))
}

function onWheel(e: WheelEvent): void {
  if (!props.src) return
  e.preventDefault()
  const factor = e.deltaY < 0 ? 1.1 : 1 / 1.1
  scale.value = clamp(scale.value * factor, 0.2, 8)
}

function onMouseDown(e: MouseEvent): void {
  if (!props.src || e.button !== 0) return
  dragging.value = true
  startX = e.clientX
  startY = e.clientY
  baseTx = tx.value
  baseTy = ty.value
  window.addEventListener('mousemove', onMouseMove)
  window.addEventListener('mouseup', onMouseUp)
}
function onMouseMove(e: MouseEvent): void {
  if (!dragging.value) return
  tx.value = baseTx + (e.clientX - startX)
  ty.value = baseTy + (e.clientY - startY)
}
function onMouseUp(): void {
  dragging.value = false
  window.removeEventListener('mousemove', onMouseMove)
  window.removeEventListener('mouseup', onMouseUp)
}

function onDblClick(): void {
  if (props.src) emit('view')
}

function onContextMenu(e: MouseEvent): void {
  e.preventDefault()
  ctx.value = { x: e.clientX, y: e.clientY }
}
function closeCtx(): void {
  ctx.value = null
}
function ctxPaste(): void {
  closeCtx()
  emit('paste')
}
function ctxView(): void {
  closeCtx()
  if (props.src) emit('view')
}
function ctxClear(): void {
  closeCtx()
  if (props.src) emit('clear')
}
function onDocDown(): void {
  if (ctx.value) closeCtx()
}

onMounted(() => {
  document.addEventListener('mousedown', onDocDown, true)
})
onBeforeUnmount(() => {
  document.removeEventListener('mousedown', onDocDown, true)
  window.removeEventListener('mousemove', onMouseMove)
  window.removeEventListener('mouseup', onMouseUp)
})
</script>

<template>
  <div
    class="fail-img-box"
    :class="{ grabbable: !!props.src && dragging, 'has-img': !!props.src }"
    data-testid="fail-img-box"
    @wheel="onWheel"
    @mousedown="onMouseDown"
    @dblclick="onDblClick"
    @contextmenu="onContextMenu"
  >
    <img
      v-if="props.src"
      class="fail-img"
      :src="props.src"
      alt="失效图片"
      draggable="false"
      :style="{
        transform: `translate(${tx}px, ${ty}px) scale(${scale})`,
      }"
    />
    <div v-else class="fail-img-placeholder">
      <i class="ph-plus">＋</i>
      <span class="ph-main">截图后点击此处或按 Ctrl+V 粘贴</span>
      <em class="ph-sub">滚轮缩放 · 拖拽平移 · 双击放大</em>
    </div>

    <div
      v-if="ctx"
      class="ctx-menu"
      :style="{ left: ctx.x + 'px', top: ctx.y + 'px' }"
      @mousedown.stop
    >
      <div class="ctx-item" @click="ctxPaste">粘贴截图</div>
      <div class="ctx-item" :class="{ disabled: !props.src }" @click="ctxView">放大查看</div>
      <div class="ctx-sep"></div>
      <div class="ctx-item danger" :class="{ disabled: !props.src }" @click="ctxClear">
        删除图片
      </div>
    </div>
  </div>
</template>

<style scoped>
.fail-img-box {
  width: 100%;
  height: 126px;
  border: 1px dashed var(--color-accent-border);
  background: var(--color-accent-soft-subtle);
  border-radius: 8px;
  overflow: hidden;
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  user-select: none;
  transition: background-color 0.12s ease, border-color 0.12s ease;
}
.fail-img-box:hover {
  background: var(--color-accent-soft);
  border-color: var(--color-accent);
}
.fail-img-box.has-img {
  border: 1px solid var(--color-border);
  background: #fff;
}
.fail-img-box.grabbable {
  cursor: grabbing;
}
.fail-img {
  width: 100%;
  height: 100%;
  object-fit: contain;
  transform-origin: center center;
  cursor: grab;
  pointer-events: auto;
}
.fail-img-placeholder {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 3px;
  padding: 0 10px;
  text-align: center;
  pointer-events: none;
}
.ph-plus {
  width: 26px;
  height: 26px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border-radius: 50%;
  border: 1px solid var(--color-accent-border);
  background: #fff;
  color: var(--color-accent);
  font-size: 15px;
  font-style: normal;
  font-weight: 700;
  line-height: 1;
  margin-bottom: 2px;
}
.ph-main {
  color: var(--color-accent-deep);
  font-size: 11.5px;
  font-weight: 600;
  line-height: 1.45;
}
.ph-sub {
  color: var(--color-text-faint);
  font-size: 10px;
  font-style: normal;
  line-height: 1.4;
}
</style>