/**
 * 前端单测配置（vitest）。与 vite.config.ts 分开：那份是打包配置，
 * 这里只关心把 TS/Vue 跑起来；环境用 jsdom（与 CarRe 保持一致）。
 */
import vue from '@vitejs/plugin-vue'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  plugins: [vue()],
  test: {
    environment: 'jsdom',
    include: ['tests/**/*.test.ts'],
    restoreMocks: true
  }
})