# OpusCad / 3DExplorer

3DExplorer（远端仓库名 **OpusCad**）是一个桌面端 AI CAD Agent Harness：

- 用自然语言或其他大模型驱动参数化 B-Rep 建模，所有几何操作基于 Rust 移植的 OCCT 内核（[dogs](https://github.com/demxyuanli/dogs)）。
- 原生嵌入式实时视口（winit + wgpu，经 rustcoin3d 渲染），支持多文档标签页、自动拟合、标准视图、显示模式与离屏截图。
- 完整 Agent 协作循环：工作模式（Ask / Plan / Build / Inspect）、计划确认、统一工具结果信封、结构化自纠错、命名检查点回退、会话持久化与归档恢复。
- 确定性离线评测与回归基线：100 个场景全通过、基线对比与结构化漂移报告。

> 当前版本：`0.1.0`（本地与远端标签 `v0.1.0`、`v0.1.1`）。

---

## 核心能力

### 建模与几何内核（R3）

- 参数化特征：`box`、`cylinder`、`sphere`、`cone`、`torus`、`plate_hole`，以及布尔（cut / fuse / common）、变换、圆角 `fillet`、倒角 `chamfer`、抽壳 `shell`、楔形 `wedge`、二维草图拉伸 `extrude`、二维草图旋转 `revolve`、草图放样 `loft`、沿路径扫掠 `path_sweep`、阵列 `pattern`、镜像 `mirror`、扫掠 `sweep`。
- 草图特征：`extrude` / `revolve` / `path_sweep` 在原点平面（`xy` / `yz` / `zx`）上以闭合二维轮廓点列 (`[u, v]`) 构建实体并支持可绑定尺寸的草图约束求解（`parallel` / `perpendicular` / `tangent` / `length` / `distance` / `angle`，作用于规范化外轮廓 0-based 边/顶点，最小范数 Gauss-Newton 求解）；`extrude` 沿平面法向拉伸 `height`；`revolve` 绕位于草图平面内的原点轴（`x` / `y` / `z`）旋转 `angle_deg ∈ (0, 360]`，轮廓需位于旋转轴一侧；`loft` 在严格递增偏移的平行平面间连接 2–32 个截面（支持 `ruled` 直纹/平滑与内孔）；`path_sweep` 沿 2–64 点开放平面折线路径扫掠截面轮廓（`[a, b]` 相对路径站点：初始切线左法向与平面法向）。支持最多 16 个内孔闭环 `holes`（须严格位于外轮廓内部且互不重叠，总点数 ≤ 1024），以及 `operation` 组合方式（`fuse` 融合 / `cut` 切除 / `common` 求交；首特征仅允许 `fuse`）。支持 `feature_edit` 编辑平面、轮廓、约束、内孔、路径、截面、组合方式、尺寸/轴/角度/`ruled` 与参数绑定。
- 每个特征带稳定 `FeatureId`（`F-nnn`）与可选名称，支持按索引 / ID / 名称编辑与重命名，编辑后可完整重放历史。
- 五项验证门禁（体积、包围盒、拓扑、网格、验证状态），失败不提交文档。
- 参数化表达式与绑定：文档级命名参数支持算术、常量 `pi`、数学函数（`sqrt` / `abs` / `sin` / `cos` / `tan` / `floor` / `ceil` / `round` / `min` / `max` / `pow`）与参数引用，按依赖拓扑求值并检测循环；特征参数共 21 项可绑定到表达式：12 个标量尺寸（`width` / `depth` / `height` / `radius` / `top_radius` / `major_radius` / `minor_radius` / `hole_radius` / `distance` / `thickness` / `ltx` / `angle_deg`）、6 个向量分量（`translate_x` / `translate_y` / `translate_z` / `rotate_x` / `rotate_y` / `rotate_z`，作用于 boolean / transform / pattern / sweep）、2 个整数（`count` / `steps`，须求值为整数）与旋转轴选择器（`axis`：1 = x、2 = y、3 = z），另支持草图约束尺寸绑定 `constraint_<1-based index>_value`（作用于 extrude / revolve / path_sweep 的 length / distance / angle 约束）；修改参数即原子重放整条特征链，解绑冻结当前求值；提供 `parameter_set` / `parameter_list` / `parameter_delete` / `feature_bind` / `feature_unbind` 工具与前端“参数”Dock 编辑面板。
- 工程格式 v5：保存特征历史、稳定 ID、命名、参数定义与绑定，以及草图 `extrude` / `revolve` / `loft` / `path_sweep` 特征与约束（`constraints` / `sections` / `path` / `ruled`），并兼容 v1 / v2 / v3 / v4 自动迁移。
- 导入导出：STEP / BREP 导入、STEP / STL / OBJ / BREP 导出（导出与导入需审批）。

### 查询与视图（R3）

- 查询工具：`query_measure`（体积 / 面积 / 包围盒）、`query_topology`（面 / 边 / 顶点索引）、`query_section`（剖切截面）。
- 视口工具：7 个标准视图预设、6 种显示模式、相机复位、示例场景加载、`viewport_capture` 截图。
- 截图写入 `sandbox/captures/capture-nnn.png`，并以多模态图片注入下一轮模型上下文，形成视觉闭环。

### Agent 协作模型（R2）

- **工作模式**：`Ask`（只读问答）、`Plan`（先产出待确认计划，确认后执行）、`Build`（默认可建模）、`Inspect`（只读检查）。模式边界由 `harness-agent::mode` 统一执行，禁止工具返回明确提示且不修改文档。
- **计划确认**：Plan 模式下写工具调用进入 `PendingPlan`，前端显示计划轨；`confirm_plan` 执行并验证，`reject_plan` 丢弃。
- **统一工具结果信封**：所有工具输出 `version = 1` JSON 信封：`tool` / `ok` / `message` / `metrics` / `verification` / `history` / `hints` / `docs` / `checkpoint`（失败附 `error`）。
- **结构化自纠错**：失败信封携带 `hints`，系统提示约束最多 2 次修正尝试；超预算后改为无工具收尾总结。
- **动态上下文**：系统消息包含模式规则、活动检查点、计划摘要、最近截图、选中实体与实时工作区状态。
- **命名检查点与回退**：每个回合生成 `CP-nn`，支持时间线、对话与活动文档回退，并同步视口。

### 工作台与界面（R1）

- 精密蓝图视觉语言：Dark / Midnight / Light 三主题语义令牌、蓝图网格、验证结果、计划轨、检查点标记、等宽指标。
- Agent 会话流：按回合分组的扁平日志结构（每回合以检查点分隔线与用户提示开头，其余条目挂在同一条左侧轨道上且不使用卡片边框）；工具调用默认折叠为一行摘要（工具名、状态、验证结果、耗时）加一行结果摘要，展开后显示失败检查、指标、恢复提示与参数/输出代码块；待审批调用同时显示行内审批行与输入框上方的固定审批栏。
- 三栏布局：左侧导航（可折叠为 54px 图标轨道）、中间 Agent 会话区、右侧原生视口与五标签检查器（参数 / 特征 / 工作区 / 评测 / 运行时）。
- 多文档标签页：独立文档与撤销/重做栈（上限 64），标签与活动模型持久化。
- 完整中英文 i18n；标题栏“?”帮助弹窗包含快速上手、工具参考与应用内图文设计蓝图。
- 应用内确认栏（`InlineConfirmBar` + `useInlineConfirm`）替代原生 `window.confirm`，避免阻塞 WebView2 消息循环。

### 持久化、插件与评测（R4）

- **会话持久化（SQLite）**：所有会话状态统一存入 `sandbox/sessions/sessions.db`（`rusqlite` bundled）：`sessions` 表保存活动与归档会话快照/元数据，`messages` 与 `timeline_entries` 分表保存消息和时间线，`workspaces` 保存多标签文档工作区快照，`checkpoints` 按活动/归档作用域保存 `CP-nn` 检查点文档，`checkpoint_index` 关联索引表保存各会话检查点元数据（轮次、标签、时间线/历史长度），`sessions_fts`（FTS5 trigram）索引会话标题与消息/时间线全文，`meta` 记录 schema 版本（当前 v2）与活动会话指针；首次启动自动把旧版 `session.json`、`workspace.json`、`checkpoints/CP-*.json` 与 `archive/` 迁移进数据库并清理已迁移文件；旧版 v1 数据库自动升级并重建检查点索引与全文索引。
- **会话历史与归档**：活动会话与归档会话同为 `sessions` 表中 `archived_at` 区分的数据行，归档行拥有独立工作区与检查点作用域；支持列表、全文搜索（标题/消息内容，短查询回退 LIKE）、恢复、删除、清空与“删除当前会话”；写入、恢复与检查点替换均在 SQLite 事务中完成（`prepare_checkpoint_restore` 备份活动检查点集合以便回滚）。
- **在线备份与恢复**：历史弹窗“备份数据库”通过 `VACUUM INTO` 将一致性快照写入 `sandbox/exports/session-backup-<时间戳>.db`，并校验备份完整性（`PRAGMA integrity_check`）与会话/归档/检查点计数；弹窗底部“数据库备份”列表展示每个备份（含自动生成的 `session-pre-restore-*.db` 安全备份）的有效性、计数与时间，可在确认后恢复备份（恢复前自动写入安全备份、通过 SQLite 在线备份 API 替换活动数据库并保留旧版 schema 自动升级、重新加载会话/工作区/检查点并同步视口，失败时回滚到安全备份）或删除备份。
- **对话导出**：将当前会话完整导出为 Markdown 到 `sandbox/exports/conversation-<时间戳>-<轮次>.md`。
- **插件 SDK 与 MCP stdio**：`sandbox/plugins/*.json` 通过 Schema-driven manifest 注册新工具与 `auto` / `confirm` 审批策略，不修改 Agent 主循环；提供 `echo` / `sum` 处理器与 MCP `tools/list` manifest 转换桥；`format = "3dexplorer-mcp-server"` 配置启动外部 MCP stdio 子进程，完成 `initialize` / `tools/list` / `tools/call` 握手并桥接为 `mcp_<server>_<tool>` 插件工具（默认 `confirm` 审批、超时、关闭清理，`command`/`args` 支持 `{exe}` 占位符），内置 `--mcp-echo-server` 确定性参考服务器。
- **评测与基线**：`harness-eval` 提供 100 个确定性场景（基础特征、编辑重放与回滚、导入导出、故障恢复、R3/R4 工具域、草图拉伸/旋转与多内孔/切除/求交、草图约束求解/绑定/恢复、放样与路径扫掠、标量/向量/整数/旋转轴/约束尺寸参数绑定、外部 STEP 导入与标准视图/显示模式/截图及恢复、会话归档与恢复回滚、搜索索引与在线备份、备份校验/恢复/安全回滚/删除生命周期、外部 MCP stdio 工具/拒绝/错误恢复），生成 JSON 报告、基线对比漂移报告，并可在桌面 Evaluation 面板直接运行。

---

## 架构

```mermaid
flowchart TB
    subgraph UI["React + TypeScript (web/) - Vite"]
        A["App / Timeline / Composer"]
        B["Parameters / FeatureEditor / Workspace / Eval"]
        C["i18n (en / zh-CN) + Help + Design Blueprint"]
    end

    subgraph Host["Tauri v2 Desktop Host (apps/desktop)"]
        H1["agent_host: commands / jobs / provider"]
        H2["viewport_tools: ViewportTools + ApprovalRegistry"]
        H3["document / session_commands / sandbox"]
        H4["viewport host thread (winit + wgpu)"]
    end

    subgraph Crates["Rust Workspace Crates"]
        CA["harness-agent<br/>mode / runner / envelope / context / session_store / plugin dispatch"]
        CAI["harness-ai<br/>OpenAI / DeepSeek compatible + LocalProvider"]
        CC["harness-cad<br/>Feature / CadDocument / expr / parameters / sketch constraints / replay / project v5"]
        CV["harness-viz<br/>viewport / scenes / cad bridge"]
        CP["harness-plugin<br/>manifest / MCP stdio / registry / handlers"]
        CE["harness-eval<br/>100 scenarios / baseline / drift report"]
    end

    DOGS["dogs<br/>Rust OCCT B-Rep kernel (sibling repo)"]
    R3D["rustcoin3d / wgpu<br/>renderer"]

    UI -->|invoke commands / events| Host
    Host --> CA
    Host --> CV
    Host --> CE
    CA --> CAI
    CA --> CC
    CA --> CP
    CE --> CA
    CE --> CC
    CC --> DOGS
    CV --> R3D
    CV --> CC
```

依赖方向严格单向：`desktop -> harness-agent -> harness-ai / harness-cad`，`desktop -> harness-viz -> harness-cad`，`desktop -> harness-eval -> harness-agent / harness-ai / harness-cad`。

### Workspace 组成

| 路径 | 职责 |
|---|---|
| `crates/harness-ai` | 模型提供方适配：OpenAI / DeepSeek 兼容流式与非流式 API、SSE 解析、配置合并与环境变量回退、连接探测 |
| `crates/harness-agent` | Agent 循环、工具目录与参数校验、模式策略、计划确认、检查点回退、统一信封、动态上下文、SQLite 会话持久化/全文搜索/在线备份与归档、对话 Markdown 导出、本地确定性意图解析 |
| `crates/harness-cad` | `CadSpec` / `Feature` / `CadDocument` / 表达式求值 / 参数依赖与绑定 / 草图约束求解 / 草图拉伸、旋转、放样与路径扫掠 / 重放 / 五项验证 / 查询 / 工程 v5 IO，桥接 dogs B-Rep 内核 |
| `crates/harness-viz` | 视口渲染线程、显示模式、场景与 CAD 构建结果呈现桥接、离屏截图 |
| `crates/harness-plugin` | 插件 manifest 校验与注册、审批策略、示例处理器、MCP manifest 转换、外部 MCP stdio 客户端传输与参考服务器 |
| `crates/harness-eval` | 无头工具执行器、确定性场景提供方与故障注入、100 场景验证、报告与基线漂移 CLI |
| `apps/desktop` | Tauri v2 桌面宿主：窗口/无边框标题栏能力、命令注册、Agent 线程、视口宿主线程、沙箱与平台对话框 |
| `web` | React 19 + TypeScript + Vite 前端工作台 |
| `data/occ` | STEP / OBJ 示例模型（由 Git LFS 管理） |
| `docs` | `requirements.md` 需求规格与 `design.md` 详细设计（模块、协议、状态流、测试与实施记录） |
| `benchmarks` | `baseline.json` 100 场景回归基线 |

---

## 环境要求

- **操作系统**：当前原生视口、文件对话框与文件夹打开均面向 Windows（非 Windows 平台编译路径返回明确错误）。Web 前端本身跨平台。
- **Rust**：stable 工具链（通过 `rust-toolchain` 之外的标准 Cargo workspace 构建；已验证 rustc 1.100.1）。
- **Node.js**：18+（已验证 v24.12.0）与 npm。
- **Git LFS**：必须安装，`data/occ/**` 下模型由 LFS 指针管理。
- **WebView2 Runtime**：Windows 10/11 通常已内置。
- **外部几何内核 `dogs`**：`crates/harness-cad/Cargo.toml` 通过相对路径 `../../../dogs/crates/...` 引用，必须将 `dogs` 仓库克隆为 `3DExplorer` 的**同级目录**。

```text
D:\source\repos\
├── 3DExplorer\      <- 本仓库
└── dogs\            <- https://github.com/demxyuanli/dogs
```

---

## 快速开始

```powershell
# 1. 克隆仓库（包含 LFS 模型）
git clone https://github.com/demxyuanli/OpusCad.git 3DExplorer
cd 3DExplorer
git lfs pull

# 2. 克隆同级 dogs 仓库
git clone https://github.com/demxyuanli/dogs.git ..\dogs

# 3. 构建前端（必须先于桌面端，tauri.conf.json 的 frontendDist 指向 web/dist）
npm --prefix web install
npm --prefix web run build

# 4. 编译并启动桌面 Release
cargo build --release -p desktop
.\target\release\3dexplorer.exe
```

开发期检查：

```powershell
cargo check --workspace
npm --prefix web run build
```

> 仅需前端热更新时可运行 `npm --prefix web run dev`；桌面端仍读取构建好的 `web/dist`。

---

## 模型提供方配置

应用支持两种模式：

1. **LocalProvider（默认）**：完全离线的确定性规划器，用英文提示解析基础建模/编辑/工程/视图指令，不需要网络或 API Key。
2. **OpenAI 兼容提供方**：支持 OpenAI 与 DeepSeek 端点、流式工具调用与推理内容回传。

### 环境变量

| 变量 | 说明 |
|---|---|
| `THREED_EXPLORER_API_KEY` / `OPENAI_API_KEY` | OpenAI 兼容 API Key |
| `DEEPSEEK_API_KEY` | 当上述 Key 缺失时使用 DeepSeek Key，并自动切换 `base_url = https://api.deepseek.com`、`model = deepseek-flash` |
| `THREED_EXPLORER_BASE_URL` / `OPENAI_BASE_URL` | 自定义端点 |
| `THREED_EXPLORER_MODEL` / `OPENAI_MODEL` | 模型名 |

优先级：已保存的非空 `api_key` 优先；否则回退到环境变量，并在字段仍为默认值时切换到对应环境预设（如 DeepSeek）。也可在界面中打开模型提供方设置进行编辑与“测试连接”。

- 提供方配置落盘：`%APPDATA%\com.explorer.threed\provider.json`
- 日志/调试开关：设置 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222` 后启动 release 可执行文件，可通过 WebView2 CDP 检查前端状态；部分冒烟流程依赖此端口。

---

## 使用说明

### 工作模式

顶部 Agent 头部提供模式选择器：

| 模式 | 行为 |
|---|---|
| **Ask** | 只读问答，写工具被拒绝且不修改文档 |
| **Plan** | 写工具先生成待确认计划；确认后执行，拒绝后丢弃 |
| **Build** | 默认，允许建模、编辑、导入导出（按工具风险审批） |
| **Inspect** | 只读检查，允许测量 / 拓扑 / 剖切 / 视图工具 |

### 提示示例

LocalProvider 离线可解析的英文示例（确定性意图解析，覆盖原始体、布尔、变换、圆角、特征编辑、工程保存/加载、导出/导入、视图与撤销/重做）：

```text
Create a box 4 x 3 x 2
Cut a cylinder radius 0.8 height 4 offset 2 1.5 0
Translate the active shape by 1 0 0
Fillet edge 0 radius 0.2
Edit feature 1 height 5
Save project as demo
Load project demo
Export STEP as model
Import step model.step
Show history
Undo / Redo
Switch to wireframe
Reset camera
Show the PBR sphere showcase
```

倒角 / 抽壳 / 楔形 / 草图拉伸 `geometry_extrude` / 草图旋转 `geometry_revolve` / 草图约束 / 放样 `geometry_loft` / 路径扫掠 `geometry_path_sweep` / 阵列 / 镜像 / 扫掠、查询（`query_measure` / `query_topology` / `query_section`）、标准视图与截图（`viewport_capture`）、参数表达式与绑定（`parameter_set` / `parameter_list` / `parameter_delete` / `feature_bind` / `feature_unbind`）等扩展工具由 Agent 工具目录直接暴露（40 个内置工具），需配置 OpenAI 兼容模型后通过自然语言调用；接入真实模型后可直接使用中文多轮任务（如“创建一把锤子”“测量当前模型体积”“把圆角改到 0.3 并重放”“把矩形草图拉伸 2”“给轮廓加平行和长度约束并绑定到参数”“放样两个截面”“沿路径扫掠一个方形截面”）。前端“参数”Dock 提供文档参数列表、表达式编辑与特征参数绑定/解绑表单，FeatureEditor 支持编辑草图平面、轮廓点、约束 JSON、内孔、路径点、放样截面、拉伸高度、旋转轴、旋转角度与 `ruled`，并按特征类型枚举可绑定参数（标量、向量分量、整数、旋转轴与约束尺寸）。

### 检查点、历史与归档

- 每轮对话自动生成 `CP-nn` 检查点，时间线中显示检查点芯片；在检查点芯片或回退入口可将时间线、消息与活动文档恢复到该检查点。
- Agent 头部“历史”按钮打开会话历史弹窗：搜索活动与归档会话、归档当前会话、刷新归档列表、恢复、删除、清空归档、在线备份会话数据库。恢复会校验会话、工作区与活动模型，并在失败时回滚。
- Agent 头部“导出对话”把当前会话导出为 Markdown 到沙箱 `exports/`。

### 沙箱与数据目录

运行时数据位于应用数据目录下的 `sandbox/`（Windows 默认 `%APPDATA%\com.explorer.threed\sandbox`）：

```text
sandbox/
├── exports/      # 导出模型与对话 Markdown、会话数据库备份、评测报告
├── imports/      # 导入的 STEP / BREP 源文件
├── projects/     # 工程 .3dxproj（v5）
├── captures/     # viewport_capture 截图 capture-nnn.png
├── plugins/      # 插件 manifest *.json
└── sessions/
    └── sessions.db   # SQLite: sessions / messages / timeline_entries / workspaces / checkpoints / checkpoint_index / sessions_fts / meta
```

### 插件示例

在 `sandbox/plugins/` 下放置 JSON manifest 即可注册新工具（支持 `auto` / `confirm` 风险策略，内置 `echo` 与 `sum` 处理器）：

```json
{
  "format": "3dexplorer-tool-plugin",
  "name": "sample",
  "version": 1,
  "description": "Sample math tools",
  "tools": [
    {
      "name": "plugin_sum",
      "description": "Sum two numbers",
      "risk": "auto",
      "handler": "sum",
      "parameters": {
        "type": "object",
        "properties": {
          "a": { "type": "number" },
          "b": { "type": "number" }
        },
        "required": ["a", "b"]
      }
    }
  ]
}
```

（`format` 默认值来自 `crates/harness-plugin/src/lib.rs` 的 `PLUGIN_FORMAT`；风险策略为 `auto` / `confirm`；内置处理器为 `echo` 与 `sum`。）

### 外部 MCP stdio 服务器示例

在 `sandbox/plugins/` 下放置 MCP server 配置即可在启动时拉起外部 stdio 子进程并动态注册工具（默认 `confirm` 审批，`command` 与 `args` 中的 `{exe}` 会展开为当前可执行文件路径）：

```json
{
  "format": "3dexplorer-mcp-server",
  "name": "demo",
  "command": "{exe}",
  "args": ["--mcp-echo-server"],
  "env": {},
  "cwd": null,
  "risk": "confirm",
  "timeout_ms": 8000
}
```

该示例使用内置确定性参考服务器（工具 `echo` / `sum`，规范名 `mcp_demo_echo` / `mcp_demo_sum`）；真实 MCP 服务器只需将 `command` / `args` 指向其可启动命令，客户端按 newline-delimited JSON-RPC 2.0 完成 `initialize` 握手、`tools/list` 发现与 `tools/call` 调用，并在关闭或进程退出时清理子进程。

---

## 评测与回归基线

命令行运行全部 100 个确定性场景，并与基线对比：

```powershell
cargo run --release -p harness-eval -- `
  --report target/eval-report.json `
  --baseline benchmarks/baseline.json `
  --drift-report target/eval-drift.json
```

- 当前基线期望输出：

```text
summary: passed=100/100 verification_rate=0.930 recovery_rate=1.000 avg_tool_calls=2.710 total_tool_calls=271 total_tool_failures=38
baseline: match (benchmarks/baseline.json)
drift report: target/eval-drift.json (8 metric(s), 100 scenario(s))
```

- 更新基线（会改写 `benchmarks/baseline.json`，仅在确认行为变更符合预期时使用）：

```powershell
cargo run --release -p harness-eval -- --update-baseline benchmarks/baseline.json
```

完整 CLI：`harness-eval [--report PATH] [--baseline PATH] [--update-baseline PATH] [--drift-report PATH]`（`--drift-report` 必须同时指定 `--baseline`）。桌面 Evaluation 面板可运行同一套场景并将报告保存到沙箱 `exports/`。

评测场景覆盖：

- 基础 18 场景：原始体、布尔、圆角、特征编辑重放与失败回滚、工程保存/加载/v1 迁移、导入工程重放、STEP 导出往返、拒绝导出的阻断、变换、撤销/重做、参数错误与注入故障恢复。
- 扩展 35 场景：倒角 / 抽壳 / 楔形 / 阵列 / 镜像 / 扫掠的正向、编辑重放与参数恢复；按 `FeatureId` / 名称编辑与重命名；测量 / 拓扑 / 剖切查询及恢复；标准视图、截图及恢复；外部 STEP 导入后 iso/front 视图切换与截图及缺失路径恢复；`shaded_with_edges` / `wireframe` / `hidden_line` 显示模式切换；插件工具与参数恢复。
- 会话存储 5 场景：归档/列表/恢复/删除往返、检查点清理失败与备份读取失败回滚、旧版单文件归档兼容与非法 id 守卫、FTS/短查询搜索与检查点元数据索引、在线备份与删除索引清理、备份列表校验与恢复/安全回滚/删除生命周期。
- 外部 MCP stdio 3 场景：握手/工具发现与调用/确认审批/关闭清理、拒绝后不执行、非法参数错误恢复。
- 参数化表达式 8 场景：表达式驱动特征绑定与动态重放、参数循环/绑定编辑/引用删除守卫、绑定错误恢复、v5 工程保存加载后参数重算、transform 向量分量绑定与向量编辑守卫、pattern `count` 整数绑定与小数拒绝、revolve `axis` 选择器绑定与非法/平面外轴回滚、sweep `steps` 小数错误 `floor()` 重试恢复。
- 草图拉伸与旋转 17 场景：`extrude` 首特征与编辑重放、`extrude` 融合到活动模型、`revolve` 首特征与角度编辑重放、退化轮廓与非法旋转轴错误恢复、含 `revolve` 的 v5 工程保存重载、`extrude` 高度与 `revolve` `angle_deg` 参数绑定重放、带内孔拉伸与旋转、内孔编辑替换与清空、拉伸切除与求交、外轮廓外内孔错误恢复。
- 高级草图 14 场景：约束求解（平行/垂直/长度/距离）与约束编辑重放、相切约束、约束尺寸参数绑定/编辑守卫/解绑、非相邻相切错误恢复、放样/放样编辑/带孔放样/非法截面顺序恢复、路径扫掠/折线路径编辑/路径扫掠约束绑定、约束与放样 v5 工程保存重载。

---

## 调试

- **WebView2 CDP**：见上文环境变量，端口 `9222`。
- **前端构建产物**：`web/dist/`；`web/src/styles.css` 按层叠顺序导入 `web/src/styles/*.css`。
- **样式/模块拆分校验技巧**：拆分 CSS 文件前后比对 Vite 产物 `web/dist/assets/index-*.css` 的 SHA-256，应完全一致。
- **单独查看视口状态**：桌面窗口右侧为原生嵌入视口，前端通过 `get_viewport_status` 合并宿主状态与多标签文档状态。

---

## 开发约定

- **单文件行数纪律**：自研 `.rs` / `.ts` / `.tsx` / `.css` 源文件保持 `< 800` 行；超过则按职责拆分子模块并在 `docs/design.md` 同步记录。
- **中英文对齐**：新增界面文案必须同时更新 `web/src/i18n/en.ts` 与 `zh-CN.ts`（`MessageKey` 类型约束）；设计蓝图内容同步更新 `web/src/design/content.en.ts` 与 `content.zh-CN.ts`。
- **无阻塞对话框**：前端禁止使用 `window.confirm` / `alert` 等原生阻塞弹窗，统一使用 `InlineConfirmBar` + `useInlineConfirm`。
- **文档与令牌同步**：功能或界面变更同步更新 `docs/`、应用内帮助/设计蓝图，以及 `.commandcode/design/` 下的设计系统令牌文档（`design-system.md` / `design-system.html`）。
- **重构保持行为不变**：优先语义等价地拆分/迁移，保留初始化与错误文案；拆分后必须通过编译、前端构建、评测 `100/100` 与 `baseline: match`。
- **验证命令汇总**：

```powershell
cargo check --workspace
npm --prefix web run build
cargo build --release -p desktop
cargo run --release -p harness-eval -- --baseline benchmarks/baseline.json --drift-report target/eval-drift.json
```

---

## 文档

- [docs/requirements.md](docs/requirements.md)：需求规格、非功能需求、验收场景、R1–R4 实施记录。
- [docs/design.md](docs/design.md)：完整设计文档（模块职责、Agent 循环、工具协议、状态与数据流、视口、样式体系、评测、阶段演进与验证记录）。
- 应用内帮助：标题栏 `?` 图标 → “快速上手” / “工具参考” / “设计蓝图 v2.0”。

---

## 许可

Workspace 声明为 MIT（见 `Cargo.toml` 的 `license = "MIT"`）。外部依赖 `dogs` 的许可与使用要求请以该仓库说明为准。
