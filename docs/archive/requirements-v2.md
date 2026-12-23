# 3DExplorer 需求文档

| 项目 | 内容 |
| --- | --- |
| 文档版本 | 2.0 |
| 适用代码基线 | `3DExplorer` workspace `0.1.0`（AI CAD Agent Harness R1–R4 已实现） |
| 平台 | Windows 10/11（当前实现的运行平台） |
| 对应设计文档 | [design.md](./design.md) |
| 文档状态 | 与当前已实现系统对齐（含 v2.0 演进 R1–R4） |

## 1. 背景与产品定位

3DExplorer 是一个面向工业场景的 **AI CAD Agent Harness** 桌面应用。它把三类能力整合在同一个工作流中：

1. 自然语言驱动的 CAD Agent 循环，可配置任意 OpenAI 兼容的流式模型提供方，也内置离线确定性回退提供方。
2. 以纯 Rust Open CASCADE Technology（OCCT）移植版 `dogs`（`D:\source\repos\dogs`）为后端的 B-Rep 几何建模内核，具备“先生成、再验证、后呈现”的验证优先（Verification-First）建模流程。
3. 以纯 Rust Coin3D 风格渲染引擎 `rustcoin3d`（`D:\source\repos\rustcoin3d`，`wgpu` 30 后端）为后端的原生 3D 视口，通过 WebView2 子窗口方式嵌入 Tauri v2 界面。

产品核心价值主张：

- **结果可信**：每个几何结果都附带拓扑、边界有效性、网格、体积、表面积五项验证报告；验证失败的模型不会进入视口或文档历史。
- **过程可回放**：文档以参数化特征程序（primitive / boolean / transform / import）为单一事实来源，任意一步特征修改都会重放整条特征链，失败时原子回滚并定位失败特征。
- **会话可持久**：特征程序可保存为 `.3dxproj` 工程文件，跨会话加载后无需重新询问模型即可完整重建几何。
- **扩展可控**：模型提供方、工具审批策略、沙箱目录解耦；文件类工具位于沙箱工作区并需用户显式审批。
- **确定性内置提供方（demo/评测基座，非离线产品功能）**：内置 Local/Recovery Provider 是英文确定性规划与 harness-eval 回归/故障恢复测试设施；真实中文 Agentic 使用依赖在线 LLM 提供方，产品不承诺离线中文自然语言建模（见 §1.1、FR-LOC）。

### 1.1 产品定位、目标用户与交互层级（v2.1 确认）

- **主要用户**：CAD 工程师/操作员的 Agent 工作台，而非开发者/评测优先的工具集。评测、MCP/插件、运行时与原始 JSON 是工程/高级能力，不占据产品主信息架构。
- **主创建路径与信任模型**：自然语言 Agent 是主要建模入口。默认 **Build** 模式乐观执行，以每轮检查点（`CP-nn`）、特征撤销/重做与失败原子回滚作为安全网；**Plan** 模式提供写操作事前批准，是同一信任拨盘的另一端。两种姿态按任务混用、均保留，蓝图 hero 的"先计划后执行"与默认 Build 不矛盾，是互补的两种信任姿态。文件导入导出/工程存取等高危操作在 **Agent 工具路径**下仍需审批；人类在 GUI 的直接编辑、撤销/重做与工程存取是本地用户作为最终权威的操作，不经 Agent 审批——审批/Plan 闸门约束的是 Agent 工具调用，不是全部本地变更。
- **手动 GUI 的角色**：特征树、参数/绑定、FeatureEditor 与工作区面板保留传统 CAD 编辑能力，但定位为**检查、微调与 Agent 之外的手动/高级兜底**，不是与 Agent 对等的第二建模 IDE；约束、放样截面、路径、内孔等原始 JSON 编辑是高级/开发者入口，默认折叠。
- **验证承诺边界（v1）**：五项检查是**内核几何有效性 + 体积/拓扑回归**印章（有效 B-rep、非空网格、正体积/面积），不证明孔位/孔径/是否贯通、选边/圆角半径、公差或设计意图正确。工程意图、测量与公差符合性是下一阶段差异化能力；UI 与设计蓝图不得把"验证 PASS"表述为"设计意图正确"。
- **连接与语言**：真实中文使用依赖在线 LLM 提供方；**不提供、也不规划离线中文自然语言建模**。Local/Recovery Provider 仅为确定性 demo 与评测/故障恢复测试基座（英文关键词）。
- **回退心智模型**：特征 Undo/Redo 回退单步几何（对话保留，每标签 64 步栈）；检查点回退是回到某轮的时间机器（时间线/消息/活动文档一起回退，并清空该标签 redo 栈）。两者范围与后果须在 UI 文案与确认中明确区分，不得混用同一"撤销"表述。

## 2. 范围

### 2.1 范围内（当前已实现）

- Windows 桌面应用外壳（Tauri v2 + WebView2 + React 19 + TypeScript + Vite 6）。
- OpenAI 兼容流式对话与函数调用（工具调用）适配层，含 SSE 流解析、非流式回退、思维链字段兼容。
- 内置本地回退模型提供方（英文确定性意图解析）。
- B-Rep 基础几何体：长方体、圆柱、球、圆锥/圆台、圆环、带通孔板、直角楔形（`Feature::Wedge` / `MakeWedge`）。
- B-Rep 特征建模：布尔运算（cut / fuse / common）、几何变换（平移 / 绕 X、Y、Z 轴旋转）、圆角（`Feature::Fillet`）、倒角（`Feature::Chamfer` / `MakeChamfer`）、抽壳（`Feature::Shell`，按厚度内偏移并切开开口面）、二维草图拉伸/旋转（`Feature::Extrude` / `Feature::Revolve`，支持草图约束求解、多内孔闭环与 `fuse` / `cut` / `common` 操作）、草图放样（`Feature::Loft`）、沿路径扫掠（`Feature::PathSweep`）、阵列（`Feature::Pattern`）、镜像（`Feature::Mirror`）与扫掠（`Feature::Sweep`）。
- 稳定特征标识与命名：每个特征拥有 `F-nnn` 形式的 `FeatureId` 与可选名称，`feature_edit` 支持按 1-based 索引、`id` 或 `name` 定位并重放整条特征链。
- 只读查询与视图：`query_measure`（体积/面积/质心/包围盒/拓扑计数）、`query_topology`（面边索引与几何）、`query_section`（轴对齐剖切）、标准视图预设与视口截图 `viewport_capture`。
- Agent 协作模型 2.0：Ask / Plan / Build / Inspect 四种工作模式与写工具边界；规划模式先提出计划并等待用户确认；每回合生成命名检查点 `CP-nn`，支持整轮回退；统一工具结果信封（`ok` / `metrics` / `verification` / `history` / `hints` / `docs` / `checkpoint`）；上下文组装器注入模式规则、活动检查点、计划状态、选中实体与最近视口截图；几何或工具失败时在有限预算内进行结构化自纠错。
- 几何验证报告与工具执行门禁。
- 参数化特征历史、顺序重放、特征参数编辑（`feature_edit`）。
- 多文档标签页：每个标签独立文档、特征历史与撤销 / 重做栈（最多 64 步），支持新建、切换、关闭活动标签并同步视口。
- STEP / BREP 导入，STEP / STL / OBJ / BREP 导出。
- `.3dxproj` 工程文件（v5）保存与加载，包含特征历史、稳定特征 ID/名称、参数定义与特征绑定、草图拉伸/旋转特征，并兼容 v1 / v2 / v3 / v4 工程加载与升级保存（含导入模型相对路径重放、稳定特征 ID 与特征名迁移）。
- 沙箱工作区（`exports` / `imports` / `projects` / `captures` / `plugins` / `sessions`）与高危工具人工审批；工程浏览器按时间间隔、窗口聚焦与回合结束后增量比对刷新。
- 会话与检查点 SQLite 持久化：`sandbox/sessions/sessions.db`（`sessions` / `messages` / `timeline_entries` / `workspaces` / `checkpoints` / `checkpoint_index` / `sessions_fts` / `meta` 表，schema v2）统一保存活动会话快照、消息、时间线、多标签文档工作区、检查点文档、检查点元数据索引、全文搜索索引与归档会话，启动时恢复并在恢复时清理悬挂的待确认计划；首次打开自动迁移旧版 JSON 会话文件并清理已迁移文件，旧版 v1 数据库自动升级并重建索引；支持会话全文搜索、`VACUUM INTO` 在线数据库备份，以及备份列表校验、恢复前自动安全备份、在线恢复（含状态/工作区/视口同步与失败回滚）和备份删除。
- Schema 驱动插件引擎（`harness-plugin`）：从 `sandbox/plugins/*.json` 加载 manifest 注册新工具与审批策略，不改动 Agent 主循环；提供 `plugin_echo` / `plugin_sum` 示例处理器、MCP `tools/list` manifest 转换桥，以及外部 MCP stdio 客户端传输（`format = "3dexplorer-mcp-server"`，支持 `{exe}` 可执行路径占位符、`initialize` / `notifications/initialized` / `tools/list` / `tools/call` 握手桥接、默认 `confirm` 审批、超时与子进程关闭清理）和内置 `--mcp-echo-server` 确定性参考服务器。
- 原生嵌入 3D 视口、6 种显示模式、7 个标准视图预设、3 个示例场景、CAD 网格呈现、环绕/缩放/拾取、相机复位、离屏 PNG 截图。
- 前端工作台：无边框标题栏、可折叠导航轨、工作模式切换、计划确认、检查点芯片与回退、文档标签栏、Agent 时间线、审批卡片、模型树与 B-Rep 属性、原始参数面板、可视化特征树与直接参数编辑表单、工作区面板、Evaluation 评测面板、运行时与工具列表、状态栏、提供方设置弹窗、设置弹窗（English / 简体中文界面语言切换，主题配色、强调色、字号、字体族，实时预览并本地持久化）、标题栏“?”帮助弹窗（快速上手 / 工具参考 / 设计蓝图）。
- 自动化 CAD Agent 评测与回归基准（`harness-eval`）：无头工具执行器、100 个内置场景（覆盖 R1–R4 特征、参数表达式与绑定重放/守卫/恢复、向量分量/整数/旋转轴参数绑定与非法值回滚、草图拉伸与旋转及其编辑/融合/多内孔/切除/求交/恢复/参数绑定、草图约束求解（平行/垂直/相切/长度/距离/角度）、约束参数绑定与回滚、放样、路径扫掠、查询、视图、截图、外部 STEP 导入后标准视图切换/截图与缺失路径恢复、显示模式切换、插件、外部 MCP stdio 工具/拒绝/错误恢复、检查点回滚、会话归档恢复回滚、搜索索引与数据库备份及备份恢复生命周期与故障恢复）、确定性故障注入与自纠正恢复评测、JSON 报告、可复现基线对比与结构化漂移报告（`--drift-report`），并集成桌面 Evaluation 面板。

### 2.2 范围外（当前未实现）

- NURBS 曲面造型、装配体与多体运动学。
- 多文档仅共享单一原生视口（只显示活动标签的模型），不提供多视口分屏。
- 3D 视口中的直接特征编辑/拖拽手柄（特征参数编辑通过 Parameters 面板特征树表单或 Agent 提示/工具调用完成）。
- 非 Windows 平台运行时的原生视口嵌入、原生文件对话框与资源管理器打开（平台抽象层已分层，非 Windows 路径明确返回不支持错误）。
- 多语言本地意图解析（本地回退仅识别英文关键词；中文提示需由 LLM 提供方处理）。
- MCP SSE / HTTP 等 stdio 之外的传输方式；当前实现 stdio 传输（newline-delimited JSON-RPC 2.0）。

## 3. 术语

| 术语 | 定义 |
| --- | --- |
| Agent 循环 | 单轮用户提示驱动的一次多步推理/工具执行流程，由 `run_turn` 实现。 |
| 提供方（Provider） | 实现 `ModelProvider` 的模型后端：`openai` 兼容流式后端或 `local` 本地回退。 |
| 工具（Tool） | Agent 可调用的原子能力，规范名为 `namespace_action`，界面显示为 `namespace.action`。 |
| 特征（Feature） | 参数化文档历史中的一步建模指令：Primitive / Boolean / Transform / Fillet / Chamfer / Shell / Wedge / Pattern / Mirror / Sweep / Extrude / Revolve / Loft / PathSweep / Import。 |
| 特征标识（FeatureId） | 稳定的 `F-nnn` 特征编号，与可选名称共同支持按标识编辑、重放与迁移，不依赖位置序号。 |
| 工作模式（AgentMode） | Ask（只读问答）/ Plan（只读调查后提议，写操作需确认）/ Build（默认完整建模）/ Inspect（只读测量与视图）。 |
| 检查点（Checkpoint） | 每个 Agent 回合开始时创建的命名恢复点 `CP-nn`，保存时间线与活动文档快照，支持整轮回退。 |
| 工具结果信封（Envelope） | 工具执行后返回给卡片与模型的结构化 JSON：`version`、`tool`、`ok`、`message`、`metrics`、`verification`、`history`、`hints`、`docs`、`checkpoint`。 |
| 重放（Replay） | 从空形状开始顺序执行特征列表，得到最终 B-Rep 形状与元数据的过程。 |
| 验证门禁 | 几何构建后必须通过 `VerificationReport` 五项检查才能呈现与提交。 |
| 沙箱 | 应用数据目录下的 `sandbox` 目录，包含 `exports`、`imports`、`projects`、`captures`、`plugins`、`sessions` 子目录。 |
| 高危工具 | 风险等级为 `confirm` 的工具（文件导出、文件导入、工程保存、工程加载），执行前必须经用户审批。 |
| 默认消融度（Deflection） | 三角化精度参数，取值范围 `(0, 1]`，默认 `0.05`，越小网格越细。 |

## 4. 角色与典型用例

| 角色 | 说明 |
| --- | --- |
| CAD 工程师 / 操作员 | 在桌面工作台输入自然语言，审批文件操作，检查模型属性、特征树与视口结果。 |
| AI Agent | 在系统提示词约束下调用工具完成建模、编辑、导入导出与工程管理。 |
| 系统管理员 / 开发者 | 配置模型提供方端点、API Key、迭代上限与审批开关；维护 Rust crate 与前端构建。 |

典型用例：

- **UC-01 创建基础体**：用户输入 `Create a box 4 x 3 x 2`，Agent 调用 `geometry_build_box`，内核构建、三角化、验证并推送到视口。
- **UC-02 追加布尔特征**：用户输入 `Cut a cylinder radius 0.8 height 4 offset 2 1.5 0`，在活动模型上执行布尔切割并追加历史特征。
- **UC-03 修改历史特征**：用户在 Parameters 面板特征树中选中特征并提交参数表单，或输入 `Edit feature 1 height 5` / 模型调用 `feature_edit`，修改目标特征参数后重放整条特征链并显示验证结果。
- **UC-04 失败回滚与自纠正**：非法参数或重放失败时返回带特征定位的错误，文档保持修改前状态，Agent 可基于错误信息修正参数后重试。
- **UC-05 导入外部模型**：用户在 Workspace 通过原生文件对话框选择 STEP/BREP 文件复制到 `imports`，再由 Agent `file_import`（需审批）导入。
- **UC-06 导出模型**：用户要求导出 STEP/STL/OBJ/BREP，Agent 调用 `file_export`（需审批）写入 `exports`。
- **UC-07 保存与恢复工程**：保存 `.3dxproj` 到 `projects`，新会话或重启后加载并重放特征历史，包括导入模型相对路径。
- **UC-08 撤销与重做**：在界面工具栏或通过 Agent 工具撤销/重做文档变更。
- **UC-09 视口控制**：切换显示模式、重置相机、加载 rustcoin3d 示例场景、拾取对象。
- **UC-10 离线演示**：未配置模型时使用本地回退，完成基础建模、布尔、编辑、工程保存加载与视口控制。

## 5. 功能需求

优先级定义：P0 = 核心能力，P1 = 重要增强。当前基线所有列出的 FR 均为已实现状态，个别“部分实现”在备注中说明。

### 5.1 应用外壳与运行时（FR-APP）

| 编号 | 优先级 | 需求描述 | 验收要点 |
| --- | --- | --- | --- |
| FR-APP-01 | P0 | 提供单窗口桌面应用，主窗口标题 `3DExplorer - CAD Agent Harness`，默认 1440×880，最小 1080×680；采用无边框（frameless）窗口（`decorations: false`、`shadow: true`、深色背景 `#151517`），自带 40px 高自定义标题栏：品牌区与空白区域通过 `data-tauri-drag-region="deep"` 支持拖拽与双击最大化/还原，右侧提供最小化、最大化/还原（随窗口状态切换图标）、关闭（悬停红色）按钮，所需窗口权限在 capabilities 中显式声明。 | 启动后窗口可见且无系统原生标题栏，前端工作台加载完成；拖拽、双击、最小化、最大化/还原、关闭均生效。 |
| FR-APP-02 | P0 | 启动时创建原生视口宿主、活动文档存储、Agent 状态（加载已保存提供方配置），并在窗口关闭时优雅停止渲染线程。 | 应用退出无残留渲染线程/进程。 |
| FR-APP-03 | P0 | 前端由 React + TypeScript + Vite 构建为静态资源，由 Tauri 从 `web/dist` 嵌入。 | `npm run build` 成功，释放构建包含最新前端。 |
| FR-APP-04 | P0 | 维护多文档标签页工作区，每个标签拥有独立 CAD 文档、特征历史与撤销/重做栈；任一时刻只有一个活动标签，其模型呈现在视口中；启动时至少存在一个空标签，关闭其他标签后至少保留一个标签；`new_session` 仅重置 Agent 时间线与对话历史，不影响所有文档标签；标签页文档、标题与活动标签持久化到 `sandbox/sessions/sessions.db` 的 `workspaces` 表（`slot = "active"`），重启后自动恢复并呈现（缺失时回退到最新含文档的检查点）。 | 新建/切换/关闭标签不串扰文档与历史；新建会话后各标签文档仍保留；重启应用后活动标签模型仍在视口与特征历史中。 |
| FR-APP-05 | P0 | Agent 回合在后台线程运行，不阻塞界面；同一时刻只允许一个回合在执行。 | 运行中再次提交、切换提供方或新建会话被拒绝并给出错误信息。 |

### 5.2 Agent 循环与模型提供方（FR-AGT）

| 编号 | 优先级 | 需求描述 | 验收要点 |
| --- | --- | --- | --- |
| FR-AGT-01 | P0 | 支持 `openai` 兼容模式（含 DeepSeek API：`https://api.deepseek.com`、`deepseek-flash`，当前由 DeepSeek-V4.1-Flash-1214 提供）与 `local` 本地回退模式；提供方配置可校验、可持久化到应用配置目录 `provider.json`，并可从环境变量初始化；当已保存配置的 API Key 为空时回退采用环境变量 Key（`DEEPSEEK_API_KEY` 自动切换为 DeepSeek 端点与模型）；加载已保存配置时将指向 `api.deepseek.com` 的旧模型名（`deepseek-chat` / `deepseek-reasoner` / `deepseek-v4-flash` / `deepseek-v4-flash-vision-exp`）迁移为 `deepseek-flash`；默认 `max_tokens = 8192`，加载 DeepSeek 配置时若旧值 `> 0 且 ≤ 1024` 自动提升为 8192，避免思考模式的推理令牌耗尽后无法发出工具调用。 | 修改配置后重启应用仍生效；非法配置返回明确错误；仅设置 `DEEPSEEK_API_KEY` 即可启用 DeepSeek 提供方；旧 DeepSeek 模型与 1024 令牌配置加载后自动迁移为 `deepseek-flash` 与 8192。 |
| FR-AGT-02 | P0 | 支持 OpenAI 兼容的流式 Chat Completions：`stream: true`，解析 SSE 的文本、推理字段（`reasoning_content` / `reasoning`）与工具调用增量（含按 `index` 聚合的 ID、名称、参数分片）；对 DeepSeek 端点将全部 assistant 历史（含带工具调用与无工具调用的最终答复）连同 `reasoning_content` 回传，并对其模型省略思考模式不支持的 temperature 字段；当 `finish_reason = length` 且无工具调用时输出明确的 `max_tokens` 截断提示。 | 模型流式返回时时间线逐字更新，工具参数完整拼接；DeepSeek 思考模式工具调用可多轮往返；令牌不足时用户收到可操作的截断提示。 |
| FR-AGT-03 | P1 | 若响应为 `application/json` 非流式格式，仍能解析文本、推理与工具调用。 | 非流式端点可完成完整回合。 |
| FR-AGT-04 | P0 | 支持 OpenAI `tools` / `tool_choice: auto` 函数调用协议；每轮最多 `max_iterations` 次模型调用，达到上限以错误条目结束。 | 工具调用与结果回填正确，超限有提示。 |
| FR-AGT-05 | P0 | 工具执行结果以文本回填为 `tool` 消息；失败结果以 `error: ...` 前缀回填，使模型能够读取错误并自我修正。 | 注入非法参数时模型在后续迭代接收错误文本。 |
| FR-AGT-06 | P0 | 向前端推送计划与状态：每个回合生成“Execution plan”条目并逐步更新步骤状态（pending / running / done / error）；流式文本、推理、工具条目实时更新。 | 时间线显示计划步骤与实时工具状态。 |
| FR-AGT-07 | P0 | 提供方设置界面支持模式切换、Base URL、Model、API Key（只写/脱敏显示/清除）、Temperature、Max tokens、Timeout、Max iterations 与“Confirm risky tool calls”开关，提供 OpenAI / DeepSeek 4.1 Flash 1214（`https://api.deepseek.com` / `deepseek-flash`）/ Ollama 预设，Max tokens 默认 8192 并提示思考模型需要为推理预留足够令牌，并提供“Test connection”按钮在不保存配置的前提下探测端点连通性、模型与延迟。 | 保存后左侧导航栏底部 Provider 入口与运行时信息更新；API Key 仅显示末四位提示；探测成功/失败在弹窗内以状态卡片或错误信息展示。 |
| FR-AGT-08 | P0 | 系统提示词约束 Agent：只用工具声明事实、优先 B-Rep 原语、遇到验证失败或错误须检查/回滚/重试、明确的工具语义（`geometry_build_*` 与 `file_import` 替换活动文档；`geometry_boolean` / `geometry_transform` / `geometry_fillet` / `feature_edit` 修改活动文档）、布尔/变换/特征编辑/工程工具用法、参数合法性、Z-up 与 Y-up 坐标约定、沙箱路径规则、与用户语言一致。 | 提示词随每次模型请求注入。 |
| FR-AGT-09 | P0 | 工具名规范化与别名映射：容忍点号、连字符、空格、双下划线及常见别名（如 `build_box`、`export`、`save_project`）。 | 别名调用被正确路由至规范工具。 |
| FR-AGT-10 | P0 | 实时工作区上下文注入：每次模型调用前由 `ToolExecutor::state_summary` 读取活动文档标签页、活动模型（标签/类型/偏导）、特征历史（1-based 索引与可编辑标记）、视口场景/显示模式/选择、当前模型体积与包围盒、沙箱 `imports` / `projects` / `exports` 文件列表（每目录最多 20 项），追加到系统提示词；工具执行后的下一轮迭代自动刷新。 | 外部模型无需猜测即可回答当前模型尺寸、选择正确特征索引并基于当前状态继续建模；新建会话即可识别已有文档与沙箱文件。 |
| FR-AGT-11 | P0 | 文本工具调用回退：当外部 OpenAI 兼容模型未返回原生 `tool_calls` 时，从响应文本中提取 `<tool_call>...</tool_call>`、围栏 JSON 代码块、裸 JSON 对象/数组中的 `{"name","arguments"}` / `{"tool","input"}` / `{"function":{"name","arguments"}}` / `{"tool_calls":[...]}` 调用（名称经规范化且必须属于已注册工具），剥离调用 JSON 后按正常工具循环执行并回填结果。 | 仅输出文本 JSON 的模型可驱动建模等工具完成多轮；普通答复中的非工具 JSON 不被误判。 |

### 5.3 CAD 几何建模（FR-GEO）

| 编号 | 优先级 | 需求描述 | 验收要点 |
| --- | --- | --- | --- |
| FR-GEO-01 | P0 | 基于 `dogs` 提供 6 种参数化基础体：`box`、`cylinder`、`sphere`、`cone`、`torus`、`plate_hole`。未显式给出的参数使用按类型区分的默认值。 | 每种体均可构建并显示正确标签与指标。 |
| FR-GEO-02 | P0 | 参数校验：尺寸必须为有限正数；`deflection ∈ (0, 1]`；圆锥 `top_radius ≥ 0` 且 `< radius`；圆环 `minor_radius < major_radius`；带孔板 `hole_radius < min(width, depth) / 2`。 | 非法参数返回包含参数名与取值的错误。 |
| FR-GEO-03 | P0 | 支持布尔运算 `cut` / `fuse` / `common`，操作数为带平移与旋转定位的原始体（操作数类型限定为 box / cylinder / sphere / cone / torus）；布尔结果面无面时返回“操作数可能不相交”的错误。 | cut/fuse/common 结果正确，不相交/退化报错。 |
| FR-GEO-04 | P0 | `plate_hole` 通过长方体与偏移圆柱执行 `cut` 生成通孔。 | 生成有效带通孔实体，体积小于等尺寸板。 |
| FR-GEO-05 | P0 | 支持对活动模型追加变换特征：`[rx, ry, rz]`（度）依次绕 X、Y、Z 轴旋转，再应用平移 `[x, y, z]`；全零变换被拒绝。 | 平移/旋转后包围盒与体积符合预期。 |
| FR-GEO-06 | P0 | 对 B-Rep 形状按 `deflection` 三角化，生成顶点位置、顶点法线与三角索引；OCCT Z-up 坐标统一转换为视口 Y-up：`(x, y, z) -> (x, z, -y)`。 | 网格非空，渲染朝向正确。 |
| FR-GEO-07 | P0 | 每次构建输出指标：形状标签、体积、网格表面积、包围盒尺寸、拓扑面/边/点数量、网格顶点/三角形数量、验证摘要。 | 工具输出与属性面板一致。 |
| FR-GEO-08 | P1 | 前端 Parameters 面板支持选择原始体并实时修改参数（180 ms 防抖）重建模型。 | 修改参数后视口与属性更新。 |
| FR-GEO-09 | P0 | 支持圆角特征 `Feature::Fillet`：对 0-based 边索引列表应用恒定半径圆角（dogs `BRepFilletAPI_MakeFillet` 链路）；校验半径有限正数且边索引非空、互不重复，圆角结果不得为空且必须通过五项验证。 | 盒体边 0 加圆角后生成有效实体、体积略减且拓扑更新；非法半径/空边列表/越界边返回包含特征定位的错误。 |
| FR-GEO-10 | P0 | 支持倒角特征 `Feature::Chamfer`（`MakeChamfer`）：对 0-based 边索引列表应用恒定距离倒角，校验距离有限正数、边索引非空且互不重复且不越界。 | 盒体倒角后生成有效实体、体积减小；非法距离/越界边返回特征定位错误且可恢复。 |
| FR-GEO-11 | P0 | 支持抽壳特征 `Feature::Shell`：给定正厚度与至少一个 0-based 开口面索引，先构建内偏移体并与外形状做布尔差得到空心体，再按开口面法向切出开口；开口面索引越界、厚度过大或偏移失效返回特征定位错误；结果必须通过五项验证。 | 4×3×2 盒体 t=0.2 开口面 0 后体积约 8.192（9.024 空心体减去 0.832 开口壁）；编辑厚度/开口面后重放体积与拓扑正确。 |
| FR-GEO-12 | P0 | 支持直角楔形首特征 `Feature::Wedge`（`MakeWedge`）：参数 `dx` / `dy` / `dz` 为有限正数，`ltx ∈ [0, dx]`，可构建并作为首特征重放与编辑。 | 楔形构建有效、体积符合 `dy * dz * (dx + ltx) / 2` 且编辑参数联动更新。 |
| FR-GEO-13 | P0 | 支持阵列 `Feature::Pattern`、镜像 `Feature::Mirror` 与扫掠 `Feature::Sweep`：阵列按步进平移/旋转复制并融合（count 2–64）；镜像按 `xy` / `yz` / `zx` 原点平面镜像，可选融合原件；扫掠按步进变换序列复制并融合（steps 2–64）；多步变换要求非零平移或旋转。 | 各特征生成有效融合实体、体积按实例数增长、可编辑重放；非法数量/零变换/非法平面返回明确错误。 |
| FR-GEO-14 | P0 | 支持草图拉伸 `Feature::Extrude` 与草图旋转 `Feature::Revolve`：在原点平面（`xy` / `yz` / `zx`）上以 `[u, v]` 闭合多边形轮廓（3–256 个非重合顶点，重复闭合点自动去除，鞋带面积非零）构造面并分别经 dogs `make_prism_solid_from_profile2d` / `make_revol_solid_from_profile2d` 生成外实体；本地 `(u, v)` 映射为 `(X, Y)` / `(Y, Z)` / `(Z, X)`；拉伸 `height` 为有限非零沿法向距离；旋转 `angle_deg ∈ (0, 360]`，旋转轴 `x` / `y` / `z` 必须位于草图平面内且轮廓与内孔不得跨越旋转轴。支持最多 16 个内孔闭环 `holes`（每个 3–256 点，含外轮廓总点数 ≤ 1024；顶点与边中点必须严格位于外轮廓内部、孔之间不重叠或相接），重放时逐个对内孔拉伸/旋转体执行布尔差集；`operation` 默认 `fuse`，后续特征可按 `cut` / `common` 与活动模型做布尔切除或求交，首特征仅允许 `fuse`。外轮廓支持可选草图约束 `constraints`（见 FR-GEO-15）。两者支持 `feature_edit` 编辑平面、轮廓、约束、内孔（空数组清空）、操作类型、高度/轴、角度。 | 4×3 矩形沿 XY 拉伸 h=2 体积 24.000；r=1..3 环形矩形绕 X 轴旋转 360° 体积约 50.265、180° 约 25.133；带 2×2 内孔的 4×4 板厚 2 体积 24.000，改为双孔体积 28.000，清空内孔体积 32.000；带内孔旋转体体积约 37.699；长方体上拉伸切除体积 20.000、求交体积 4.000；外轮廓外的内孔、非法轮廓、平面外旋转轴被拒绝且可恢复；编辑高度/角度/内孔重放体积正确。 |
| FR-GEO-15 | P0 | 支持草图约束求解：`SketchConstraint` 支持 `parallel` / `perpendicular`（两不同 0-based 边）、`tangent`（两相邻边在公共顶点处 G1 相切连续，即共线同向）、`length`（一条边目标长度，正数）、`distance`（两不同顶点目标距离，正数）与 `angle`（两不同边有向夹角，`angle_deg ∈ [-360, 360]`）；约束作用于规范化后的外轮廓（去重闭合点后），最多 32 条。采用确定性的最小范数 Gauss-Newton 迭代（阻尼正则化、数值雅可比、步长限幅）调整轮廓点，收敛后重新规范化校验非退化与正面积；越界索引、非相邻 tangent、重复边、非正尺寸、冲突/过约束或收敛失败返回明确错误。 | 4 点近似矩形轮廓经垂直/平行/长度/距离约束求解后拉伸体积 24.000；5 点带折线接缝轮廓经 tangent 约束求解后拉伸体积 32.000；冲突约束被拒绝且文档不变；非法索引/非相邻 tangent 可恢复。 |
| FR-GEO-16 | P0 | 支持草图驱动放样 `Feature::Loft` 与沿路径扫掠 `Feature::PathSweep`：`loft` 在原点平面法向的多个平行偏移平面上接收 2–32 个截面（`offset` 严格递增、各截面外轮廓正点数与绕向一致、最高 16 个内孔且孔数/每孔点数在所有截面一致），经 dogs `BRepOffsetAPI_ThruSections` 构建外放样实体并逐个对内孔放样体布尔差集；`path_sweep` 接收 2–64 点开放平面折线路径与闭合截面轮廓（`[a, b]` 相对路径站点：`a` 沿初始切线在平面内的左法向，`b` 沿平面法向，站点切线折中平均），在折线站点生成截面导线并经 `ThruSections` 扫掠并按内孔差集。两者支持 `ruled` 直纹/平滑选项、`operation`（`fuse` / `cut` / `common`，首特征仅 `fuse`）、可选外轮廓约束、`feature_edit`（平面/截面/路径/轮廓/内孔/约束/操作/`ruled`）与工程持久化。 | 2×2 到 4×4 截面偏移 0→2 放样体积约 18.667，偏移改 4 后约 37.333；4×4 截面带 2×2 内孔放样偏移 2 体积 24.000；路径 (0,0)→(4,0) 的 1×1 截面扫掠体积 4.000，改为 (0,0)→(6,0) 后体积 6.000；折线路径扫掠通过验证；非法截面顺序被拒绝并可恢复。 |

### 5.4 几何验证（FR-VER）

| 编号 | 优先级 | 需求描述 | 验收要点 |
| --- | --- | --- | --- |
| FR-VER-01 | P0 | 每次几何构建生成 `VerificationReport`，包含五项检查：`topology`（面数>0 且顶点数>0）、`boundary`（`BRepCheck_Analyzer` 通过）、`mesh`（三角形数>0）、`volume`（有限且>0）、`surface_area`（有限且>0）。 | 正常模型五项全部 PASS。 |
| FR-VER-02 | P0 | 所有进入视口/提交文档的路径（Agent 工具、UI 参数面板、工程加载、撤销重做）都必须先通过验证，否则拒绝并返回失败项摘要。 | 构造失败场景不会污染当前模型。 |

### 5.5 参数化特征历史与编辑（FR-HIS）

| 编号 | 优先级 | 需求描述 | 验收要点 |
| --- | --- | --- | --- |
| FR-HIS-01 | P0 | 文档以有序特征列表表示，支持 `primitive`（仅允许作为首特征）、`wedge`（仅允许作为首特征）、`extrude` / `revolve` / `loft` / `path_sweep`（可作为首特征或后续按 `fuse` / `cut` / `common` 组合的特征；拉伸/旋转/路径扫掠外轮廓支持可选约束）、`boolean`、`transform`、`fillet`、`chamfer`、`shell`、`pattern`、`mirror`、`sweep`、`import`（仅允许作为首特征，记录相对沙箱路径与格式用于重放）。每个特征拥有稳定 `FeatureId`（`F-nnn`）与可选名称；历史查询返回每条特征的编号、ID、名称、类型、标签、可编辑标志以及完整特征详情 `detail`。 | `document_history` 返回正确编号、ID、名称、类型、标签、可编辑标志与详情；新特征自动分配递增 ID。 |
| FR-HIS-02 | P0 | 重放从首特征构建基形状，顺序执行后续特征；任一步失败则整个重放原子失败，错误信息包含 `feature {index} ({label}): {reason}`。 | 失败不改变文档现有特征与形状。 |
| FR-HIS-03 | P0 | `feature_edit` 支持按 1-based 索引、`id` 或 `name` 定位目标特征，修改指定参数；primitive / wedge 仅接受尺寸字段；extrude 接受 `plane` / `profile` / `holes` / `constraints` / `operation` / `height`，revolve 接受 `plane` / `profile` / `holes` / `constraints` / `operation` / `axis` / `angle_deg`，loft 接受 `plane` / `sections` / `operation` / `ruled`，path_sweep 接受 `plane` / `profile` / `holes` / `constraints` / `path` / `operation` / `ruled`；布尔、变换、圆角、倒角、抽壳、阵列、镜像、扫掠接受各自参数；仅传 `name` 时重命名特征；导入特征不可编辑。修改后验证参数并重放整个特征链。 | 编辑较早特征会联动更新所有下游结果；按 `F-002` 或自定义名称可编辑/重命名目标。 |
| FR-HIS-04 | P0 | 编辑失败（越界、无字段、参数非法、重放/布尔失败等）时文档保持原状态，错误定位到具体特征。 | 失败编辑后历史与视口均不变。 |
| FR-HIS-05 | P1 | 编辑已导入的文档（首特征为 `import`）时使用缓存的导入基形状，无需重新解析源文件即可重放下游特征。 | 导入模型后编辑布尔/变换特征成功。 |
| FR-HIS-06 | P0 | 首特征为原语或导入以外的特征、后续出现原语或导入特征、变换为单位变换、导入文件缺失或路径逃逸均返回明确错误。 | 错误可被模型理解并修正。 |
| FR-HIS-07 | P0 | 提供 Tauri 命令 `edit_document_feature(index, edit)` 供前端直接编辑特征：复用 `CadDocument::edit_feature` 重放并执行五项几何验证，验证通过后推送视口并提交活动标签文档（进入该标签撤销栈、清空重做栈），返回 `{ edited_feature, shape, volume, surface_area, verification, history, workspace }`；任何失败返回错误且文档、视口、撤销栈不变。 | 命令成功时视口与历史联动更新且可撤销；失败时状态不变并返回特征定位错误或验证失败摘要。 |
| FR-HIS-08 | P0 | 文档级命名参数（`ParameterDef { name, expression }`，最多 64 个）：名称须以字母或下划线开头、仅含字母/数字/下划线、长度 ≤32 且不得为保留标识符；表达式解析支持数值、`+ - * / ^`、括号、常量 `pi`、函数 `sqrt` / `abs` / `sin` / `cos` / `tan` / `floor` / `ceil` / `round` / `min` / `max` / `pow` 与参数引用；按依赖拓扑求值，使用三色 DFS 检测循环并返回 `parameter cycle detected: a -> b -> a` 等路径，未知参数引用与非法表达式返回明确错误；参数修改失败时文档保持原状态。 | 定义 `p1 = 4 / 2`、`width = p1 * 3` 后取值范围正确；循环、未知引用与非法表达式被拒绝且不污染已有参数。 |
| FR-HIS-09 | P0 | 特征参数绑定（`ParameterBinding { feature, parameter, expression }`，最多 128 个）：支持 12 个标量参数（`width` / `depth` / `height` / `radius` / `top_radius` / `major_radius` / `minor_radius` / `hole_radius` / `distance` / `thickness` / `ltx` / `angle_deg`）、6 个向量分量（`translate_x` / `translate_y` / `translate_z` / `rotate_x` / `rotate_y` / `rotate_z`，作用于 boolean / transform / pattern / sweep）、2 个整数参数（`count` / `steps`，表达式须求值为整数）、旋转轴选择器（`axis`，1 = x、2 = y、3 = z）以及草图约束尺寸绑定（`constraint_<1-based index>_value`，作用于 extrude / revolve / path_sweep 的 length / distance / angle 约束）绑定到表达式；重放前按当前参数值求值并应用到特征副本（向量分量保留其余分量字面量，约束绑定克隆约束列表后替换目标尺寸），再重放整条特征链并执行五项验证；参数或绑定变化原子重建几何；已绑定参数禁止被 `feature_edit` 直接修改（向量分量绑定同时保护对应 `translate` / `rotate_deg` 编辑，约束绑定保护对应特征的 `constraints` 整体编辑）并提示改参数或先解绑；解除绑定将当前求值结果冻结为特征字面量。 | 修改上游参数后绑定尺寸、平移/旋转分量、阵列数量/扫掠步数与旋转轴随动重放；约束长度绑定修改参数后驱动约束求解重放；直接编辑已绑定字段被拒绝；整数绑定拒绝小数并提示使用 `floor` / `round`，非法轴选择器与平面外轴回滚；解绑后字面量保留原值；几何失败时参数与绑定回滚。 |
| FR-HIS-10 | P0 | 提供 Agent 工具 `parameter_set`（新增/更新参数并原子重放）、`parameter_list`（列出参数、表达式、求值结果与绑定；Ask/Inspect 只读模式允许）、`parameter_delete`（删除未被其他参数或绑定引用的参数）、`feature_bind`（按索引/ID/名称绑定特征标量、向量分量、整数、旋转轴或 `constraint_<index>_value` 约束尺寸）与 `feature_unbind`（解绑并冻结数值）。 | 工具输出包含 `parameter` / `expression` / `value` / `binding_value` / `deleted_parameter` 等字段与重建指标；违规删除、无效绑定和未知参数引用返回明确错误。 |
| FR-HIS-11 | P0 | 提供 Tauri 命令 `set_document_parameter` / `remove_document_parameter` / `bind_document_feature_parameter` / `unbind_document_feature_parameter`：复用文档参数 API，经五项几何验证后推送视口并提交活动标签（进入撤销栈），返回 `{ shape, volume, surface_area, verification, history, workspace }`；前端“参数”Dock 提供文档参数列表、新增/编辑/删除、特征绑定列表与解绑，FeatureEditor 为当前特征可绑定参数（标量、向量分量、整数、旋转轴与草图约束尺寸）提供表达式输入与绑定/解绑操作，并支持编辑草图约束、路径点、放样截面与 `ruled`。 | 面板操作即时刷新参数与绑定并重放视口；失败显示错误且模型与历史不变。 |

### 5.6 文档历史撤销与重做（FR-UNDO）

| 编号 | 优先级 | 需求描述 | 验收要点 |
| --- | --- | --- | --- |
| FR-UNDO-01 | P0 | 每次提交新文档时将活动标签的旧文档压入该标签撤销栈（最大深度 64），清空该标签重做栈；不同标签的撤销/重做栈互相隔离。 | 连续操作后可逐步撤销，切换标签后各标签栈保持独立。 |
| FR-UNDO-02 | P0 | 撤销/重做对活动标签执行一次历史移动后重建并验证形状并推送到视口；若失败则回滚历史移动并返回错误。 | 视口与活动标签撤销栈保持一致。 |
| FR-UNDO-03 | P0 | 无可用撤销/重做时分别返回 `nothing to undo` / `nothing to redo`；空文档时 `document_history` 报告无特征；工作区状态为每个标签报告 `can_undo` / `can_redo`。 | 界面按钮禁用状态与错误提示正确。 |

### 5.7 文件导入与导出（FR-IO）

| 编号 | 优先级 | 需求描述 | 验收要点 |
| --- | --- | --- | --- |
| FR-IO-01 | P0 | 支持从沙箱目录导入 STEP（`.step` / `.stp`）与 BREP（`.brep`）文件；多形状 STEP 自动组合为复合形状；统计并校验拓扑非空。 | 导入成功后在视口显示并生成 `import` 首特征。 |
| FR-IO-02 | P0 | 导入路径只允许指向沙箱根目录内部：相对路径禁止 `..`/根/驱动器前缀，绝对路径必须规范化后仍位于沙箱内且为普通文件。 | 越界路径被拒绝。 |
| FR-IO-03 | P0 | 支持导出 STEP、STL、OBJ、BREP 到 `sandbox/exports`；文件名禁止非法字符、路径分隔符、Windows 保留设备名与末尾点/空格；缺失扩展名自动补齐。 | 导出文件存在且字节数大于 0。 |
| FR-IO-04 | P0 | Agent 发起的 `file_import` / `file_export` 属于高危工具，需用户审批（可配置关闭审批）。 | 未审批前工具处于 `pending` 状态，不能执行。 |
| FR-IO-05 | P1 | 导入特征保存相对沙箱路径（统一 `/` 分隔）与格式，供工程文件重放使用。 | 保存并重新加载导入工程可重建形状。 |

### 5.8 参数化工程持久化（FR-PRJ）

| 编号 | 优先级 | 需求描述 | 验收要点 |
| --- | --- | --- | --- |
| FR-PRJ-01 | P0 | 工程文件为 JSON，字段：`format = "3dexplorer-cad-project"`、`version = 5`（新增草图 `extrude` / `revolve` / `loft` / `path_sweep` 特征及其可选 `holes`、`constraints`、`sections`、`path`、`ruled` 与 `operation` 字段，同时包含稳定特征 ID/名称、命名参数 `parameters` 与特征绑定 `bindings`）、`deflection`、`features`、`feature_ids`、`feature_names`、`next_feature_id`；加载兼容 `version = 1 / 2 / 3 / 4 / 5` 工程并在重新保存时升级为 v5（缺失 ID/名称时自动补齐）；文件名以 `.3dxproj` 结尾，名称规则同导出文件名（禁止路径分隔符、非法字符、保留设备名）。 | 保存后 `projects` 列出该文件且字节数大于 0；v1/v2/v3/v4 工程可加载重放并升级保存为 v5；v5 工程保存草图特征、约束、放样/路径扫掠特征、参数定义与绑定。 |
| FR-PRJ-02 | P0 | 加载工程校验格式与版本（`1 <= version <= 5`），解析特征、约束、参数与绑定并使用沙箱根作为导入根目录重放（导入特征使用相对路径），通过验证后呈现并提交到活动标签文档（可撤销），活动标签标题更新为工程文件名（不含扩展名）；加载后修改参数仍可触发绑定特征与约束重算。 | 跨会话加载后特征历史、约束、参数、绑定、几何指标与保存前一致，加载后可继续调参重放。 |
| FR-PRJ-03 | P0 | 工程加载路径必须解析到 `projects` 目录内部；支持裸文件名、`projects/xxx.3dxproj` 相对路径及无扩展名自动补全。 | 指向其他目录或 `..` 的路径被拒绝。 |
| FR-PRJ-04 | P0 | Agent 工具 `project_save` / `project_load` 需用户审批；前端 Workspace 面板提供“Save current”与“Load”直接操作（用户显式触发，不走 Agent 审批）。 | Agent 路径弹出审批卡片；UI 按钮直接保存/加载。 |
| FR-PRJ-05 | P1 | 保存无活动文档时返回 `no active CAD document to save`；加载失败不得改变当前文档。 | 错误后原文档保持。 |

### 5.9 沙箱工作区与审批（FR-SBX）

| 编号 | 优先级 | 需求描述 | 验收要点 |
| --- | --- | --- | --- |
| FR-SBX-01 | P0 | 沙箱根目录为应用数据目录下的 `sandbox`，自动创建 `exports`、`imports`、`projects` 三个子目录。 | 首次启动后目录存在。 |
| FR-SBX-02 | P0 | 文件列表返回根目录与三个子目录内文件（名称、相对路径、大小、修改时间），按名称不区分大小写排序。 | Workspace 面板正确展示分类列表。 |
| FR-SBX-03 | P0 | 删除文件仅允许三个已知子目录内的普通文件，拒绝符号链接与路径逃逸，删除前需用户确认。 | 越界与符号链接被拒绝。 |
| FR-SBX-04 | P0 | 原生文件选择对话框仅接受 `.step` / `.stp` / `.brep`，选中后复制到 `imports` 并在重名时自动追加 `-1`、`-2` 等序号。 | 导入文件出现在 Imports 列表。 |
| FR-SBX-05 | P0 | 支持在资源管理器中打开三个沙箱子目录。 | 点击 “Open folder” 打开对应目录。 |
| FR-SBX-06 | P0 | 审批协议：高危工具执行前在时间线生成审批卡片（Approve / Reject），Agent 线程阻塞等待；审批超时（300 秒）或通道关闭自动拒绝；拒绝原因回填给模型。 | 拒绝后工具不执行，模型收到 `tool call denied` 错误。 |
| FR-SBX-07 | P1 | 提供方设置中的 `confirm_risky_tools` 可关闭审批确认，但风险分类仍展示在工具元数据中。 | 关闭开关后高危工具直接执行。 |
| FR-SBX-08 | P1 | Workspace 工程浏览器增量刷新：面板每隔 4 秒（页面可见时）、窗口重新聚焦时以及 Agent 回合结束后拉取沙箱列表，与本地缓存按根目录、文件路径、大小与修改时间逐项比对，仅在存在差异时更新视图；删除沙箱文件使用共享应用内确认栏 `InlineConfirmBar` + `useInlineConfirm`（显示 `sandbox.confirmDelete` 文案与共享 `confirm.cancel` / `confirm.delete` 按钮，`Escape`、取消、`busy` 或目标文件从列表消失时关闭确认栏），不调用 `window.confirm`。 | 外部新增/删除/修改工程或导入导出文件后，列表自动出现变化且无变化时不触发无意义重渲染。 |
| FR-SBX-09 | P0 | 会话与检查点 SQLite 持久化：使用内嵌 SQLite（`sandbox/sessions/sessions.db`，WAL 模式，schema v2）持久化会话快照与元数据（`sessions`）、消息（`messages`，`role` + 规范 JSON）、时间线（`timeline_entries`）、多标签工作区（`workspaces`）、检查点文档（`checkpoints`，按 `scope` 隔离活动与归档）、检查点元数据关联索引（`checkpoint_index`：`session_id`/`checkpoint_id`/`turn`/`label`/`timeline_len`/`history_len`，外键级联删除）、全文搜索索引（`sessions_fts`，FTS5 trigram 分词，索引标题、消息文本与时间线标题/正文）与元数据（`meta`：`schema_version`、`active_session_id`）；会话快照沿用 `3dexplorer-harness-session` v1 JSON 编解码；每次写入会话行时同步刷新检查点索引与全文索引，删除会话时同步清理全文索引并级联删除检查点索引；首次打开自动导入旧版 `session.json`、`workspace.json`、`checkpoints/CP-*.json`、`archive/<id>/` 与 `<id>.json` 并清理已迁移旧文件；已存在的 v1 数据库自动在事务中升级到 v2 并重建两张索引；`search_sessions` 对 ≥3 字符查询使用 FTS5 MATCH（短语转义、bm25 排序），短查询回退 LIKE（转义通配符）并返回命中片段；`list_session_checkpoints` 按会话返回索引后的检查点元数据；`backup_database` 通过 `VACUUM INTO` 生成一致性快照并执行 `PRAGMA integrity_check` 与会话/归档/检查点计数校验（校验失败删除半成品）；启动时恢复会话、工作区与检查点，恢复后调用 `normalize` 清理 `busy` 并把悬挂的待确认计划标记为错误提示重新提交。 | 重启后时间线、模式、检查点列表与消息上下文恢复，可回退到重启前检查点；旧版数据目录升级后自动出现在 SQLite 中且旧文件被清理；旧版 v1 数据库升级后 `checkpoint_index` 与 `sessions_fts` 自动填充且 `schema_version = 2`；`search_sessions` 能命中活动与归档会话的中英文标题/消息内容，短查询不报错，删除会话后不再命中；在线备份生成的 `.db` 文件可独立打开且完整性检查为 ok。 |
| FR-SBX-10 | P0 | Schema 驱动插件引擎：`harness-plugin` 读取 `sandbox/plugins/*.json`（manifest `format = "3dexplorer-tool-plugin"` 或 MCP server `format = "3dexplorer-mcp-server"`），按 manifest 的 `name` / `description` / `parameters` / `risk` / `handler` 注册工具；支持 `auto` / `confirm` 风险策略、`echo` / `sum` 处理器、重名工具拒绝与 MCP `tools/list` 到 manifest 的转换；MCP server 配置声明 `name` / `command`（支持 `{exe}`）/ `args` / `env` / `cwd` / `risk`（默认 `confirm`）/ `timeout_ms`，启动子进程完成 JSON-RPC 2.0 `initialize` + `notifications/initialized` 握手，调用 `tools/list`（含 `nextCursor` 分页）将远端工具以 `mcp_<server>_<tool>` 注册并绑定 `tools/call`，把 `content` 文本/`isError` 映射到统一工具结果信封，`shutdown_mcp_servers` 与 `Drop` 负责关闭 stdin、等待并终止子进程；插件工具无需改动 Agent 主循环即可出现在工具目录与评测中。 | 放入合法 manifest 后工具被发现并调用；MCP server 配置启动并桥接工具；非法风险/格式/重名/启动失败/超时返回明确错误；关闭后调用返回连接已关闭；审批拒绝时请求不会到达 MCP 服务器。 |

### 5.10 3D 视口渲染（FR-VIZ）

| 编号 | 优先级 | 需求描述 | 验收要点 |
| --- | --- | --- | --- |
| FR-VIZ-01 | P0 | 通过原生 winit 子窗口嵌入到 WebView2 透明区域下方；前端根据舞台区域位置、尺寸、可见性与 `devicePixelRatio` 同步子窗口矩形。 | 窗口缩放/滚动后视口区域保持对齐且不遮挡界面。 |
| FR-VIZ-02 | P0 | 使用 rustcoin3d 渲染：CAD 形状转为 PBR 材质网格场景，随包围盒自动取景相机；支持环绕/缩放/平移等引擎内建交互。 | 旋转缩放流畅，CAD 模型完整可见。 |
| FR-VIZ-03 | P0 | 支持 6 种显示模式：`shaded_with_edges`、`shaded`、`wireframe`、`hidden_line`、`flat`、`flat_with_edge`。 | 切换后渲染样式与状态栏显示一致。 |
| FR-VIZ-04 | P0 | 支持 3 个示例场景：`pbr_showcase`（PBR 球体网格）、`rotating_cube`（动画旋转立方体）、`hello_scene`；默认加载 `pbr_showcase`。 | 场景切换正常，旋转立方体持续重绘。 |
| FR-VIZ-05 | P0 | 支持相机复位：CAD 模式按当前模型包围盒重新取景，示例场景恢复预设机位。 | Reset view 按钮生效。 |
| FR-VIZ-06 | P1 | 支持点击拾取：记录选中节点及世界坐标到状态栏 Selection。 | 点击模型后 Selection 文本更新。 |
| FR-VIZ-07 | P0 | 视口状态（运行中、帧数、分辨率、可见三角形数、GPU 适配器、场景、显示模式、拾取、CAD 属性、错误）可经 Tauri 命令查询。 | 状态栏与 Inspector/Runtime 面板显示一致。 |
| FR-VIZ-08 | P0 | 标准视图预设：通过 `viewport_set_standard_view` 切换 `top` / `bottom` / `front` / `back` / `left` / `right` / `iso` 相机视角。 | 每种预设切换后视图朝向正确，非法预设返回明确错误。 |
| FR-VIZ-09 | P0 | 视口截图 `viewport_capture`：按宽高（64–2048，默认 480×360）将当前视口离屏渲染为 PNG 保存到 `sandbox/captures/capture-nnn.png`，返回 `capture_path` 指标与 base64 data URL，作为多模态图片内容注入下一轮模型上下文（`ChatMessage::UserImage`）。 | 截图文件存在且字节数大于 0；下一轮模型请求包含图片内容；无活动模型时可恢复。 |

### 5.11 前端工作台（FR-UI）

| 编号 | 优先级 | 需求描述 | 验收要点 |
| --- | --- | --- | --- |
| FR-UI-01 | P0 | 界面布局：自定义无边框标题栏（品牌、副标题、最小化/最大化/关闭窗口按钮）、左侧导航栏（New session、快捷提示、原始体、示例场景，以及底部 Provider 与 Settings 入口、内核/渲染芯片和运行状态）、Agent 对话区（头部显示会话标题与轮次）、右侧视口区（文档标签栏、工具栏、舞台、底部 Dock）、底部状态栏；整体视觉参照 DeepSeek Harness（中性蓝黑表面、`#5686fe` 强调色、圆角与 superellipse、胶囊控件、5px 滚动条）。 | 整体布局完整可用，拖拽区不与交互控件冲突。 |
| FR-UI-02 | P0 | 左侧导航提供 New session、折叠/展开侧栏按钮、9 个快捷提示、6 个内核原始体入口、3 个 rustcoin3d 场景入口，以及工具数/规划器/沙箱/渲染器运行状态；侧栏可收缩隐藏并再次展开，折叠状态写入 `localStorage`（`3dexplorer.rail.collapsed.v1`）在刷新/重启后保持。 | 点击入口触发对应提示；点击 Hide sidebar 后侧栏隐藏且视口区扩展占满空出宽度，Agent 头部显示 Show sidebar 按钮可恢复侧栏，折叠/展开状态跨刷新保持。 |
| FR-UI-03 | P0 | Agent 面板以「回合 + 左侧轨道」的扁平日志流渲染会话：每回合以检查点分隔线（含 `CP-nn` 与回退入口）与用户提示开头，其后的执行计划、推理、工具调用与助手回复挂在同一条轨道上，条目不使用卡片边框或嵌套容器；已完成的计划与推理默认折叠为单行摘要；工具调用默认折叠为一行摘要（工具名、状态、验证结果 `verified n/m` 或 `verify failed n/m`、耗时）并附一行结果摘要，展开后以无框分节显示失败检查、指标、恢复提示、相关文档、参数与输出代码块（代码块是流内唯一带表面的元素）；待审批工具调用保持展开并显示行内审批行（Approval required、风险、Approve/Reject），同时在输入框上方固定显示审批栏（工具名、参数、Approve/Reject）并将回合状态芯片切换为 Awaiting approval；条目在溢出滚动时不得被压缩折叠。 | 各条目状态与数据正确；导入 STEP 等高风险工具暂停时，工具行内审批行与输入框上方审批栏均可见可点击，批准/拒绝即时生效。 |
| FR-UI-04 | P0 | 视口工具栏：Undo / Redo（随历史可用性禁用）、显示模式下拉、Reset view。 | 按钮行为与状态同步。 |
| FR-UI-05 | P0 | 底部 Dock 五个标签页：Inspector（场景/模型树含特征列表、B-Rep 属性）、Parameters（文档参数列表与表达式编辑、特征绑定列表与解绑、特征树与特征编辑表单及特征参数绑定/解绑、原始体选择与参数表单）、Workspace（Imports / Exports / Projects 管理、导入文件选择、保存当前工程、加载工程、应用内确认删除、打开目录、增量刷新）、Evaluation（离线基准运行、汇总指标、场景结果列表与报告保存）、Runtime and tools（运行时属性、GPU 状态、内置工具注册表：40 个内置工具加插件工具）。 | 各标签页信息准确、操作生效。 |
| FR-UI-06 | P0 | 通过 `harness-event` 事件订阅 Agent 快照；每 300 ms 轮询视口状态（含 `workspace` 标签页信息与活动标签历史）；错误信息集中显示在 Agent 区域或内联提示。 | 状态更新及时，错误可见。 |
| FR-UI-07 | P0 | Parameters 面板左侧提供可视化特征树：显示特征编号、标签、类型与 editable / locked 状态；点击特征选中编辑，点击内核原始体芯片清除选择并替换为新原始体文档。右侧选中特征后按类型渲染编辑表单：primitive 显示对应原始体尺寸字段；boolean 提供 operation 与 operand 类型下拉、操作数尺寸及平移/旋转向量；transform 提供平移/旋转向量；fillet 提供圆角半径与逗号/空格分隔的 0-based 边索引输入；extrude / revolve / path_sweep 提供草图平面、组合方式、轮廓/内孔/路径点与约束 JSON；loft 提供平面、组合方式、`ruled` 与截面 JSON；import 显示只读提示且不提供应用按钮。表单提供 Apply edit 与 Reset；应用成功显示 VERIFICATION PASS 徽章、五项检查、重放后形状标签、体积、面积与特征数；应用失败显示 EDIT FAILED 或 VERIFICATION FAIL 徽章与具体错误且不改变文档。 | 编辑 primitive/boolean/fillet/草图约束/放样/路径扫掠特征联动重放下游并显示验证通过；非法输入显示失败且状态不变；Undo/Redo 可撤回/恢复 UI 编辑。 |
| FR-UI-08 | P0 | 视口区顶部提供文档标签栏：展示每个标签标题、是否有模型与特征数指示，活动标签高亮；支持新建标签（+）、点击切换标签与关闭非唯一标签（x）；标签操作在 Agent 运行中禁用；切换标签后同步活动文档、视口模型与 Undo/Redo 可用性，新建空标签清除视口 CAD 显示并恢复示例场景。 | 新建/切换/关闭标签行为正确，至少保留一个标签，标签间特征历史互不串扰。 |
| FR-UI-09 | P0 | 提供设置弹窗（由左侧导航栏底部 Settings 入口打开）：支持界面语言切换（English / 简体中文，覆盖标题栏、导航栏、Agent 面板、视口工具栏、文档标签栏、Dock 五个标签页、状态栏与设置弹窗等全部静态 UI 文案，并提供数据标签如原始体/字段/场景/显示模式及后端计划步骤与工具描述的多语言映射）、主题（Dark / Midnight / Light）、强调色（主题默认与 7 个预设色、自定义取色与十六进制输入）、字号（11–16 px 滑块与 S/M/L/XL 预设）与字体族（System UI / Segoe UI / Inter / Monospace）；修改即时全局预览（含语言切换即时重绘并同步 `document.documentElement.lang`），实时预览卡显示气泡、徽章、按钮与芯片；Cancel 或 Escape 恢复打开前设置，Reset to defaults 恢复默认，Save settings 将语言与外观写入 `localStorage`（`3dexplorer.appearance.v1`）并在启动时于首帧渲染前恢复；所有 CSS 字号随 `--font-scale` 缩放，强调色及配色由 CSS 变量与主题令牌统一驱动；任一模态弹窗（设置、提供方设置）打开时隐藏原生 wgpu 子视口，关闭后恢复显示，避免子窗口遮挡弹窗。 | 在设置中切换 English / 简体中文后全界面即时切换语言且取消可还原；切换后刷新/重启保持所选语言；三种主题、自定义强调色、字号与字体族即时生效；取消可完整还原；保存后刷新/重启保持；弹窗布局无溢出且不被视口遮挡。 |
| FR-UI-10 | P0 | Agent 工作模式与计划确认 UI：Agent 面板提供 Ask / Plan / Build / Inspect 模式选择器（默认 Build），Plan 模式执行写工具前显示待确认计划与 Confirm / Reject 操作；确认后继续执行，拒绝后保留只读状态。 | 模式切换即时生效并写入快照；Plan 模式确认前不修改文档；Ask / Inspect 模式写工具被拒绝并返回模式提示。 |
| FR-UI-11 | P0 | 检查点与回退 UI：每回合头部展示检查点 `CP-nn` 分隔线与回退操作，提交器提示当前活动检查点；统一工具结果信封驱动工具行摘要展示验证结果与指标，展开后显示失败检查、恢复提示与相关文档。 | 点击回退后时间线、对话与活动文档恢复到所选检查点并同步视口；工具行摘要与展开内容展示信封指标与验证状态。 |

### 5.12 本地确定性回退（FR-LOC）

| 编号 | 优先级 | 需求描述 | 验收要点 |
| --- | --- | --- | --- |
| FR-LOC-01 | P1（demo/评测设施，非用户离线功能） | Local/Recovery Provider 是确定性英文规划与 harness-eval 回归/故障恢复测试基座，不访问网络，通过关键词解析将英文提示映射为工具调用：创建原始体、布尔运算（含 `offset` / `rotate` 定位）、变换、圆角（如 `Fillet edge 0 radius 0.2`）、导入、导出、特征编辑（含圆角半径/边列表）、保存/加载工程、显示模式、相机复位、示例场景、历史、撤销、重做；无法识别时输出能力说明。它**不是面向终端用户的离线中文 NL CAD**，生产中文 Agentic 使用依赖在线 LLM（见 §1.1）。 | 确定性英文指令产生正确工具调用；评测/演示可无头复现。 |
| FR-LOC-02 | P1 | 工具结果返回后本地提供方以摘要文本结束回合；存在错误输出时以 `I could not complete the request.` 加错误原因回复。 | 确定性/评测回合有明确结果反馈。 |

### 5.13 自动化评测与回归基准（FR-EVL）

| 编号 | 优先级 | 需求描述 | 验收要点 |
| --- | --- | --- | --- |
| FR-EVL-01 | P0 | `harness-eval` 提供与桌面 `ViewportTools` 对齐的无头 `HeadlessExecutor`（实现 `ToolExecutor`）：独立临时沙箱、活动文档与 64 步撤销/重做栈、几何验证门禁、导入导出、工程保存加载、显示模式/相机/示例场景与审批策略（全部批准/全部拒绝）。 | 场景在不启动 Tauri/GPU 的情况下完整执行工具链。 |
| FR-EVL-02 | P0 | 支持确定性故障注入：`FaultSpec` 按目标操作（Build / Boolean / Transform / Fillet / EditFeature / SaveProject / LoadProject）及剩余次数，在下次匹配操作返回 `injected fault: ...`，并统计注入次数。 | 注入故障仅在目标操作触发且只触发指定次数。 |
| FR-EVL-03 | P0 | 支持确定性自纠正提供方 `RecoveryProvider`：首次调用发出预设工具调用，若工具结果为 `error:` 则携带修正参数重试一次，否则结束；覆盖参数校验失败、内核瞬时故障（含圆角故障）、布尔空结果回滚与失败圆角编辑回滚。 | 恢复场景工具失败数 ≥ 1、最终几何通过验证且零额外迭代。 |
| FR-EVL-04 | P0 | 内置 100 个基准场景：原 18 个基础场景（原始体、布尔、圆角、编辑重放与回滚、工程迁移、导入导出、变换、撤销重做、故障恢复）+ 35 个 R3/R4 场景（倒角/抽壳/楔形/阵列/镜像/扫掠及其编辑重放与参数恢复、按 FeatureId/名称编辑、测量/拓扑/剖切查询及恢复、标准视图与视口截图及恢复、外部 STEP 导入后标准视图切换/截图与缺失路径恢复、显示模式切换、插件工具二次调用与参数恢复）+ 5 个会话存储场景（`session_archive.rs`：归档/列表/恢复/删除往返、检查点清理失败回滚、旧版归档兼容/非法 id 拒绝/清空归档、FTS 搜索/检查点元数据索引/在线备份与删除索引清理、备份列表校验与恢复/安全回滚/删除生命周期）+ 3 个外部 MCP stdio 场景（`mcp_scenarios.rs`：握手/工具发现与调用/确认审批/关闭清理、拒绝后不执行、非法参数错误恢复）+ 8 个参数化表达式场景（`parameter_scenarios.rs`：表达式驱动特征绑定与动态重放、参数循环/绑定编辑/引用删除守卫、绑定错误恢复、v5 工程保存加载后参数重算、transform 向量分量绑定与向量编辑守卫、pattern `count` 整数绑定与小数拒绝、revolve `axis` 选择器绑定与非法/平面外轴回滚、sweep `steps` 整数绑定 `floor()` 错误恢复）+ 17 个草图场景（`sketch_scenarios.rs`：`extrude` 首特征与编辑重放、`extrude` 融合活动模型、`revolve` 首特征与角度编辑重放、退化轮廓与平面外旋转轴错误恢复、含 `revolve` 的 v5 工程保存重载、`extrude` 高度与 `revolve` `angle_deg` 参数绑定重放、带内孔拉伸/旋转、内孔编辑替换与清空、拉伸切除与求交、外轮廓外内孔错误恢复）+ 14 个高级草图场景（`advanced_sketch_scenarios.rs`：约束求解与编辑重放、相切约束、约束参数绑定/编辑守卫/解绑、非相邻相切恢复、放样/编辑/带孔放样/非法截面顺序恢复、路径扫掠/折线路径编辑/约束参数绑定、约束与放样工程往返）。每个场景校验最终验证状态、体积容差、特征数、工具调用上限、工具失败数/拒绝数、错误文本、信封指标或沙箱文件状态。 | 全部 100 个场景确定性通过（passed=100/100，无头、不依赖网络/GPU）。指标口径：`verification_pass_rate = verified / total`，当前报告 0.930 = 93/100，其中 7 个查询/插件/MCP/参数守卫等**无几何构建**场景为 N/A（报告汇总计为未通过），**产生几何的场景为 93/93 PASS**；`recovery_rate = 1.000` 度量的是**脚本化 RecoveryProvider 的“注入失败 → 修正重试”恢复机制**，不代表真实 LLM 的自主恢复率。端到端设计意图验收（北极星多步中文任务）与 100 个确定性工具链回归分开统计，见 §11.5。 |
| FR-EVL-05 | P0 | 生成 JSON 报告（`format = "3dexplorer-eval-report"`，`version = 1`），包含逐场景结果（passed、verification_passed、recovery、recovered、tool_calls、tool_failures、feature_count、final_shape、final_volume、error）与汇总指标（passed/failed、verification_pass_rate、recovery_rate、avg_tool_calls、total_tool_calls、total_tool_failures），不含时间戳等非确定字段。 | 重复运行报告逐字节可复现。 |
| FR-EVL-06 | P0 | 提供 CLI（`harness-eval --report PATH --baseline PATH --drift-report PATH --update-baseline PATH`）与基线对比：按汇总指标及逐场景状态/调用数/体积比较当前报告与基线，存在差异或场景失败时返回非零退出码；`--drift-report` 仅在指定 `--baseline` 时有效，输出 `format = "3dexplorer-eval-drift-report"`、`version = 1` 的结构化漂移报告（含 `matches`、`differences`、`metrics`、`scenarios`）；仓库保存 `benchmarks/baseline.json`。 | `--baseline benchmarks/baseline.json` 返回 0 且输出 `baseline: match`；漂移报告可写出且无差异时漂移列表为空。 |
| FR-EVL-07 | P1 | 桌面集成：Tauri 命令 `run_evaluation`（阻塞线程池执行评测，返回 `BenchmarkReport`）与 `save_eval_report`（将报告写入沙箱 `exports`，文件名规则同导出文件名并自动补 `.json`）；Evaluation 面板显示汇总卡片、逐场景状态/指标/错误，并支持保存报告。 | 面板运行评测显示 100/100 PASS，保存后提示 `Saved to exports/<name>.json`。 |

## 6. 非功能需求

### 6.1 安全性（NFR-SEC）

- **NFR-SEC-01 路径隔离**：导入、导出、工程加载/保存与沙箱文件删除全部限制在对应沙箱目录内；拒绝 `..`、绝对路径越界、符号链接与路径逃逸。
- **NFR-SEC-02 写入命名约束**：导出与工程文件名拒绝非法字符、路径分隔符、Windows 保留设备名（CON/PRN/AUX/NUL/COM1-9/LPT1-9）与末尾点/空格。
- **NFR-SEC-03 最小权限审批**：所有文件读写类 Agent 工具默认需要用户显式审批，审批超时自动拒绝；审批可配置关闭但默认开启。
- **NFR-SEC-04 凭据保护**：API Key 经 Tauri 命令回传前端时脱敏为 `****` 或 `...` 加末四位；配置以明文保存在应用配置目录，仅本机用户可读。
- **NFR-SEC-05 输入校验**：几何参数、变换数值、工具参数 JSON 与提供方配置均进行类型、范围与有限性校验。

### 6.2 可靠性与一致性（NFR-REL）

- **NFR-REL-01 原子回滚**：特征编辑、重放、工程加载、撤销/重做失败时不得部分修改文档、历史栈或视口。
- **NFR-REL-02 验证门禁**：验证未通过的几何不进入视口与文档历史。
- **NFR-REL-03 线程安全**：所有共享状态使用互斥锁保护；锁中毒返回明确错误；Agent 回合捕获 panic 并转为错误条目，随后恢复 `busy = false`。
- **NFR-REL-04 流式容错**：模型请求失败、流中断、SSE `error` 事件、HTTP 非 2xx 与非法 JSON 均转为可见错误；未完成的工具条目标记为失败；agent 线程异常退出时 `busy` 必然复位。
- **NFR-REL-05 审批健壮性**：审批等待超时、通道断开、重复/过期审批 ID 均安全处理（返回 `false` 或拒绝）。

### 6.3 性能（NFR-PERF）

- **NFR-PERF-01 响应性**：视口尺寸同步经 `requestAnimationFrame` 合并；参数面板输入防抖 180 ms；状态轮询间隔 300 ms。
- **NFR-PERF-02 渲染线程独立**：视口渲染在独立 winit/wgpu 线程运行，不与 Agent 推理或 Tauri 命令争用主线程。
- **NFR-PERF-03 内存边界**：撤销栈上限 64 步；工具调用迭代上限可配置（默认 8，最大 32）。
- **NFR-PERF-04 构建**：提供 `cargo build --release -p desktop` 发布构建；支持 `--parallel` 多线程编译。

### 6.4 可维护性（NFR-MAINT）

- **NFR-MAINT-01 模块边界**：按职责划分为 `harness-ai`、`harness-agent`、`harness-cad`、`harness-eval`、`harness-viz`、`apps/desktop` 与 `web`。
- **NFR-MAINT-02 文件规模**：单个 Rust 源文件不超过 800 行；超限时拆分为子模块（当前最大 Rust 文件 745 行，`crates/harness-eval/src/advanced_sketch_scenarios.rs`；参数化评测场景位于 `crates/harness-eval/src/parameter_scenarios.rs`，草图约束求解位于 `crates/harness-cad/src/sketch.rs`）。
- **NFR-MAINT-03 代码规范**：程序代码中不使用中文注释，不使用超出 ASCII 范围的字符串字面量；注释与标识符使用英文；用户可见中文由模型生成而非硬编码。
- **NFR-MAINT-04 可测试数据**：仓库提供 `data/occ` 下的真实 STEP 样本（`a3n00.stp`、`acs10.stp`、`ATU01038.step`、`bottom.step`、`motoc.step` 等）用于导入验证；`benchmarks/baseline.json` 保存最新回归基线。

### 6.5 兼容性与平台（NFR-COMPAT）

- **NFR-COMPAT-01**：平台相关能力集中抽象：`crates/harness-viz/src/platform.rs` 负责视口父窗口挂载，`apps/desktop/src/platform.rs` 负责主窗口 HWND 获取、`GetOpenFileNameW` 文件对话框与 `explorer` 打开目录；Windows 平台保持既有行为，非 Windows 编译路径返回明确的 unsupported 错误；`apps/desktop/Cargo.toml` 将 `windows` 与 `raw-window-handle` 依赖限定在 `cfg(target_os = "windows")`。
- **NFR-COMPAT-02**：前端目标 `es2021`，依赖 React 19、Tauri API 2、Vite 6、TypeScript 5.6。
- **NFR-COMPAT-03**：外部依赖通过本地路径引用 `../dogs` 与 `../rustcoin3d`，需与本仓库同级检出；第三方依赖使用 Cargo.lock 与 package-lock.json 锁定。

### 6.6 可用性（NFR-UX）

- **NFR-UX-01**：关键错误（参数非法、验证失败、路径越界、提供方失败、审批被拒）均以可读文本在时间线或内联错误区显示。
- **NFR-UX-02**：长时间操作（模型流式输出、工具执行、审批等待、保存/加载）具有状态徽章或加载文案。
- **NFR-UX-03**：状态栏持续显示渲染器运行状态、帧数、分辨率、三角形数量、GPU 适配器、拾取与显示模式。

## 7. 工具需求清单

当前注册 40 个内置 Agent 工具（规范名以 `_` 连接，界面显示为点分命名），另从 `sandbox/plugins/*.json` 动态加载插件工具（不计入内置数量）：

| 序号 | 规范名 | 显示名 | 风险 | 说明 |
| --- | --- | --- | --- | --- |
| 1 | `geometry_build_box` | `geometry.build_box` | auto | 创建长方体 |
| 2 | `geometry_build_cylinder` | `geometry.build_cylinder` | auto | 创建圆柱 |
| 3 | `geometry_build_sphere` | `geometry.build_sphere` | auto | 创建球 |
| 4 | `geometry_build_cone` | `geometry.build_cone` | auto | 创建圆锥/圆台 |
| 5 | `geometry_build_torus` | `geometry.build_torus` | auto | 创建圆环 |
| 6 | `geometry_build_plate_hole` | `geometry.build_plate_hole` | auto | 创建带通孔板 |
| 7 | `geometry_boolean` | `geometry.boolean` | auto | 布尔 cut / fuse / common |
| 8 | `geometry_transform` | `geometry.transform` | auto | 平移 / 旋转活动模型 |
| 9 | `viewport_set_display_mode` | `viewport.set_display_mode` | auto | 切换显示模式 |
| 10 | `viewport_reset_camera` | `viewport.reset_camera` | auto | 复位相机取景 |
| 11 | `viewport_load_example` | `viewport.load_example` | auto | 加载示例场景 |
| 12 | `file_export` | `file.export` | confirm | 导出到 `exports` |
| 13 | `file_import` | `file.import` | confirm | 从沙箱导入 STEP/BREP |
| 14 | `document_history` | `document.history` | auto | 查看特征历史与撤销/重做可用性 |
| 15 | `document_undo` | `document.undo` | auto | 撤销 |
| 16 | `document_redo` | `document.redo` | auto | 重做 |
| 17 | `feature_edit` | `feature.edit` | auto | 编辑特征并重放 |
| 18 | `project_save` | `project.save` | confirm | 保存 `.3dxproj` |
| 19 | `project_load` | `project.load` | confirm | 加载 `.3dxproj` 并重放 |
| 20 | `geometry_fillet` | `geometry.fillet` | auto | 对活动 B-Rep 模型指定 0-based 边列表应用恒定半径圆角（`radius` 必填正数，`edges` 可选默认 `[0]`） |
| 21 | `geometry_build_wedge` | `geometry.build_wedge` | auto | 创建直角楔形首特征（`dx` / `dy` / `dz` / `ltx`） |
| 22 | `geometry_chamfer` | `geometry.chamfer` | auto | 对 0-based 边列表应用恒定距离倒角 |
| 23 | `geometry_shell` | `geometry.shell` | auto | 按墙厚与 0-based 开口面列表抽壳 |
| 24 | `geometry_pattern` | `geometry.pattern` | auto | 按步进平移/旋转复制并融合阵列（count 2–64） |
| 25 | `geometry_mirror` | `geometry.mirror` | auto | 按 `xy` / `yz` / `zx` 平面镜像，可选融合原件 |
| 26 | `geometry_sweep` | `geometry.sweep` | auto | 按步进变换序列复制并融合扫掠（steps 2–64） |
| 27 | `query_measure` | `query.measure` | auto | 测量体积、面积、质心、包围盒与拓扑计数 |
| 28 | `query_topology` | `query.topology` | auto | 列出面/边索引、边长度与边界计数 |
| 29 | `query_section` | `query.section` | auto | 按轴对齐平面剖切并报告截面边数与总长 |
| 30 | `viewport_set_standard_view` | `viewport.set_standard_view` | auto | 切换标准视图预设（top/bottom/front/back/left/right/iso） |
| 31 | `viewport_capture` | `viewport.capture` | auto | 将活动视口渲染为 PNG 存入 `captures/` 并注入多模态上下文 |
| 32 | `geometry_extrude` | `geometry.extrude` | auto | 将原点平面上的闭合二维轮廓 `profile`（可选内孔 `holes` 与草图约束 `constraints`）沿法向拉伸 `height` 为首特征或按 `operation`（`fuse` / `cut` / `common`）与活动模型组合 |
| 33 | `geometry_revolve` | `geometry.revolve` | auto | 将闭合二维轮廓（可选内孔 `holes` 与草图约束 `constraints`）绕位于草图平面内的原点轴旋转 `angle_deg` 为首特征或按 `operation`（`fuse` / `cut` / `common`）与活动模型组合 |
| 34 | `parameter_set` | `parameter.set` | auto | 新增/更新文档参数表达式并原子重放绑定特征与约束 |
| 35 | `parameter_list` | `parameter.list` | auto | 列出文档参数、求值结果与特征绑定（Ask / Inspect 只读允许） |
| 36 | `parameter_delete` | `parameter.delete` | auto | 删除未被其他参数或绑定引用的文档参数 |
| 37 | `feature_bind` | `feature.bind` | auto | 将特征标量、向量分量、整数、旋转轴或 `constraint_<index>_value` 约束尺寸绑定到表达式 |
| 38 | `feature_unbind` | `feature.unbind` | auto | 解绑特征参数并冻结当前求值为字面量 |
| 39 | `geometry_loft` | `geometry.loft` | auto | 在多个严格递增偏移的草图截面上放样实体并支持内孔差集、`operation` 与 `ruled` |
| 40 | `geometry_path_sweep` | `geometry.path_sweep` | auto | 将闭合截面轮廓沿开放平面折线路径扫掠为实体，支持轮廓约束、内孔、`operation` 与 `ruled` |
| 动态 | `plugin_*` | `plugin.*` | manifest 指定 | 由 `sandbox/plugins/*.json` 声明的 Schema 驱动插件工具 |

### 5.14 Agent 协作模型 2.0（FR-AGT-12 起）

| 编号 | 优先级 | 需求描述 | 验收要点 |
| --- | --- | --- | --- |
| FR-AGT-12 | P0 | 工作模式：`AgentMode` 为 `ask` / `plan` / `build` / `inspect`，默认 `build`；Ask 仅允许只读查询/历史/截图；Inspect 额外允许视图控制；Plan 允许只读调查，写工具与 confirm 工具延迟到计划确认后执行；Build 允许全部工具。 | 各模式写工具越权时返回模式提示，不修改文档；切换模式写入快照并持久化。 |
| FR-AGT-13 | P0 | 计划确认：Plan 模式下模型提出的写工具调用保存为 `PendingPlan`（含计划文本、推理、工具调用与检查点），等待用户确认后执行；拒绝时丢弃计划并保持只读。 | 确认前文档不变；确认后按计划执行并验证；拒绝后时间线记录结果。 |
| FR-AGT-14 | P0 | 命名检查点与回退：每个回合开始（`prompt_count`）生成 `CP-nn` 检查点，记录时间线长度、特征历史长度与文档快照；`rewind_to_checkpoint` 恢复时间线、消息历史与活动文档至该检查点，并修正回退后的会话状态。 | 回退后模型、特征、消息均回到检查点状态；再次建模与检查点编号正常递增。 |
| FR-AGT-15 | P0 | 统一工具结果信封：每个工具执行结果包装为 JSON（`version = 1`、`tool`、`ok`、`message`、`metrics`、`verification`、`history`、`hints`、`docs`、`checkpoint`）；从消息解析数值/布尔/字符串指标与五项验证摘要；失败时生成结构化 `hints` 与 `error`。 | 时间线卡片、模型上下文与评测均能解析信封；指标含 `volume`、`surface_area`、`capture_path` 等。 |
| FR-AGT-16 | P0 | 动态上下文组装：每轮模型调用注入系统提示、模式规则、活动检查点、计划状态、最近视口截图路径、实时工作区状态（文档标签、模型、特征历史、选中实体、视口状态、沙箱文件）；用户图片消息以多模态内容块发送。 | 模型能基于注入状态与截图继续操作；上下文随工具结果刷新。 |
| FR-AGT-17 | P0 | 结构化自纠错：单回合并行/顺序工具失败后，将信封错误与提示回填模型；在系统提示与恢复评测中限定最多 2 次修正尝试，失败不污染文档；超预算时发起一次无工具收尾总结并保留此前成功操作；拦截 panic 并恢复 `busy = false`。 | 故障恢复场景工具失败数 ≥ 1 且后续修正成功；超预算不无限重试且输出收尾说明。 |
| FR-AGT-18 | P0 | 对话导出：Agent 面板提供“导出对话”按钮，调用 `export_conversation_markdown` 将当前会话快照（标题、模式、规划器、检查点表、完整时间线条目及工具参数/输出）与完整模型消息历史（含推理、工具调用、工具结果信封与截图占位说明）渲染为 Markdown，写入沙箱 `exports/conversation-<UTC 时间戳>-<轮次>.md`；导出完成后在对话区显示相对路径与字节数，文件出现在工作区 Exports 列表。 | 点击后在 `sandbox/exports` 生成可读 `.md` 文件且不触发审批；文件名重名自动追加序号；导出失败显示错误信息且不修改会话状态。 |
| FR-AGT-19 | P0 | 会话历史与归档（SQLite）：活动与归档会话统一存储在 `sandbox/sessions/sessions.db` 的 `sessions` 表，以 `archived_at` 区分；归档行保存规范会话快照、消息、时间线与元数据，工作区快照存于 `workspaces` 表 `slot = 归档 id`，会话引用的检查点副本存于 `checkpoints` 表 `scope = 归档 id`（`authoritative_checkpoints = 1`；迁移的旧版单文件 `<id>.json` 归档为 `0`，不触碰活动检查点集合）；`sessions` 写入同步更新 `checkpoint_index`（各会话检查点元数据）与 `sessions_fts`（标题与消息/时间线全文索引）；`list_session_history` 返回当前会话摘要与按更新时间倒序、带 `checkpoint_count` 的归档列表及数据库路径；`search_session_history(query)` 返回活动与归档的匹配会话（≥3 字符走 FTS5 trigram，短查询走 LIKE 回退），包含 `archived` 标记与命中片段；`archive_current_session` 归档当前非空会话、文档工作区与检查点；`backup_session_database` 在 Agent 空闲时通过 `VACUUM INTO` 将会话数据库一致性快照写入 `sandbox/exports/session-backup-<时间戳>.db` 并校验完整性与计数；`restore_archived_session` 原子恢复归档：先只读加载归档行、`DocumentState::prepare_workspace_json` 解析重放工作区并构建/验证活动模型、`prepare_checkpoint_restore` 读取归档 `scope` 检查点并备份活动 `scope` 检查点集合，全部校验通过后在 SQLite 事务中把活动检查点集合替换为归档集合（`CheckpointRestore::apply` 失败时事务回滚，后续提交步骤失败时 `rollback` 恢复备份）、提交工作区、呈现活动模型到视口并清理内存检查点缓存，任一提交步骤失败时回滚工作区、视口与检查点集合并返回错误，保持恢复前状态，成功后保存活动会话行并发布事件；`delete_archived_session` 与 `clear_archived_sessions` 在事务中删除归档会话行、搜索索引行及其工作区与检查点作用域；`delete_active_session` 在 Agent 空闲时删除活动会话行与搜索索引行（保留 CAD 文档、`active` 工作区与检查点作用域），清空模型消息并把当前会话重置为空白快照，前端“历史”弹窗“当前会话”行提供“删除当前会话”入口并经共享确认栏确认；归档条目在 `IMMEDIATE` 事务中抢占唯一 id，快照、消息、时间线、工作区与检查点写入同一事务，任一步骤失败时整体回滚；`new_session` 在重置前自动归档 `prompt_count > 0` 的对话；Agent 头部“历史”按钮打开会话历史弹窗执行上述操作（含搜索框与“备份数据库”按钮）；删除与清空归档使用共享应用内确认栏 `InlineConfirmBar` + `useInlineConfirm`（显示确认文案与共享 `confirm.cancel` / `confirm.delete` / `confirm.clear` 按钮，`Escape`、遮罩点击或取消先关闭确认栏），不调用 `window.confirm`。 | 归档、恢复、删除、清空均可在应用内完成且重启后归档仍可见；并发归档不会相互覆盖；归档写入任一步骤失败时事务整体回滚不残留半成品行；损坏的归档工作区、无法验证的模型或检查点替换失败时恢复被拒绝且当前工作区、视口、检查点与会话状态保持不变；恢复归档后标签页、活动模型、视口与检查点集合均回到归档时状态，活动检查点作用域仅保留归档内检查点；新建会话不会静默丢失既有对话；当前会话可通过“删除当前会话”直接清空并删除活动会话记录，CAD 文档、工作区与检查点不受影响；搜索可跨活动/归档命中中文与英文内容并在删除后立即移除；备份成功生成可独立打开的 `.db` 快照且不覆盖既有目标；归档 id 校验防止非法标识。 |

## 8. 当前实现状态与差距

| 能力域 | 状态 | 说明 |
| --- | --- | --- |
| 桌面外壳与视口嵌入 | 已实现 | Release 构建通过，前端嵌入 `web/dist`。 |
| OpenAI 兼容流式提供方 | 已实现 | 含 SSE、非流式回退、推理字段、工具调用聚合、文本工具调用回退、实时工作区状态注入；支持 DeepSeek API（`deepseek-flash`，DeepSeek-V4.1-Flash-1214）、思考模式全量 `reasoning_content` 回传、8192 默认 `max_tokens` 与旧配置迁移、截断诊断、连接探测、旧模型名迁移与环境变量 Key 回退。 |
| 本地确定性回退 | 已实现 | 仅英文提示；中文由 LLM 提供方处理。 |
| B-Rep 特征建模 | 已实现 | 基础体（含楔形）、布尔、变换、圆角、倒角（`MakeChamfer`）、抽壳（内偏移 + 布尔差 + 按法向开口切割）、草图拉伸/旋转（含草图约束求解、多内孔闭环与 `fuse` / `cut` / `common` 组合）、草图放样与沿路径扫掠、阵列、镜像、扫掠；约束尺寸参数绑定；稳定 `FeatureId` 与命名特征。 |
| 查询与视图域 | 已实现 | `query_measure` / `query_topology` / `query_section` 只读查询；7 个标准视图预设；`viewport_capture` 离屏 PNG 截图并入多模态上下文。 |
| Agent 协作模型 2.0 | 已实现 | Ask / Plan / Build / Inspect 模式与写工具边界；计划确认、拒绝与待确认计划持久化清理；`CP-nn` 命名检查点与整轮回退；统一工具结果信封；上下文组装器；结构化自纠错提示。 |
| 几何验证门禁 | 已实现 | 五项检查，所有呈现路径强制校验。 |
| 参数化特征历史与重放 | 已实现 | 原子回滚、错误定位。 |
| 特征参数编辑 | 已实现 | Agent 提示 / 工具调用，以及 Parameters 面板特征树表单（`edit_document_feature`，含验证结果展示、失败不改状态、可撤销）。 |
| 撤销 / 重做 | 已实现 | 深度 64；失败回滚。 |
| 导入 / 导出 | 已实现 | STEP/BREP 导入；STEP/STL/OBJ/BREP 导出。 |
| 工程保存 / 加载 | 已实现 | v5 工程格式（含草图特征、参数定义与绑定），兼容 v1 / v2 / v3 / v4 迁移，含 STEP 导入相对路径重放。 |
| 沙箱与审批 | 已实现 | 路径隔离、平台文件对话框抽象、审批卡片、300 秒超时、工程浏览器增量刷新。 |
| 视口渲染 | 已实现 | 6 显示模式、3 示例场景、PBR CAD 场景、拾取、复位、空标签清除 CAD。 |
| 工作台 UI | 已实现 | 文档标签栏、5 个 Dock 标签页（含 Evaluation）、标题栏帮助图标与帮助弹窗（快速上手 / 工具参考 / 设计蓝图）、提供方弹窗、工具行内审批行与固定审批栏。 |
| 工作台外壳 v2.0（R1） | 已实现 | 精密蓝图视觉令牌（语义色、印章色、等宽指标、蓝图网格）；左侧导航图标态折叠；计划轨（编号节点、连接线、进度）；工具行内联验证结果与指标（`verified n/m`）；回合检查点标记；状态栏单位 / 体积 / 面积 / 最近验证摘要；标题栏“?”帮助弹窗。 |
| 工程格式 v5 | 已实现 | `version = 5` 保存稳定特征 ID/名称、草图 `extrude` / `revolve` / `loft` / `path_sweep` 特征（含可选 `holes` / `constraints` / `sections` / `path` / `ruled` / `operation`）、参数定义与特征绑定，向后兼容 v1 / v2 / v3 / v4 并在保存时升级。 |
| 会话与检查点持久化（R4） | 已实现 | `sandbox/sessions/sessions.db`（SQLite，schema v2）保存会话快照/元数据、消息、时间线、多标签工作区、检查点文档、检查点元数据索引（`checkpoint_index`）、全文搜索索引（`sessions_fts`）与归档会话行；首次启动自动迁移旧版 JSON 会话文件并清理旧文件，v1 数据库自动升级重建索引；支持应用内搜索、历史/归档/恢复/删除/清空、在线备份、删除当前会话与重启恢复。 |
| 插件与工具 SDK（R4） | 已实现 | `harness-plugin` Schema 驱动 manifest 注册（`sandbox/plugins`）、`auto` / `confirm` 审批策略、`echo` / `sum` 处理器、MCP `tools/list` manifest 转换桥与外部 MCP stdio 客户端（initialize / tools/list / tools/call、confirm 审批、超时与子进程清理）。 |
| 自动化评测基准 | 已实现 | `harness-eval` 100 个场景（100/100 通过，`verification_rate = 0.930`，`recovery_rate = 1.000`），故障注入、恢复率、草图约束求解/绑定、放样与路径扫掠、草图拉伸/旋转与参数绑定、参数表达式与标量/向量/整数/旋转轴绑定守卫与恢复、外部 STEP 导入与标准视图/显示模式切换及恢复、会话归档/检查点恢复回滚/搜索索引与备份/备份恢复生命周期场景、确定性 JSON 报告、基线对比、结构化漂移报告与桌面 Evaluation 面板。 |
| 多文档 / 跨平台抽象 | 已实现 | 多标签独立文档与撤销栈；平台视口句柄/文件对话框接口分层，Windows 行为保持不变。 |
| 3D 直接操纵 / 选择即目标 | 未实现 | 列为后续演进：优先做“视口拾取面/边/顶点 → 回写为 Agent 上下文与 FeatureEditor/命令目标”的 select→act 回路，再到自由拖拽手柄；当前靠 0-based 索引或 Agent 选择。 |
| 工程意图 / 公差验证 | 未实现 | v1 印章为内核几何有效性 + 体积/拓扑回归；测量、最小间隙、贯通、公差与用户验收约束是下一阶段差异化能力（见 §1.1、design.md §14）。 |
| 信息架构分层 | 部分 | 五 Dock 标签与原始 JSON 编辑当前同权；设计修订要求操作员主面（Agent/视口/检查器/参数/工作区）与高级/开发者面（评测/运行时/MCP/插件/JSON）渐进披露（见 §1.1、design.md §1.1）。 |
| 离线中文 NL | 不规划 | 在线 LLM 为真实使用路径；Local/Recovery Provider 仅英文 demo/评测设施，不投入中文本地解析（见 §1.1、FR-LOC）。 |

## 9. 验收场景

以下场景为当前实现已覆盖并验证的端到端验收基线（Release 构建 + WebView2 调试通道实测）：

1. **A1 基础建模**：提交 `Create a box 4 x 3 x 2`，生成 `Box 4.00 x 3.00 x 2.00`，体积 24.000，12 个三角形，验证 PASS。
2. **A2 布尔特征**：提交 `Cut a cylinder radius 0.8 height 4 offset 2 1.5 0`，生成 `Boolean Cut`，体积约 19.979，验证 PASS，历史包含 2 个特征。
3. **A3 特征编辑与联动重放**：提交 `Edit feature 1 height 5`，特征 1 高度更新后整条链重放，体积约 51.958，`edited_feature: 1`。
4. **A4 失败原子回滚**：提交 `Edit feature 2 radius 0`，返回 `feature 2 (...): parameter radius must be positive, got 0`，文档保持编辑前状态。
5. **A5 工程保存与重放**：提交 `Save project as demo` 经审批保存 `projects/demo.3dxproj`；清空模型为球体后提交 `Load project demo` 经审批恢复 2 特征文档与体积约 51.958 的几何。
6. **A6 导入模型持久化**：导入 `imports/a3n00.stp`（约 34,554 三角形），保存为工程，替换视口模型后重新加载工程，可从相对路径重建导入几何。
7. **A7 布尔运算类型编辑**：加载含 `cut` 布尔特征的工程后执行 `Edit feature 2 operation common`，结果切换为 `Boolean Common`，体积约 8.042，验证 PASS。
8. **A8 工作区 UI 与撤销重做**：Workspace 面板保存并加载工程；视口工具栏 Undo / Redo 与历史可用性同步；`Edit feature 1 width 2` 后形状变为 `Box 2.00 x 3.00 x 2.00`、体积 12.000。
9. **A9 自动化评测基准**：`harness-eval` 运行 100 个场景全部 PASS（passed=100/100、verification_rate=0.930、recovery_rate=1.000、avg_tool_calls=2.710、total_tool_calls=271、total_tool_failures=38）；第二次运行对比 `benchmarks/baseline.json` 输出 `baseline: match`，`--drift-report` 输出无差异漂移报告（`matches: true`、零指标/场景漂移）；桌面 Evaluation 面板运行显示 100/100 PASS 并可保存至 `exports/eval-report.json`。
10. **A10 Parameters 面板特征树直接编辑**：构建 4×3×2 长方体并切割 r0.8/h4 圆柱后，在 Parameters 面板特征树选中特征 1，将 Height Z 改为 5 并 Apply edit：显示 `VERIFICATION PASS`、五项检查（topology/boundary/mesh/volume/surface_area）全部 PASS、形状 `Box 4.00 x 3.00 x 5.00 - Cylinder r=0.80 h=4.00 at [2.00, 1.50, 0.00]`、体积 51.958、面积 114.057、特征数 2；随后编辑 Height Z 为 0 被拒绝，显示 `EDIT FAILED` 与 `parameter height must be positive, got 0`，文档保持 51.958；选中特征 2 将 operation 改为 `common` 并 Apply edit，显示 `VERIFICATION PASS` 与 `Box 4.00 x 3.00 x 5.00 & Cylinder ...`、体积 8.042；工具栏 Undo 恢复为 `cut` 且体积 51.958，Redo 再次切回 `common` 且体积 8.042。
11. **A11 圆角特征与编辑**：构建 4×3×2 长方体后提交 `Fillet edge 0 radius 0.2`，生成 `Fillet` 特征，体积约 23.983，验证 PASS；执行 `Edit feature 2 radius 0.3` 重放后体积约 23.961；提交 `Edit feature 2 radius 0` 被拒绝并保持原特征与几何不变；v1 工程文件可加载并在重新保存后写为 `version = 2`。
12. **A12 多文档标签页**：新建标签后视口 CAD 清空并恢复 `pbr_showcase` 示例场景；标签 A 构建 4×3×2 长方体（1 特征、无可撤销），标签 B 构建 r1/h3 圆柱后编辑高度为 5，Undo 恢复 `Cylinder r=1.00 h=3.00`、Redo 恢复 `Cylinder r=1.00 h=5.00`；切换标签后恢复对应模型与各标签独立的撤销/重做可用性；关闭非活动标签不改变活动文档且仅保留一个标签；尝试关闭最后一个标签返回 `cannot close the last document tab`。
13. **A13 DeepSeek API 接入**：Provider 弹窗仅提供 DeepSeek 4.1 Flash 1214 预设（`https://api.deepseek.com` / `deepseek-flash`，由 DeepSeek-V4.1-Flash-1214 提供）并点击 Test connection，对 `https://api.deepseek.com/chat/completions` 发起探测，无 Key 时展示 `HTTP 401: Authentication Fails ...`，有效 Key 时返回模型与耗时；兼容 DeepSeek 思考模式的流式回合可完成 `reasoning_content` 推理流、分片工具调用聚合与 `reasoning_content` 回传校验，构建 Box 2×3×4（体积 24.000）并输出最终答复；连续第二轮对话保留上一轮 assistant 答复；仅设置 `DEEPSEEK_API_KEY` 时自动以 `openai` 模式、`https://api.deepseek.com`、`deepseek-flash` 启动并脱敏显示 Key；已保存 `provider.json` 中的旧 DeepSeek 模型名加载时迁移为 `deepseek-flash`。
14. **A14 审批入口可见性**：在本地模式提交 `Import imports/a3n00.stp` 后，`file.import` 工具行保持展开并显示行内 Approval required 审批行，与输入框上方固定审批栏（工具名、参数、Approve / Reject）同时可见；顶部回合芯片显示 `Awaiting approval`；点击审批栏 Approve 后导入完成并加载 STEP 模型（34,554 三角形）；再次导入并点击 Reject 后工具状态变为 `denied` 且提示 `tool call denied: rejected by user`。
15. **A15 左侧栏图标态折叠与展开**：默认 1440x880 窗口下三栏宽度为 248 / 404 / 788；点击侧栏顶部 Hide sidebar 按钮后 `.harness-body.rail-collapsed` 生效，左侧保留 54px 紧凑图标轨道（新建会话、展开侧栏、6 个原始体、3 个场景、模型提供方、设置），网格变为 54 / 404 / 982，`localStorage` 记录 `1`；刷新后保持图标态折叠；点击图标轨道顶部 Show sidebar 按钮（PanelLeft 图标）后网格恢复 248 / 404 / 788，完整侧栏恢复，`localStorage` 记录 `0`。
16. **A16 外部 AI 理解与操作**：已保存的 DeepSeek `provider.json`（`max_tokens = 1024`）启动后自动迁移为 `max_tokens = 8192`；提交 `Create a box 4 x 3 x 2` 后 DeepSeek 调用 `geometry.build_box` 生成体积 24.000 模型并回复指标；第二轮中文提示 `把盒子的高度改为 5` 成功调用 `feature.edit`（`{"index":1,"height":5}`）将体积更新为 60.000；第三轮询问 `现在视口里的模型是什么尺寸？` 时模型通过 `document.history` 与注入状态正确回答 4.00 × 3.00 × 5.00 并指出当前标签页标题为旧名称；使用仅以文本返回 `<tool_call>{"name":"geometry_build_box","arguments":{"width":2,"depth":2,"height":2}}</tool_call>` 的 OpenAI 兼容 mock 模型时，系统解析文本调用、剥离标签并执行 `geometry.build_box` 生成体积 8.000 模型，第二轮模型收到工具结果并正常结束。
17. **A17 R1 工作台外壳**：`web/src/styles/base.css` 提供三主题精密蓝图令牌（`--blueprint-grid`、`--seal-pass-*`、`--seal-fail-*`、`--seal-warn-*`），空视口 `stage-surface` 与设计图解 `.design-figure-frame` 使用蓝图网格；折叠侧栏渲染 `.nav-rail-compact` 图标轨道；Agent 回合时间线包含 `kind = "checkpoint"` 的 CP-01 标记，计划条目使用步骤标记与 `done/total` 进度，工具行内联验证结果（PASS 显示 5/5，FAIL 显示失败数）与体积 / 面积 / 包围盒 / 拓扑 / 网格指标；状态栏显示 `单位 mm`、`V`、`A` 与最近验证摘要；提交器下方显示当前回合检查点。
18. **A18 R2 Agent 协作模型 2.0**：模式选择器提供 Ask / Plan / Build / Inspect 并默认 Build；Ask/Inspect 下调用写工具返回模式禁止提示且文档不变；Plan 下写工具生成 `PendingPlan`，用户确认后执行并验证，拒绝后丢弃；每回合生成 `CP-nn` 检查点，调用回退后时间线、对话与活动文档恢复到该检查点；工具结果统一为含 `ok/metrics/verification/history/hints/docs/checkpoint` 的 JSON 信封；上下文包含模式规则、活动检查点、计划摘要、最近截图路径与选中实体；失败信封带结构化 hints，自纠错预算限制为最多 2 次修正。
19. **A19 R3 参数化特征深度与查询**：`feature_chamfer`（4×3×2 盒体边 0 倒角 0.2，体积约 23.983）、`feature_shell`（t=0.2 开口面 0，体积 8.192）、`feature_wedge`、`feature_pattern`、`feature_mirror`、`feature_sweep` 均通过五项验证并可编辑重放；每个新特征的非法参数恢复场景成功；按 `FeatureId` / 名称编辑特征成功；`query_measure`、`query_topology`、`query_section` 返回正确测量/索引/截面；标准视图 7 预设与 `viewport_capture` 输出 `captures/capture-nnn.png` 成功；工程 v3 保存稳定 ID/名称并兼容 v1/v2 迁移。
20. **A20 R4 生态与信任**：重启后会话快照、消息与检查点恢复，回退到 `CP-nn` 可恢复对应文档并同步视口；`viewport_capture` 的 data URL 作为多模态图片注入下一轮模型上下文；`sandbox/plugins` 下 manifest 注册的 `plugin_echo` / `plugin_sum` 可被 Agent 调用且参数错误可恢复；`sandbox/plugins` 下 MCP server 配置启动外部 stdio 子进程并桥接 `mcp_demo_echo` / `mcp_demo_sum`（默认 `confirm` 审批，拒绝时不在服务器执行，错误 `isError` 触发重试恢复，关闭后调用返回连接已关闭）；`harness-eval` 100/100 全部通过、`baseline: match`、漂移报告零差异。
21. **A21 最终构建验证**：`cargo check --workspace`、`npm --prefix web run build`、`cargo build --release -p desktop` 全部通过；`cargo run --release -p harness-eval -- --report target/eval-report.json --baseline benchmarks/baseline.json --drift-report target/eval-drift.json` 输出 `passed=100/100`、`baseline: match` 且漂移报告无差异。
22. **A22 会话历史、归档、恢复与 SQLite 迁移**：Agent 头部“历史”按钮打开会话历史弹窗并显示当前会话摘要与数据库路径 `sandbox/sessions/sessions.db`；首次启动自动把旧版 `session.json`、`workspace.json`、`checkpoints/CP-*.json` 与 `archive/` 迁移进 SQLite 并清理已迁移旧文件（实测活动会话 1 条、消息 43 条、时间线 48 条、活动工作区 7919 字节、活动检查点 22 个 `CP-01`..`CP-22`，`meta.schema_version = 1` 且 `active_session_id = session-1`）；点击“归档当前会话”在 SQLite `sessions` 表生成归档行（`archived_at` 非空、工作区副本与 `scope` 为归档 id 的检查点副本）并刷新列表为 1 条；`harness-eval` 会话存储场景验证归档、恢复、检查点事务回滚、SQLite 迁移、FTS 搜索/短查询回退、检查点元数据索引计数、在线备份与备份恢复生命周期（72/72 通过、基线零漂移）；旧版 v1 数据库（`schema_version = 1`）升级 v2 实测：`checkpoint_index` 与 `sessions_fts` 自动填充，活动会话标题“创建一把精细的榔头”、43 条消息、22 个活动检查点作用域完整保留且 `schema_version = 2`；历史弹窗搜索“榔头”命中活动会话并显示“当前”徽章与命中片段，无匹配查询显示“没有匹配的会话。”；点击“备份数据库”在 `exports` 生成 `session-backup-20261222-044006.db`（`PRAGMA integrity_check = ok`、schema v2、1 个会话/22 个检查点、593920 字节）并提示“会话数据库已备份到 exports/session-backup-20261222-044006.db（1 个会话，22 个检查点，593920 字节）”；备份列表实测：写入损坏文件 `session-backup-badtest.db` 后列表显示“无效”徽章与完整性错误且“恢复备份”按钮禁用；点击“备份数据库”生成 `session-backup-20261222-050157.db`（593920 字节）并刷新列表提示；点击该行“恢复备份”显示确认栏“确定从……恢复会话数据库？当前数据库将被替换，恢复前会先在 exports 生成一份安全备份。”，点击“确认恢复”后生成安全备份 `session-pre-restore-20261222-050157.db` 并提示“已从 session-backup-20261222-050157.db 恢复会话数据库（安全备份：session-pre-restore-20261222-050157.db；1 个会话 / 0 个归档 / 22 个检查点）。”，会话标题与标签 `Restored CP-21` 保持一致；通过界面确认删除新建备份、安全备份与损坏测试文件后列表仅保留原备份，重启应用后恢复会话与 `dogs: BOPAlgo_BOP BoolOp::Cut` 模型（体积 377354.032），`PRAGMA integrity_check = ok`；重启应用后从 `sessions.db` 恢复活动会话标题“创建一把精细的榔头”、1 轮、48 条时间线、体积 377354.032 与验证通过 5/5；旧版单文件 `<id>.json` 与目录归档迁移后可在列表显示、恢复并删除；启动新会话时当前非空会话自动归档；弹窗删除/清空归档与沙箱文件删除使用共享 `InlineConfirmBar` + `useInlineConfirm` 应用内确认栏（CDP 实测：确认栏根节点分别为 `inline-confirm session-confirm` / `inline-confirm sandbox-confirm`；点击“删除”显示确认文案与“取消 / 确认删除”，“取消”或 `Escape` 仅关闭确认栏且归档/沙箱目标保留，点击“确认删除”后归档行及其作用域数据删除并提示“已删除归档会话。”、临时沙箱文件删除；点击“清空归档”显示“取消 / 确认清空”，确认后归档行清空并提示“已清空 1 个归档会话。”；弹窗确认栏打开时 `Escape` 不关闭弹窗，确认栏关闭后 `Escape` 关闭弹窗）；弹窗“删除当前会话”显示确认文案“删除当前会话的对话记录？CAD 文档、工作区与检查点将保留。”，确认后删除活动会话记录并重置为空白快照且保留工作区与检查点；`harness-eval` 会话归档场景覆盖 SQLite 归档往返、检查点恢复事务回滚与旧版 JSON 迁移/非法 id/清空（72/72 通过、基线零漂移）；`web/src` 中不再存在 `window.confirm`。


23. **A23 参数化表达式与特征绑定**：`parameter_set` 定义 `p1 = 4 / 2`（value 2.000）与 `width = p1 * 3`（value 6.000），`feature_bind` 将 `F-001.width` 绑定到 `width`（binding_value 6.000，几何 `Box 6.00 x 3.00 x 2.00`，体积约 36.000）；修改 `p1 = 1.5` 后绑定宽度动态重放为 `Box 4.50 x 3.00 x 2.00`（体积约 27.000），`feature_unbind` 将 4.500 冻结为字面量，`parameter_delete` 删除 `width` 后仅保留 `p1`。守卫场景验证循环 `a -> b -> a` 返回 `parameter cycle detected: a -> b -> a`，直接 `feature_edit` 已绑定参数提示先改参数或解绑，绑定未知参数 `missing_param` 与删除被引用参数 `a` 均被拒绝且原参数/绑定保持不变。恢复场景验证绑定错误使用字面量 `6` 重试成功（体积 36.000）。工程场景保存 v5 工程（含 `"version": 5`、`"parameters"`、`"bindings"`、表达式 `scale * 1.5`），加载后修改 `scale = 4` 使 `w` 重算为 6.000 并重放体积 36.000。前端 Parameters Dock 新增文档参数列表、表达式新增/编辑/删除、特征绑定列表与 FeatureEditor 参数绑定/解绑表单；`npm --prefix web run build` 通过；`harness-eval` 100/100 通过、`baseline: match` 且漂移报告零差异。

24. **A24 草图拉伸与旋转**：`geometry_extrude` 在 XY 平面拉伸 4×3 矩形 h=2 生成 `Extrude 4-pt profile h=2.00 on XY`（体积 24.000），`feature_edit` 高度改为 3 后体积 36.000；在 1×1×1 长方体上追加 x=2..4 的拉伸轮廓后融合为 2 特征模型（体积 13.000）；`geometry_revolve` 在 XY 平面绕 X 轴旋转 r=1..3 环形矩形 360° 生成有效圆环柱（体积约 50.265），角度编辑为 180° 后体积约 25.133；退化轮廓与平面外旋转轴错误恢复成功；含 `revolve` 的工程保存为 `"version": 5` 并重载重放；`extrude` 高度与 `revolve` `angle_deg` 参数绑定分别重放为体积 48.000 与约 12.566。FeatureEditor 支持草图平面、轮廓点、拉伸高度、旋转轴与旋转角度编辑；`harness-eval` 新增 10 个草图场景，总计 76/76 通过、`baseline: match` 且零漂移（随后扩展至 17 个草图场景；当前总计 100/100）。

25. **A25 向量、整数与旋转轴参数绑定**：`parameter_vector_binding` 将 transform 的 `translate_x = dx` 与 `rotate_z = dx * 6` 绑定到参数 `dx`（`dx = 5` 时解析为 translate `[5,0,0]`、rotate `[0,0,30]`），直接 `feature_edit` 修改 `translate` 被拒绝并提示 `bound to expression 'dx'`；`dx = 7` 后重放为 translate `[7,0,0]` / rotate `[0,0,42]` 并保持体积 24.000；解绑 `translate_x` 冻结为 7.000，参数再改为 `4` 时仅 `rotate_z` 随动为 24°。`parameter_pattern_count_binding` 绑定 `count = n`（n=3 时体积 3.000），`n = 2.5` 被拒绝并提示 `must evaluate to an integer`，`n = 4` 重放为 `pattern x4`（体积 4.000），解绑后冻结 `count=4`。`parameter_axis_binding` 在 XY 平面旋转体上绑定 `axis = ax`，`ax = 2` 切换为绕 Y 轴，`ax = 4` 返回轴选择器错误、`ax = 3` 返回平面外轴错误并均回滚，`ax = 1` 恢复绕 X 轴（体积约 28.274）后解绑冻结 `axis = X`。`recovery_parameter_integer` 对 sweep `steps` 先尝试 `n / 2`（3.5 被拒绝并提示 `floor()` / `round()`），再以 `floor(n / 2)` 重试成功（steps=3，体积 3.000）。FeatureEditor 按特征类型枚举向量分量、整数与旋转轴绑定项，中英文标签同步；`harness-eval` 新增 4 个参数化场景，总计 76/76 通过、`baseline: match` 且零漂移（随后扩展至 100 个场景）。

26. **A26 多段草图轮廓与布尔语义**：带 2×2 内孔的 4×4 拉伸板（h=2）体积 24.000，`feature_edit` 替换为双 1×1 内孔后体积 28.000，清空内孔后恢复 32.000；在 4×3×2 长方体上以 2×1 拉伸轮廓执行 `cut` 切除（h=3）体积 20.000、执行 `common` 求交体积 4.000；带内孔的 r=1..3 环形矩形绕 X 轴旋转 360° 体积约 37.699；外轮廓外的内孔被拒绝并提示 `must lie strictly inside the outer profile` 且可恢复；`geometry_extrude` / `geometry_revolve` / `feature_edit` 接受 `holes` 与 `operation`，FeatureEditor 提供组合方式下拉与内孔闭环编辑；`harness-eval` 当时扩展至 83/83 通过（随后扩展至 100/100）、`baseline: match` 且零漂移。
27. **A27 草图约束、放样与路径扫掠**：4 点近似矩形轮廓经垂直/平行/长度/距离约束求解后拉伸体积 24.000，编辑长度约束为 5 后重放体积 30.000；5 点折线接缝轮廓经相切约束求解后体积 32.000；`constraint_4_value` 绑定参数 `w=5` 时体积 30.000，改为 6 后 36.000，直接编辑 `constraints` 被拒绝并提示已绑定，解绑冻结长度 6 后不再随参数变化；非相邻相切约束被拒绝并提示 `share a vertex`，重试合法约束后体积 24.000。2×2→4×4 截面偏移 0→2 放样体积约 18.667，偏移改 4 后约 37.333；带 2×2 内孔放样体积 24.000；非法截面偏移恢复成功。1×1 截面沿 4 长路径扫掠体积 4.000，折线路径通过验证并编辑为 6 长直线路径后体积 6.000；路径扫掠约束绑定参数 `w` 驱动体积 8→12。约束与放样工程保存重载保持几何与 JSON 字段（`op` / `constraints` / `sections` / `path`）；`harness-eval` 扩展至 100/100 通过、`baseline: match` 且零漂移。
28. **A28 STEP 相切孔边界与导入视图回归**：`ATU01038.step` 中 `z=10` 平面（面 315）的两个 r=8.5 通孔与外侧边相切，`BRepCheck_Analyzer` 修复周期 pcurve 参数域钳制后不再误报 `IntersectingWires`，模型解析为 386 面 / 34,219 三角面并 `verification: PASS`；`harness-eval` 新增 `step_import_views`、`viewport_display_modes` 与 `recovery_step_import` 场景，覆盖外部 STEP 导入、iso/front 标准视图切换、`shaded_with_edges` / `wireframe` / `hidden_line` 显示模式切换、`viewport_capture` 截图落盘与缺失导入路径重试恢复，全部 100/100 通过且基线零漂移。

## 10. 分阶段开发任务

依据设计文档演进方向拆分为四个阶段（详见 `docs/design.md` 14.1 节）：

四个阶段均已完成，并通过 `cargo check --workspace`、`npm --prefix web run build`、`cargo build --release -p desktop` 与 `harness-eval` 100/100 场景回归验证：

1. **P1 参数化特征扩展（已完成）**：新增圆角特征 `Feature::Fillet`（dogs 3D 圆角链路），贯通特征重放、`FeatureEdit`、工程 v1→v2 迁移、Agent 工具 `geometry_fillet`、本地意图解析、FeatureEditor 表单与评测场景。
2. **P2 评测与基线增强（已完成）**：扩展 `geometry_transform`、撤销/重做、导入工程重放、混合故障注入评测场景（共 18 个），增加结构化基线漂移报告（`--drift-report`）并更新 `benchmarks/baseline.json`。
3. **P3 多文档工作区（已完成）**：文档标签页（`DocumentTabBar` + `DocumentState` 多标签工作区）、独立撤销栈与活动文档切换、空标签清除视口、Workspace 工程浏览器增量刷新。
4. **P4 跨平台抽象（已完成）**：`harness-viz::platform` 与 `desktop::platform` 分层视口父窗口挂载、主窗口句柄、原生文件对话框与打开目录，非 Windows 路径返回明确错误。

## 11. 演进需求 v2.0：AI CAD Agent Harness

> 状态：**D1–D4 已确认；R1–R4 全部实现并通过构建与评测验证**。详细图文蓝图见 Cursor 右侧栏 Canvas：`C:\Users\85332\.cursor\projects\d-source-repos-3DExplorer\canvases\ai-cad-agent-harness.canvas.tsx`（中文，7 幅图解与决策表），以及 `docs/design.md` 第 16 节。应用内帮助通过标题栏窗口控制按钮前的“?”图标按需打开弹窗，包含“快速上手”“工具参考”“设计蓝图 v2.0”三个主题，设计文档作为应用帮助的一项内容呈现。

### 11.1 产品方向

- 从可用的 CAD Agent 原型，演进为干净整洁、辨识度高的专业 **AI CAD Agent Harness** 工作台。
- 体验诉求：一眼可辨的三区工作台（可折叠导航 / 带计划的 Agent 任务流 / 视口 + 可切换 Dock）；证据在流程中（工具行摘要内联验证结果、指标与耗时）；CAD 专属视觉语言（精密蓝图）。
- 保留已实现能力与既有 18 场景评测基线不发生回归。

### 11.2 提案需求（FR-NEXT）

| 编号 | 需求 | 说明 |
| --- | --- | --- |
| FR-NEXT-01 | 识别度与工作台外壳 | 统一视觉令牌；导航折叠为图标态；计划轨、验证印章、检查点标记；状态栏单位与最近验证摘要；设计评审蓝图以 Cursor 右侧栏 Canvas 承载，应用内设计文档作为“帮助 → 设计蓝图”的一项内容 |
| FR-NEXT-02 | Agent 工作模式 | 问答 / 规划 / 建模 / 检查四模式；规划模式确认前不写入文档；问答与检查只读 |
| FR-NEXT-03 | 检查点与回退 | 每个 Agent 回合生成命名检查点，支持整轮回退与单特征撤销 |
| FR-NEXT-04 | 统一工具结果信封 | 所有工具返回 `ok` / `metrics` / `verification` / `history` / `hints` / `docs`，供卡片展示与模型自纠错 |
| FR-NEXT-05 | 上下文与视觉反馈 | 上下文纳入选中实体与可选视口截图；新增 `viewport.capture` 支持多模态模型“看结果再修模型” |
| FR-NEXT-06 | 参数化特征扩展 | 稳定 `FeatureId` 与命名特征；倒角、抽壳、楔形、阵列、镜像；测量与面/边查询；标准视图与剖切；工程格式 v3 兼容迁移 |
| FR-NEXT-07 | 扩展工具域 | 新增 Query / View / Document 工具域；File IO 仍为 confirm 审批；新工具纳入评测基线后方算完成 |
| FR-NEXT-08 | 评测与漂移扩展 | 多轮状态上下文、检查点回退、新特征与查询、外部模型兼容、视觉路径场景；基线漂移同步更新 |
| FR-NEXT-09 | 会话与检查点持久化 | 会话、消息与检查点落盘恢复（R4） |
| FR-NEXT-10 | 插件与工具 SDK | Schema 驱动注册新工具与审批策略，不修改 Agent 主循环；按需提供 MCP 桥（R4） |

### 11.3 验收场景（已确认并补充为 A17+）

1. 在 Cursor 右侧栏打开 Canvas 设计蓝图，可阅读完整中文图文设计文档（闭环图、三区工作台线框、视觉语言样张、单轮闭环、五项验证门禁、架构分层、四阶段路线图），并在末尾确认 D1–D4。
2. 在应用内点击标题栏“?”帮助图标，弹出帮助弹窗并默认显示“快速上手”；切换到“工具参考”显示已注册工具及审批策略；切换到“设计蓝图”显示完整图文设计文档；点击遮罩或按 Esc 关闭。帮助不常驻占用 Dock 或侧栏，中英文界面下内容同步切换，且不影响视口渲染与拾取。
3. A17（R1）：现有功能与 58 场景评测回归全部通过，精密蓝图视觉令牌、导航图标态折叠、计划轨、验证印章、检查点标记、状态栏单位与最近验证摘要落地且不影响视口渲染与拾取（Release 构建与 WebView2 CDP 视觉复核已完成，见 `docs/design.md` 16.5、16.9）。
4. R2 完成后，中英文多轮任务完成“计划 → 执行 → 修改 → 验证”，每轮生成可回退检查点。
5. R3 完成后，每个新特征通过五项验证、支持编辑重放与工程迁移，并进入评测基线。
6. R4 完成后，新工具通过 Schema 注册即可被 Agent 调用，评测覆盖完整并生成漂移报告。

### 11.4 v2.0 实施记录（R1–R4，均已实现）

- **R1 工作台外壳**：精密蓝图三主题令牌、导航图标轨道折叠、计划轨、工具行内联验证结果、检查点标记、状态栏单位与最近验证摘要、标题栏“?”帮助弹窗；设计蓝图同步内嵌为应用帮助的“设计蓝图”主题。
- **R2 Agent 协作模型 2.0**：`harness-agent::mode` 定义 Ask/Plan/Build/Inspect 与只读/视图/写工具边界；Plan 模式经 `PendingPlan` 与 `confirm_plan` / `reject_plan` 确认后执行；`CP-nn` 命名检查点与 `rewind_to_checkpoint` 恢复时间线/消息/文档；`envelope.rs` 为所有工具生成统一 JSON 信封并从消息提取指标与验证摘要；`context.rs` 注入模式规则、活动检查点、计划状态、最近截图、选中实体与实时工作区状态；失败时返回结构化 hints 和最多 2 次修正预算；桌面端 `set_agent_mode` / `confirm_plan_command` / `reject_plan_command` / `rewind_checkpoint` 与前端模式选择、计划确认、检查点芯片和回退联动。
- **R3 参数化特征深度与查询**：`Feature` 增加 `Chamfer` / `Shell` / `Wedge` / `Pattern` / `Mirror` / `Sweep`，`CadDocument` 引入稳定 `FeatureId`（`F-nnn`）与命名支持，`feature_edit` 支持索引/ID/名称定位与重命名；抽壳在基础体上构造内偏移体、布尔差并沿开口面法向单次切割形成干净开口（4×3×2 盒体 t=0.2 体积 8.192）；`query_measure` / `query_topology` / `query_section` 与 `viewport_set_standard_view` / `viewport_capture` 接入查询与视图工具域；工程格式升级 v3 并兼容 v1/v2 迁移。
- **R4 生态与信任**：`harness-agent::session_db` 以 `rusqlite`（bundled）将活动会话快照、消息、时间线、多标签工作区快照、检查点文档、检查点元数据索引与归档会话统一持久化到 `sandbox/sessions/sessions.db`，并在首次打开时自动迁移旧版 `session.json`、`workspace.json`、`checkpoints/CP-*.json` 与 `archive/` JSON 文件；schema v2 增加 `checkpoint_index` 与 FTS5 `sessions_fts` 全文搜索并支持 v1 数据库自动升级重建索引，历史弹窗支持会话搜索、`VACUUM INTO` 在线备份、备份列表校验与恢复/安全回滚/删除；桌面端日志与检查点读写走 SQLite，重启后自动恢复；`viewport_capture` 通过 rustcoin3d 离屏渲染写出 `captures/capture-nnn.png`，并将 base64 data URL 以 `ChatMessage::UserImage` 注入下一轮上下文；`harness-plugin` 提供 Schema 驱动 manifest 注册、`auto` / `confirm` 审批、`echo` / `sum` 处理器、MCP manifest 转换与外部 MCP stdio 客户端传输（`mcp.rs`：newline-delimited JSON-RPC 2.0、initialize 握手、tools/list 分页、tools/call 内容与 `isError` 映射、读取线程超时、字符串 `{exe}` 展开、`shutdown_mcp_servers` 与 Drop 清理；`mcp/server.rs` 提供 `--mcp-echo-server` 内置参考 stdio 服务器），桌面端从 `sandbox/plugins` 加载。
- **草图约束、放样与路径扫掠扩展**：`crates/harness-cad/src/sketch.rs` 实现 `SketchConstraint`（parallel / perpendicular / tangent / length / distance / angle）与最小范数 Gauss-Newton 求解器；`Feature::Extrude` / `Revolve` / `PathSweep` 接入约束求解与 `constraint_<1-based index>_value` 绑定；新增 `Feature::Loft` 与 `Feature::PathSweep`（复放样 `BRepOffsetAPI_ThruSections`、匹配截面/内孔导线、`BRepShape` 布尔组合），`document/replay/loft.rs` 负责导线构造与重放；`geometry_loft` / `geometry_path_sweep` 工具、`ToolExecutor`、桌面与无头执行器、FeatureEditor（约束/路径/截面/`ruled` 编辑）和 14 个高级草图评测场景接入；`harness-eval` 扩展至 100 个场景（含约束求解与编辑、相切约束、约束绑定与回滚、放样/带孔放样/放样编辑、路径扫掠/折线路径编辑/约束绑定、约束与放样工程往返、外部 STEP 导入与标准视图/显示模式/截图及恢复）并更新基线。
- **验证证据**：`cargo check --workspace`、`npm --prefix web run build`、`cargo build --release -p desktop` 通过；`cargo run --release -p harness-eval -- --report target/eval-report.json --baseline benchmarks/baseline.json --drift-report target/eval-drift.json` 输出 `passed=100/100 verification_rate=0.930 recovery_rate=1.000 avg_tool_calls=2.710 total_tool_calls=271 total_tool_failures=38`、`baseline: match` 且零漂移。

### 11.5 设计修订后的后续任务（v2.1，待排期）

> 来源：§1.1 产品定位澄清与 design.md §1.1/§14。以下为**设计/体验任务，尚未实现**，与已完成并通过 100 场景基线的 R1–R4 能力分开跟踪；不改变既有验证门禁与基线。

1. **IA 渐进披露**：右侧 Dock 收敛为操作员主面（检查器 / 参数 / 工作区）；评测、运行时与工具注册表、MCP/插件、约束/截面/路径/内孔原始 JSON 编辑移入“高级/开发者”开关或独立模式；FeatureEditor 保留结构化微调字段，JSON 文本框默认折叠。
2. **回退心智统一**：区分特征 Undo/Redo（单步几何、保留对话、每标签 64 步）与 CP 检查点回退（时间线/消息/文档整体回退、清空 redo），在按钮、芯片与确认文案中写明范围与后果，避免同一“撤销”表述混用。
3. **审批叙事对齐**：README、design 与应用内蓝图明确审批栏 / Plan 闸门约束的是 **Agent 工具路径**（高危 IO 审批、Plan 写调用事前批准）；人类 GUI 直接编辑、undo/redo、工程存取是本地权威操作，不经 Agent 审批。
4. **验证印章措辞与意图验证路线**：UI/蓝图把 5/5 表述为“几何有效性验证”而非“设计意图正确”；规划测量、公差、最小间隙、贯通与用户验收约束等下一阶段意图/符合性检查；评测报告统一 N/A 场景与脚本化 recovery 口径（见 FR-EVL-04）。
5. **选择即目标（select→act）**：视口拾取面/边/顶点并回写为 Agent 上下文与 FeatureEditor/命令目标，优先于自由拖拽手柄，支撑“选边→圆角/开孔”这类操作员 Agent 主流程。
6. **端到端设计意图验收**：新增少量中文多步北极星任务（如安装板开孔 → 外侧边圆角 → 验证 → 审批/检查点 → 总结与下一步），按结果几何、验证、恢复与回退评判，与 100 个确定性工具链回归分开统计。
7. **文档与应用内蓝图同步**：requirements / design / README 已按 v2.1 对齐；`web/src/design/content.zh-CN.ts` 与 `content.en.ts` 的审批范围、Build/Plan 混合信任、IA 分层、验证措辞、离线定位与路线图需做对等更新（中英文键与内容同步）。



