<script setup lang="ts">
import { ref } from 'vue'

/** 失效说明弹窗（对应原版 FailureDialog）。 */
const props = defineProps<{ initial: string }>()
const emit = defineEmits<{
  (e: 'ok', text: string): void
  (e: 'cancel'): void
}>()

const text = ref(props.initial)

function onOk(): void {
  emit('ok', text.value.trim())
}
function onCancel(): void {
  emit('cancel')
}
</script>

<template>
  <el-dialog
    title="失效说明"
    width="440px"
    :model-value="true"
    :close-on-click-modal="false"
    append-to-body
    @update:model-value="(v: boolean) => { if (!v) onCancel() }"
  >
    <div class="dlg-label">请输入失效说明：</div>
    <textarea v-model="text" class="rec-textarea" rows="6" autofocus data-testid="failure-note-input"></textarea>
    <template #footer>
      <button class="ghost-btn" type="button" @click="onCancel">取消</button>
      <button class="primary-btn" type="button" data-testid="failure-note-ok" @click="onOk">保存</button>
    </template>
  </el-dialog>
</template>

<style scoped>
.dlg-label {
  color: var(--muted);
  font-size: 12px;
  margin-bottom: 6px;
}
.rec-textarea {
  width: 100%;
}
</style>