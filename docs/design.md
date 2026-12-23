# OpusCAD 设计规格 v3.0

| 项目 | 内容 |
| --- | --- |
| 文档版本 | 3.0（2026-12-23 评审修订） |
| 状态 | 目标设计；用于指导 v3 实现 |
| 对应需求 | [requirements.md](./requirements.md) |
| 系统架构 | [architecture.md](./architecture.md) |
| 实施计划 | [implementation-plan.md](./implementation-plan.md) |
| 历史归档 | [design-v1.md](./archive/design-v1.md) |

## 1. 产品定义与设计原则

OpusCAD 是 CAD 工程师/操作员的 Agent 工作台。产品 v1 的核心不是工具数量，而是把一次 CAD 意图变成可观察、可验证、可恢复的特征程序。版本术语以 [requirements.md §1.3](./requirements.md) 为准。

设计原则：

1. **视口优先**：模型是工作对象，Agent 是主创建路径，但聊天不取代空间工作区。
2. **证据先于结论**：几何有效性、工程意图、实际测量与版本信息分开呈现。
3. **默认可恢复**：每次 Agent 变更都有可用检查点；恢复失败不留半状态。
4. **模式是硬边界**：Ask/Inspect 不写；Plan 先批后做；Build 乐观执行但可停止、可回退。
5. **人类权威**：Agent 审批只约束 Agent 工具；GUI 破坏性操作有本地确认。
6. **渐进披露**：操作员主面只保留检查、参数、验证、文件与 Agent；开发者能力进入高级菜单。
7. **不静默失败**：进度、取消、超时、资源预算与明确终态是长任务的基本要求。
8. **数据边界可见**：单位、凭据、出域范围、插件权限与审计是产品功能，不是附录。

## 2. 信任模型

### 2.1 信任契约

需求 TC-01–TC-08 是 UI、Agent、CAD、视口与持久化共同遵守的契约。任何一层不得通过文案把较弱的保证伪装成更强保证。

### 2.2 模式状态机

```mermaid
stateDiagram-v2
    [*] --> Build
    Build --> Ask: 用户切换
    Build --> Inspect: 用户切换
    Build --> Plan: 用户切换
    Ask --> Build: 用户显式切换
    Inspect --> Build: 用户显式切换
    Plan --> PlanPending: 写工具请求
    PlanPending --> PlanRejected: 拒绝
    PlanPending --> Executing: 确认
    PlanRejected --> Plan: 等待新任务
    Executing --> Build: 完成
    Executing --> Cancelled: 停止
    Executing --> Failed: 错误/超时
    Failed --> Build: 重试/回退后
    Cancelled --> Build: 重试/回退后
```

约束：

- Ask/Inspect 下写工具在分发前拒绝，不触发文档、视口或文件写入。
- 不再使用 `auto_escalate_read_only_mode`；需要写时返回 `mode_denial_hint`，提示用户显式切换。
- Plan 的 `PendingPlan` 必须包含完整调用与参数；确认前只读调查可以执行，写调用必须等待。
- Build 的乐观执行不等于无边界：文件/工程/插件高危动作仍按策略审批，所有几何变更可撤销。

### 2.3 审批模型

审批仅存在于 Agent 工具路径：

- 请求包含 `tool`、规范化参数、目标文档/文件、风险原因、预期影响与过期时间。
- UI 显示具体值，不只显示“该工具访问沙箱”。
- 拒绝、超时、断连、取消均回填结构化结果。
- GUI 直接编辑/保存/导出是本地用户动作，使用本地确认（如覆盖、替换文档），不进入 Agent 审批注册表。

## 3. 核心工作流

### 3.1 新建参数化零件（Build）

1. 用户选择 Build，描述目标与验收条件。
2. 系统创建标签/修订与回合检查点。
3. Agent 读取当前文档、单位、选择与意图断言，生成计划并执行工具。
4. 每个工具经 Schema、模式、风险与取消检查。
5. 几何构建后执行几何验证与意图验证；通过后视口 ACK，再提交事务。
6. UI 显示计划进度、测量证据、检查点与恢复动作。

退出条件：几何与意图均通过；文档、视口、会话同修订；用户可撤销或回退。

### 3.2 Plan 修改

1. 用户选择 Plan，描述修改。
2. Agent 只读调查并提出完整调用清单。
3. UI 展示每个工具、参数、目标特征/文件、预期变化。
4. 用户确认或拒绝；确认前文档修订不变。
5. 确认后按 Build 事务执行；拒绝后保留只读状态。

### 3.3 导入并修改

1. 用户通过统一对话框选择 STEP/BREP，看到单位/尺度与目标文档。
2. 导入进入 `queued → importing → meshing → ready`，可取消、可超时。
3. 系统保留 dogs 侧既有修复，校验所有面网格化成功。
4. 导入提交后显示几何报告、拓扑摘要与源文件信息。
5. Agent 或参数面板在下游特征上修改；导入基形状可缓存。

### 3.4 选择即操作

1. 用户点击视口面。
2. 渲染回调提供 node 与 world point；harness-viz 用 CPU raycast 命中三角索引。
3. `CadPartRange.index_start/index_count` 映射到稳定 `face_id`。
4. `SelectionTarget` 进入桌面状态、Agent 上下文与 composer 芯片。
5. 用户要求偏移/拉伸/倒角/测量该面；工具使用 face_id 并验证结果。

### 3.5 验证与恢复

- 验证面板显示几何检查、意图断言、实际测量、单位、文档修订与证据时间。
- 失败工具提供“重试 / 修改参数 / 回到检查点”。
- CP 回退同时恢复会话、标签、文档、视口与撤销栈；任一步失败全部回滚。
- 单步 Undo/Redo 只回退几何，保留对话。

### 3.6 保存与导出

- 保存工程与导出模型是不同动作。
- 工程记录单位、特征、参数、绑定、修订与导入缓存选项。
- 导出对话框选择格式、目录、覆盖策略，并在导出前显示当前验证状态。
- 文件写入使用临时文件 + 原子 rename；失败不留下半文件。

## 4. Agent Harness 设计

### 4.1 执行循环

```mermaid
flowchart LR
    U[用户意图/选择/验收条件] --> C[上下文组装]
    C --> M{模式}
    M -->|Ask/Inspect| R[只读工具]
    M -->|Plan| P[完整计划预览]
    P -->|确认| E
    M -->|Build| E[工具执行]
    R --> V[证据]
    E --> S[Schema/策略/取消检查]
    S --> T[工具调用]
    T --> G[几何+意图验证]
    G -->|通过| A[视口 ACK]
    A --> D[文档事务提交]
    D --> V
    G -->|失败| F[结构化失败/恢复动作]
    F --> C
    V --> U
```

### 4.2 工具契约

每个工具调用统一经过：

1. 名称规范化与注册表查找。
2. JSON Schema 运行时校验（类型、required、additionalProperties、范围、数组上限）。
3. 模式守卫与风险策略。
4. 取消令牌与截止时间检查。
5. 执行与 panic 隔离。
6. 结果信封、审计记录与证据绑定。

JSON Schema 不再只是给模型的说明，而是执行前强制契约。插件工具与内置工具使用同一验证器。

### 4.3 上下文

上下文至少包含：

- 当前 session/turn、模式、活动检查点。
- 当前 document_id、tab_id、revision_id、单位。
- 特征历史、参数/绑定、选择目标。
- 最近几何/意图证据与未满足断言。
- 沙箱文件列表（受数据出域策略控制）。
- 可选截图（用户允许时）。

上下文必须标记来源与修订，禁止把其他标签或旧修订证据当作当前事实。

### 4.4 停止与恢复

- 每个回合有取消令牌；模型请求、工具等待、审批等待与视口 ACK 均可响应取消。
- 取消后不再启动后续工具，已成功步骤保留并生成检查点；回合线程不整轮持有文档 `operation` 锁，取消必须在完成清理后立即释放事务锁，使 GUI 写恢复可用。
- 回合期间用户仍可编辑：每次工具变更事务以 `expected_revision` 校验；若用户编辑已推进修订，工具返回 `stale_revision` 结构化失败并提示刷新/重试，而不是静默覆盖。
- 失败按参数/几何/资源/提供方/审批/取消/修订冲突分类，附可执行恢复动作与自纠错总预算。

## 5. CAD 领域模型

### 5.1 文档

```text
CadDocument {
    document_id, revision_id, unit
    features: Vec<Feature>
    resolved_features: Vec<Feature>
    feature_ids, feature_names, next_feature_id
    parameters, bindings, parameter_values
    deflection
    base_shape, shape, meta
    source_imports: Vec<ImportSource>
    verification: EvidenceBundle  // runtime cache only, not serialized to project
}
```

- 结构体统一命名为 `CadDocument`，不再使用容易与产品版本混淆的 `CadDocumentV3`。
- `revision_id` 每次成功提交递增，失败不变；工程与工具/事务通过它定位证据与检测并发冲突。
- 工程 v6 增加 `unit`、`revision_id`、导入缓存元数据；兼容加载 v1–v5。

#### 单位数据契约（FR-CAD-06）

| 项 | 契约 |
| --- | --- |
| 支持集合 | 产品 v1 P0 支持 `mm` 与 `inch`（序列化为 `"mm"` / `"inch"`）；其他单位或大小写非法值明确拒绝；`cm` / `m` 等不在 v1 承诺内 |
| 运行时字段 | `CadDocument.unit: Unit`；`Measurement` 与 `EvidenceBundle` 携带 `unit`，期望值/实际值/容差均以文档单位表示 |
| 工程 JSON 字段 | 顶层 `"unit": "mm" \| "inch"` 与 `"revision_id": <u64>`；写入 `format: "opuscad-cad-project"`、`version: 6` |
| 工具信封字段 | 新增 `revision_id`；度量/验证结果附带 `unit`；旧字段保留并标记 deprecated |
| 旧格式迁移 | v1–v5 工程缺少 `unit` 时迁移默认 `"mm"`，并记录默认迁移来源；非法/缺失版本仍拒绝加载 |
| 换算基准 | 1 inch = 25.4 mm；STEP 导入读取文件单位并转入文档单位，导出按目标单位写出 STEP 单位元数据；转换集中在内核 IO 桥接层 |
| 容差与误差 | 内核校验阈值定义在毫米基准，按文档单位换算；证据中的容差、误差、测量值与文档单位一致 |
| 变更单位 | 只允许显式单位转换动作，同步重缩放所有长度型特征字段、参数/绑定常量、deflection 与容差；不允许隐式猜测或只改标签 |
| UI 规则 | 视口工具栏、状态栏、属性、测量与验证面板读取文档/证据 `unit`，不得硬编码 `mm` |

### 5.2 特征与草图

保留既有特征类型与重放模型。v3 新增：

- 基准面/局部坐标系（P1）。
- 圆弧/圆/样条草图实体（P1）。
- 完整特征编辑与重命名 UI（P1）。
- 选中面操作使用稳定拓扑目标，不要求用户猜 0-based 索引。

### 5.3 验证证据

```text
GeometryReport { topology, boundary, mesh_coverage, volume, surface_area }
IntentReport { assertions: Vec<AssertionResult>, passed }
EvidenceBundle {
    id, session_id, tab_id, document_id, revision_id, unit
    geometry: GeometryReport
    intent: Option<IntentReport>
    measurements: Vec<Measurement>
    model_version, tool_versions, kernel_version
    created_at
    source: stored | recomputed
}
```

意图断言从北极星任务所需开始：包围盒、体积范围、孔数量/直径/位置、圆角半径、贯通/间隙/壁厚。断言未配置时显示“未配置”，不能显示为通过。

#### 证据持久化边界（FR-VER-03 / FR-OBS-02）

- `.opuscad` 工程文件只保存可确定性重放的数据：特征程序、稳定 ID/名称、参数/绑定、`unit`、`revision_id` 与导入缓存元数据；不保存 `EvidenceBundle`、时间戳、模型/工具/内核版本等易漂移信息。
- `EvidenceBundle` 持久化到会话数据库 `evidence_bundles` 表，按 `(session_id, tab_id, document_id, revision_id)` 关联；`audit_events.evidence_ref` 引用证据 ID。
- 读取优先级：当前 `(document_id, revision_id)` 已保存 `source=stored` 证据时直接展示该证据；仅当对应修订无已存证据（例如新导入/重开工程）时才重算，并以 `source=recomputed` 写入新记录与新的 `created_at`，不得覆盖历史证据。
- UI 与导出报告显示证据来源、创建时间与版本字段；重算证据必须带标记，不能冒充原始存储证据。

## 6. 事务、检查点与视口发布

### 6.1 变更事务

所有文档变更使用统一 `MutationCoordinator`：

1. `prepare`：校验 `expected_revision`，克隆文档，执行编辑/重放，生成新 revision。
2. `verify`：几何 + 意图验证，生成 EvidenceBundle。
3. `present`：发送带 revision 的视口发布，等待场景应用/首帧 ACK。
4. `commit`：替换文档、更新撤销/重做、持久化工作区与证据。
5. `publish`：发布会话/UI 事件与审计记录。

`operation` 锁只在 `prepare → commit` 事务窗口持有，不跨越模型请求、审批等待或长时间只读等待；视口 ACK 等待不持有文档 inner 锁。任一步失败执行补偿：恢复旧文档、旧视口修订、旧撤销栈与会话状态，并立即释放 `operation` 锁。事务超时视为失败，不能假设异步入队等于成功。

### 6.2 检查点

```text
Checkpoint {
    id, session_id, tab_id, document_id, revision_id
    timeline_len, history_len, created_at, status
}
```

- 保存覆盖会话、标签、文档修订与消息/时间线；失败即 fail-closed。
- 恢复是事务：先准备快照，再切换文档/视口/会话，全部成功后发布；失败全部回滚。
- CP 回退清空该标签 redo；单步 Undo/Redo 保留对话。

### 6.3 视口 ACK

`SetCadBuild` 携带 `revision_id`，渲染线程应用场景后回传 ACK 或错误。桌面事务只在 ACK 后提交文档。GPU/渲染失败不能留下“文档已变、视口未变”。

## 7. 选择即目标

### 7.1 选择协议

```text
SelectionTarget {
    kind: Face,
    node_id,
    face_id,
    point: [f64; 3],
    feature_id: Option<String>,
    document_id,
    revision_id
}
```

面 ID 来自现有 `GeometryPart.index_start/index_count/face_id`。CPU raycast 使用相机射线与当前网格三角索引求交，再映射面区间。选择随修订失效，文档变更后需重新确认。

### 7.2 命令目标

- composer 显示选择芯片，可清除。
- Agent 上下文注入结构化选择，不只注入文本。
- 工具参数接受 `target.selection_id` 或 `face_id`，执行前校验其属于当前修订。
- 操作结果证据记录目标 face_id 与前后测量。

边/顶点选择延后到面级闭环稳定后。

## 8. 验证与评测

### 8.1 两层验证

- 几何门禁：拓扑、B-Rep、网格覆盖、正体积、正表面积。
- 意图门禁：任务声明的工程约束与测量。
- UI 分别显示两类状态；任何一类失败都不得合并为“PASS”。

### 8.2 评测体系

| 套件 | 目的 | 基线 |
| --- | --- | --- |
| 工具回归 | 保持既有 100 场景行为 | `benchmarks/baseline.json`，不随 E2E 改数 |
| `scripted-e2e` | 离线确定性多步 Agent 工作流 | 独立 `benchmarks/e2e-baseline.json`，`suite: "scripted"`，无 Key CI 必过 |
| `live-llm-e2e` | 真实在线模型多步任务与波动评估 | 独立基线/报告，`suite: "live-llm"`；需 API Key，记录模型版本、重复次数、temperature 与失败分类，不做无 Key 硬门禁 |
| 意图/恢复 | 意图反例、故障注入、检查点/视口事务、取消后锁释放 | 独立报告与门禁 |
| 视口/视觉 | 真实渲染可见性或显式模拟标注、标准视图、选择 | 每条记录带 `real \| simulated` 标签；模拟路径不得伪装真实渲染 |

`benchmarks/e2e-baseline.json` 至少包含：`format: "opuscad-e2e-baseline"`、`version: 1`、`suite`、`scenarios[{ id, prompt, assertions, expected_measurements, pass }]`、`metrics`、`model { provider, model, version, temperature, repeats }` 与波动容忍度/失败分类。报告必须区分 N/A、脚本化恢复、真实模型恢复、存储证据与重算证据，并记录模型版本、重复次数与波动。

## 9. 安全与数据设计

- **凭据**：Windows DPAPI/凭据管理器；配置只存 key reference；UI 脱敏。
- **路径**：导入、工程重放、导出、删除统一规范化与包含性校验，覆盖 junction/符号链接。
- **数据出域**：发送前展示模型将收到的文档/文件/截图范围；支持脱敏与禁用截图/文件列表。
- **插件/MCP**：启动前声明 executable、args、env、cwd 与文件/网络能力；默认拒绝未声明能力。
- **提示注入**：模型文本、工具描述、工具输出均视为不可信数据；高风险动作需明确确认。
- **审计**：记录版本、参数、结果、证据与恢复动作，不记录明文凭据。

## 10. 界面与信息架构

### 10.1 目标布局

```text
标题栏
[新建] [打开/导入] | 文档名 + 保存状态 | Ask/Plan/Build/Inspect | [保存] [导出]

左栏：文档与结构
├─ 文档标签 / 最近文档
├─ 特征树
├─ 草图与约束
└─ 检查点与历史

中栏：视口优先
├─ 标准视图 / 显示模式 / 选择与测量
├─ 大尺寸原生 3D 视口
└─ 当前任务紧凑状态条

右栏：上下文工作区
├─ Agent（默认主路径）
├─ 属性 / 参数
├─ 验证 / 测量
└─ 文件

Agent 面板底部
├─ 扁平计划/审批预览
└─ 输入框 + 选择芯片 + 验收条件

状态栏
当前文档 / 修订 / 单位 / 选择 / 当前验证 / 保存状态

高级菜单
提供方高级参数 / 运行时 / 评测 / 插件 / 原始 JSON / 诊断
```

### 10.2 布局规则

- 视口是最大、最稳定区域；Agent 与属性/验证共享右侧上下文区。
- 特征树是一级导航，不藏在底部 Dock。
- 验证是独立工作区，状态栏只显示当前文档/修订摘要。
- 评测、运行时、插件、原始 JSON 进入高级菜单，不与操作员标签同权。
- 会话流保持扁平：分隔、间距、单行摘要、按需展开；代码块可带表面，避免盒子套盒子。
- 窄窗口/高缩放提供紧凑模式，不强行压缩三栏。
- 布局迁移顺序固定为：**T2.8 在 M2 先落地“中视口 + 右上下文”骨架**（左文档/特征入口、右上下文标签占位、保留既有操作），T3.5 验证工作区与 T4.2 选择芯片基于新骨架实现，T5.1 再做视觉收尾、窄窗紧凑与高级菜单。

### 10.3 关键交互

- 新建会话/新建文档明确区分；未保存文档有另存/取消。
- 导入有预览、单位、目标文档、进度与取消。
- Plan 确认显示完整参数与目标。
- 运行态显示停止、进度、迭代、耗时。
- 验证面板显示几何/意图两类结论与实际测量。
- 错误提供重试/修改/回退；弹窗内错误就地显示。
- 焦点管理、键盘导航、live region 与对比度纳入验收。

## 11. 当前基线与目标差异

| 领域 | 当前基线 | v3 目标 |
| --- | --- | --- |
| 模式 | Ask/Inspect 硬只读，写意图仅生成显式切换提示 | 硬只读，显式切换（T1.1 已落地） |
| 检查点 | 保存失败阻断回合；恢复失败补偿回旧 workspace；仍为活动文档快照 | 标签+修订作用域，fail-closed，原子恢复 |
| 变更提交 | 视口 ACK 后提交文档；仍无 revision 编号 | revision + ACK 后提交 |
| 执行锁 | Agent 回合整轮持有 `operation` 锁 | 仅变更事务窗口持锁；model/approval 等待不持锁；取消即释放（T1.10） |
| 取消与预算 | 有 max_iterations、审批超时与连续失败自纠错；无用户停止 | 取消令牌贯穿全链路与收尾总结（T1.9） |
| 验证 | 五项几何检查，无意图 | 几何+意图，文档修订绑定，证据持久化到会话库 |
| 单位 | 隐式 mm | `mm/inch` 显式契约、STEP 转换、v5→v6 迁移 |
| 导入 | dogs 修复与样本证据存在 | 带 LFS 前置检查的矩阵门禁 + 进度/取消/超时/资源隔离 |
| 选择 | node+point→三角索引→CadPartRange→face_id，绑定 document/revision；composer 芯片；面工具 fail-closed；证据记录目标与前后测量（T4.1–T4.4 完成） | face_id + select→act（T4.1–T4.4 完成） |
| 评测 | 100 工具回归，视口模拟 | 保留回归 + scripted/live-llm 双 E2E + 真实/模拟标注 |
| 安全 | 路径隔离，Key 明文配置 | OS 凭据库、出域治理、插件能力边界、提示注入防护 |
| 可观测 | 零散日志 | session/turn/tool/revision 关联 ID 结构化日志与审计 |
| UI | Agent 居中，底部 Dock | T2.8 先迁视口优先骨架，T5.1 视觉与可访问性收尾 |

## 12. 关键架构决策

| 设计决策 | 选择 | 理由/代价 |
| --- | --- | --- |
| D-01 工作台重心 | 视口优先，Agent 右侧上下文 | CAD 是空间工作；T2.8 先迁骨架，T5.1 再视觉收尾 |
| D-02 模式边界 | 移除自动升级，Ask/Inspect 硬只读 | 控制感优先；代价是用户需显式切 Build |
| D-03 验证分层 | 几何与意图分开，证据绑定修订并持久化会话库 | 防止绿色印章误导；工程文件保持确定性 |
| D-04 内核隔离 | 优先评估进程级 worker 处理导入/网格化/重放 | 进程内超时无法杀死死循环/OOM；代价是 IPC 与生命周期复杂度 |
| D-05 视口提交 | revision + ACK 后提交 | 保证文档/视口一致；代价是提交延迟与失败补偿 |
| D-06 执行锁 | 只覆盖变更事务窗口，模型/审批等待不持锁 | 避免长等待阻塞 GUI；代价是需 expected_revision 冲突处理 |
| D-07 面级选择 | CPU raycast + CadPartRange 映射 face_id | 不阻塞外部仓；代价是需维护网格/拓扑修订一致性 |
| D-08 评测基线 | 工具回归、scripted-e2e、live-llm-e2e 分库 | 不污染既有回归；代价是多套门禁 |
| D-09 数据治理 | OS 凭据库 + 出域策略 + 审计 | CAD IP 是核心信任；代价是配置与 UX 复杂度 |

系统级 ADR 编号见 [architecture.md §13](./architecture.md)；本表使用 `D-` 前缀避免编号冲突。

详细边界、数据流与失败补偿见 [architecture.md](./architecture.md)。

## 13. 迁移与兼容

- 工程格式 v6：增加顶层 `unit`、`revision_id` 与导入缓存元数据；兼容加载 v1–v5（默认单位 `mm`），重存升级；证据不写入工程文件。
- 会话数据库 schema v4：检查点增加 tab/document/revision 作用域与 status；新增 `evidence_bundles` 表；T4.3 为 `evidence_bundles` 增加可空 `target_json` 记录选中 face_id/revision；迁移旧数据时补默认值并保留可恢复性。
- 工具信封增加 revision/evidence 字段，旧字段保留并标记 deprecated。
- UI 布局按 T2.8（骨架）→ T3.5/T4.2（内容）→ T5.1/T5.3（视觉与可访问性）分阶段迁移，不一次性破坏既有操作。
- 既有 100 场景基线保持不变；E2E 使用独立文件并区分 `scripted` 与 `live-llm` 两类 suite。

## 14. 历史记录

历史产品 v1 的完整模块设计、协议、A1–A28、R1–R4、100/100 与导入修复证据见 [archive/design-v1.md](./archive/design-v1.md)。历史记录保留为证据，不作为 v3.0 规划已实现声明。
