<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { snipperCancel, snipperFinish, snipperImage } from '../api/snipper'

/**
 * 全屏截图遮罩窗口（label = snipper，方案 C：轻量极简）。
 *
 * 背景是后端 GDI 抓取的整屏 PNG；淡遮罩 + 白边蓝角括号选框，
 * 选框上方白色气泡提示「松开鼠标即识别件号」，下方白色尺寸胶囊，右下角 Esc / 右键取消。
 * 拖拽框选（≥6px）后把图片像素坐标交给后端裁剪 + OCR。
 * 截图窗口与主屏 DPI 一致，所以直接使用 client 坐标（不需要额外换算）。
 */
const bg = ref('')
const dragging = ref(false)
const startX = ref(0)
const startY = ref(0)
const curX = ref(0)
const curY = ref(0)
const errorMsg = ref('')

const sel = () => {
  const x = Math.min(startX.value, curX.value)
  const y = Math.min(startY.value, curY.value)
  const w = Math.abs(curX.value - startX.value)
  const h = Math.abs(curY.value - startY.value)
  return { x, y, w, h }
}

/** 选框贴近屏幕顶部时气泡改放下方，避免被裁掉。 */
function bubbleBelow(): boolean {
  return sel().y < 46
}
/** 选框贴近屏幕底部时尺寸胶囊改放上方。 */
function sizeAbove(): boolean {
  const s = sel()
  return s.y + s.h > window.innerHeight - 42
}

function onMouseDown(e: MouseEvent): void {
  if (e.button === 2) {
    void snipperCancel()
    return
  }
  if (e.button !== 0) return
  dragging.value = true
  startX.value = e.clientX
  startY.value = e.clientY
  curX.value = e.clientX
  curY.value = e.clientY
}
function onMouseMove(e: MouseEvent): void {
  if (!dragging.value) return
  curX.value = e.clientX
  curY.value = e.clientY
}
function onMouseUp(e: MouseEvent): void {
  if (!dragging.value) return
  dragging.value = false
  curX.value = e.clientX
  curY.value = e.clientY
  const s = sel()
  if (s.w < 6 || s.h < 6) {
    // 误触/太小：继续等待用户重新框选
    return
  }
  void snipperFinish(s.x, s.y, s.w, s.h)
}
function onKey(e: KeyboardEvent): void {
  if (e.key === 'Escape') void snipperCancel()
}

onMounted(async () => {
  window.addEventListener('keydown', onKey)
  try {
    bg.value = await snipperImage()
  } catch (err) {
    errorMsg.value = String(err)
  }
})
onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKey)
})
</script>

<template>
  <div
    class="snipper-root"
    :style="bg ? { backgroundImage: `url(${bg})` } : {}"
    @mousedown="onMouseDown"
    @mousemove="onMouseMove"
    @mouseup="onMouseUp"
    @contextmenu.prevent
  >
    <div v-if="errorMsg" class="snipper-error">{{ errorMsg }}</div>

    <div
      v-if="dragging"
      class="snipper-rect"
      :class="{ 'bubble-below': bubbleBelow(), 'size-above': sizeAbove() }"
      :style="{
        left: sel().x + 'px',
        top: sel().y + 'px',
        width: sel().w + 'px',
        height: sel().h + 'px',
      }"
    >
      <span class="corner tl"></span>
      <span class="corner tr"></span>
      <span class="corner bl"></span>
      <span class="corner br"></span>
      <span class="snipper-bubble">松开鼠标即识别件号</span>
      <span class="snipper-size">{{ sel().w }} × {{ sel().h }}</span>
    </div>

    <div class="snipper-keys">
      <span class="snipper-key"><kbd>Esc</kbd>取消</span>
      <span class="snipper-key"><kbd>右键</kbd>取消</span>
    </div>
  </div>
</template>

<style scoped>
.snipper-root {
  position: fixed;
  inset: 0;
  background-color: #000;
  background-size: 100% 100%;
  background-repeat: no-repeat;
  cursor: crosshair;
  overflow: hidden;
  user-select: none;
}
.snipper-rect {
  position: fixed;
  border: 2px solid #fff;
  border-radius: 4px;
  box-shadow: 0 0 0 9999px rgba(10, 14, 22, 0.28), 0 0 0 4px rgba(74, 105, 189, 0.55);
  pointer-events: none;
}
.corner {
  position: absolute;
  width: 16px;
  height: 16px;
  border: 2.5px solid var(--color-accent);
  z-index: 3;
}
.corner.tl {
  left: -3px;
  top: -3px;
  border-right: none;
  border-bottom: none;
  border-radius: 4px 0 0 0;
}
.corner.tr {
  right: -3px;
  top: -3px;
  border-left: none;
  border-bottom: none;
  border-radius: 0 4px 0 0;
}
.corner.bl {
  left: -3px;
  bottom: -3px;
  border-right: none;
  border-top: none;
  border-radius: 0 0 0 4px;
}
.corner.br {
  right: -3px;
  bottom: -3px;
  border-left: none;
  border-top: none;
  border-radius: 0 0 4px 0;
}
.snipper-bubble {
  position: absolute;
  left: 50%;
  bottom: calc(100% + 10px);
  transform: translateX(-50%);
  padding: 4px 10px;
  border-radius: 999px;
  background: #fff;
  color: var(--color-accent-deep);
  font-size: 11.5px;
  font-weight: 600;
  white-space: nowrap;
  box-shadow: 0 4px 12px rgba(0, 0, 0, 0.28);
  z-index: 3;
}
.snipper-bubble::after {
  content: '';
  position: absolute;
  left: 50%;
  top: 100%;
  transform: translateX(-50%);
  border: 5px solid transparent;
  border-top-color: #fff;
}
.snipper-rect.bubble-below .snipper-bubble {
  bottom: auto;
  top: calc(100% + 10px);
}
.snipper-rect.bubble-below .snipper-bubble::after {
  top: auto;
  bottom: 100%;
  border-top-color: transparent;
  border-bottom-color: #fff;
}
.snipper-size {
  position: absolute;
  right: -2px;
  top: calc(100% + 8px);
  padding: 2px 8px;
  border-radius: 6px;
  background: #fff;
  color: var(--color-text-secondary);
  font-size: 11px;
  font-weight: 600;
  white-space: nowrap;
  box-shadow: 0 3px 10px rgba(0, 0, 0, 0.2);
  z-index: 3;
}
.snipper-rect.size-above .snipper-size {
  top: auto;
  bottom: calc(100% + 8px);
}
.snipper-keys {
  position: fixed;
  right: 18px;
  bottom: 18px;
  z-index: 8;
  display: flex;
  gap: 6px;
  pointer-events: none;
}
.snipper-key {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 26px;
  padding: 0 10px;
  border-radius: 999px;
  background: #1f2430;
  color: #dfe3ea;
  font-size: 11px;
  box-shadow: 0 3px 10px rgba(0, 0, 0, 0.26);
}
.snipper-key kbd {
  font-family: inherit;
  font-size: 10px;
  padding: 1px 5px;
  border-radius: 4px;
  background: rgba(255, 255, 255, 0.12);
  border: 1px solid rgba(255, 255, 255, 0.2);
}
.snipper-error {
  position: fixed;
  left: 50%;
  top: 50%;
  transform: translate(-50%, -50%);
  background: #fff;
  color: var(--color-danger);
  padding: 12px 18px;
  border-radius: 8px;
  z-index: 10;
}
</style>