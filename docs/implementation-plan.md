# OpusCAD v3.0 实施计划说明书

| 项目 | 内容 |
| --- | --- |
| 计划版本 | 3.0（2026-12-23 评审修订） |
| 状态 | 执行基线完成；M0 文档基线完成，M1–M5 全部完成（T1.1–T1.13、T2.1–T2.8、T3.1–T3.7、T4.1–T4.4、T5.1–T5.8 完成）；G1–G5 发布门禁通过 |
| 对应需求 | [requirements.md](./requirements.md) |
| 对应设计 | [design.md](./design.md) |
| 对应架构 | [architecture.md](./architecture.md) |
| 历史计划 | `~/.commandcode/plans/cad-workbench-v21-implementation.md` 已由本计划替换并保持同步 |

## 1. 执行原则

1. 按能力结果排序，不按文档、文案、报表数量排序。
2. 每个里程碑以可运行 demo + 自动验收结束；build 通过不算能力完成。
3. 100 场景确定性工具回归保持独立基线；E2E 使用独立基线并区分 `scripted-e2e` 与 `live-llm-e2e`。
4. 先修正确性与信任，再打通导入/任务，再做选择交互与操作员 UI。
5. 不提交 git，除非用户明确要求；不回退工作区既有未提交改动。
6. 任务状态统一使用：**未开始 / 部分完成 / 完成 / 阻塞**；部分完成必须列明已落地与剩余项，状态与 `requirements.md §7` 同步。
7. 版本术语按 [requirements.md §1.3](./requirements.md)：规划版本 v3.0、产品 v1、工程格式 v6、会话库 schema v4。

## 2. 里程碑总览

| 里程碑 | 结果 | 退出闸门 |
| --- | --- | --- |
| M0 文档基线 | 需求/设计/架构/计划/README 对齐 v3 | 交叉引用完整；历史归档保留；评审修订项关闭 |
| M1 信任与正确性 | 硬模式、Schema、事务、检查点、修订、单位、凭据基座、取消/锁/终态/日志基座 | 故障注入无状态分叉；Ask/Inspect 零写入；取消即释放操作锁 |
| M2 导入/检查闭环 | 可靠导入、进度/取消/超时、网格覆盖、统一文件入口、布局骨架 | 导入矩阵可复现（LFS 前置检查）；无永久 running；视口+右上下文骨架可用 |
| M3 真实任务与意图 | 北极星 Agent 任务、意图验证、独立 E2E、视觉评测口径 | 正确任务通过；意图反例失败；scripted E2E 通过；恢复可复现 |
| M4 面级 select→act | 点选面→上下文→命令目标→验证 | 操作命中正确 face_id |
| M5 操作员工作台与加固 | 布局视觉收尾、完整编辑、可访问性、安全、文档收尾 | 发布门禁全部通过 |
| M6 产品 v1 后扩展 | 装配、边/顶点、手柄、平台 | 单独规划 |

关键路径：**M1 → M2 → M3 → M4 → M5**。M1 的单位/凭据与 M2 的 Worker spike（T2.2）、布局骨架（T2.8）可部分并行；T3.5/T4.2 必须依赖 T2.8 骨架。

## 3. M0 — 文档基线（状态：完成）

- [x] 归档 v2 需求与旧版 v1 设计。
- [x] 重写 `docs/requirements.md` v3.0。
- [x] 重写 `docs/design.md` v3.0。
- [x] 新增 `docs/architecture.md`。
- [x] 新增 `docs/implementation-plan.md`。
- [x] 同步 `README.md` 与工具计划文件。
- [x] 交叉检查 ID、链接、范围与历史口径。
- [x] 2026-12-23 评审修订：补充版本术语表；补齐 FR-CAD-08/FR-IO-06/FR-AGT-07~08/FR-REL-01/04/05/FR-SEC-05/FR-OBS-01/FR-EVL-05 任务映射；明确 Agent 锁窗口与 expected_revision；补充单位与证据持久化字段契约；拆分 scripted/live E2E；布局骨架前移 T2.8；统一任务状态枚举；修正 requirements §8 章节引用；补 LFS 前置与 Worker spike 退出条件。

验收：五份文档使用同一 TC/FR/M 编号体系；README 不再把 100/100 当真实 LLM 能力；历史 A1–A28/R1–R4 可从归档追溯；相对链接可解析，FR/TC/AS 引用无缺失，残留旧口径扫描为 0；工具计划与仓库计划 SHA-256 一致。

## 4. M1 — 信任与正确性基座

### 进展（截至 2026-12-23 评审）

- [x] **T1.1 硬模式边界（完成）**：移除 `auto_escalate_read_only_mode`；Ask/Inspect 写工具分发前拒绝，写意图只生成显式切换提示（`mode unchanged`）。
- [x] **T1.2 运行时 Schema 校验（完成）**：`tool_schema.rs` 校验 required、additionalProperties、类型、enum、数值范围、数组与嵌套；`execute_calls` 在模式守卫前拒绝非法参数并回填结构化错误，插件工具走同一管道。
- [x] **TC-03 fail-closed 部分**：`run_turn` 在检查点保存失败时拒绝启动回合；桌面保存顺序改为先持久化 SQLite 再登记内存检查点（T1.4 部分完成）。
- [x] **TC-02 原子回退部分**：`restore_checkpoint_with` 在构建/呈现失败时把 workspace 与撤销栈补偿回旧状态，成功才持久化（T1.4 部分完成）。
- [x] **T1.3 文档修订与 MutationCoordinator（完成）**：`CadDocument`/`CadBuild` 引入 `document_id` 与单调递增 `revision_id`；`DocumentState::commit_transaction` 统一 prepare（预分配下一修订）→ build/verify → present → commit_at → 失败补偿；视口 `SetCadBuild` 携带 revision、丢弃过期发布并返回 applied revision ACK；工作区/检查点持久化文档身份与修订；`expected_revision` 冲突返回结构化 `stale_revision`（信封 `error_code` + 重读提示）。
- [x] **T1.10 并发锁与事务窗口收窄（完成）**：移除 `jobs.rs` 整轮持有 `operation` 锁；`ViewportTools::mutation` 仅在 prepare→commit 事务窗口内持有操作锁；`begin_iteration` 在每个模型迭代前捕获期望修订，模型流/审批等待期间用户可编辑；取消/失败路径随守卫 Drop 释放锁；单测覆盖修订推进、stale 拒绝、present 失败保持旧修订与操作锁释放。
- [x] **T1.9 Agent 取消、预算与结构化自纠错（完成）**：`harness-ai::CancelToken` 贯穿模型流（`chat_stream_cancellable`）、审批等待（50ms 轮询）、工具批次执行、视口提交 ACK 与 worker；新增 Tauri `cancel_agent_turn` 与前端 Stop 按钮；`TurnBudget` 强制回合 900s/单步 120s 超时；取消后状态收敛为 `cancelled`，在途工具标记 `cancelled`、未启动工具标记 `skipped`，生成收尾总结并立即释放操作锁；取消类工具信封统一 `error_code = cancelled` 与恢复提示；保留连续失败 2 次自纠错总预算。
- [x] **T1.4 检查点 schema v3 与原子恢复（完成）**：会话库升级 schema v3；`checkpoints`/`checkpoint_index` 增加 `tab_id`/`document_id`/`revision_id`/`status`（saved/restoring/failed）与作用域索引；v2 库自动迁移并回填作用域；检查点持久化先写 SQLite 再登记内存，保存失败阻止回合；恢复按活动标签校验作用域、标记 restoring→saved/failed 且失败回滚 workspace/视口；启动恢复仅接受 saved 检查点。
- [x] **T1.5 中断与幽灵状态清理（完成）**：`HarnessSnapshot::normalize` 在启动恢复时把 running/plan 置为 interrupted、待审批置为 expired 并清空 approval_id、pending_plan 置为 expired、restoring 检查点置为 failed、busy=false；启动调用 `recover_interrupted_checkpoints` 将崩溃遗留 restoring 检查点收敛为 failed。
- [x] **T1.6 文档级验证状态与证据持久化（完成）**：`harness-cad::evidence` 定义绑定 `(document_id, revision_id, tab_id)` 的 `EvidenceBundle`（几何/意图/测量/版本/来源/时间戳）；会话库新增 `evidence_bundles` 表与作用域索引，按 `(session_id, tab_id, document_id, revision_id)` 持久化并优先读取 stored；GUI/Agent 编辑与撤销/重做提交前写入 stored 证据，失败补偿删除，重开工程标记 recomputed 且只追加不覆盖历史；工程 JSON 不写入证据/时间戳；`ViewportStatus` 返回当前标签修订证据，状态栏与检查器只显示当前修订并标注来源。
- [x] **T1.7 单位契约与工程 v6（完成）**：`harness-cad::unit` 严格解析 `mm`/`inch`（1 inch = 25.4 mm）并集中维护毫米基准容差换算；`CadDocument`/`CadBuild`/`EvidenceBundle` 显式携带单位；`convert_unit`/`set_unit` 原子重缩放全部长度型特征字段、参数/绑定常量与 deflection，失败回滚，混合长度/角度参数用法拒绝；工程格式升级 v6（`format`/`version:6`/`unit`/`revision_id`），v1–v5 缺省迁移为 `mm` 并记录来源，v6 缺单位与非法单位 fail-closed；STEP 导入导出按文档单位换入/换出毫米；桌面命令 `convert_document_unit` 与检查器单位转换入口接入，UI 不再硬编码 mm。
- [x] **T1.8 凭据与数据出域基座（完成）**：Windows DPAPI 凭据模块保存 API Key 到独立凭据 blob，`provider.json` 仅写 `api_key_ref` 且启动时自动迁移清理旧明文；`EgressPolicy`/`EgressManifest` 显式列出发送范围，检查器/输入区实时展示出域清单；默认不发送截图与沙箱文件列表，禁用项在请求组装前剥离；输出文本执行凭据/路径/邮箱脱敏；Local 模式清单明确 `network=false` 且不联网；会话导出 Markdown 执行脱敏。
- [x] **T1.11 视口细化队列有界与过期丢弃（完成）**：`harness-viz::cad_refine` 用互斥队列+条件变量替换无界通道，`MAX_PENDING_REFINEMENTS = 4`；同一 `spec_id`+view/policy 请求合并，较新视角丢弃旧排队请求，队列满丢弃最旧请求；worker Drop 置 shutdown、清空队列并 join，切标签/重建场景取消旧 worker；`ViewportStatus` 与桌面状态响应暴露 `queue_len`、`accepted`、`merged`、`dropped_stale`、`dropped_full`、`completed`、`failed`、`cancelled` 指标，单测覆盖有界/合并/过期丢弃。
- [x] **T1.12 统一长任务状态机与终态收敛（完成）**：`harness-agent::TaskState` 统一 `idle/queued/running/pending_plan/succeeded/failed/cancelled/interrupted` 并支持旧持久化字符串迁移；`HarnessSnapshot::begin_task/finish_task` 提供终态所有权（终态后迟到写入不可覆盖），`settle_in_flight` 统一收敛在途工具/计划；启动恢复 `normalize` 把 queued/running/幽灵审批统一收敛为 interrupted/expired；回合、计划确认、检查点恢复均走统一状态机；桌面 job 线程配 960s 看门狗超时取消并收敛为 failed 且持久化发布。
- [x] **T1.13 结构化日志与关联 ID（完成）**：`harness-agent::logging` 输出脱敏 JSON 行到 `sandbox/logs/events.jsonl`，字段含 `session_id`/`turn_id`/`tool_call_id`/`mutation_id`/`document_id`/`revision_id`/`checkpoint_id`/`mode`/`actor`/`result` 与事件/消息；回合、工具、参数变更 prepare/ack/commit/fail、证据、检查点保存/恢复、会话持久化串联同一组关联 ID；日志消息和导出经 `EgressPolicy::default()` 脱敏；桌面新增 `export_diagnostics` 输出脱敏诊断日志到 `exports/`；单测断言字段与凭据/邮箱/路径脱敏。
- 历史验收（M1 已落地部分）：`cargo check --workspace --all-targets`、`npm --prefix web run build`、`cargo test -p harness-agent -p harness-ai --lib`、`cargo test -p harness-viz --lib`、`cargo test -p desktop --bin opuscad`、`harness-eval` 100/100 + `baseline: match` + 零漂移、`cargo build --release -p desktop`。基线数值未改。

### T1.1 硬模式边界（状态：完成）
- 范围：`harness-agent/mode.rs`、`runner.rs`、测试。
- 工作：移除 Ask/Inspect 自动升级；写工具分发前拒绝；UI 提示显式切 Build。
- 依赖：无。
- 验收：Ask/Inspect 下写工具执行数为 0；文档/视口/文件均不变。

### T1.2 运行时工具 Schema 校验（状态：完成）
- 范围：`harness-agent/tool_defs*`、`tools.rs`、`harness-plugin`。
- 工作：统一验证 required、additionalProperties、类型、enum、范围、数组/字符串上限；插件同管道。
- 依赖：无。
- 验收：未知字段、缺必填、非法类型/范围在执行前拒绝；既有合法调用不回归。

### T1.3 文档修订与 MutationCoordinator（状态：完成）
- 已落地：视口发布 reply/ACK 与 applied revision 校验、失败/超时等待、提交前确认、检查点保存 fail-closed 与失败补偿；`document_id`/`revision_id`、`commit_transaction` 完整事务与 `stale_revision` 结构化拒绝。
- 范围：`harness-cad/document`、`apps/desktop/document*`、`viewport_tools`、`harness-viz/viewport`。
- 工作：引入 `document_id`/`revision_id`；统一 prepare→verify→present→commit→publish；视口 revision + ACK；`expected_revision` 冲突检测；`operation` 锁仅覆盖事务窗口（与 T1.10 联调）；失败补偿与证据写入。
- 依赖：T1.2。
- 验收：视口失败/超时/取消时文档、撤销栈、会话保持一致；旧 revision 提交返回 `stale_revision` 而非覆盖；取消后锁释放。

### T1.4 检查点 schema v3 与原子恢复（状态：完成）
- 已落地：保存失败阻止回合（fail-closed）；`checkpoints`/`checkpoint_index` 增加 `tab_id`/`document_id`/`revision_id`/`status` 与作用域索引；检查点 payload 记录标签/文档/修订作用域；恢复校验活动标签、标记 restoring→saved/failed，失败回滚 workspace/视口；checkpoint_index 同步作用域字段；v2→v3 迁移与作用域回填通过单测。
- 范围：`session_db`、`checkpoint`、`document/store.rs`、`agent_host`、`session_store`。
- 工作：检查点增加 tab/document/revision/status（saved/restoring/failed）；保存 fail-closed；恢复事务化；旧数据迁移；证据与检查点作用域一致（证据关联在 T1.6 完成）。
- 依赖：T1.3。
- 验收：保存失败不显示可用 CP；恢复任一步失败全部回滚；多标签不串扰；旧 schema 可迁移。

### T1.5 中断与幽灵状态清理（状态：完成）
- 已落地：`normalize` 将遗留 running 工具/步骤收敛为 interrupted、待审批收敛为 expired 并移除 approval_id、pending plan 收敛为 expired、restoring 检查点收敛为 failed；启动扫描恢复 interrupted checkpoints；工作区仅在提交后持久化，崩溃不留下半提交文档。
- 范围：`session.rs`、启动恢复、`agent_host`、前端状态。
- 工作：running→interrupted；pending 审批→expired；未完成事务按审计/revision 回滚；启动恢复清理完成并单测覆盖。
- 依赖：T1.4。
- 验收：重启无永久 busy、不可执行审批或文档/视口分叉。

### T1.6 文档级验证状态与证据持久化（状态：完成）
- 范围：`harness-cad/evidence`、`desktop/document/evidence.rs`、`session_db/evidence.rs`、`web/StatusBar`、`InspectorDock`。
- 工作（已落地）：`EvidenceBundle` 绑定 tab/document/revision；`evidence_bundles` 表按 `(session_id, tab_id, document_id, revision_id)` 存储 source(stored/recomputed)、单位、几何/意图/测量 JSON、模型/工具/内核版本与时间戳；编辑、撤销/重做、重开工程接入持久化并保持失败补偿；`ViewportStatus.evidence` 返回当前修订证据，状态栏与检查器分别展示几何有效性/意图符合性及证据来源；工程 JSON 不写时间戳证据。
- 依赖：T1.3。
- 验收（已验证）：单测覆盖作用域隔离、stored 优先、追加不覆盖、编辑/撤销/重做证据、重开工程 recomputed；切标签/编辑读取当前标签修订证据；工程 JSON 无证据/时间戳字段。

### T1.7 单位与工程 v6（状态：完成）
- 已落地：`Unit` 严格序列化/解析 `"mm"`/`"inch"` 并提供 `tolerance_from_mm`/`tolerance_to_mm`；文档、构建结果与证据记录单位；`convert_unit` 原子重缩放原始特征、参数与绑定常量，转换失败回滚；工程 v6 写出 `unit` 与 `revision_id`，v1–v5 自动迁移默认 `mm` 并保留迁移来源；STEP 导入按文档单位缩放、导出转回毫米；检查器提供单位转换动作并显示当前单位。
- 范围：`harness-cad/unit`、`feature/units`、`document/units`、`io`、`model`、`evidence`、`desktop/document_commands`、`web/InspectorDock`、迁移测试。
- 依赖：无（与 T1.3 协调字段）。
- 验收（已验证）：mm↔inch 几何/参数往返与容差换算单测、非法单位与 v6 缺失单位拒绝、v5→v6 默认 mm 迁移、证据/测量记录单位、UI 读取证据单位并可显式转换。

### T1.8 凭据与数据出域基座（状态：完成）
- 已落地：`credentials` 使用 Windows DPAPI 加密保存 API Key，`provider.json` 仅持久化不透明引用并在加载旧明文配置时自动迁移清除；`EgressPolicy` 默认保守（截图/文件列表关闭），`EgressManifest` 覆盖文档摘要/特征/参数/选择/文件列表/截图并可由 `get_egress_manifest` 预览；运行期按策略过滤状态摘要、截图历史与消息内容并执行凭据/路径/邮箱脱敏；Provider 设置页提供出域范围开关，输入区展示发送前范围提示；Local 模式明确无网络请求。
- 范围：`harness-ai/egress/config`、`harness-agent/runner`、`apps/desktop/credentials`、`agent_host/provider`、`egress_manifest`、`web/ProviderSettings`、`AgentComposer`。
- 依赖：无。
- 验收（已验证）：DPAPI 往返与磁盘无明文单测通过；禁用截图不出现在出站消息；脱敏规则单测通过；出域清单命令与发送前提示接入；Local 清单标记 `network=false`。

### T1.9 Agent 取消、预算与结构化自纠错（状态：完成）
- 已落地：`max_iterations`、审批等待 300s 超时、连续失败自纠错预算（2 次）；`CancelToken` 贯穿模型流/审批等待/工具执行/视口 ACK/worker；用户停止命令与 UI 停止入口；回合/单步超时预算；取消后 `cancelled` 终态、`skipped` 未启动工具、收尾总结、结构化 `cancelled` 信封与操作锁立即释放。
- 范围：`harness-agent/runner*`、`policy`、`envelope`、`desktop/agent_host`、`web/AgentComposer`。
- 工作：回合取消令牌贯穿模型流、审批等待、工具执行、视口 ACK 与 worker；停止命令与 UI 停止入口；迭代/单步/总超时预算；取消后生成收尾总结并把未启动工具标记 skipped/cancelled；统一自纠错总预算与结构化恢复动作；取消/结束立即释放操作锁。
- 依赖：T1.3、T1.10。
- 验收：模型流/审批/工具等待中取消后不再执行后续工具，状态收敛为 `cancelled`，GUI 写恢复可用；不无限重试；收尾总结存在。

### T1.10 并发锁与事务窗口收窄（状态：完成）
- 当前基线：`apps/desktop/src/agent_host/jobs.rs` 在回合线程整轮持有 `operation` 锁，审批/模型等待阻塞 GUI 写。
- 范围：`apps/desktop/document*`、`agent_host/jobs.rs`、`viewport_tools`、`document_commands`、`viewport_commands`。
- 工作：把 `operation` 锁缩小到 `prepare → commit` 变更事务窗口；模型/审批/长等待不持文档锁；每次事务校验 `expected_revision`；UI 写 fail-fast；锁顺序固定 `operation -> workspace/inner -> checkpoint/session`；只读轮询不持 op 锁；锁中毒恢复并记录；取消路径释放所有锁。
- 依赖：T1.3。
- 验收：审批等待期间 GUI 可编辑；并发编辑触发 `stale_revision` 而非丢失更新；取消后锁立即释放；故障注入无死锁、无锁中毒残留。

### T1.11 视口细化队列有界与过期丢弃（状态：完成）
- 已落地：互斥队列+条件变量有界容量 4；同 spec/view/policy 合并；较新视角丢弃旧排队请求；满队列丢弃最旧；Drop/切场景取消清空并 join worker；`ViewportStatus`/桌面状态响应暴露队列与丢弃指标；单测覆盖合并、过期与容量上限。
- 范围：`harness-viz/cad_refine.rs`、`harness-viz/viewport*`、`desktop/viewport_commands`。
- 工作：细化/渲染请求有界队列；同 revision 可合并；过期请求丢弃；切标签/Drop 取消并 join worker，不阻塞渲染线程；队列长度与丢弃指标可观测。
- 依赖：T1.3。
- 验收：连续相机操作不积压无限任务；旧 revision 请求被丢弃且不影响 ACK；Drop 无泄漏/卡死。

### T1.12 统一长任务状态机与终态收敛（状态：完成）
- 已落地：`TaskState` 统一状态枚举、兼容旧字符串并序列化一致；`begin_task`/`finish_task` 终态所有权；`normalize` 启动对账 active/queued/ghost 状态收敛为 interrupted/expired；回合/计划确认/检查点恢复使用统一状态机；agent job 960s 看门狗取消并收敛 failed、写库发布。
- 范围：`harness-agent/session.rs`、`task_state.rs`、`runner*`、`desktop/agent_host*`、前端状态。
- 工作：统一任务状态（queued/running/succeeded/failed/cancelled/interrupted）与终态所有权；持久化状态迁移；启动对账；看门狗；所有长任务（回合、导入、重放、检查点恢复、视口发布）禁止永久 running。
- 依赖：T1.4、T1.5。
- 验收：故障注入（崩溃、超时、取消、断连）后全部收敛到明确终态；无永久 busy/running；审计可追踪。

### T1.13 结构化日志与关联 ID（状态：完成）
- 已落地：`harness-agent/logging.rs` JSON 行事件与线程关联上下文；字段完整且脱敏；runner/工具/事务/视口 ACK/证据/检查点/持久化全链路写入 `sandbox/logs/events.jsonl`；`export_diagnostics` 输出脱敏诊断包；单测断言字段与密钥/邮箱/路径脱敏。
- 范围：`harness-agent/logging.rs`、`runner*`、`persistence.rs`、`apps/desktop/document.rs`、`viewport_tools.rs`、`diagnostics.rs`、评测/诊断导出。
- 工作：结构化日志带 `session_id`/`turn_id`/`tool_call_id`/`mutation_id`/`document_id`/`revision_id`/`checkpoint_id`/`mode`/`actor`/`result`；一次变更全链路关联；脱敏不记录 Key/敏感正文；诊断导出。
- 依赖：T1.3。
- 验收：可从请求追踪到工具、事务、视口 ACK、证据与持久化；日志不含明文凭据；评测/测试可断言字段。

### M1 闸门 G1
- Ask/Inspect 零写入测试通过。
- 工具 Schema 负向测试通过。
- 检查点保存/恢复/视口 ACK 故障注入无分叉。
- 取消后无后续工具执行且操作锁立即释放；审批等待期间 GUI 可写；`expected_revision` 冲突测试通过。
- 长任务故障注入无永久 running；结构化日志关联 ID 可追踪。
- 工程 v6 单位迁移测试通过（mm↔inch、非法单位拒绝、v5→v6）。
- 100 场景回归保持 baseline match。

## 5. M2 — 导入/检查核心闭环

### T2.1 导入矩阵与 profiling（状态：完成）
- 范围：`data/occ`、`harness-eval`、基准脚本。
- 前置：运行前执行 `git lfs pull` 并校验 `data/occ` 样本不是 LFS 指针、文件哈希可用；记录参考机配置（CPU/内存/OS/构建版本）。
- 工作：固化 T0M/TDB/a3n00/ATU 的解析/网格化/验证/内存/耗时基线；记录样本版本与 SHA-256；定义失败分类字段（format/geometry/resource/cancel）；保留 dogs 侧历史修复证据。
- 依赖：M1。
- 验收：矩阵在参考机可复现；失败分类明确；LFS 样本缺失或指针未解析时 CI 门禁 **fail-closed**（仅允许本地开发显式标记 skipped 并记录原因）；不靠手工截图判断。

### T2.2 Kernel Worker spike 与实现（状态：完成）
- 范围：新 worker 进程/IPC、`harness-cad`、`apps/desktop`。
- 工作：评估进程隔离开销；先隔离导入/网格化，再评估重放；支持取消/终止；按 architecture §10.1 量化退出条件验收：IPC 往返 p95 ≤ 50 ms 且端到端开销 ≤ 10%，取消确认 ≤ 500 ms / 强杀 ≤ 2 s，子进程崩溃恢复 ≤ 2 s，序列化边界不跨 IPC 共享内核句柄，几何结果与进程内一致。
- Fallback：spike 未达标时允许以“进程内导入/网格化 + 进度/取消/看门狗 + 显式限制说明”推进 M3，ADR-04 与发布报告记录限制，不得宣称硬超时。
- 依赖：T2.1。
- 验收：worker 卡死时宿主可终止并恢复；取消响应有测量；IPC 不破坏几何结果；spike 报告记录判据与结论。
- 结论（`crates/harness-cad/tests/worker_spike.rs`，参考机 debug 构建实例）：stdio NDJSON IPC ping p95 = 0 ms（预算 ≤50 ms）；a3n00.stp 导入进程内 6522 ms / worker 6540 ms，端到端开销 0.28%（预算 ≤10%）；取消强杀 10 ms、取消墙钟 109 ms（预算 ≤500 ms/≤2 s）；重启恢复 4 ms（预算 ≤2 s）；进程内与 worker 几何 SHA-256 摘要完全一致；仅传递可序列化请求/结果，不跨 IPC 共享内核句柄。桌面端通过 `--kernel-worker` 自派生，测试通过 `opuscad-kernel-worker` 独立二进制验证。

### T2.3 导入状态机、进度、取消、超时（状态：完成）
- 范围：`agent_host/jobs`、`viewport_tools`、`web/App`/文件面板。
- 工作：queued/importing/meshing/ready/failed/cancelled；阶段进度；每阶段截止时间；UI 停止入口；终态写入 T1.12 状态机。
- 依赖：T2.2。
- 验收：无永久 running；取消不提交半成品；超时错误可操作。

### T2.4 网格覆盖与资源预算（状态：完成）
- 范围：`harness-cad/model/verify`。
- 工作：任何面三角化失败/非有限坐标即失败；文件/面/边/三角/内存/耗时预算。
- 依赖：T2.1。
- 验收：缺面模型不得 PASS；超预算明确失败且应用仍可操作。

### T2.5 统一文件入口与文档生命周期（状态：完成）
- 范围：`web` 文件对话框、`NavRail`、`DocumentTabBar`、`desktop` 命令。
- 工作：新建/打开/导入/保存/导出统一；空白启动；未保存状态；目标文档/覆盖确认。
- 依赖：T1.7。
- 验收：新建会话与新建文档不混淆；导入不再“复制后还需 Agent 加载”；导出与工程保存分离。

### T2.6 导入回归门禁（状态：完成）
- 范围：CI/评测报告。
- 工作：导入矩阵进入自动门禁，报告阶段耗时、取消、失败分类、LFS 校验结果、参考机与样本版本/哈希。
- 依赖：T2.1–T2.5。
- 验收：CI 可重复运行；历史 dogs 修复不回归；LFS 前置失败时明确报错。

### T2.7 导入源缓存与自包含工程（状态：完成）
- 范围：`harness-cad/document/io`、`desktop` 项目命令、`web` 工程保存对话框。
- 工作：导入源文件/派生基形状缓存选项；记录来源路径、大小、SHA-256；自包含工程保存缓存元数据；加载时源缺失或哈希不匹配的提示与降级；缓存清理策略。
- 依赖：T2.5、T1.7。
- 验收：删除源文件后仍可打开缓存工程，或明确提示缺失并保持当前文档不变；哈希不匹配明确失败；缓存不无限增长。

### T2.8 视口优先布局骨架（状态：完成）
- 范围：`web/App`、布局组件、`NavRail`、`InspectorDock`、样式、i18n。
- 工作：在 M3 前迁移骨架：中栏大视口、右栏上下文工作区（Agent 默认，属性/参数、验证/文件占位）、左栏文档/特征/检查点入口、顶部模式/文件动作；保留既有操作入口；T3.5 验证工作区与 T4.2 选择芯片将基于此骨架实现。
- 依赖：M1（T1.3 文档/ACK 接口稳定即可并行）。
- 验收：1440×880 与 1080×680 无遮挡；视口始终可见；Agent 不永久占据中间主通道；既有操作可完成冒烟。

### M2 进展（2026-12-23）

- [x] T2.1/T2.6：`harness-eval --import-matrix` 固化 T0M/TDB/a3n00/ATU 样本、SHA-256、参考机、阶段耗时、失败分类与 LFS 指针 fail-closed 门禁。
- [x] T2.2：Kernel Worker stdio NDJSON 进程边界落地，spike 判据全部达标（见 T2.2 结论）。
- [x] T2.3：导入状态机 queued/importing/meshing/ready/failed/cancelled、阶段进度、截止时间与 UI 停止入口接入，终态写入统一任务状态。
- [x] T2.4：面级网格覆盖 fail-closed 与 `ResourceBudget` 文件/面/边/三角/内存/耗时预算落地；修复导入三角化缺陷——周期缝合线 pcurve 在 UV 域连续展开（TDB 圆锥面）、内核返回空的细长折叠面走边界耳切回退（T0M face 1327），仍对空面/非有限坐标 fail-closed。
- [x] T2.5：统一 Open/Import/Save/Export 对话框、空白新建、脏标记、未保存确认、覆盖确认与原子导出落地。
- [x] T2.7：导入源缓存、工程内嵌 B-Rep dump 与 SHA-256 校验、缺失降级提示落地。
- [x] T2.8：中栏大视口 + 右上下文 Dock（Agent 默认、属性/参数、验证/测量、文件）+ 左导航轨布局骨架落地。

### M2 闸门 G2
- T0M/TDB/a3n00/ATU 矩阵结果可复现，LFS 前置检查与参考机/样本哈希已记录。
- 无永久 running；长阶段有进度与取消。
- 缺面/超预算/worker 崩溃均明确失败且不污染文档。
- 文件工作流在 UI 可完成（含自包含工程/缺失提示）。
- 视口优先布局骨架（T2.8）在 M3 开始前可运行。

## 6. M3 — 真实 Agent 任务与工程意图

### T3.1 北极星任务与意图 schema（状态：完成）
- 范围：需求/评测任务定义。
- 工作：确认安装板或同等任务；定义几何、孔位、圆角、贯通/间隙等断言。
- 依赖：M2。
- 验收：任务有明确输入、预期测量、容差与反例。

### T3.2 测量与意图引擎（状态：完成）
- 范围：`harness-cad/query/verify`、新 `intent` 模块。
- 工作：Assertion/Measurement/EvidenceBundle；从最小断言集开始，不造通用大框架；接入 T1.6 证据表。
- 依赖：T3.1、T1.6。
- 验收：正确模型通过；几何有效但孔位错误模型意图失败；显示实际测量与单位/容差。

### T3.3 Agent 工作流与 Plan 证据（状态：完成）
- 范围：`harness-agent`、`desktop`、`web/Timeline`。
- 工作：完整 Plan 参数预览；执行过程绑定 revision/证据；停止/重试/回退动作；取消与失败恢复接入 T1.9/T1.10。
- 依赖：T3.2、M1。
- 验收：用户可核对将做什么；结果页展示几何+意图+检查点；并发编辑冲突给出可操作恢复。

### T3.4 独立 E2E 套件（状态：完成）
- 范围：`harness-eval` 或新 `harness-eval-e2e`、`benchmarks/e2e-baseline.json`。
- 工作：拆分两类 suite：`scripted-e2e`（离线确定性脚本，CI 必过）与 `live-llm-e2e`（需 API Key，记录 provider/model/version/temperature/repeats/失败分类/波动容忍度，无 Key 时不阻断 CI，仅输出 skipped 报告）；基线字段按 design §8.2；独立计数，不修改 100 场景 baseline。
- 依赖：T3.2、T3.3。
- 验收：`scripted-e2e` 可重复并在 CI 通过；`live-llm-e2e` 独立报告且明确标注非脚本；失败类别可定位；100 场景 baseline 未改。

### T3.5 验证/测量工作区（状态：完成）
- 范围：`web` 右侧上下文（基于 T2.8 骨架）、`StatusBar`、i18n。
- 工作：几何/意图分栏；期望/实际/单位/容差；断言未配置状态；存储/重算证据来源标记；报告导出。
- 依赖：T3.2、T2.8。
- 验收：不使用单一绿色印章；切换文档不串证据；单位/来源/时间可见。

### T3.6 故障恢复套件（状态：完成）
- 范围：`harness-eval`、桌面集成测试。
- 工作：注入检查点、视口 ACK、工具、审批、导入失败、取消后锁释放、并发编辑冲突；验证恢复动作与终态收敛。
- 依赖：T1.4、T1.5、T1.10、T1.12、T3.3。
- 验收：注入后状态收敛；恢复成功可复现；不无限重试；取消/失败后操作锁已释放。

### T3.7 视口视觉评测真实化或显式模拟标注（状态：完成）
- 范围：`harness-eval` executor/报告、`harness-viz` 离屏捕获、评测 UI。
- 工作：移除或显式标注固定 1×1 PNG 模拟路径；能在离线/参考机调用的真实渲染用例走真实捕获；报告每条视觉项记录 `real`/`simulated` 与原因；视觉断言独立报告。
- 依赖：T3.4。
- 验收：1×1 PNG 不再冒充真实模型可见；报告与 UI 可见渲染方式标签；真实渲染用例或明确限制说明。

### M3 进展（2026-12-23）

- [x] T3.1：`benchmarks/north-star-task.json` 定义安装板几何/孔位/圆角/贯通/间隙断言、容差与反例。
- [x] T3.2：`harness-cad/src/intent.rs` 与 `evidence.rs` 实现测量与意图断言引擎，接入证据表；集成测试验证正确模型通过、孔位偏移反例几何 PASS/意图 FAIL。
- [x] T3.3：Plan 步骤预览（工具/参数/目标/影响/风险）、执行与终态时间线绑定 revision 与证据、`result` 结果卡、停止/重试/回退/修改请求动作、并发编辑与切标签冲突 fail-closed 恢复。
- [x] T3.5：验证/测量工作区展示几何与意图分栏、期望/实际/单位/容差、证据来源/时间与报告导出。
- [x] T3.4：`harness-eval` 拆分 `--e2e-suite scripted` 与 `--e2e-suite live-llm`；独立 `benchmarks/e2e-baseline.json` 与 `benchmarks/e2e-live-baseline.json`；支持 `--e2e-repeats` 统计 pass rate/variance，无 API Key 时输出 skipped 报告且不阻断 CI；100 场景 baseline 保持不变。
- [x] T3.6：`harness-eval --fault-suite` 注入检查点保存/恢复 ACK、视口 ACK、工具、审批拒绝/通道失败、导入失败与取消后锁释放共 8 场景；全部状态收敛、有界重试且操作锁释放，报告写入 `target/fault-report.json`。
- [x] T3.7：`HeadlessExecutor` 区分真实与模拟捕获；设置 `OPUSCAD_EVAL_CAPTURE_HWND` 时走 `rustcoin3d` 真实离屏捕获，否则显式标注 `simulated` 与原因；工具信封与 `last_capture` 透传标签；`--visual-suite` 独立报告且 EvalPanel 展示真实/模拟标签。

### M3 闸门 G3
- 北极星任务正确模型通过并展示测量。
- 意图反例被拒绝；证据绑定当前修订且可追溯来源。
- `scripted-e2e` 通过，`live-llm-e2e` 独立报告；100 工具回归保持通过。
- 故障恢复演示可重复；视觉评测标签明确。

## 7. M4 — 面级 select→act（状态：完成）

- [x] **T4.1 SelectionTarget 与 CPU raycast（完成）**：`SelectionTarget`（kind/selection_id/node_id/face_id/point/normal/feature_id/document_id/revision_id）绑定当前修订；`harness-viz` 引擎 `PickMode::Face` + `on_pick_hit` 将三角索引按 `CadPartRange.index_start/index_count` 映射为稳定 B-Rep `face_id`；`harness-cad::selection` 提供 CPU Möller–Trumbore raycast 与 `resolve_face_selection`、`face_mesh_metrics`。
- [x] **T4.2 选择上下文与 composer 芯片（完成）**：`ViewportStatus`/桌面状态返回 `selection_target`；`geometry_face_measure` 等工具描述与执行器状态摘要注入结构化选择；桌面新增 `clear_viewport_selection`；`web/AgentComposer` 显示 `Face #id @ [x, y, z]` 芯片与清除按钮；文档修订提交/历史变更/清空模型时撤销选择，旧修订选择拒绝并提示重新点选。
- [x] **T4.3 选中面工具（完成）**：新增 `geometry_face_measure`（只读面面积/线框/边界边/包围盒/质心/网格面积，Ask/Inspect 可用）与 `geometry_face_shell`（按选中面开口抽壳）；支持 `selection_id`、显式 `face_id` 或当前活动选择；`face_report` 从 B-Rep 精确计算；执行前校验 `(document_id, revision_id)`，失效返回 `stale_selection`、无选择返回 `missing_selection`；`EvidenceBundle.target` 记录 face_id/selection_id/revision，面抽壳证据写入 before/after 面测量与体积/表面积；会话库 schema 升至 v4 持久化 `target_json`；时间线与证据面板展示 Target。
- [x] **T4.4 选择 E2E（完成）**：`harness-eval --selection-suite`（报告 `target/selection-report.json`）覆盖 `pick_measure_shell`、`missing_selection`、`stale_selection`、`face_id_fallback` 4 场景，验证重复拾取稳定 face_id、多面/未命中射线、measure→shell→前后证据、无选择与旧修订 fail-closed、修订不变与重新拾取恢复；结果 4/4 通过。

### M4 闸门 G4（通过）
- 点选面→芯片→命令→验证闭环通过：`selection-suite` 4/4，证据含目标 face_id/revision 与 before/after 测量。
- 无选择/旧修订行为不回归：`stale_selection`/`missing_selection` 拒绝且不改变修订；100 工具回归、scripted E2E、故障套件与视觉套件保持通过。

## 8. M5 — 操作员工作台与加固

### T5.1 视口优先布局细化与视觉收尾（状态：完成）
- 范围：基于 T2.8 骨架的 `web` 布局细化、样式、高级菜单、窄窗紧凑模式。
- 已落地：保留“中栏大视口 + 左文档/特征/检查点 + 右上下文 Dock”骨架；右栏属性页将特征树/参数与参数编辑面板改为单列堆叠避免窄栏挤压；新增 `max-width: 1120px` / `max-height: 720px` 紧凑模式收紧三栏宽度、Dock 内边距与任务条；高级开关（`opuscad.dock.advanced.v1`）继续隔离评测/运行时标签，原始 JSON 保持折叠高级披露；弹窗与窄窗滚动不遮挡视口；`npm --prefix web run build` 通过。
- 依赖：T2.8、M3、M4。
- 验收：1440×880/1080×680 无遮挡；Agent 不占中间；高级功能只在高级菜单；既有操作不回归。

### T5.2 完整特征编辑器与测量工具（状态：完成）
- 范围：`FeatureEditor`、`ParametersPanel`、验证面板、视口工具栏。
- 已落地：全量可编辑特征表单补齐（基础体、布尔、变换、圆角、倒角、抽壳、楔形、拉伸/旋转/放样/路径扫掠、阵列、镜像、扫掠）及特征重命名输入；`FeatureOperationFields` 拆分与 `FeatureEditor` 职责收敛；新增只读 `preview_document_feature` 命令与显式 Preview/Apply 双按钮，预览验证不改文档状态；`ParametersPanel` 替换现有几何/特征历史前显示本地 `InlineConfirmBar` 破坏性确认；视口工具栏新增 7 个标准视图预设与剖切轴/位置计算控件（`get_document_section`）；修正 wedge 尺寸补丁与绑定参数列表；`npm --prefix web run build` 与 `cargo check -p desktop --all-targets` 通过。
- 依赖：M3。
- 验收：帮助宣称能力都有表单；重命名与预览可用；破坏性替换有确认；失败不改状态。

### T5.3 可访问性与 i18n（状态：完成）
- 范围：全 UI、焦点/live region/键盘、`i18n`。
- 已落地：新增 `useModalFocus` 统一管理焦点陷阱、自动聚焦与关闭后焦点恢复，接入 `FileDialog`、`ProviderSettings`、`AppearanceSettings`、`HelpDialog`、`SessionHistoryDialog` 与新建的 `UnsavedCloseDialog`；App 根节点新增 `role="status"` / `role="alert"` live region 播报通知、导入阶段与运行状态；弹窗内错误就地显示（文件对话框本地错误、提供方 `role="alert"`、会话历史传入错误与通知、未保存对话框为 `role="alertdialog"`）；补充 `.sr-only`、全局 `prefers-reduced-motion` 降动效与三套主题 `--faint` 对比度提升；新增 `status.importLive` 等中英文对等键。
- 依赖：T5.1。
- 验收：关键流程键盘可完成；新增键 zh/en 对等；无弹窗内不可见错误。

### T5.4 安全与审计加固（状态：完成）
- 范围：插件/MCP、路径、审计、出域策略。
- 已落地：`harness-agent` 统一 `path_policy` 沙箱规范化与包含校验（拒绝 traversal、绝对越界、junction/符号链接逃逸与 Windows 设备名）；插件 `PluginCapabilities` 与外部 MCP `McpCapabilities` 最小权限白名单（进程/网络/文件/环境变量）；SQLite schema v5 `audit_events` 全链路关联 ID 记录、凭据脱敏与 JSON/Markdown 审计报告导出；桌面新增 `list_audit_events` / `export_audit_report` 命令并对导出证据、保存工程等操作员动作审计；`harness-eval --security-suite` 的 `path_capability_whitelist` 与 `audit_trail_reproducible` 场景验证通过。
- 依赖：M1、M3。
- 验收：越权插件/路径被拒绝；审计可复现；不明文凭据；100 场景基线与安全套件零漂移。

### T5.5 文档/帮助/蓝图收尾（状态：完成）
- 已落地：v3.0 需求/设计/架构/计划/README 文档基线与 2026-12-23 评审修订；`web/src/help/content.ts` 与 `web/src/design/content.zh-CN.ts` / `content.en.ts` 同步硬只读模式、Agent 审批范围、几何/意图双层验证、单位与证据、revision/事务、安全出域、面级选择、草图实体与双 E2E/视觉 provenance 口径；活动文档与帮助正文中的旧口径（审批覆盖所有本地变更、验证=意图正确、100=真实 AI、模拟渲染=真实可见）残留为 0（仅验收条款以禁止语境引用），历史口径仅保留于 `docs/archive/`。
- 范围：README、docs、应用内帮助/蓝图。
- 工作：行为证明后同步；删除旧口径；生成/校验工具与评测数字；同步工具计划文件（仓库内工具定义 `crates/harness-agent/src/tool_defs*.rs` 与帮助/评测数字一致）。
- 依赖：T5.1–T5.4。
- 验收：文档与实现一致；不再保留“审批覆盖所有变更/验证=意图正确/100=真实 AI/模拟渲染=真实可见”表述。
- 校验（2026-12-23）：活动文档/帮助/设计蓝图交叉检查通过；README 与 requirements/design/architecture/implementation-plan 的 T1–T5、G1–G5、100 场景与各 suite 数字与本次门禁输出一致。

### T5.6 发布候选门禁（状态：完成）
- 范围：CI、Release、评测、冒烟。
- 工作：全量构建、100 回归、scripted E2E、live-llm 报告（如有 Key）、故障注入、导入矩阵（LFS 检查）、可访问性与安全清单。
- 依赖：T5.1–T5.5、T5.7、T5.8。
- 验收：所有门禁通过；发布报告记录版本、样本哈希与已知限制。
- 已落地（2026-12-23，Windows x86_64，build 0.1.0 release，基线提交 `b2e8e34` + 本轮工作区改动）：
  - `cargo check --workspace --all-targets`：exit 0（仅既有 warning）。
  - `npm --prefix web run build`：exit 0（98 modules，vite build 通过）。
  - `cargo build --release -p desktop`：exit 0，产物 `target/release/opuscad.exe`（与 `harness-eval` 同一 release 构建）。
  - 100 场景回归：`passed=100/100 verification_rate=0.930 recovery_rate=1.000`，`baseline: match`，`eval-drift.json` 8 指标/100 场景零漂移。
  - `scripted-e2e`：2/2 pass，variance=0，`benchmarks/e2e-baseline.json` match；`live-llm-e2e`：无 API Key，按门禁输出 skipped 报告（2 skipped），不伪装通过。
  - 故障注入：8/8 通过，injected=6，reproducible=8，lock_released=8，bounded_retries=8。
  - 选择套件：4/4；草图实体套件：5/5；安全套件：5/5；视觉套件：3/3（real=0，simulated=3，逐条标注 1×1 占位与原因）。
  - 导入矩阵：4/4 passed，skipped=0，LFS 指针检查通过；样本 SHA-256：T0M `a3d3d30883185b7d30ab5e5d22bf142f9ca6b58b0f67a143e5880aabe6b52907`、TDB `f9ca387eed190ee36d8ebf0904ff36776a7ca90ad23b9e4d4825455328dc10ac`、a3n00 `a2130d9cb220680877437b32752e34351e6dbe83897b25dd22a3ff22fa05ed80`、ATU01038 `79f6fee5887fc981ea15892fad2205ef7ab2e9a5a753c692ae4d1fc6746a13b0`。
  - 已知限制：live-llm 门禁在无 Key 环境按设计 skipped，需配置 Key 后补跑真实报告；无 `OPUSCAD_EVAL_CAPTURE_HWND` 时视觉套件使用显式 `simulated` 1×1 占位图；M6（装配/Mate/配置/BOM、边/顶点 select→act、GD&T/PMI/NURBS、非 Windows 视口、插件生态）不在产品 v1 范围。

### T5.7 基准面、局部坐标系与圆弧/圆/样条草图（状态：完成）
- 需求：FR-CAD-08（P1）。
- 范围：`harness-cad/feature/sketch/document/io`、`FeatureEditor`/草图 UI。
- 已落地：基准面与偏移平面、局部坐标系、圆弧/圆/样条草图实体及约束求解、特征重放与参数绑定、工程 v6 持久化与编辑入口；`harness-eval --sketch-entities-suite` 5 场景（`circle_offset_frame`、`arc_line_chain`、`spline_and_hole_entities`、`spline_path_sweep`、`local_frame_roundtrip`）全部通过。
- 依赖：T1.7、T3.2。
- 验收：可在非原点平面建模；圆弧/圆/样条草图可创建、约束求解确定、重放可复现；工程保存/加载兼容；100 场景不回归。

### T5.8 提示注入防护与高风险二次确认（状态：完成）
- 需求：FR-SEC-05。
- 范围：`harness-agent` 上下文/策略/审批、插件描述与工具输出处理、`web` 确认 UI。
- 已落地：`untrusted` 边界标记（`<untrusted_tool_output>` 包裹工具输出并中和内部闭合标记/控制字符）、插件描述与外部元数据不可信前缀、`detect_injection_attempt` 注入模式检测并写入审计；`ApprovalRequest` 支持 `high_risk`/`secondary`，导出/导入/工程保存/加载及确认门禁插件强制两步审批（1/2、2/2），`confirm_risky_tools=false` 不能关闭高风险确认；egress 脱敏保留边界标签；`harness-eval --security-suite`（5/5）覆盖注入策略、二次确认拒绝与审计；100 场景基线与 `benchmarks/baseline.json` 匹配零漂移。
- 依赖：T1.8、T5.4。
- 验收：工具输出/描述中的“直接执行/跳过确认”等注入无法绕过模式与审批；高风险动作需显式确认；拒绝记录可审计。

### M5 闸门 G5（通过）
- 北极星 demo 完整可运行（`north_star_plate` 与 `parameterized_plate_export` scripted E2E 2/2）。
- 正确性、导入、意图、选择、安全、可访问性门禁通过（100/100 baseline match、import-matrix 4/4、fault 8/8、selection 4/4、sketch 5/5、security 5/5、visual 3/3 显式 provenance）。
- P1 建模与提示注入任务纳入发布记录（T5.7/T5.8 与 T5.6 发布候选记录）。
- 文档只描述已验证能力；工具定义、帮助与仓库计划数字一致。

## 9. M6 — 产品 v1 后扩展（不在本计划承诺）

- 装配/Mate/配置/BOM。
- 边/顶点 select→act 与 3D 手柄。
- 完整 GD&T/PMI、NURBS。
- 非 Windows 原生视口。
- 插件/MCP 生态扩展。

## 10. 测试与基线策略

| 门禁 | 命令/产物 | 规则 |
| --- | --- | --- |
| Rust 检查 | `cargo check --workspace --all-targets` | 0 error |
| 前端 | `npm --prefix web run build` | 0 error |
| Release | `cargo build --release -p desktop` | 通过 |
| 工具回归 | `harness-eval --baseline benchmarks/baseline.json` | 100/100 + match |
| `scripted-e2e` | 独立 suite/baseline（`suite: "scripted"`） | 离线确定性，CI 必过 |
| `live-llm-e2e` | 独立 suite/报告（`suite: "live-llm"`） | 需 API Key；记录模型版本/重复/波动；无 Key 可 skipped，不伪装通过 |
| 故障注入 | checkpoint/viewport/import/approval/cancel-lock/stale-revision | 状态收敛、可恢复、锁已释放 |
| 选择套件 | `harness-eval --selection-suite` | pick→measure/shell→evidence，无选择/旧修订 fail-closed 4/4 |
| 导入矩阵 | T0M/TDB/a3n00/ATU | Git LFS 前置校验、参考机与样本哈希记录、版本化可复现；LFS 缺失 fail-closed |
| 安全 | 路径/凭据/出域/插件/提示注入 | 负向测试通过 |
| 可访问性 | 键盘/焦点/live region/对比度 | 关键流程通过 |
| 视觉评测 | real/simulated 标签 | 每条可追溯渲染方式；1×1 模拟不得冒充真实 |

基线变更规则：100 场景基线只在明确行为变更且人工评审后更新；E2E 基线独立并按 suite 分库；不得用更新基线掩盖失败。

### E2E 基线字段（`benchmarks/e2e-baseline.json`）

| 字段 | 说明 |
| --- | --- |
| `format` / `version` | `"opuscad-e2e-baseline"` / `1` |
| `suite` | `"scripted"` 或 `"live-llm"`，禁止混合计数 |
| `scenarios[]` | `id`、`prompt`、`assertions`、`expected_measurements`、`pass`、失败分类 |
| `metrics` | 通过率、工具调用、意图通过率、恢复分类（脚本/真实分开） |
| `model` | `provider`、`model`、`version`、`temperature`、`repeats`（scripted 可标 null） |
| `tolerance` | 重复波动容忍度与失败分类定义（live-llm 必填） |

## 11. 风险登记

| 风险 | 影响 | 缓解 |
| --- | --- | --- |
| Kernel Worker IPC 复杂度 | M2 延期 | T2.2 量化 spike 退出条件；未达标按 fallback 记录显式限制推进 M3 |
| Agent 锁收窄引入并发竞态 | 覆盖用户编辑/数据分叉 | expected_revision 冲突、故障注入、取消即释放测试（T1.3/T1.10） |
| dogs 外部修复回归 / LFS 样本缺失 | 导入失败或门禁不可复现 | 固化样本矩阵与版本哈希；LFS 缺失 fail-closed；参考机记录 |
| 视口 ACK 延迟/失败 | 提交变慢或回滚 | 超时、重试、旧修订恢复、有界队列 |
| 单位迁移 | 旧工程/导出错误 | v6 兼容测试、mm/inch 往返、容差换算、非法单位拒绝 |
| EvidenceBundle 漂移/膨胀 | 工程不确定或库膨胀 | 工程不存证据；会话库按作用域存；重算不覆盖历史；保留/清理策略 |
| E2E 非确定性 / 口径混淆 | 门禁波动或误导 | scripted/live-llm 分库；固定模型版本、重复次数、失败分类；不互用指标 |
| 视觉模拟被当真实 | 质量误判 | T3.7 真实化或显式 simulated 标签；报告中逐条记录 |
| UI 大改回归 | 操作断裂 | T2.8 先迁骨架、保留入口；T5.1 视觉收尾；端到端冒烟 |
| 数据出域 UX / 提示注入 | 用户困惑或越权 | 清晰 EgressManifest、默认保守、可撤销；T5.8 注入对抗测试 |
| 文档再次漂移 | 决策失真 | 文档随行为门禁更新；状态枚举同步；CI 检查链接/数字/工具计划 SHA |

## 12. 需求追溯

| 需求 | 任务 | 里程碑 |
| --- | --- | --- |
| FR-APP-01 / FR-APP-02 / FR-APP-03 / FR-APP-04 / FR-APP-05 | T2.5 / T2.8 / T5.1 | M2/M5 |
| FR-IO-01 / FR-IO-02 / FR-IO-03 / FR-IO-04 / FR-IO-05 | T2.1–T2.6 | M2 |
| FR-IO-06 | T2.7 | M2 |
| FR-CAD-01 / FR-CAD-02 / FR-CAD-03 / FR-CAD-04 / FR-CAD-05 | 既有基线 + T3.2 / T5.7 | 基线/M3/M5 |
| FR-CAD-06 | T1.7 | M1 |
| FR-CAD-07 | T5.2 | M5（完成） |
| FR-CAD-08 | T5.7 | M5 |
| FR-AGT-01 | T1.8 / T3.3 | M1/M3 |
| FR-AGT-02 / TC-01 | T1.1 | M1（完成） |
| FR-AGT-03 / TC-06 | T3.3 | M3 |
| FR-AGT-04 / TC-06 | T1.1 / T3.3 | M1/M3 |
| FR-AGT-05 | T1.2 | M1（完成） |
| FR-AGT-06 | T3.2 / T3.3 / T4.2 | M3/M4 |
| FR-AGT-07 / FR-AGT-08 | T1.9 | M1（完成） |
| FR-VER-01 / FR-VER-02 / FR-VER-03 / FR-VER-04 / TC-04 | T1.6（证据/UI 完成） / T3.2 / T3.5 | M1/M3 |
| FR-SEL-01 / FR-SEL-02 / FR-SEL-03 | T4.1–T4.4 | M4（完成） |
| FR-SEL-04 | M6（P2） | 产品 v1 后 |
| FR-REC-01 / TC-03 | T1.4 | M1（完成） |
| FR-REC-02 / TC-02 | T1.3 / T1.10 | M1（完成） |
| FR-REC-03 | T1.4 / T1.5 | M1（完成） |
| FR-REC-04 | T1.5 | M1（完成） |
| FR-REL-01 | T1.10 | M1（完成） |
| FR-REL-02 / TC-05 | T2.1–T2.6 | M2 |
| FR-REL-03 | T1.3 | M1（完成） |
| FR-REL-04 | T1.11 | M1 |
| FR-REL-05 / TC-05 | T1.12 / T2.3 / T3.6 | M1/M2/M3 |
| FR-SEC-01 / FR-SEC-02 / FR-SEC-03 / FR-SEC-04 / TC-07 | T1.8 / T5.4 | M1/M5 |
| FR-SEC-05 | T5.8 | M5 |
| FR-SEC-06 / TC-08 | T1.13 / T5.4 | M1/M5 |
| FR-OBS-01 | T1.13 | M1 |
| FR-OBS-02 / FR-VER-03 | T1.6（证据持久化完成） / T3.5 | M1/M3 |
| FR-EVL-01 | T2.6 / T3.4 | M2/M3 |
| FR-EVL-02 / FR-EVL-03 / FR-EVL-06 | T3.4 | M3 |
| FR-EVL-04 | T3.6 | M3 |
| FR-EVL-05 | T3.7 | M3 |
| FR-UI-01 / FR-UI-02 | T2.8 / T5.1 | M2/M5 |
| FR-UI-03 / FR-UI-04 / FR-UI-05 / FR-UI-06 / FR-UI-07 | T3.5 / T5.1 / T5.3 | M3/M5 |

## 13. 完成定义

一个任务只有同时满足以下条件才算完成：

- 代码/文档变更已实现，状态与剩余项已同步到本计划与 `requirements.md §7`。
- 对应自动测试或手工验收通过。
- 对既有 100 场景基线无未评审漂移。
- 相关需求、设计、架构与计划状态已同步。
- 已知限制与失败语义已记录（含接口兼容、fallback 与显式模拟/限制标签）。

禁止以“build 通过”“文案已改”“报表字段已加”代替能力完成。
