# OpusCAD 架构规划 v3.0

| 项目 | 内容 |
| --- | --- |
| 文档版本 | 3.0（2026-12-23 评审修订） |
| 状态 | 目标架构；指导 M1–M5 实现 |
| 对应需求 | [requirements.md](./requirements.md) |
| 产品设计 | [design.md](./design.md) |
| 实施计划 | [implementation-plan.md](./implementation-plan.md) |

## 1. 架构目标

架构必须支撑四条产品承诺：

1. **一致**：文档、视口、会话、检查点与撤销栈不会分叉。
2. **可控**：模式、审批、取消、数据出域与插件权限是硬边界。
3. **可证**：每次变更都有版本化几何/意图证据与审计记录。
4. **可恢复**：导入、工具、渲染与持久化失败都能收敛并恢复。

本文件描述目标架构，不把当前实现能力提前记为已完成。文档/规划 v3.0、产品 v1、工程格式 v6 与会话 schema v4 的术语区分见 [requirements.md §1.3](./requirements.md)。

## 2. 系统上下文

```mermaid
flowchart TB
    subgraph Client
        WEB[WebView2 / React 工作台]
        VIZ[原生 winit + rustcoin3d 视口]
    end
    subgraph Host[Tauri Desktop Host]
        CMD[命令边界 / 校验 / 审计]
        COORD[MutationCoordinator]
        AGH[Agent Host / Cancellation]
        DOC[DocumentState / Workspace]
        SES[Session / Checkpoint Store]
        SEC[Credential / Egress / Plugin Policy]
    end
    subgraph Core
        AG[harness-agent]
        AI[harness-ai]
        CAD[harness-cad]
        VZ[harness-viz]
        PLUG[harness-plugin]
        EVAL[harness-eval / E2E]
    end
    subgraph Workers
        KW[Kernel Worker Process]
        DB[(SQLite)]
    end
    EXT[Online LLM]
    DOGS[dogs B-Rep]
    R3D[rustcoin3d / wgpu]

    WEB --> CMD
    CMD --> COORD
    COORD --> DOC
    COORD --> VZ
    COORD --> SES
    CMD --> AGH
    AGH --> AG
    AG --> AI --> EXT
    AG --> PLUG
    AG --> CAD
    CAD --> KW
    KW --> DOGS
    VZ --> R3D
    VIZ --> R3D
    DOC --> DB
    SES --> DB
    SEC --> CMD
    SEC --> AGH
    EVAL --> AG
    EVAL --> CAD
```

## 3. 组件职责

| 组件 | 职责 | 不应承担 |
| --- | --- | --- |
| `web` | 工作台布局、任务/证据呈现、用户决策、可访问性 | 直接判定 CAD 正确性 |
| `apps/desktop` | 组合根、命令校验、事务协调、线程/进程生命周期、审计 | 业务规则散落在 Tauri 命令 |
| `harness-agent` | 模式、计划、工具编排、上下文、取消、结果信封 | 直接操作 Tauri/渲染句柄 |
| `harness-ai` | 提供方协议、流式解析、模型消息 | CAD 业务与文件策略 |
| `harness-cad` | 特征程序、重放、单位、测量、几何/意图验证、IO | UI 状态与网络 |
| `harness-viz` | 网格/场景桥接、拾取、渲染 ACK、队列管理 | 文档提交决策 |
| `harness-plugin` | 工具注册、MCP 传输、能力声明 | 绕过统一策略执行 |
| `harness-eval` | 工具回归、E2E、意图/恢复/选择门禁 | 修改生产基线来掩盖失败 |
| Kernel Worker | 隔离导入/网格化/重放，提供进度/取消/超时 | 持有 UI/文档锁 |

## 4. 关键数据流

### 4.1 Agent 回合

```mermaid
sequenceDiagram
    participant UI as Web
    participant HOST as Desktop Host
    participant AG as harness-agent
    participant TOOL as ToolExecutor
    participant COORD as MutationCoordinator
    participant VIZ as Viewport
    participant DB as Session Store

    UI->>HOST: submit_prompt(mode, prompt, intent)
    HOST->>DB: save_checkpoint(fail-closed)
    HOST->>AG: run_turn(cancel_token)
    Note over HOST,AG: 模型与审批等待期间不持有文档 operation 锁
    loop 模型/工具迭代
        AG->>AG: 组装版本化上下文
        AG->>TOOL: validated tool call
        TOOL->>COORD: prepare(expected_revision)/verify
        Note over COORD: operation 锁仅覆盖 prepare -> commit 窗口
        COORD->>VIZ: SetCadBuild(revision_id)
        VIZ-->>COORD: ACK(revision_id)
        COORD->>DB: commit workspace + evidence + audit
        COORD-->>AG: EvidenceBundle
        AG-->>UI: snapshot/event
    end
    AG-->>HOST: completed/failed/cancelled
    HOST->>DB: persist final state
```

若用户在 Agent 模型/审批等待期间修改了文档，下一次工具事务的 `expected_revision` 不匹配，返回结构化 `stale_revision` 恢复动作，而不是覆盖用户编辑。

### 4.2 文档变更事务

```mermaid
stateDiagram-v2
    [*] --> Prepared
    Prepared --> Verified: 几何+意图通过
    Verified --> Presented: 视口 ACK
    Presented --> Committed: 文档/栈/工作区提交
    Committed --> Published: 事件/审计
    Prepared --> Compensating: 失败/取消
    Verified --> Compensating: 失败/取消
    Presented --> Compensating: 失败/取消
    Committed --> Compensating: 发布前失败
    Compensating --> [*]: 恢复旧 revision
```

事务锁顺序固定为 `operation -> workspace/inner -> checkpoint/session`。`operation` 锁只覆盖 `prepare → commit` 变更事务与提交窗口，不覆盖模型流式等待、审批等待或长只读等待；视口 ACK 等待不持有文档 inner 锁，避免渲染线程反向等待。失败或取消路径必须在返回前释放 `operation` 锁。

### 4.3 导入管线

```mermaid
flowchart LR
    F[文件选择/预览/单位] --> Q[queued]
    Q --> I[importing]
    I --> M[meshing]
    M --> V[几何验证]
    V --> A[视口 ACK]
    A --> C[提交 import 特征]
    I -->|错误| E[failed]
    M -->|错误| E
    V -->|错误| E
    Q -->|取消| X[cancelled]
    I -->|取消| X
    M -->|取消| X
```

- 解析、网格化、重放进入 Kernel Worker；宿主只接收进度与结果。
- 每个阶段有截止时间与取消令牌；worker 不可响应时宿主可终止进程。
- 所有 B-Rep 面必须产生有效三角网格；任何缺失/非有限坐标均为失败。

### 4.4 选择管线

```mermaid
flowchart LR
    P[on_pick node + point] --> R[相机射线]
    R --> T[三角索引命中]
    T --> M[CadPartRange 映射]
    M --> S[SelectionTarget face_id]
    S --> D[桌面状态/审计]
    S --> A[Agent 上下文]
    S --> U[composer 芯片]
    U --> C[工具目标校验]
```

### 4.5 验证管线

```mermaid
flowchart LR
    B[CadBuild / 测量] --> G[GeometryReport]
    I[IntentAssertions] --> N[IntentReport]
    G --> E[EvidenceBundle]
    N --> E
    E --> V[视口/文档门禁]
    E --> UI[验证工作区]
    E --> DB[审计/评测]
```

## 5. 并发、所有权与取消

| 执行单元 | 所有权 | 通信 | 取消 |
| --- | --- | --- | --- |
| Tauri 主线程 | 窗口、命令路由、状态注册 | invoke/event | 不执行长任务 |
| WebView | UI 状态、用户决策 | Tauri event/invoke | 发送取消命令 |
| Agent 线程 | 回合、模型流、工具编排；模型/审批等待不持文档锁 | snapshot/event、mpsc | 取消令牌传递到模型/审批/工具/等待 |
| 文档操作 | `operation` 互斥锁仅覆盖变更事务窗口 | 命令/工具事务 + `expected_revision` | 准备阶段可取消，取消/失败立即释放锁 |
| 渲染线程 | 引擎、场景、拾取、ACK | UserEvent + revision | 丢弃过期发布 |
| 细化 worker | 网格 LOD 任务 | 有界队列 | 合并/丢弃过期请求 |
| Kernel Worker | 导入/网格化/重放 | IPC + 进度 | 终止进程 |
| SQLite | 会话、工作区、检查点、审计 | 事务 | 回滚 |

规则（目标基线，T1.10 收窄现有整轮持锁实现）：

- UI 轮询只读，不获取 `operation` 锁；`workspace()`、`current()`、`history()` 等只读查询只取 inner 锁。
- Agent 回合**不整轮持有** `operation` 锁；每次写工具在变更事务窗口获取，事务结束或取消立即释放。模型请求、审批等待、工具等待期间 GUI 可正常编辑。
- 并发写通过 `expected_revision` 防护：若 GUI 编辑推进了修订，Agent 下一次写事务返回 `stale_revision`，不静默覆盖；用户触发写时若事务正在进行，`begin_operation` fail-fast 并给出可操作提示。
- `operation` 与后续锁顺序固定为 `operation -> workspace/inner -> checkpoint/session`；渲染线程不反向获取文档锁。
- 所有等待审批、模型请求、视口 ACK、worker 结果均可取消；取消路径必须释放已持有的 `operation` 与 inner 锁。
- 共享锁中毒时恢复 inner/operation 并记录错误，不静默忽略。

> 当前实现基线（T1.10 前）：`apps/desktop/src/agent_host/jobs.rs` 在回合线程开头获取 `lock_operation()` 并持有到回合结束。这是待替换的过渡实现，不得作为默认安全设计；T1.10 验收包含取消后锁立即释放与审批等待期间 GUI 可写的故障注入测试。

## 6. 事务与失败语义

### 6.1 MutationCoordinator

```text
MutationRequest {
    session_id, tab_id, document_id, expected_revision
    mutation, intent_assertions, cancel_token
}

MutationResult {
    status: committed | failed | cancelled
    old_revision, new_revision
    evidence: Option<EvidenceBundle>
    error: Option<StructuredError>
}
```

处理步骤：

1. 获取 `operation` 锁并校验 `expected_revision`，防止基于旧状态提交（失败返回 `stale_revision`）。
2. 克隆文档并应用变更。
3. 几何 + 意图验证。
4. 发布视口并等待同 revision ACK（等待期间不持有文档 inner 锁）。
5. 提交文档、撤销/重做、工作区、证据与审计。
6. 发布会话/UI 事件并释放 `operation` 锁。

失败/取消补偿：恢复旧文档与视口 revision；撤销栈不变；会话事件只发布最终状态；立即释放操作锁。任何“已提交但发布失败”必须记录可恢复审计，不能假装未发生。

### 6.2 检查点

- `Checkpoint` 作用域包含 session/tab/document/revision。
- 保存使用数据库事务；失败返回错误，Agent 回合不得继续假装有安全网。
- 恢复先准备所有资源，再原子切换；视口 ACK 失败则恢复旧视口。
- 旧检查点缺少 tab/revision 时按活动标签迁移，并标记 `legacy=true`。

### 6.3 中断恢复

启动时扫描：

- `busy=true` 或 `running` 工具 → `interrupted`。
- `pending` 审批 → `expired/interrupted`，不保留可点击假审批。
- 未完成事务 → 按 audit/revision 回滚到最后一致状态。
- 损坏工作区 → 单标签降级，不影响其他标签。

## 7. 工具契约与策略

### 7.1 执行前管线

```text
normalize name
→ registry lookup
→ runtime JSON Schema validation
→ mode guard
→ risk/approval policy
→ target/revision validation
→ cancellation/deadline check
→ execute (panic isolated)
→ envelope + evidence + audit
```

### 7.2 Schema 校验

- 内置工具由静态定义生成 Schema；插件提供同一结构。
- 运行时校验 required、additionalProperties、类型、enum、范围、数组长度、字符串长度。
- 校验失败不进入执行器，返回 `invalid_arguments` 与字段路径。
- 数值必须有限；索引/数量必须符合域约束。

### 7.3 策略

- Ask/Inspect：只读工具白名单；写工具拒绝。
- Plan：只读调查自动执行；写调用进入完整计划预览。
- Build：auto/confirm 按工具风险；confirm 可配置但默认开启。
- 插件/MCP：能力声明 + 风险等级 + 用户确认；不得绕过模式守卫。

### 7.4 取消

- 回合级取消令牌传递到模型请求、审批等待、工具执行、视口 ACK 与 worker；迭代预算、单步/回合超时与取消共同受控。
- 已成功工具保留并生成检查点；未启动工具标记 skipped/cancelled；取消收尾生成总结；操作锁在清理完成后立即释放，使 GUI 写恢复可用。
- 取消不是错误恢复的替代品；UI 提供回到检查点或继续。

## 8. 领域模型与持久化

### 8.1 文档与工程

- `CadDocument` 增加 `document_id`、`revision_id`、`unit`、`source_imports`、`verification`（运行时缓存）。
- 单位字段契约（与 design §5.1 一致）：
  - 支持单位：`mm` / `inch`（序列化 `"mm"` / `"inch"`），其他值拒绝；`cm`/`m` 不在产品 v1 承诺。
  - 运行时与证据：`CadDocument.unit`、`EvidenceBundle.unit`、`Measurement.unit` 均显式记录；期望/实际/容差/误差使用文档单位。
  - 工程 v6 JSON 顶层字段：`format: "opuscad-cad-project"`、`version: 6`、`"unit": "mm" | "inch"`、`"revision_id": <u64>`；同时保存可重放特征/参数/导入缓存元数据。
  - 旧工程 v1–v5：缺少 `unit` 时迁移默认 `"mm"` 并记录迁移来源；非法/未知单位拒绝加载。
  - 换算：1 inch = 25.4 mm；STEP 导入/导出读取/写入文件单位并转换到文档/目标单位；内核校验阈值以毫米基准换算到文档单位；显式单位转换动作负责重缩放长度型参数、绑定常量、deflection 与容差。
  - 工具信封：新增 `revision_id` 与度量/验证结果 `unit`；旧字段保留并标记 deprecated。

### 8.2 会话数据库 schema v4

| 表 | 变化 |
| --- | --- |
| `sessions` | 增加 active_document/revision、数据出域策略快照（当前策略快照随 provider 配置与运行期清单保存） |
| `workspaces` | 每标签 document_id/revision/unit/dirty |
| `checkpoints` | 增加 tab_id/document_id/revision_id/status（saved/restoring/failed） |
| `checkpoint_index` | 增加作用域字段与索引 |
| `evidence_bundles` | 新增：`id`、`session_id`、`tab_id`、`document_id`、`revision_id`、`unit`、`source`（`stored`/`recomputed`）、`geometry_json`、`intent_json`、`measurements_json`、v4 增加可空 `target_json`（选中 face 的 `EvidenceTarget`）、`model_version`、`tool_versions_json`、`kernel_version`、`created_at`；索引 `(document_id, revision_id, created_at)` |
| `audit_events` | 新增：关联 ID、版本、参数摘要、结果、`evidence_ref`（指向 `evidence_bundles.id` 或重算记录） |
| `credentials` | 只存 OS 凭据引用，不存明文 Key |

迁移原则：旧数据可加载；迁移失败保留原库并返回明确错误；不静默丢弃检查点。

### 8.3 证据存储

- **工程文件边界**：`.opuscad` 只保存可确定性重放的几何/特征/参数/绑定/`unit`/`revision_id`/导入缓存元数据，不保存 `EvidenceBundle`、时间戳或版本快照，避免工程重存不确定与跨版本漂移。
- **会话库边界**：`EvidenceBundle` 持久化到 `evidence_bundles`，以 `(session_id, tab_id, document_id, revision_id)` 作用域关联；运行时 `CadDocument.verification` 只是缓存，反序列化工程后为空。
- **读取优先级与重算**：同一 `(document_id, revision_id)` 存在 `source=stored` 证据时优先展示与审计引用；缺失时才可确定性重算，写入 `source=recomputed` 的新记录与新的 `created_at`。历史证据不可覆盖；UI/报告必须显示 source、created_at 与版本字段。
- **审计脱敏**：审计记录不保存完整模型响应中的敏感内容；按数据策略保存摘要/哈希，不记录明文凭据。

## 9. 安全边界

### 9.1 文件系统

- 所有路径解析统一 `canonicalize + contains`，覆盖 Windows junction/符号链接。
- 导入源、工程重放、导出、删除使用同一路径策略模块。
- 临时文件 + 原子 rename；失败清理半成品。

### 9.2 凭据

- Windows DPAPI/凭据管理器；`provider.json` 仅存引用与公开配置。
- UI 只显示 set/hint；日志与审计脱敏。
- 提供方切换/删除凭据有明确 UI 动作。

### 9.3 数据出域

- 模型请求前生成 `EgressManifest`：文档摘要、特征、文件列表、截图、选择。
- 用户可配置允许范围与脱敏规则；UI 在实际发送前提示。
- Local/Recovery 不访问网络，仅用于 demo/评测。

### 9.4 插件/MCP

- manifest 声明 executable、args、env、cwd、文件/网络能力。
- 默认最小权限；未声明能力拒绝。
- 子进程生命周期、超时、输出大小与关闭清理受宿主管理。

### 9.5 提示注入

- 系统提示与用户意图分离；工具输出标记为不可信数据。
- 高风险工具不因模型文本中的“请直接执行”而跳过确认。
- 审计记录策略拒绝原因。

## 10. 性能与资源隔离

### 10.1 Kernel Worker

目标：将导入、网格化、重放放入独立进程，通过 IPC 传递请求、进度、取消与结果。

理由：进程内 `catch_unwind` 无法处理死循环、OOM、abort；线程超时也不能强制终止 Rust 线程。

阶段：

1. M2 spike：测量 IPC 成本、序列化边界、进程启动/复用、取消响应。
2. 先隔离导入/网格化，再评估重放。
3. 若进程隔离暂不可行，必须明确标注限制，并提供进度、取消、看门狗与失败恢复；不得承诺硬超时。

T2.2 spike 退出条件（参考机测量，写入 spike 报告；数值随 profiling 校准但不得取消）：

| 判据 | 通过标准 |
| --- | --- |
| IPC 延迟 | 典型请求/元数据往返 p95 ≤ 50 ms，且端到端开销相对进程内基线 ≤ 10% |
| 取消响应 | 可响应 worker 取消确认 ≤ 500 ms；卡死 worker 可被宿主强制终止 ≤ 2 s |
| 崩溃恢复 | 子进程崩溃/断开检测并恢复宿主可操作 ≤ 2 s，不污染当前文档 |
| 序列化边界 | 仅传递可序列化请求/结果（特征/工程 JSON、网格缓冲、报告）；不跨 IPC 共享内核句柄 |
| 生命周期 | worker 复用无状态泄漏；几何结果与进程内基线指标/哈希一致 |

Spike 未达标的 fallback：允许以“进程内导入/网格化 + 进度/取消/看门狗 + 显式限制说明”推进 M3，不得宣称硬超时已解决；限制写入发布报告与 ADR-04，同时保留后续进程隔离任务。

> T2.2 实测结论（2026-12-23，debug 参考机，`crates/harness-cad/tests/worker_spike.rs`）：stdio NDJSON ping p95 = 0 ms；a3n00.stp 端到端开销 0.28%（6522 ms vs 6540 ms）；取消强杀 10 ms / 取消墙钟 109 ms；重启恢复 4 ms；进程内与 worker 几何 SHA-256 摘要一致。Kernel Worker 进程边界已落地并满足全部判据。

### 10.2 资源预算

- 文件大小、面/边/顶点数、三角数、内存、耗时预算可配置。
- 超预算返回 `resource_budget_exceeded`，不提交半成品。
- 导入矩阵在参考机记录基线，预算由 profiling 结果固定。

### 10.3 渲染队列

- 细化请求有界；同 revision 的旧请求可合并/丢弃。
- 视口发布携带 revision，过期 ACK 不影响当前事务。
- Drop/切标签时取消并 join worker，避免阻塞渲染线程。
- 当前实现：`CadRefinementWorker` 容量 4，合并同 spec/view/policy 请求、丢弃旧视角与满队列最旧请求；指标经 `ViewportStatus.refinement` 暴露（queue_len/accepted/merged/dropped_stale/dropped_full/completed/failed/cancelled）。

## 11. 可观测性与审计

### 11.1 关联 ID

每次会话、回合、工具、变更事务、视口发布、检查点与导入任务都有关联 ID。结构化日志（JSON 行或 tracing 字段）至少包含：`session_id`、`turn_id`、`tool_call_id`、`mutation_id`、`document_id`、`revision_id`、`checkpoint_id`、`mode`、`actor`、`result`；日志与 UI 事件使用同一 ID。一次变更可从用户请求追踪到工具、事务、视口 ACK、证据与持久化记录，且不记录明文凭据或敏感正文。实现任务见 T1.13。

当前实现：`harness-agent::logging` 维护线程关联上下文与脱敏 JSON 行追加写入 `sandbox/logs/events.jsonl`；桌面 `export_diagnostics` 将脱敏日志导出到 `sandbox/exports/`。

### 11.2 审计事件

```text
AuditEvent {
    id, timestamp, actor
    session_id, turn_id, tool_call_id
    document_id, tab_id, old_revision, new_revision
    mode, policy_decision
    model_version, tool_version, kernel_version
    arguments_digest, result_status, evidence_ref
}
```

### 11.3 指标

- 导入阶段耗时、取消率、失败分类。
- Agent 工具成功率、意图通过率、恢复成功率。
- 视口 ACK 延迟/失败率。
- 检查点保存/恢复成功率。
- 真实 LLM E2E 的重复波动与失败类别。

## 12. 构建、测试与部署

### 12.1 构建门禁

```text
cargo check --workspace --all-targets
npm --prefix web run build
cargo build --release -p desktop
harness-eval --baseline benchmarks/baseline.json --drift-report ...
E2E suite (independent baseline)
Fault-injection suite
```

### 12.2 测试分层

| 层 | 内容 |
| --- | --- |
| 单元 | 表达式、约束、Schema、单位换算、路径、策略、锁/取消状态机、日志关联 ID |
| 组件 | MutationCoordinator、CheckpointStore、EvidenceStore、SelectionResolver |
| 集成 | 文档→视口 ACK→会话、导入 worker、插件策略、取消后锁释放与 expected_revision 冲突 |
| E2E | `scripted-e2e`（CI 必过）与 `live-llm-e2e`（需 Key，独立报告）；北极星任务、意图反例、选择操作、恢复 |
| 视觉/可访问性 | 真实渲染或显式 simulated 标签、标准视图、焦点、键盘、对比度 |

### 12.3 部署

- 产品 v1 保持 Windows 单进程桌面 + Kernel Worker 子进程。
- 前端静态资源由 Tauri 嵌入；视口保持原生子窗口。
- 外部 dogs/rustcoin3d 版本锁定并在发布报告中记录。

## 13. 架构决策记录

| ADR | 决策 | 备选 | 理由 |
| --- | --- | --- | --- |
| ADR-01 | 统一 MutationCoordinator | 各命令自行提交 | 跨资源一致性只能集中管理 |
| ADR-02 | 视口 revision + ACK | 异步入队即成功 | 文档/视口不能分叉 |
| ADR-03 | 检查点 tab/document/revision 作用域 | 仅活动文档 | 多标签与重启恢复需要明确作用域 |
| ADR-04 | Kernel Worker 进程隔离 | 进程内线程 + catch_unwind | 死循环/OOM/abort 无法靠线程超时解决 |
| ADR-05 | 运行时 Schema 强制校验 | 仅模型侧 Schema | 插件与模型输出都不可信 |
| ADR-06 | 几何+意图双层证据 | 单一验证印章 | 几何有效不等于设计正确 |
| ADR-07 | CPU raycast 面选择 | 等待 rustcoin3d 三角 ID | 现有 CadPartRange 已具备映射基础 |
| ADR-08 | E2E 独立基线 | 并入 100 场景 | 避免污染确定性工具回归 |
| ADR-09 | OS 凭据库 + 出域清单 | 明文配置 | CAD IP 与凭据是核心信任 |
| ADR-10 | 审计事件与版本快照 | 仅聊天记录 | 需要可复现与可审计 |
| ADR-11 | `operation` 锁只覆盖变更事务窗口 | 整轮持锁 | 长模型/审批等待不能阻塞 GUI；以 expected_revision 解决并发编辑 |
| ADR-12 | 工程文件不存时间戳证据，证据入库 `evidence_bundles` | 证据随工程 JSON | 工程确定性重存与审计可复现分开满足 |

## 14. 迁移计划

1. **数据兼容**：工程 v1–v5 → v6（默认 `unit: "mm"`）；会话 schema v2 → v3 → v4；旧检查点补 tab/document/revision 作用域；新增 `evidence_bundles`，v4 增加 `target_json` 目标列。
2. **行为兼容**：保留既有工具名与信封旧字段，新增 `revision_id`/evidence/unit；废弃字段标记；并发写以 `expected_revision` 冲突收敛。
3. **UI 迁移**：T2.8 在 M2 先落地“中视口 + 右上下文”骨架并保留既有操作；T3.5/T4.2 基于新骨架实现；T5.1 再做视觉收尾与高级菜单。
4. **基线兼容**：100 场景基线不变；E2E 新基线独立并按 `scripted`/`live-llm` 分库评审；视觉评测标注 real/simulated。
5. **回滚**：新格式写入前保留旧格式可读；迁移失败不覆盖原数据；T2.2 spike 失败按 fallback 记录显式限制推进，不静默伪装硬超时。

## 15. 需求追溯

| 需求 | 架构机制 | 任务 | 验证 |
| --- | --- | --- | --- |
| TC-01 / FR-AGT-02 | 模式守卫、移除自动升级 | T1.1 | Ask/Inspect 零写入测试 |
| FR-AGT-05 | 运行时 Schema 校验 | T1.2 | 非法参数执行前拒绝测试 |
| FR-AGT-07/08 | 取消令牌、timeouts、预算、结构化恢复动作 | T1.9 | 取消/收尾/预算测试 |
| TC-02 / FR-REC-02 / FR-REL-01 | MutationCoordinator、补偿、事务窗口锁、expected_revision | T1.3 / T1.10 | 故障注入无分叉、无死锁、取消即释放 |
| TC-03 / FR-REC-01 | fail-closed、作用域检查点 | T1.4 / T1.5 | 保存/恢复失败测试、迁移测试 |
| TC-04 / FR-VER | EvidenceBundle、双层验证、`evidence_bundles` | T1.6 / T3.2 / T3.5 | 意图反例、证据作用域测试 |
| FR-REL-04/05 | 有界渲染队列、统一长任务终态、启动对账 | T1.11 / T1.12 | 队列/故障注入终态测试 |
| TC-05 / FR-IO / FR-REL-02 | Worker、进度/取消/超时、资源预算、LFS 矩阵前置 | T2.1–T2.6 | 导入矩阵与故障测试 |
| FR-IO-06 | 导入缓存、自包含工程、缺失提示 | T2.7 | 删除源文件可重开/明确缺失测试 |
| FR-CAD-06 | 单位字段/格式/STEP 转换契约 | T1.7 | mm↔inch 往返、v5→v6、非法单位拒绝 |
| FR-CAD-07/08 | 完整特征编辑器、基准面/局部坐标系、圆弧草图 | T5.2 / T5.7 | 帮助能力表单、非原点平面与草图重放 |
| TC-06 / FR-AGT-04 | Agent 审批与本地确认分离 | T1.1/T3.3/T5.8 | 双路径 UI/策略、注入负向测试 |
| TC-07 / FR-SEC | 凭据、出域、插件能力、路径、提示注入防护 | T1.8 / T5.4 / T5.8 | 安全负向测试 |
| TC-08 / FR-OBS-01 | 关联 ID 结构化日志、AuditEvent、版本快照 | T1.13 / T5.4 | 链路日志与审计导出测试 |
| FR-SEL | SelectionResolver、CadPartRange、revision 作用域选择与 fail-closed 面工具 | T4.1–T4.4（完成） | `harness-eval --selection-suite` 4/4 |
| FR-EVL | 三套基线、独立 scripted/live E2E、真实/模拟标注 | T2.6 / T3.4 / T3.6 / T3.7 | CI 门禁与报告字段检查 |
| FR-UI | 视口优先骨架先行、右侧上下文、可访问性 | T2.8 / T5.1 / T5.3 | 布局尺寸/键盘/焦点门禁 |
