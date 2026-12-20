<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { ElMessageBox } from 'element-plus'
import { save } from '@tauri-apps/plugin-dialog'
import type { WordRequestData, WordSample } from '../api/types'
import * as mailApi from '../api/mail'
import { wordDefaultName } from '../api/system'
import { getBootstrap } from '../stores/bootstrap'
import { addDaysStr, todayStr } from '../ui/date'
import CalendarPopup from './CalendarPopup.vue'

/**
 * Word 测试申请单弹窗（对应原版 WordRequestDialog）。
 * 材料实验室 → 物理实验室测试申请单；油品实验室 → 化学实验室测试申请单。
 */
const props = defineProps<{
  labName: string
  /** 已解析占位符的项目 / 项目号 / 件号（与 Python `_get_project_info()` 一致） */
  project: string
  projectNo: string
  partNo: string
  testName: string
  requirement: string
}>()

const emit = defineEmits<{
  (e: 'exported', absPath: string): void
  (e: 'close'): void
}>()

const isOil = computed(() => props.labName === '油品实验室')
const title = computed(() => (isOil.value ? '化学实验室测试申请单' : '物理实验室测试申请单'))

const reportTypes = ref<string[]>(['正式报告，内部使用 / Formal report for internal', '无需报告，仅提交数据 Formless, only data'])
const sampleConditions = ref<string[]>(['/', '渗碳淬火', '通淬', '感应淬火'])
const maxSamples = ref(5)

const projectNo = ref(props.projectNo)
const reportType = ref(reportTypes.value[0])
const background = ref(
  `${props.project} ${props.testName || ''} ${props.partNo} ${props.requirement}`.trim(),
)
const receiveDate = ref(todayStr())
const expectedDate = ref(addDaysStr(todayStr(), 3))
const samples = ref<WordSample[]>([])

const calOpen = ref<'receive' | 'expected' | null>(null)

onMounted(async () => {
  try {
    const b = await getBootstrap()
    reportTypes.value = b.reportTypes
    sampleConditions.value = b.sampleConditions
    maxSamples.value = b.wordMaxSamples
    reportType.value = b.reportTypes[0]
  } catch {
    // 使用内置默认值
  }
  // 第一行默认样品（与 Python `__init__` 一致）
  addSample({
    sampleName: props.partNo || (isOil.value ? '油品' : ''),
    quantity: '1',
    material: '/',
    condition: '/',
    testItem: props.requirement || (isOil.value ? '硬质颗粒大小及分布' : ''),
    criterion: '/',
    additional: '/',
  })
})

function addSample(def?: Partial<WordSample>): void {
  if (samples.value.length >= maxSamples.value) return
  samples.value.push({
    sampleName: def?.sampleName ?? '',
    quantity: def?.quantity ?? '',
    material: def?.material ?? '/',
    condition: def?.condition ?? '/',
    testItem: def?.testItem ?? '',
    criterion: def?.criterion ?? '/',
    additional: def?.additional ?? '/',
  })
}

function pickDate(which: 'receive' | 'expected', d: string): void {
  if (which === 'receive') {
    receiveDate.value = d
    expectedDate.value = addDaysStr(d, 3)
  } else {
    expectedDate.value = d
  }
  calOpen.value = null
}

async function exportWord(): Promise<void> {
  const firstTestItem = samples.value.length ? samples.value[0].testItem.trim() : ''
  let defaultName = ''
  try {
    defaultName = await wordDefaultName(isOil.value, props.project, firstTestItem, receiveDate.value)
  } catch {
    defaultName = ''
  }
  let outPath = await save({
    title: '导出 Word 申请单',
    defaultPath: defaultName || undefined,
    filters: [{ name: 'Word 文档', extensions: ['docx'] }],
  })
  if (!outPath) return
  if (!outPath.toLowerCase().endsWith('.docx')) outPath += '.docx'

  const data: WordRequestData = {
    isOil: isOil.value,
    projectNo: projectNo.value.trim(),
    reportType: reportType.value,
    background: background.value.trim(),
    samples: samples.value.map((s) => ({
      sampleName: s.sampleName.trim(),
      quantity: s.quantity.trim(),
      material: s.material.trim() || '/',
      condition: s.condition.trim() || '/',
      testItem: s.testItem.trim(),
      criterion: s.criterion.trim() || '/',
      additional: s.additional.trim() || '/',
    })),
    receiveDate: receiveDate.value,
    expectedDate: expectedDate.value,
  }
  try {
    const abs = await mailApi.wordExport(data, outPath)
    try {
      await mailApi.mailAttachmentSave(props.labName, props.project, props.partNo, abs)
    } catch {
      // 附件记忆失败不阻断导出结果提示
    }
    emit('exported', abs)
    await ElMessageBox.alert('Word 申请单已保存：\n' + abs, '导出成功', {
      confirmButtonText: '确定',
    })
  } catch (e) {
    const msg = String(e)
    const t = msg.startsWith('未找到模板') ? '模板不存在' : '导出失败'
    await ElMessageBox.alert(msg, t, { type: 'error', confirmButtonText: '确定' })
  }
}
</script>

<template>
  <el-dialog
    :title="title"
    width="940px"
    :model-value="true"
    :close-on-click-modal="false"
    append-to-body
    @update:model-value="(v: boolean) => { if (!v) emit('close') }"
  >
    <div class="wr-grid">
      <label>项目号</label>
      <input v-model="projectNo" class="rec-input" data-testid="wr-project-no" />
      <label>报告形式</label>
      <el-select v-model="reportType" style="width: 100%">
        <el-option v-for="t in reportTypes" :key="t" :label="t" :value="t" />
      </el-select>
      <label class="top">背景信息和其他信息</label>
      <textarea v-model="background" class="rec-textarea" rows="4"></textarea>
    </div>

    <div class="wr-sample-head">
      <span class="muted">样品信息与试验项目</span>
      <button
        type="button"
        class="wr-add"
        :disabled="samples.length >= maxSamples"
        data-testid="wr-add-sample"
        @click="addSample()"
      >
        +
      </button>
    </div>
    <table class="wr-table">
      <thead>
        <tr>
          <th style="width: 34px">No.</th>
          <th>样品名称</th>
          <th style="width: 54px">数量</th>
          <th style="width: 80px">材料</th>
          <th style="width: 100px">样品状态</th>
          <th>试验项目</th>
          <th style="width: 90px">评价标准</th>
          <th style="width: 90px">附加条件</th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="(s, i) in samples" :key="i">
          <td class="idx">{{ i + 1 }}</td>
          <td><input v-model="s.sampleName" class="wr-input" /></td>
          <td><input v-model="s.quantity" class="wr-input" /></td>
          <td><input v-model="s.material" class="wr-input" /></td>
          <td>
            <select v-model="s.condition" class="wr-input">
              <option v-for="c in sampleConditions" :key="c" :value="c">{{ c }}</option>
            </select>
          </td>
          <td><input v-model="s.testItem" class="wr-input" /></td>
          <td><input v-model="s.criterion" class="wr-input" /></td>
          <td><input v-model="s.additional" class="wr-input" /></td>
        </tr>
      </tbody>
    </table>

    <div class="wr-dates">
      <span class="muted">收样日期</span>
      <div class="date-anchor">
        <button type="button" class="date-btn blue" data-testid="wr-receive-date" @click="calOpen = calOpen === 'receive' ? null : 'receive'">
          {{ receiveDate }}
        </button>
        <CalendarPopup
          v-if="calOpen === 'receive'"
          :model-value="receiveDate"
          @pick="(d: string) => pickDate('receive', d)"
          @close="calOpen = null"
        />
      </div>
      <span class="muted" style="margin-left: 24px">期望完成日期</span>
      <div class="date-anchor">
        <button type="button" class="date-btn blue" data-testid="wr-expected-date" @click="calOpen = calOpen === 'expected' ? null : 'expected'">
          {{ expectedDate }}
        </button>
        <CalendarPopup
          v-if="calOpen === 'expected'"
          :model-value="expectedDate"
          @pick="(d: string) => pickDate('expected', d)"
          @close="calOpen = null"
        />
      </div>
    </div>

    <template #footer>
      <button class="ghost-btn" type="button" @click="emit('close')">取消</button>
      <button class="primary-btn" type="button" data-testid="wr-export" @click="exportWord">
        导出 Word
      </button>
    </template>
  </el-dialog>
</template>

<style scoped>
.wr-grid {
  display: grid;
  grid-template-columns: 120px 1fr;
  gap: 8px 10px;
  align-items: center;
}
.wr-grid label {
  color: var(--muted);
  font-size: 12px;
}
.wr-grid label.top {
  align-self: start;
  padding-top: 6px;
}
.wr-sample-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin: 12px 0 4px;
}
.wr-add {
  width: 42px;
  height: 26px;
  background: linear-gradient(180deg, #3b82f6, #2563eb);
  color: #fff;
  border: none;
  border-radius: 7px;
  font-weight: 700;
  cursor: pointer;
  box-shadow: 0 2px 6px rgba(37, 99, 235, 0.25);
}
.wr-add:hover:not(:disabled) {
  filter: brightness(0.95);
}
.wr-add:disabled {
  background: #cbd5e1;
  cursor: not-allowed;
  box-shadow: none;
}
.wr-table {
  width: 100%;
  border-collapse: separate;
  border-spacing: 0;
  table-layout: fixed;
  border: 1px solid var(--border);
  border-radius: 8px;
  overflow: hidden;
}
.wr-table th {
  background: #f1f5f9;
  color: #475569;
  font-size: 12px;
  font-weight: 600;
  padding: 6px;
  text-align: left;
  border-bottom: 1px solid var(--border);
}
.wr-table td {
  padding: 4px 4px 4px 0;
  border-bottom: 1px solid #f1f5f9;
}
.wr-table tr:last-child td {
  border-bottom: none;
}
.wr-table td.idx {
  text-align: center;
  padding-right: 0;
  color: var(--muted);
  font-size: 12px;
}
.wr-input {
  width: 100%;
  border: 1px solid var(--border-strong);
  border-radius: 5px;
  padding: 4px 6px;
  font-size: 12px;
  outline: none;
  background: #fff;
  transition: border-color 0.15s ease, box-shadow 0.15s ease;
}
.wr-input:focus {
  border-color: var(--blue);
  box-shadow: var(--ring);
}
.wr-dates {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-top: 14px;
}
.date-anchor {
  position: relative;
}
.date-btn {
  border: 1px solid var(--blue-border);
  background: var(--blue-soft);
  border-radius: 8px;
  padding: 4px 10px;
  font-size: 12px;
  font-weight: 600;
  cursor: pointer;
}
.date-btn.blue {
  color: var(--blue);
}
.date-btn:hover {
  background: #e0ebff;
  border-color: #93c5fd;
}
</style>