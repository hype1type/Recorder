<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { ElMessageBox } from 'element-plus'
import type { MailData } from '../api/types'
import * as mailApi from '../api/mail'
import { basenameOf } from '../ui/format'
import ComboBox from './ComboBox.vue'

/**
 * 邮件预览弹窗（对应原版 EmailPreviewDialog）：
 * 左键 LabDialog 的"邮件"后右键打开；可编辑收件人/抄送/主题/正文，下拉历史右键可删除；
 * 点"打开 Outlook"时把收件人/抄送 push 进历史并调起邮件。
 */
const props = defineProps<{ mailData: MailData }>()
const emit = defineEmits<{ (e: 'close'): void }>()

const labName = props.mailData.lab_name
const to = ref(props.mailData.to)
const cc = ref(props.mailData.cc)
const subject = ref(props.mailData.subject)
const body = ref(props.mailData.body)
const toOptions = ref<string[]>([])
const ccOptions = ref<string[]>([])

const attachment = computed(() => props.mailData.attachment || '')

function withInitial(hist: string[], initial: string): string[] {
  const arr = [...hist]
  if (initial && !arr.includes(initial)) arr.unshift(initial)
  return arr
}

onMounted(async () => {
  try {
    const hist = await mailApi.mailHistoryGet(labName)
    if (hist.to.length) to.value = hist.to[0]
    if (hist.cc.length) cc.value = hist.cc[0]
    toOptions.value = withInitial(hist.to, to.value)
    ccOptions.value = withInitial(hist.cc, cc.value)
  } catch (e) {
    toOptions.value = withInitial([], to.value)
    ccOptions.value = withInitial([], cc.value)
  }
})

async function onDelete(which: 'to' | 'cc', value: string): Promise<void> {
  const list = which === 'to' ? toOptions : ccOptions
  list.value = list.value.filter((v) => v !== value)
  try {
    await mailApi.mailHistoryDelete(labName, which, list.value)
  } catch (e) {
    await ElMessageBox.alert(String(e), '删除历史失败', { type: 'error' })
  }
}

async function openOutlook(): Promise<void> {
  const toAddr = to.value.trim()
  const ccAddr = cc.value.trim()
  // 修改后的地址自动保存：按实验室分别记忆，置顶去重
  try {
    await mailApi.mailHistoryPush(labName, 'to', toAddr)
    await mailApi.mailHistoryPush(labName, 'cc', ccAddr)
  } catch (e) {
    void e
  }
  const mail: MailData = {
    lab_name: labName,
    to: toAddr,
    cc: ccAddr,
    subject: subject.value.trim(),
    body: body.value.trim(),
    attachment: props.mailData.attachment,
  }
  try {
    await mailApi.mailOpen(mail)
  } catch (e) {
    await ElMessageBox.alert(String(e), attachment.value ? '无法添加附件' : '打开邮件失败', {
      type: 'error',
      confirmButtonText: '确定',
    })
  }
}
</script>

<template>
  <el-dialog
    :title="'邮件预览' + (labName ? ' - ' + labName : '')"
    width="700px"
    :model-value="true"
    :close-on-click-modal="false"
    append-to-body
    @update:model-value="(v: boolean) => { if (!v) emit('close') }"
  >
    <div class="mail-grid">
      <label>收件人</label>
      <ComboBox
        v-model="to"
        :options="toOptions"
        testid="mail-to"
        @delete="(v: string) => onDelete('to', v)"
      />
      <label>抄送</label>
      <ComboBox
        v-model="cc"
        :options="ccOptions"
        testid="mail-cc"
        @delete="(v: string) => onDelete('cc', v)"
      />
      <label>主题</label>
      <input v-model="subject" class="rec-input" data-testid="mail-subject" />
      <label class="top">正文</label>
      <textarea v-model="body" class="rec-textarea" rows="12" data-testid="mail-body"></textarea>
    </div>
    <div v-if="attachment" class="mail-attach">附件：{{ basenameOf(attachment) }}</div>
    <template #footer>
      <button class="ghost-btn" type="button" @click="emit('close')">取消</button>
      <button class="primary-btn" type="button" data-testid="mail-open" @click="openOutlook">
        打开 Outlook
      </button>
    </template>
  </el-dialog>
</template>

<style scoped>
.mail-grid {
  display: grid;
  grid-template-columns: 56px 1fr;
  gap: 9px 10px;
  align-items: center;
}
.mail-grid label {
  color: var(--muted);
  font-size: 12px;
}
.mail-grid label.top {
  align-self: start;
  padding-top: 6px;
}
.mail-attach {
  display: inline-block;
  color: #15803d;
  background: var(--green-soft);
  border: 1px solid #bbf7d0;
  border-radius: 999px;
  padding: 2px 10px;
  font-size: 12px;
  margin-top: 10px;
  margin-left: 66px;
}
</style>