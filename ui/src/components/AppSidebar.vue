<script setup lang="ts">
/**
 * 主窗口侧边栏（CarRe sidebar 语言，对齐 ui-demos/sidebar-pages-demo.html）。
 *
 * 三个页面入口：主界面 / 送测中 / 全部记录统计；底部可收起为 56px 图标栏。
 * 纯展示组件：页面切换与收起由 App.vue 控制，角标数字来自真实数据。
 */
import type { AppPage } from '../ui/nav'

withDefaults(
  defineProps<{
    active: AppPage
    mini: boolean
    /** 进行中记录数（主界面角标） */
    progressCount: number
    /** 待完成送测项数（送测中角标） */
    pendingCount: number
    /** 最近项目（按记录日期倒序去重） */
    recentProjects?: string[]
    /** 当前主界面按项目筛选的值，用于高亮最近项目 */
    activeProject?: string
    /** 本地记录总数 */
    recordCount?: number
    /** 本地数据是否已加载就绪 */
    dataReady?: boolean
  }>(),
  {
    recentProjects: () => [],
    activeProject: '',
    recordCount: 0,
    dataReady: false,
  },
)

const emit = defineEmits<{
  (e: 'navigate', page: AppPage): void
  (e: 'toggle'): void
  (e: 'open-project', project: string): void
}>()
</script>

<template>
  <aside class="sidebar" :class="{ mini }" data-testid="sidebar" aria-label="主导航">
    <div class="side-brand">
      <span class="brand-logo" title="每日工作记录">
        <svg width="15" height="15" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.25">
          <rect x="2.2" y="1.6" width="9.6" height="10.8" rx="1.8" />
          <path d="M4.6 4.6h4.8M4.6 7h4.8M4.6 9.4h3" stroke-linecap="round" />
        </svg>
      </span>
      <div class="brand-copy">
        <span class="brand-name">每日工作记录</span>
        <span class="brand-sub">测试记录 · 送测跟踪</span>
      </div>
      <span class="brand-ver">v1.0</span>
    </div>

    <nav class="nav">
      <div class="nav-cap">工作台</div>
      <button
        type="button"
        class="nav-item"
        :class="{ on: active === 'main' }"
        title="主界面"
        data-testid="nav-main"
        @click="emit('navigate', 'main')"
      >
        <span class="nav-ico">
          <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round">
            <path d="M2.4 7.3 8 2.5l5.6 4.8V13a1 1 0 0 1-1 1H3.4a1 1 0 0 1-1-1z" />
            <path d="M6.1 14V9.4h3.8V14" />
          </svg>
        </span>
        <span class="nav-label">主界面</span>
        <span v-if="progressCount > 0" class="nav-count accent">{{ progressCount }}</span>
      </button>

      <button
        type="button"
        class="nav-item"
        :class="{ on: active === 'pending' }"
        title="送测中"
        data-testid="nav-pending"
        @click="emit('navigate', 'pending')"
      >
        <span class="nav-ico">
          <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round">
            <circle cx="8" cy="8" r="5.6" />
            <path d="M8 4.9V8l2.1 1.35" />
          </svg>
        </span>
        <span class="nav-label">送测中</span>
        <span v-if="pendingCount > 0" class="nav-count warn">{{ pendingCount }}</span>
      </button>

      <button
        type="button"
        class="nav-item"
        :class="{ on: active === 'summary' }"
        title="全部记录统计"
        data-testid="nav-summary"
        @click="emit('navigate', 'summary')"
      >
        <span class="nav-ico">
          <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round">
            <path d="M2.4 13.4h11.2" />
            <rect x="3.4" y="8.2" width="2.4" height="4" rx=".5" />
            <rect x="6.8" y="5.6" width="2.4" height="6.6" rx=".5" />
            <rect x="10.2" y="3.2" width="2.4" height="9" rx=".5" />
          </svg>
        </span>
        <span class="nav-label">全部记录统计</span>
      </button>
    </nav>

    <div class="side-recent" data-testid="side-recent">
      <div class="nav-cap">最近项目</div>
      <div v-if="recentProjects.length === 0" class="recent-empty">暂无项目</div>
      <button
        v-for="p in recentProjects"
        :key="p"
        type="button"
        class="recent-item"
        :class="{ on: activeProject === p }"
        :title="`在主界面筛选「${p}」`"
        :data-testid="'recent-project-' + p"
        @click="emit('open-project', p)"
      >
        <span class="recent-dot"></span>
        <span class="recent-name">{{ p }}</span>
      </button>
    </div>

    <div class="side-data" :title="`本地数据${dataReady ? '已就绪' : '加载中'}，共 ${recordCount} 条记录`" data-testid="side-data">
      <span class="data-dot" :class="{ ok: dataReady }"></span>
      <span class="data-text">{{ dataReady ? '本地数据已就绪' : '本地数据加载中' }} · {{ recordCount }} 条</span>
    </div>

    <div class="side-foot">
      <button
        type="button"
        class="side-settings"
        :class="{ on: active === 'settings' }"
        title="设置"
        data-testid="nav-settings"
        @click="emit('navigate', 'settings')"
      >
        <svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round">
          <circle cx="8" cy="8" r="2.2" />
          <path d="M8 1.8v1.5M8 12.7v1.5M1.8 8h1.5M12.7 8h1.5M3.6 3.6l1.1 1.1M11.3 11.3l1.1 1.1M12.4 3.6l-1.1 1.1M4.7 11.3l-1.1 1.1" />
        </svg>
        <span class="label">设置</span>
      </button>
      <button
        type="button"
        class="side-collapse"
        :title="mini ? '展开侧栏（Ctrl+\\）' : '收起侧栏（Ctrl+\\）'"
        data-testid="side-collapse"
        @click="emit('toggle')"
      >
        <svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round">
          <rect x="2" y="2.5" width="12" height="11" rx="2" />
          <path d="M6 2.5v11" />
        </svg>
        <span class="label">{{ mini ? '展开侧栏' : '收起侧栏' }}</span>
        <kbd>Ctrl+\</kbd>
      </button>
    </div>
  </aside>
</template>

<style scoped>
.sidebar {
  width: 208px;
  flex: none;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: var(--color-sidebar-bg);
  border-right: 1px solid var(--color-sidebar-sep);
  color: var(--color-sidebar-fg);
  transition: width 0.18s ease;
}
.side-brand {
  height: 56px;
  flex: none;
  display: flex;
  align-items: center;
  gap: 9px;
  padding: 0 12px 0 14px;
  border-bottom: 1px solid var(--color-sidebar-sep);
  overflow: hidden;
}
.brand-logo {
  width: 30px;
  height: 30px;
  flex: none;
  display: grid;
  place-items: center;
  border-radius: 8px;
  background: #273445;
  color: #fff;
  box-shadow: 0 1px 3px rgba(24, 38, 58, 0.18);
}
.brand-copy {
  display: flex;
  flex-direction: column;
  gap: 1px;
  min-width: 0;
  flex: 1;
}
.brand-name {
  font-size: 13.5px;
  font-weight: 700;
  line-height: 1.2;
  color: var(--color-sidebar-active-fg);
  white-space: nowrap;
}
.brand-sub {
  font-size: 9.5px;
  line-height: 1.25;
  color: var(--color-sidebar-muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.brand-ver {
  flex: none;
  padding: 1px 5px;
  border-radius: 5px;
  background: var(--color-sidebar-active-bg);
  color: var(--color-sidebar-mark);
  font-size: 9.5px;
  font-weight: 600;
}
.nav {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 10px 9px 6px;
}
.nav-cap {
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.8px;
  color: var(--color-sidebar-muted);
  padding: 4px 10px 6px;
}
.nav-item {
  position: relative;
  display: flex;
  align-items: center;
  gap: 9px;
  width: 100%;
  height: 36px;
  padding: 0 9px 0 11px;
  margin-bottom: 2px;
  border: none;
  border-radius: 8px;
  background: transparent;
  color: var(--color-sidebar-fg);
  font-family: inherit;
  font-size: 12.5px;
  font-weight: 500;
  text-align: left;
  cursor: pointer;
  transition: background-color 0.12s ease, color 0.12s ease;
}
.nav-item:hover {
  background: rgba(33, 47, 66, 0.055);
  color: var(--color-sidebar-active-fg);
}
.nav-item.on {
  background: var(--color-sidebar-active-bg);
  color: var(--color-sidebar-active-fg);
  font-weight: 700;
}
.nav-item.on::before {
  content: '';
  position: absolute;
  left: 0;
  top: 9px;
  bottom: 9px;
  width: 3px;
  border-radius: 99px;
  background: var(--color-accent);
}
.nav-ico {
  width: 18px;
  height: 18px;
  flex: none;
  display: grid;
  place-items: center;
  color: #8290a0;
  transition: color 0.12s ease;
}
.nav-item:hover .nav-ico,
.nav-item.on .nav-ico {
  color: var(--color-accent-deep);
}
.nav-label {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}
.nav-count {
  flex: none;
  min-width: 20px;
  height: 18px;
  padding: 0 6px;
  border-radius: 999px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 10.5px;
  font-weight: 700;
  line-height: 1;
  font-variant-numeric: tabular-nums;
}
.nav-count.accent {
  background: var(--color-accent-soft);
  color: var(--color-accent-deep);
}
.nav-count.warn {
  background: var(--color-warning-soft);
  color: var(--color-warning);
  box-shadow: inset 0 0 0 1px #f0e2bd;
}
.side-recent {
  flex: none;
  padding: 8px 9px 5px;
  border-top: 1px solid var(--color-sidebar-sep);
}
.side-recent .nav-cap {
  padding: 2px 8px 5px;
}
.recent-empty {
  padding: 4px 9px 5px;
  font-size: 11px;
  color: var(--color-sidebar-muted);
}
.recent-item {
  width: 100%;
  height: 27px;
  display: flex;
  align-items: center;
  gap: 7px;
  padding: 0 9px;
  border: none;
  border-radius: 7px;
  background: transparent;
  color: var(--color-sidebar-fg);
  font-family: inherit;
  font-size: 11.5px;
  text-align: left;
  cursor: pointer;
  transition: background-color 0.12s ease, color 0.12s ease;
}
.recent-item:hover {
  background: rgba(33, 47, 66, 0.055);
  color: var(--color-sidebar-active-fg);
}
.recent-item.on {
  background: var(--color-sidebar-active-bg);
  color: var(--color-sidebar-active-fg);
  font-weight: 700;
}
.recent-dot {
  width: 5px;
  height: 5px;
  flex: none;
  border-radius: 50%;
  background: #b8c2ce;
}
.recent-item.on .recent-dot {
  background: var(--color-accent);
}
.recent-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.side-data {
  flex: none;
  margin: 0 9px 7px;
  padding: 7px 9px;
  display: flex;
  align-items: center;
  gap: 6px;
  border-radius: 8px;
  background: var(--color-surface-muted);
  border: 1px solid var(--color-border-lighter);
  color: var(--color-sidebar-muted);
  font-size: 10.5px;
  white-space: nowrap;
  overflow: hidden;
}
.data-dot {
  width: 6px;
  height: 6px;
  flex: none;
  border-radius: 50%;
  background: var(--color-text-faint);
}
.data-dot.ok {
  background: var(--color-success);
  box-shadow: 0 0 0 2px rgba(47, 133, 90, 0.12);
}
.data-text {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
}
.side-foot {
  flex: none;
  margin: 0 9px 9px;
  padding: 8px 0 0;
  border-top: 1px solid var(--color-sidebar-sep);
}
.side-settings {
  position: relative;
  width: 100%;
  height: 32px;
  margin-bottom: 2px;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 0 9px;
  border: none;
  border-radius: 8px;
  background: transparent;
  color: var(--color-sidebar-fg);
  font-family: inherit;
  font-size: 11.5px;
  font-weight: 600;
  white-space: nowrap;
  overflow: hidden;
  cursor: pointer;
  transition: background-color 0.12s ease, color 0.12s ease;
}
.side-settings:hover {
  background: rgba(33, 47, 66, 0.055);
  color: var(--color-sidebar-active-fg);
}
.side-settings.on {
  background: var(--color-sidebar-active-bg);
  color: var(--color-sidebar-active-fg);
  font-weight: 700;
}
.side-settings.on::before {
  content: '';
  position: absolute;
  left: 0;
  top: 8px;
  bottom: 8px;
  width: 3px;
  border-radius: 99px;
  background: var(--color-accent);
}
.side-settings svg {
  flex: none;
  color: #8290a0;
  transition: color 0.12s ease;
}
.side-settings:hover svg,
.side-settings.on svg {
  color: var(--color-accent-deep);
}
.side-settings .label {
  flex: 1;
  text-align: left;
  overflow: hidden;
  text-overflow: ellipsis;
}
.side-collapse {
  width: 100%;
  height: 32px;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 0 9px;
  border: none;
  border-radius: 8px;
  background: transparent;
  color: var(--color-sidebar-muted);
  font-family: inherit;
  font-size: 11.5px;
  white-space: nowrap;
  overflow: hidden;
  cursor: pointer;
}
.side-collapse:hover {
  background: rgba(33, 47, 66, 0.055);
  color: var(--color-sidebar-fg);
}
.side-collapse svg {
  flex: none;
}
.side-collapse .label {
  flex: 1;
  text-align: left;
  overflow: hidden;
  text-overflow: ellipsis;
}
.side-collapse kbd {
  flex: none;
  font-family: inherit;
  font-size: 9.5px;
  color: var(--color-sidebar-muted);
  background: var(--color-surface-muted);
  border: 1px solid var(--color-border-lighter);
  border-radius: 4px;
  padding: 0 4px;
  line-height: 15px;
}

/* 收起态：56px 图标栏 */
.sidebar.mini {
  width: 56px;
}
.sidebar.mini .side-brand {
  justify-content: center;
  padding: 0;
}
.sidebar.mini .brand-logo {
  width: 28px;
  height: 28px;
}
.sidebar.mini .brand-copy,
.sidebar.mini .brand-ver,
.sidebar.mini .nav-cap,
.sidebar.mini .nav-label,
.sidebar.mini .nav-count,
.sidebar.mini .side-settings .label,
.sidebar.mini .side-collapse .label,
.sidebar.mini .side-collapse kbd {
  display: none;
}
.sidebar.mini .nav,
.sidebar.mini .side-recent {
  padding-left: 6px;
  padding-right: 6px;
}
.sidebar.mini .side-recent {
  display: none;
}
.sidebar.mini .side-data {
  justify-content: center;
  margin: 0 6px 6px;
  padding: 7px 0;
}
.sidebar.mini .data-text {
  display: none;
}
.sidebar.mini .nav-item {
  justify-content: center;
  padding: 0;
  gap: 0;
  height: 38px;
}
.sidebar.mini .nav-item.on::before {
  top: 8px;
  bottom: 8px;
}
.sidebar.mini .side-foot {
  margin: 0 6px 8px;
}
.sidebar.mini .side-settings,
.sidebar.mini .side-collapse {
  justify-content: center;
  padding: 0;
}
</style>