# AGENTS.md — 给 AI / 新开发者的开发规范

> 本文件是本仓库的"AI 入口规则"。任何人（或 AI）在改这个仓库前，先读完本文件与 `docs/architecture.md`。
> 风格与规则沿用 `D:\CarRe` 的实践，研究笔记见 `docs/carre-architecture-study.md`，提示词模板见 `docs/ai-prompt-rules.md`。

## 1. 项目一句话

`Recorder`（每日工作记录）：Rust 核心 `recorder-core`（纯业务、可单测）+ Tauri 2 外壳 `recorder-tauri`（薄 IPC 命令层）+ Vue 3 / TypeScript / Vite / Element Plus / Pinia 前端 `ui/`。
它是对 `raw/每日工作记录.py`（tkinter 单文件）的完整重写：**功能一致、数据文件（memory.json / email_history.json / fail_img）格式完全兼容**。

## 2. 红线（不可违反）

1. **`raw/` 是只读参考**：不得修改、删除、格式化 `raw/` 里的 Python 原版和 `raw/memory.json`。需要真数据做测试时复制到 `data/` 或 `crates/recorder-core/tests/fixtures/`。
2. **`recorder-core` 不得依赖 tauri / 窗口 / 剪贴板 / PowerShell / 文件对话框**：它只做纯数据与业务规则（`cargo test -p recorder-core` 必须能脱离桌面环境跑）。任何 `use tauri` 都是破坏分层。
3. **前端 `.vue` / `stores` / `components` 不得直接 `invoke(...)`**：所有 IPC 只能写在 `ui/src/api/<域>.ts`（`system / records / labs / mail / snipper`），页面只 import 这些函数。
4. **命令层不直接写数据文件**：所有对 `memory.json` / `email_history.json` / 失效图片的读写，必须通过 `MemoryStore::update_memory` / `update_email_history` / `persist_failure_image`（内部加锁 + 内容未变不写 + 临时文件原子替换）。
5. **数据文件损坏时不得覆盖**：`MemoryStore` 读到损坏 JSON 返回 `CoreError::Corrupt`，调用方原样报错，禁止当成空数据继续写（原版 Python 会静默清空，这是有意的改进）。
6. **`memory.json` 顶层字段名/记录字段名是 snake_case 契约**，不得改名或删除；`Memory` / `Record` / `LabRecord` / `EmailHistory` 的 `extra`（`#[serde(flatten)]`）必须保留未知字段，保证向前兼容。
7. **命令签名契约**：命令名 `<域>_<动作>`（小写下划线），参数 camelCase（Tauri 自动转换，Rust 侧写 snake_case），返回 `Result<T, String>`。改签名必须同步 `ui/src/api/*.ts` 与 `docs/architecture.md`。
8. **重活不能阻塞主线程**：COM/Outlook、PowerShell、Excel、截图、导出、OCR 必须是 `async fn` + `tauri::async_runtime::spawn_blocking`（或 `run_script` 子进程）；同步命令只允许做轻量的内存/文件读写。**所有会调用 `WebviewWindowBuilder::build()` / 窗口与 webview 操作（`url()`、`set_focus()` 等）的命令也必须是 `async fn`**（见红线 9）。
9. **窗口路由与建窗**：所有窗口共用同一份内嵌前端。动态建窗（`WebviewWindowBuilder`）必须同时满足两条，否则表现为「窗口边框/标题正常但内容区纯白」：
   - **命令必须是 `async fn`**：`build()` 会把建窗任务投递到主线程再等它返回；同步 command 跑在主线程上会等自己而死锁（CarRe `image_window.rs` 与本项目 `open_window` 都踩过）。
   - **URL 不能自己拼 `WebviewUrl::App("index.html")`**：custom-protocol 下资源协议只认根路径，要沿用主窗口的 URL（`same_url()`：`main.url()` → `WebviewUrl::External`）。
   
   前端 `main.ts` 用 `getCurrentWindow().label` 分流根组件（`main` / `summary-*` / `send-pending` / `snipper`），不靠 URL 查询串。新增窗口要同时改：建窗命令（`labs.rs`/`windows.rs`）、`capabilities/default.json` 的 windows 列表、`main.ts` 路由。
10. **自绘标题栏（参考 CarRe，不用 Win10 原生标题栏）**：主窗口（`tauri.conf.json`）与 `summary-*` / `send-pending`（`labs.rs::open_window`）都是无边框透明窗口：`decorations:false` + `shadow:false` + `transparent:true`；窗口外形圆角/描边由根节点 `.win-shell`（`base.css`）裁出，`TitleBar.vue` 在最大化时给 `<html>` 加 `win-maximized` 去掉圆角。标题栏与最小化/最大化/关闭统一用 `ui/src/components/TitleBar.vue`；`data-tauri-drag-region` 只打在标题条与纯文本上，**按钮上不要打**（否则点击变成拖动）。所需权限（`core:window:allow-start-dragging / internal-toggle-maximize / toggle-maximize / is-maximized` 等）已在 `capabilities/default.json`。新增普通窗口也必须走这套；`snipper` 截图窗是无边框全屏遮罩，不需要 TitleBar。
11. **不引入未评估的依赖**；不要顺手升级 Tauri / Vue / Element Plus 大版本。不要使用 pnpm 假设（本机用 npm，且脚本走 `node ./node_modules/...` 直调，避免 `npx` spawn `cmd.exe` 被拦）。

## 3. 目录速览

```
crates/recorder-core/     纯领域层（无 tauri 依赖）
  src/model.rs            数据结构 + 常量（与 memory.json 一一对应）
  src/store.rs            MemoryStore：加锁、原子写、内容未变不写、失效图片落盘
  src/ops.rs              表单 upsert、记录增删改、项目号记忆、去重分类、送测保存
  src/rules.rs            纯查询视图：记录卡片 / 右侧面板 / 汇总 / 送测中
  src/email.rs            邮件正文/主题生成、收件人历史、附件路径记忆
  src/export.rs           记录导出文件夹结构
  src/ocr.rs              OCR 文本规范化 + PowerShell OCR 脚本
  src/wordsheet.rs        按模板填充 Word 申请单（zip + XML 字符串替换）
  src/paths.rs            数据目录/模板/工具路径解析
  tests/domain.rs         领域集成测试（真实 memory.json fixture）
crates/recorder-tauri/    Tauri 2 外壳
  src/lib.rs              Builder：数据目录、插件、窗口生命周期、托盘/退出、panic 钩子
  src/state.rs            AppState（store / window_ctx / snipper / summary_count / seq）
  src/commands/*.rs       app / form / records / labs / mail / windows 命令
  src/win/*.rs            GDI 截图、PowerShell 脚本（Outlook/Excel/QTest）
  tauri.conf.json         主窗口、bundle、图标
  capabilities/default.json  权限（窗口、opener、dialog、clipboard）
ui/                       Vue 3 + TS + Vite + Element Plus + Pinia
  src/api/*.ts            唯一允许 invoke 的地方
  src/ui/date.ts,format.ts 纯展示辅助（有单测）
  src/stores/app.ts       Pinia 共享状态（bootstrap/snapshot/panel/sortMode）
  src/stores/bootstrap.ts 弹窗/独立窗口按需取常量的缓存
  src/components/*.vue    表单弹窗、编辑弹窗、送测弹窗、Word 弹窗、日历、截图框等
  src/windows/*.vue       SummaryWindow（summary-*）、SendPendingWindow（send-pending）
  tests/*.test.ts         vitest 单测
docs/                     架构、数据格式、功能对照、交接
scripts/                  check.ps1 / build.ps1 / run.ps1
data/                     本地开发数据目录（不要提交；由 scripts/run.ps1 首次生成）
```

## 4. 改代码的工作流

1. 先读 `docs/architecture.md` 相关章节与要改的文件；对照 `docs/feature-parity.md` 确认对应原版行为。
2. 改领域逻辑：写/改 `recorder-core` + 在 `tests/domain.rs` 或模块 `#[cfg(test)]` 补测试 → `cargo test -p recorder-core`。
3. 改 IPC：`commands/*.rs` 新增/调整命令 → `commands/mod.rs` 注册 → `ui/src/api/<域>.ts` 包一层类型化函数 → `ui/src/api/types.ts` 补类型。
4. 改界面：只用 `api/*` 与 `ui/*`；新增样式优先复用 `styles/base.css` 的变量与 `.rec-input/.rec-textarea/.primary-btn/.ghost-btn/.flat-btn/.ctx-menu/.cal-pop`。
5. 交付前跑 `./scripts/check.ps1`（分层守卫 + 后端测试 + 前端单测 + 类型检查 + 构建）。任何一项红都不要声称完成。
6. 改了行为/命令/数据字段：同步更新 `docs/architecture.md`、`docs/feature-parity.md`、`docs/handoff.md` 中对应内容。

## 5. 测试与构建门

```powershell
cargo test -p recorder-core            # 领域单测 + 集成测试（41 个）
cargo test -p recorder-tauri --lib     # 命令层/脚本生成单测
cd ui; node ./node_modules/vitest/vitest.mjs run
cd ui; node ./node_modules/vue-tsc/bin/vue-tsc.js --noEmit
cd ui; node ./node_modules/vite/bin/vite.js build
cargo build -p recorder-tauri --features custom-protocol   # debug（必须带 feature！）
```

- **debug 构建必须 `--features custom-protocol`**，否则 exe 会按 devUrl 模式启动，窗口白屏不报错。
- 前端必须先 `vite build` 再 `cargo build`（`frontendDist = ../../ui/dist` 内嵌进 exe）。
- 本机 npm 的 install 生命周期脚本可能被安全策略拦（esbuild postinstall EACCES）：用 `npm install --ignore-scripts`，esbuild 二进制已随平台包提供；`npx` 可能因 spawn `cmd.exe` 被拒，统一用 `node ./node_modules/...`。
- 三套测试的分工：`recorder-core` 测业务规则与数据兼容；`recorder-tauri` 测 PowerShell 脚本生成、路径/参数校验这类外壳逻辑；`ui/tests` 只测纯函数（展示格式、日期、标签），**不要**在 UI 测试里 mock invoke 去复制后端规则。

## 6. 常见扩展点（照着做就不容易错）

| 想做什么 | 改哪里 |
|---|---|
| 新增字段到记录 | `model.rs` 的 `Record` 加 `Option<T>` + `#[serde(default)]`；`ops.rs` 保存/更新时赋值；前端 `types.ts` + 编辑/展示组件；更新 `docs/data-format.md` 与 fixture 测试 |
| 新增实验室或结果类实验室 | `model.rs` 的 `LAB_NAMES / LAB_RESULT_LABS`；若可在 Word 填表，补 `wordsheet.rs` 模板映射；前端从 `app_bootstrap` 读取，不要硬编码 |
| 新增 Tauri 命令 | `commands/<域>.rs` 加 `#[tauri::command]`（重活用 `async`+`spawn_blocking`）；`commands/mod.rs` 注册；`ui/src/api/<域>.ts` 封装 |
| 新增独立窗口 | `commands/windows.rs` 建窗口 + 写 `window_ctx`；`lib.rs` 的 `on_window_event` 处理关闭回调；`capabilities/default.json` 加 label；`ui/src/main.ts` 分流；`AppState` 需要的话加字段 |
| 新增右键菜单项 | 前端参照 `App.vue` 的 `.ctx-menu`（`position:fixed` + `mousedown` 外部关闭） |
| 新增 PowerShell 脚本 | `win/powershell.rs` 加常量与参数校验单测；执行统一走 `run_script(script, envs, timeout)`（`-EncodedCommand` + 无窗口） |

## 7. 提交前自查清单

- [ ] 没有改 `raw/`；没有把真实个人路径写进代码（原版 `get_msg_dir` 里的 OneDrive 硬编码已去掉，改由 `paths.rs` 推导）
- [ ] 新逻辑在 core 有测试，或前端纯函数有 vitest
- [ ] `./scripts/check.ps1` 全绿
- [ ] `invoke` 只在 `ui/src/api/*.ts`；core 里没有 `tauri`
- [ ] 新/改命令的 Rust 参数名（snake_case）与前端 `invoke` 的 camelCase 键一致
- [ ] 文档已同步（`architecture.md` / `feature-parity.md` / `handoff.md`）
- [ ] 与原版的差异是有意的、已写进 `docs/handoff.md` 的"与原版差异"一节

## 8. 给 AI 的提示词模板

见 `docs/ai-prompt-rules.md`（含"读架构→定位→小步改→跑门→更新文档"模板）。最简开场：

```
先读 AGENTS.md 和 docs/architecture.md，再读 docs/feature-parity.md 里「<功能名>」一行。
我要改：<需求>。请先给出涉及的文件与影响范围，再按分层规则修改；改完跑 ./scripts/check.ps1，
并同步更新 docs 中受影响的段落。
```