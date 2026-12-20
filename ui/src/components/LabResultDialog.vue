<script setup lang="ts">
import { ref } from 'vue'
import { ElMessageBox } from 'element-plus'

/** 送测结果弹窗（对应原版 LabResultDialog）：正常 / 异常（异常必填描述）。 */
const props = withDefaults(
  defineProps<{
    labName: string
    initialResult?: string | null
    initialProblem?: string
  }>(),
  { initialResult: null, initialProblem: '' },
)

const emit = defineEmits<{
  (e: 'ok', result: 'normal' | 'abnormal', problem: string): void
  (e: 'cancel'): void
}>()

const choice = ref<'normal' | 'abnormal'>(props.initialResult === 'abnormal' ? 'abnormal' : 'normal')
const text = ref(props.initialProblem || '')

async function onOk(): Promise<void> {
  const problem = text.value.trim()
  if (choice.value === 'abnormal' && !problem) {
    await ElMessageBox.alert('选择"异常"时，请填写具体问题描述。', '请填写问题', {
      type: 'warning',
      confirmButtonText: '知道了',
    })
    return
  }
  emit('ok', choice.value, problem)
}

function onKeydown(e: KeyboardEvent): void {
  const tag = (e.target as HTMLElement | null)?.tagName
  if (e.key === 'Enter' && tag !== 'TEXTAREA') {
    e.preventDefault()
    void onOk()
  }
}
</script>

<template>
  <el-dialog
    :title="`送测结果 - ${props.labName}`"
    width="480px"
    :model-value="true"
    :close-on-click-modal="false"
    append-to-body
    @update:model-value="(v: boolean) => { if (!v) emit('cancel') }"
    @keydown="onKeydown"
  >
    <div class="res-head">请选择「{{ props.labName }}」的送测结果：</div>
    <div class="res-opts">
      <button
        type="button"
        class="res-btn"
        :class="choice === 'normal' ? 'on-normal' : 'off'"
        data-testid="result-normal"
        @click="choice = 'normal'"
      >
        {{ choice === 'normal' ? '正常 ✓' : '正常' }}
      </button>
      <button
        type="button"
        class="res-btn"
        :class="choice === 'abnormal' ? 'on-abnormal' : 'off'"
        data-testid="result-abnormal"
        @click="choice = 'abnormal'"
      >
        {{ choice === 'abnormal' ? '异常 ✗' : '异常' }}
      </button>
    </div>
    <div class="res-label" :class="choice === 'abnormal' ? 'abn' : 'nor'">
      {{ choice === 'abnormal' ? '异常问题描述（必填）：' : '送测结果说明/描述（选填）：' }}
    </div>
    <textarea v-model="text" class="res-textarea" rows="4" data-testid="result-problem"></textarea>
    <template #footer>
      <button class="ghost-btn" type="button" @click="emit('cancel')">取消</button>
      <button class="primary-btn" type="button" data-testid="result-ok" @click="onOk">确定</button>
    </template>
  </el-dialog>
</template>

<style scoped>
.res-head {
  font-weight: 700;
  color: var(--text);
  margin-bottom: 4px;
}
.res-opts {
  display: flex;
  gap: 10px;
  margin-top: 12px;
}
.res-btn {
  flex: 1;
  border: 1px solid transparent;
  border-radius: 10px;
  padding: 11px 0;
  font-weight: 700;
  font-size: 14px;
  cursor: pointer;
}
.res-btn.off {
  background: #f1f5f9;
  color: #475569;
  border-color: var(--border);
}
.res-btn.off:hover {
  background: #e8edf5;
  color: var(--text);
}
.res-btn.on-normal {
  background: linear-gradient(180deg, #22c55e, #16a34a);
  color: #fff;
  box-shadow: 0 4px 12px rgba(22, 163, 74, 0.3);
}
.res-btn.on-abnormal {
  background: linear-gradient(180deg, #ef4444, #dc2626);
  color: #fff;
  box-shadow: 0 4px 12px rgba(220, 38, 38, 0.3);
}
.res-label {
  font-size: 12px;
  margin: 14px 0 5px;
}
.res-label.abn {
  color: var(--red);
}
.res-label.nor {
  color: #15803d;
}
.res-textarea {
  width: 100%;
  border: 1px solid var(--border-strong);
  border-radius: var(--radius-sm);
  padding: 7px 9px;
  font-size: 13px;
  line-height: 1.55;
  resize: vertical;
  outline: none;
  transition: border-color 0.15s ease, box-shadow 0.15s ease;
}
.res-textarea:focus {
  border-color: var(--blue);
  box-shadow: var(--ring);
}
</style>