import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'

// Tauri 2 的 WebView2 是 Chromium，版本下限按 Tauri 官方建议给（chrome105）。
// 构建产物直接嵌进 exe（tauri.conf.json 的 frontendDist），所以 base 用相对路径。
export default defineConfig({
  plugins: [vue()],
  base: './',
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true
  },
  build: {
    target: ['chrome105', 'safari13'],
    minify: 'esbuild',
    sourcemap: !!process.env.TAURI_DEBUG,
    chunkSizeWarningLimit: 1500
  }
})