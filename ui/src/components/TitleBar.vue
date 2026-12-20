<script setup lang="ts">
/**
 * 自绘标题栏（参考 CarRe 的 TitleBar.vue）。
 *
 * Win10 下不再使用系统原生标题栏：主窗口 / 汇总窗口 / 送测中窗口都在
 * tauri.conf.json 或建窗命令里设置了 `decorations: false`，由本组件接管拖动与
 * 最小化 / 最大化 / 关闭。
 *
 * 拖动区只打在外层标题条与纯文本上，按钮上不打 `data-tauri-drag-region`，
 * 否则点按钮会被当成拖窗口。双击标题栏最大化依赖 Tauri 的 drag-region 默认行为
 * （capabilities 中需要 `core:window:allow-internal-toggle-maximize`）。
 */
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { Close, FullScreen, Minus, Notebook } from '@element-plus/icons-vue'

withDefaults(
  defineProps<{
    /** 标题文字（主窗口为应用名，子窗口为当前页面标题） */
    title?: string
    /** 标题右侧的补充文字（如主窗口副标题）；留空则不显示 */
    subtitle?: string
    /** true = 应用图标 + 标题（主窗口）；false = 蓝色竖条 + 标题（子窗口） */
    brand?: boolean
    /** 标题文字的 data-testid，便于冒烟脚本定位 */
    titleTestid?: string
    /** 主窗口侧边栏模式：在标题栏最左显示汉堡按钮 + 面包屑（每日工作记录 / 当前页面） */
    burger?: boolean
    breadcrumbRoot?: string
    /** 非空时进入面包屑模式（title 不再展示） */
    breadcrumbPage?: string
  }>(),
  { title: '', subtitle: '', brand: true, titleTestid: '', burger: false, breadcrumbRoot: '', breadcrumbPage: '' },
)

const emit = defineEmits<{ (e: 'toggle-sidebar'): void }>()

const win = getCurrentWindow()
const maximized = ref(false)
let unlistenResized: (() => void) | undefined

async function refresh(): Promise<void> {
  try {
    maximized.value = await win.isMaximized()
  } catch {
    maximized.value = false
  }
  // 最大化时窗口铺满屏幕，去掉外壳圆角（Win10 透明窗口的圆角由 .win-shell 裁出）
  document.documentElement.classList.toggle('win-maximized', maximized.value)
}

onMounted(() => {
  void refresh()
  void win
    .onResized(() => void refresh())
    .then((un) => {
      unlistenResized = un
    })
    .catch(() => undefined)
})

onBeforeUnmount(() => {
  unlistenResized?.()
  document.documentElement.classList.remove('win-maximized')
})

async function minimize(): Promise<void> {
  try {
    await win.minimize()
  } catch {
    // 无权限或窗口已关闭时忽略
  }
}
async function toggleMaximize(): Promise<void> {
  try {
    await win.toggleMaximize()
    await refresh()
  } catch {
    // ignore
  }
}
async function close(): Promise<void> {
  try {
    await win.close()
  } catch {
    // ignore
  }
}
</script>

<template>
  <header class="titlebar" data-tauri-drag-region>
    <template v-if="breadcrumbPage">
      <button
        v-if="burger"
        type="button"
        class="tb-burger"
        title="收起 / 展开侧栏（Ctrl+\\）"
        aria-label="收起或展开侧栏"
        data-testid="sidebar-burger"
        @click="emit('toggle-sidebar')"
      >
        <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round">
          <path d="M2.5 4h11M2.5 8h11M2.5 12h11" />
        </svg>
      </button>
      <div class="tb-crumb" data-tauri-drag-region>
        <span class="root" data-tauri-drag-region>{{ breadcrumbRoot }}</span>
        <span class="sep" data-tauri-drag-region>/</span>
        <b :data-testid="titleTestid || undefined" data-tauri-drag-region>{{ breadcrumbPage }}</b>
      </div>
    </template>
    <div v-else class="tb-brand" :class="{ plain: !brand }" data-tauri-drag-region>
      <span v-if="brand" class="tb-logo" aria-hidden="true" data-tauri-drag-region>
        <el-icon><Notebook /></el-icon>
      </span>
      <span class="tb-title" :data-testid="titleTestid || undefined" data-tauri-drag-region>{{ title }}</span>
      <slot name="trailing" />
    </div>

    <div class="spacer" data-tauri-drag-region>
      <span v-if="subtitle" class="tb-sub" data-tauri-drag-region>{{ subtitle }}</span>
    </div>

    <slot name="actions" />

    <div class="controls">
      <button type="button" class="ctl" title="最小化" aria-label="最小化" data-testid="win-min" @click="minimize">
        <el-icon><Minus /></el-icon>
      </button>
      <button
        type="button"
        class="ctl"
        :title="maximized ? '还原' : '最大化'"
        :aria-label="maximized ? '还原' : '最大化'"
        data-testid="win-max"
        @click="toggleMaximize"
      >
        <el-icon><FullScreen /></el-icon>
      </button>
      <button type="button" class="ctl close" title="关闭" aria-label="关闭" data-testid="win-close" @click="close">
        <el-icon><Close /></el-icon>
      </button>
    </div>
  </header>
</template>

<style scoped>
.titlebar {
  height: 44px;
  flex: none;
  display: flex;
  align-items: center;
  gap: 8px;
  padding-left: 10px;
  background: var(--color-titlebar-bg);
  border-bottom: 1px solid var(--color-sidebar-sep);
  user-select: none;
}
.tb-burger {
  width: 30px;
  height: 30px;
  flex: none;
  display: grid;
  place-items: center;
  border: none;
  border-radius: 8px;
  background: transparent;
  color: var(--color-sidebar-fg);
  opacity: 0.72;
  cursor: pointer;
}
.tb-burger:hover {
  background: rgba(33, 47, 66, 0.055);
  opacity: 1;
}
.tb-crumb {
  display: flex;
  align-items: center;
  gap: 7px;
  font-size: 12px;
  color: var(--color-text-muted);
  white-space: nowrap;
  min-width: 0;
}
.tb-crumb .root {
  color: var(--color-text-secondary);
  font-weight: 600;
}
.tb-crumb .sep {
  color: var(--color-border-strong);
}
.tb-crumb b {
  color: var(--color-text);
  font-weight: 700;
  font-size: 12.5px;
}
.tb-brand {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 100%;
  min-width: 0;
}
.tb-logo {
  width: 22px;
  height: 22px;
  flex-shrink: 0;
  border-radius: 6px;
  background: linear-gradient(135deg, #7f9be0, #3b58a5);
  color: #fff;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 13px;
  box-shadow: 0 2px 5px rgba(59, 88, 165, 0.28);
}
.tb-title {
  font-size: 13.5px;
  font-weight: 700;
  color: var(--text);
  letter-spacing: 0.2px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.tb-brand.plain .tb-title::before {
  content: '';
  display: inline-block;
  vertical-align: -2px;
  width: 4px;
  height: 15px;
  margin-right: 8px;
  border-radius: 999px;
  background: var(--color-accent);
}
.spacer {
  flex: 1;
  min-width: 0;
  height: 100%;
  display: flex;
  align-items: center;
  justify-content: center;
  overflow: hidden;
}
.tb-sub {
  font-size: 12px;
  color: var(--light);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  letter-spacing: 0.3px;
}
.controls {
  display: flex;
  align-items: center;
  gap: 2px;
  height: 100%;
  padding: 0 8px 0 0;
}
.ctl {
  width: 34px;
  height: 28px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border: none;
  border-radius: 8px;
  background: transparent;
  color: #4b5565;
  cursor: pointer;
  font-size: 13px;
  transition: background-color 0.12s ease, color 0.12s ease;
}
.ctl:hover {
  background: rgba(31, 36, 48, 0.06);
  color: var(--color-text);
}
.ctl:active {
  transform: translateY(0.5px);
}
.ctl.close:hover {
  background: #dc2626;
  color: #fff;
}
</style>