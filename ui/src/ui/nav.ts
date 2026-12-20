/** 主窗口侧边栏页面标识与标题（纯常量，供 App / AppSidebar / 单测复用）。 */
export type AppPage = 'main' | 'pending' | 'summary' | 'settings'

export const APP_PAGES: AppPage[] = ['main', 'pending', 'summary', 'settings']

export const PAGE_TITLES: Record<AppPage, string> = {
  main: '主界面',
  pending: '送测中',
  summary: '全部记录统计',
  settings: '设置',
}