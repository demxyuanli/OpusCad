# OpusCAD

OpusCAD 是面向 CAD 工程师与操作员的 Agent CAD 工作台。

核心目标：

> 把 LLM 的工程意图，转化为可观察、可验证、可撤销、可恢复的 CAD 特征程序，并让工程师始终掌握最终控制权。

当前仓库已按 v3.0 规划完成 M1–M5 实施：参数化 B-Rep 建模、Agent 受限工具循环与 cancellation、revision/MutationCoordinator 事务、检查点与证据持久化、显式 mm/inch 单位与工程 v6、隔离导入与导入矩阵、面级 select→act、OS 凭据与出域治理、提示注入边界与审计、视口优先工作台与独立评测门禁。版本术语（规划 v3.0、产品 v1、工程格式 v6、会话 schema v4 / 审计 schema v5）见 [requirements.md §1.3](docs/requirements.md)，详细状态以 [implementation-plan.md](docs/implementation-plan.md) 为准。

## 文档入口

- [需求规格 v3.0](docs/requirements.md)：产品定位、信任契约、功能范围、NFR、验收与追溯。
- [设计规格 v3.0](docs/design.md)：模式、工作流、验证、恢复、选择与界面布局。
- [架构规划 v3.0](docs/architecture.md)：事务边界、视口 ACK、检查点、工具契约、内核隔离与数据治理。
- [实施计划 v3.0](docs/implementation-plan.md)：M1–M5 里程碑、任务、依赖、门禁与风险。
- 历史：[需求 v2](docs/archive/requirements-v2.md)、[设计 v1](docs/archive/design-v1.md)。

## 当前能力基线

### 已具备实质实现

- 单实体参数化特征程序：基础体、带孔板、布尔、变换、圆角、倒角、抽壳、楔形、阵列、镜像、扫掠。
- 基准面/偏移平面、局部坐标系、折线/圆弧/圆/样条草图、内孔、约束求解、拉伸、旋转、放样、路径扫掠。
- 稳定 FeatureId、特征名称、参数表达式与特征绑定（标量/向量分量/整数/旋转轴/约束尺寸）。
- 工程格式 v6（`unit`、`revision_id`、导入缓存元数据），兼容加载 v1–v5 并默认迁移为 mm；显式 mm/inch 单位契约与 STEP 单位转换。
- STEP/BREP 导入（预览、目标文档、单位、覆盖确认、进度/取消/超时状态机、Kernel Worker 进程隔离、源缓存 SHA-256）与 STEP/STL/OBJ/BREP 原子导出。
- Agent 流式循环、模式（Ask/Inspect 硬只读、Plan 确认、Build 乐观执行）、运行时工具 Schema 校验、取消/预算/收尾总结、结果信封与结构化恢复。
- revision 与 MutationCoordinator：操作锁仅覆盖 prepare→commit 事务窗口，视口 ACK 携带 revision，过期写入返回 `stale_revision`，失败/取消原子回滚。
- 检查点 schema v3（tab/document/revision/status）fail-closed 保存与原子恢复；启动清理悬挂运行/审批/计划状态；会话库 schema v4 持久化证据束 `evidence_bundles` 与选择目标，schema v5 记录关联 ID 审计事件。
- 几何有效性 + 意图断言双层验证、文档级证据来源与单位、测量/拓扑/剖切查询。
- 面级 select→act：射线→三角索引→CadPartRange→face_id，选择进入 Agent 上下文与 composer 芯片，选中面测量/抽壳工具 fail-closed。
- OS 凭据库（Windows DPAPI 凭据 blob，配置仅存引用）、出域清单与路径/邮箱/凭据脱敏、统一沙箱路径策略、插件/MCP 最小能力白名单、提示注入不可信边界与高风险两步确认、JSON/Markdown 审计报告导出。
- 原生 winit + wgpu 视口、7 个标准视图、显示模式、轴对齐剖切、离屏截图（视觉评测显式区分 real/simulated）。
- 视口优先三栏工作台（左文档/特征/检查点、中视口、右上下文 Dock 默认 Agent），完整特征编辑器（显式 Preview/Apply、重命名、破坏性替换确认）、可访问性焦点管理/live region/紧凑模式与中英文对等。
- 100 个确定性工具回归场景与基线漂移报告；独立 selection 4/4、sketch-entities 5/5、security 5/5、fault-suite、import-matrix、visual-suite 与 scripted/live-llm E2E 门禁。

### v3.0 已落地范围

- 文档/视口/会话/检查点的原子事务与 revision 绑定。
- 检查点作用域、fail-closed 与中断恢复。
- Agent 取消令牌/停止入口与操作锁收窄。
- 几何有效性 + 工程意图两层验证、证据持久化。
- 显式单位（`mm`/`inch`）与工程格式 v6。
- 导入进度、取消、超时、资源隔离与含 LFS 前置的矩阵门禁。
- 面级 select→act。
- 独立的 `scripted-e2e` / `live-llm-e2e` 基线、意图反例与恢复评测；视觉评测真实渲染或显式模拟标签。
- OS 凭据库、数据出域治理、插件能力边界、提示注入防护与审计。
- 视口优先的操作员工作台布局、特征编辑器与可访问性收尾。

## 北极星工作流

导入或新建零件 → Agent 按 Build/Plan 执行修改 → 展示几何有效性与意图测量 → 用户点选面继续微调 → 保存工程或导出。

产品 v1 默认候选任务：120×80×10 安装板、4×Ø8 指定位置通孔、R3 圆角；最终场景在 M3 开始时确认。

## 工作模式

| 模式 | 目标行为 |
| --- | --- |
| Ask | 只读问答；写工具拒绝，不自动升级 |
| Inspect | 只读测量、拓扑、剖切与视图控制 |
| Plan | 只读调查后展示完整工具/参数/目标；确认后才写 |
| Build | 默认乐观执行；高危 Agent 工具仍审批；可停止、撤销、回退 |

> Ask/Inspect 已为硬只读（T1.1）：写工具在分发前被拒绝，需要用户显式切换 Build/Plan。

## 模型提供方

真实中文 Agent 使用依赖在线 OpenAI 兼容或 DeepSeek 提供方。

- OpenAI 兼容：流式工具调用、推理字段与非流式回退。
- DeepSeek：`https://api.deepseek.com` / `deepseek-flash`。
- Local/Recovery Provider：英文确定性 demo 与评测/故障恢复基座，**不是离线中文 CAD**。

环境变量：

| 变量 | 说明 |
| --- | --- |
| `OPUSCAD_API_KEY` / `OPENAI_API_KEY` | OpenAI 兼容 Key |
| `DEEPSEEK_API_KEY` | 无上述 Key 时使用 DeepSeek 并切换预设 |
| `OPUSCAD_BASE_URL` / `OPENAI_BASE_URL` | 自定义端点 |
| `OPUSCAD_MODEL` / `OPENAI_MODEL` | 模型名 |

旧版 `THREED_EXPLORER_*` 环境变量仍作为兼容回退被读取。

API Key 存入 OS 凭据库（Windows DPAPI 加密凭据 blob），`provider.json` 仅保留 `api_key_ref` 引用与公开配置；启动时自动迁移并清理旧明文。提供方设置可配置出域清单与脱敏项，日志/导出/审计不记录明文 Key（FR-SEC-02、FR-SEC-03）。

## 环境要求

- Windows 10/11（当前原生视口、文件对话框与打开目录平台）。
- Rust stable、Node.js 18+、npm、Git LFS、WebView2 Runtime。
- 同级 `dogs` 仓库；`rustcoin3d` 按 workspace 路径依赖可用。

```text
D:\source\repos\
├── OpusCAD\
├── dogs\
└── rustcoin3d\
```

## 快速开始

```powershell
git lfs pull
npm --prefix web install
npm --prefix web run build
cargo build --release -p desktop
.\target\release\opuscad.exe
```

开发检查：

```powershell
cargo check --workspace --all-targets
npm --prefix web run build
```

## 评测口径

现有 `harness-eval` 的 100/100 是**确定性工具链回归**，不是真实 LLM 任务成功率。

```powershell
cargo run --release -p harness-eval -- `
  --report target/eval-report.json `
  --baseline benchmarks/baseline.json `
  --drift-report target/eval-drift.json
```

- `verification_rate=0.930`：93/100 场景产生几何并通过；7 个无几何场景为 N/A。
- `recovery_rate=1.000`：脚本化 RecoveryProvider 的注入失败→重试机制，不是真实模型自主恢复率。
- 视觉评测：设置 `OPUSCAD_EVAL_CAPTURE_HWND` 时走真实渲染捕获，否则在报告与 UI 中显式标注 `simulated` 与原因（`harness-eval --visual-suite`），不把模拟截图当真实可见。
- 独立 E2E 基线：`scripted-e2e` 离线 CI 必过（`benchmarks/e2e-baseline.json`）；`live-llm-e2e` 需 API Key，记录 provider/model/version/repeats/波动与失败分类，无 Key 时输出 skipped 报告且不阻断 CI（`benchmarks/e2e-live-baseline.json`）。
- 其他独立门禁：`--fault-suite`、`--selection-suite`（4/4）、`--sketch-entities-suite`（5/5）、`--security-suite`（5/5）、`--visual-suite`、`--import-matrix`；均不修改 100 场景基线。

## 开发约定

- 自研 `.rs` / `.ts` / `.tsx` / `.css` 文件保持 `< 800` 行。
- 新增 UI 文案同步 `web/src/i18n/en.ts` 与 `zh-CN.ts`。
- 前端禁止 `window.confirm` / `alert`，使用 `InlineConfirmBar` + `useInlineConfirm`。
- 功能变更同步需求、设计、架构与实施计划；历史记录保留在 `docs/archive/`。
- 不以 build、文案或报表通过代替能力验收。

## 发布门禁

```powershell
cargo check --workspace --all-targets
npm --prefix web run build
cargo build --release -p desktop
cargo run --release -p harness-eval -- --baseline benchmarks/baseline.json --drift-report target/eval-drift.json
cargo run --release -p harness-eval -- --e2e-suite scripted --e2e-baseline benchmarks/e2e-baseline.json
cargo run --release -p harness-eval -- --e2e-suite live-llm --e2e-baseline benchmarks/e2e-live-baseline.json
cargo run --release -p harness-eval -- --fault-suite
cargo run --release -p harness-eval -- --selection-suite
cargo run --release -p harness-eval -- --sketch-entities-suite
cargo run --release -p harness-eval -- --security-suite
cargo run --release -p harness-eval -- --visual-suite
cargo run --release -p harness-eval -- --import-matrix
```

门禁要求：含 LFS 前置检查的导入矩阵通过、`scripted-e2e` 必过与 `live-llm-e2e` 独立报告、意图反例、检查点/视口/导入/取消锁故障注入、选择 4/4、草图实体 5/5、安全 5/5、视口视觉 provenance 与文档一致性检查；发布报告记录版本、样本哈希与已知限制。

## 明确不做（产品 v1）

- 完整 CAD 内核替代、离线中文 NL。
- 装配/Mate/配置/BOM、多体运动学。
- 生产级 GD&T/PMI、NURBS 曲面造型。
- 边/顶点 select→act、3D 编辑手柄。
- 非 Windows 原生视口。
- 在核心闭环跑通前扩展插件/MCP 生态。
