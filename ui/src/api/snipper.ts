import { invoke } from '@tauri-apps/api/core'

/** 主窗调用：截取主屏并打开全屏 snipper 窗口。 */
export function snipperCapture(): Promise<void> {
  return invoke('snipper_capture')
}

/** snipper 窗口调用：获取背景截图（PNG data URL）。 */
export function snipperImage(): Promise<string> {
  return invoke('snipper_image')
}

/** snipper 窗口调用：框选区域（图片像素坐标）。 */
export function snipperFinish(x: number, y: number, w: number, h: number): Promise<void> {
  return invoke('snipper_finish', { x, y, w, h })
}

export function snipperCancel(): Promise<void> {
  return invoke('snipper_cancel')
}