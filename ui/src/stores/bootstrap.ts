import type { Bootstrap } from '../api/types'
import { appBootstrap } from '../api/system'

let cached: Promise<Bootstrap> | null = null

/** 弹窗/独立窗口按需获取启动常量（进程内只请求一次）。 */
export function getBootstrap(): Promise<Bootstrap> {
  if (!cached) cached = appBootstrap()
  return cached
}