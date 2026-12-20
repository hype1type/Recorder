# Recorder — 每日工作记录

对 `raw/每日工作记录.py`（tkinter 单文件 4744 行）的完整重写：**功能一致、数据格式兼容**，技术栈与 CarRe 一致：

- **Rust workspace**：`crates/recorder-core`（纯领域层，无 UI/系统依赖）+ `crates/recorder-tauri`（Tauri 2 薄命令层）
- **前端 `ui/`**：Vue 3 + TypeScript + Vite + Element Plus + Pinia（单元测试用 vitest）
- **数据**：继续读写原来的 `memory.json`、`email_history.json`、`fail_img/`（详见 `docs/data-format.md`）

## 快速开始（Windows / PowerShell）

```powershell
# 1. 安装前端依赖（若 esbuild postinstall 被安全策略拦，用 --ignore-scripts）
cd ui; npm install --ignore-scripts; cd ..

# 2. 检查门：分层守卫 + core 测试 + tauri 单测 + 前端单测/类型检查/构建
./scripts/check.ps1

# 3. 构建 debug exe（必须先建好 ui/dist；debug 必须带 custom-protocol）
./scripts/build.ps1 -DebugBuild

# 4. 运行（默认用仓库下 data\，首次会从 raw\memory.json 复制一份开发数据，绝不改 raw）
./scripts/run.ps1
```

- 日常开发迭代：`cd ui; npm run dev`（Vite）仅用于看样式；真正跑功能要走 `scripts/build.ps1 -DebugBuild` + `scripts/run.ps1`（前端 dist 内嵌进 exe）。
- 发布构建：`./scripts/build.ps1`（release exe 在 `target\release\recorder-tauri.exe`）。未引入 `@tauri-apps/cli`，所以没有自动 NSIS 安装包；需要安装包时自行安装 Tauri CLI 并执行 `tauri build --config crates/recorder-tauri/tauri.conf.json`。
- 数据目录解析：环境变量 `RECORDER_HOME` > exe 向上找到含 `data\memory.json` 的仓库根 > exe 所在目录。

## 文档索引

| 文档 | 内容 |
|---|---|
| `CHANGELOG.md` | **更新说明**：本次新增功能、界面优化、兼容性与验证记录 |
| `AGENTS.md` | **AI / 新人入口规则**：红线、分层、IPC 约定、数据安全、测试门、扩展点、自查清单 |
| `docs/architecture.md` | 架构、模块职责、全部 IPC 命令表、窗口与会话、构建与运行机制 |
| `docs/data-format.md` | `memory.json` / `email_history.json` / `fail_img/` / `logs/` 字段说明与兼容性约定 |
| `docs/feature-parity.md` | Python 原版功能 ↔ 新实现对照表（含每个交互的落地位置） |
| `docs/handoff.md` | **交接文档**：当前状态、如何让 AI 接着开发、与原版的有意差异、待确认事项、调试与验证方法 |
| `docs/carre-architecture-study.md` | 对 `D:\CarRe` 程序架构、代码管理、测试门的调研总结 |
| `docs/ai-prompt-rules.md` | 从 CarRe 提炼的 AI 协作 prompt 规则与模板 |
| `raw/` | 原版 Python 单文件与原始数据（**只读参考**） |

## 交接给下一位 / 下个 AI

1. 先读 `AGENTS.md`（约束）与 `docs/handoff.md`（现状 + 待确认项）。
2. 要改功能时查 `docs/feature-parity.md` 定位原版行为与新代码位置。
3. 改完跑 `./scripts/check.ps1` 并同步文档。