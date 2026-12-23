import type { DesignBlock } from "../design/types";
import type { Locale } from "../i18n";

export interface HelpGuideSection {
  id: string;
  kicker: string;
  title: string;
  summary: string;
  blocks: DesignBlock[];
}

export interface HelpGuideContent {
  kicker: string;
  title: string;
  summary: string;
  sections: HelpGuideSection[];
}

const zhCN: HelpGuideContent = {
  kicker: "应用帮助 / 快速上手",
  title: "3DExplorer 使用指南",
  summary:
    "3DExplorer 是一个基于 dogs B-Rep 内核与 rustcoin3d 视口的 AI CAD 智能体工作台。本页带你走完建模、审批、特征编辑、文件交换与评测的主流程。",
  sections: [
    {
      id: "start",
      kicker: "01 / START",
      title: "六步完成一次完整建模",
      summary: "从配置模型到保存工程，每一步都对应工作台中的一个可见区域。",
      blocks: [
        {
          kind: "lead",
          text: "核心原则：自然语言由智能体转换为工具调用；几何变更经 dogs 内核执行，并通过五项验证后才会提交到文档与视口。所有文件访问都限制在沙箱目录内。",
        },
        {
          kind: "steps",
          items: [
            {
              index: "01",
              tag: "配置",
              title: "配置模型提供方",
              body: "打开左侧栏底部的“模型提供方”，选择 OpenAI 兼容模式并填写 Base URL、模型与 API Key，可先用“测试连接”探测。未配置时使用本地确定性回退，只能解析固定的英文提示。",
            },
            {
              index: "02",
              tag: "描述",
              title: "用自然语言描述任务",
              body: "在 Agent 面板选择工作模式（问答 / 规划 / 建模 / 检查，默认建模），再在输入框描述模型或修改需求，例如“Create a box 4 x 3 x 2”“Chamfer edge 0 distance 0.2”或“Measure the model”。规划模式会先给出计划，确认后才写入文档；智能体会流式展示推理、执行计划、检查点与工具调用行（默认折叠为一行摘要，可展开查看参数与输出）。",
            },
            {
              index: "03",
              tag: "审批",
              title: "处理审批",
              body: "导入、导出、工程保存与加载属于需要确认的工具：智能体会暂停，并在输入框上方显示审批栏，也可在工具行内批准或拒绝，超时时间为 300 秒。",
            },
            {
              index: "04",
              tag: "特征",
              title: "查看并编辑参数化特征",
              body: "打开“参数”Dock，顶部可新增/编辑/删除文档参数表达式并查看求值结果与绑定列表；在特征树中选择特征（按索引、稳定 FeatureId 或名称定位），可编辑原始体、布尔、变换、圆角、倒角、抽壳、草图拉伸/旋转（轮廓、内孔、约束与路径）、放样截面、路径扫掠、阵列、镜像、扫掠等参数并重命名，也可将标量尺寸、向量分量（平移/旋转）、整数（阵列数量/扫掠步数）、旋转轴选择器或草图约束尺寸（constraint_<index>_value）绑定到参数表达式，修改参数后整条特征链原子重放，解绑时冻结当前求值。重放成功后显示五项验证与体积、面积指标；失败则保持原状态。可用 Query 工具测量、查看面边拓扑或按轴剖切，也可切换标准视图或调用视口截图。",
            },
            {
              index: "05",
              tag: "文件",
              title: "保存、导出与重新加载",
              body: "在“工作区”Dock 导入 STEP / BREP、保存或加载 .3dxproj 工程、打开沙箱目录。工程文件（格式 v5）保存完整特征历史、草图拉伸/旋转/放样/路径扫掠特征（含约束、内孔与组合操作）、命名参数表达式与特征绑定，重新加载时按历史重放。",
            },
            {
              index: "06",
              tag: "评测",
              title: "运行评测确认回归",
              body: "在“评测”Dock 运行离线基准场景，查看通过数、验证通过率、恢复率与工具调用统计，并可将报告保存到沙箱 exports 目录。",
            },
          ],
        },
      ],
    },
    {
      id: "workbench",
      kicker: "02 / WORKBENCH",
      title: "界面区域与职责",
      summary: "四个区域围绕 3D 视口协作，每个区域只承担一项清晰职责。",
      blocks: [
        {
          kind: "cards",
          columns: 2,
          items: [
            {
              tag: "左侧栏",
              title: "快捷入口",
              body: "快捷提示、CAD 内核原始体、rustcoin3d 示例场景；底部提供模型提供方与设置入口，并可一键折叠隐藏侧边栏。",
            },
            {
              tag: "任务流",
              title: "智能体任务流",
              body: "展示用户提示、执行计划、折叠推理、工具调用参数与输出、审批卡片；输入框支持多行输入，顶部显示新会话与状态。",
            },
            {
              tag: "视口",
              title: "3D 视口",
              body: "rustcoin3d wgpu 原生视口，搭配文档标签页、撤销 / 重做、显示模式切换与重置视图工具栏。",
            },
            {
              tag: "Dock",
              title: "面板 Dock",
              body: "在检查器、参数、工作区、评测、运行时与工具之间切换，不常驻占用额外入口。",
            },
            {
              tag: "标题栏",
              title: "帮助图标",
              body: "标题栏右侧、窗口控制按钮之前的“?”图标可随时打开帮助弹窗，内含快速上手、工具参考与设计蓝图 v2.0 三个主题；点击遮罩或按 Esc 关闭。",
            },
          ],
        },
      ],
    },
    {
      id: "viewport",
      kicker: "03 / VIEWPORT & APPEARANCE",
      title: "视口操作与外观设置",
      summary: "这些操作完全在本地完成，无需模型提供方。",
      blocks: [
        {
          kind: "bullets",
          items: [
            "视口操作：拖拽旋转视角，滚轮缩放，点击模型表面拾取实体，检查器会显示当前选中项。",
            "显示模式：在视口工具栏切换着色 + 边线、着色、线框、隐藏线、平面着色、平面着色 + 边线。",
            "撤销与重做：工具栏按钮与文档历史同步；每个文档标签页维护独立的撤销栈。",
            "检查点与回退：每个 Agent 回合生成命名检查点（CP-nn），时间线芯片与提交器显示当前检查点；回退会恢复该回合开始前的对话、时间线与活动文档，并支持重启后从 sandbox/sessions/sessions.db（SQLite）恢复。",
            "会话历史与归档：会话快照、消息、时间线、多标签文档工作区与检查点统一保存在 sandbox/sessions/sessions.db（SQLite），检查点元数据写入独立关联索引表，会话标题与消息内容通过 FTS5 全文索引支持搜索。Agent 头部“历史”按钮打开会话历史弹窗，可搜索活动与归档会话标题/消息内容、把当前对话、工作区与检查点归档为数据库归档行、恢复某个归档会话（对话、标签页模型与检查点一并还原并同步视口）、删除单个归档或清空全部归档，也可“删除当前会话”直接清空活动会话记录（保留 CAD 文档、工作区与检查点）；“备份数据库”通过 VACUUM INTO 把一致性快照备份到 sandbox/exports/session-backup-*.db 并校验完整性，弹窗底部备份列表会显示每个快照的有效性与计数，可在确认后恢复某个备份（恢复前自动写入 session-pre-restore-*.db 安全备份并同步刷新会话、工作区与视口）或删除备份；点击“新建会话”时非空对话也会自动归档，避免直接丢失；旧版 JSON 会话、工作区、检查点与归档文件会在首次启动时自动迁移进 SQLite，旧版数据库自动升级并重建索引。",
            "查询与视图：query.measure 返回体积/面积/质心/包围盒，query.topology 列出面边索引，query.section 做轴对齐剖切；viewport.set_standard_view 提供 7 个标准预设，viewport.capture 生成 captures/capture-nnn.png 并把截图送入多模态上下文。",
            "外观与语言：左侧栏“设置”可切换 English / 简体中文、深色 / 午夜蓝 / 浅色主题，并调整强调色、字号与字体族。",
            "模型树与 B-Rep 属性：检查器 Dock 显示场景树、特征列表（含 ID/名称）、体积、表面积、包围盒、拓扑计数与网格统计。",
          ],
        },
      ],
    },
    {
      id: "faq",
      kicker: "04 / FAQ",
      title: "常见问题",
      summary: "遇到问题时可以先检查以下四种情况。",
      blocks: [
        {
          kind: "cards",
          columns: 2,
          items: [
            {
              tag: "APPROVAL",
              title: "工具行停在“需要审批”",
              body: "文件导入、导出与工程保存 / 加载默认标记为需要确认。请在输入框上方审批栏或工具行内点击批准 / 拒绝；请求超时或已被处理后再次点击会提示失效。",
            },
            {
              tag: "ROLLBACK",
              title: "特征编辑为什么失败？",
              body: "尺寸、半径、高度等参数必须为有效正数。重放任意一步失败时，整个编辑会被拒绝，文档与视口保持修改前状态，并返回失败原因。",
            },
            {
              tag: "LOCAL",
              title: "中文提示没有响应本地规划器",
              body: "本地确定性回退只理解固定的英文表达；请配置 OpenAI 兼容模型（如 DeepSeek）以处理中文与开放式需求。",
            },
            {
              tag: "IMPORT",
              title: "STEP / BREP 导入失败",
              body: "先通过“工作区”Dock 的“导入文件”把模型复制到沙箱 imports 目录，再让智能体导入；文件访问不会超出沙箱目录。",
            },
          ],
        },
        {
          kind: "callout",
          tone: "accent",
          title: "想了解完整设计？",
          text: "“设计蓝图”主题描述了 AI CAD Agent Harness v2.0 的视觉语言、Agent 协作模型、参数化特征深度、命名参数表达式与特征绑定、草图拉伸/旋转（含多内孔与切除/求交）、草图约束求解、放样与路径扫掠、生态扩展与四阶段实施记录；R1–R4、参数表达式/绑定（标量/向量/整数/旋转轴/约束尺寸）、草图约束与草图驱动特征均已实现并通过 97 场景评测基线验证。",
        },
      ],
    },
  ],
};

const en: HelpGuideContent = {
  kicker: "App help / Quick start",
  title: "3DExplorer user guide",
  summary:
    "3DExplorer is an AI CAD agent workbench built on the dogs B-Rep kernel and the rustcoin3d viewport. This page walks through modeling, approvals, feature editing, file exchange, and evaluation.",
  sections: [
    {
      id: "start",
      kicker: "01 / START",
      title: "Six steps to a complete modeling pass",
      summary:
        "From provider setup to saving a project, each step maps to a visible area of the workbench.",
      blocks: [
        {
          kind: "lead",
          text: "Core principle: natural language is turned into tool calls by the agent; geometry changes run through the dogs kernel and are committed to the document and viewport only after the five verification checks pass. All file access stays inside the sandbox directory.",
        },
        {
          kind: "steps",
          items: [
            {
              index: "01",
              tag: "SETUP",
              title: "Configure the model provider",
              body: "Open Model provider at the bottom of the sidebar, choose OpenAI-compatible, and fill in Base URL, model, and API key; use Test connection to probe. Without configuration the local deterministic fallback parses fixed English prompts only.",
            },
            {
              index: "02",
              tag: "PROMPT",
              title: "Describe the task in natural language",
              body: "Pick a work mode in the Agent panel (Ask / Plan / Build / Inspect, default Build), then type a model or edit request in the composer, such as \"Create a box 4 x 3 x 2\", \"Chamfer edge 0 distance 0.2\", or \"Measure the model\". Plan mode proposes a plan and waits for confirmation before writing; the agent streams reasoning, execution plan, checkpoints, and tool call cards.",
            },
            {
              index: "03",
              tag: "APPROVAL",
              title: "Handle approvals",
              body: "Import, export, project save, and project load require confirmation: the agent pauses and shows the approval bar above the composer, and you can also approve or reject inside the tool row. Requests time out after 300 seconds.",
            },
            {
              index: "04",
              tag: "FEATURES",
              title: "Inspect and edit parametric features",
              body: "Open the Parameters dock to add, edit, or delete named document parameters with expressions, see evaluated values and active bindings, and select a feature in the tree (by index, stable FeatureId, or name) to edit primitive, boolean, transform, fillet, chamfer, shell, sketch extrude/revolve (profile, holes, constraints, path), loft sections, path sweep, pattern, mirror, sweep parameters or rename it. Scalar dimensions, vector components (translate/rotate), integers (pattern count / sweep steps), the revolve axis selector, and dimensional sketch constraints (constraint_<index>_value) can be bound to parameter expressions so changing a parameter atomically replays the feature chain and unbinding freezes the evaluated value. A successful replay shows the five verification checks plus volume and area; a failure keeps the previous state. Use Query tools to measure, list face/edge topology, or slice with an axis plane, and switch standard views or capture the viewport.",
            },
            {
              index: "05",
              tag: "FILES",
              title: "Save, export, and reload",
              body: "Use the Workspace dock to import STEP / BREP, save or load .3dxproj projects, and open the sandbox folders. Project files (format v5) store the full feature history, sketch extrude/revolve/loft/path_sweep features (including optional constraints, inner holes, sections, paths, ruled options, and combine operations), named parameter expressions, and feature bindings, and replay them on load.",
            },
            {
              index: "06",
              tag: "EVAL",
              title: "Run evaluation to confirm no regressions",
              body: "Run the offline benchmark suite in the Evaluation dock to inspect passed scenarios, verification rate, recovery rate, and tool call counts, then save the report to the sandbox exports folder.",
            },
          ],
        },
      ],
    },
    {
      id: "workbench",
      kicker: "02 / WORKBENCH",
      title: "Workbench regions and responsibilities",
      summary: "Four regions cooperate around the 3D viewport; each region has one clear job.",
      blocks: [
        {
          kind: "cards",
          columns: 2,
          items: [
            {
              tag: "SIDEBAR",
              title: "Prompt and asset shortcuts",
              body: "Prompt starters, CAD kernel primitives, and rustcoin3d example scenes; the footer holds Provider and Settings entries. The sidebar can be collapsed out of the layout.",
            },
            {
              tag: "AGENT",
              title: "Agent task stream",
              body: "Shows user prompts, execution plans, collapsed reasoning, tool arguments and output, and approval cards. The composer supports multi-line input; the header shows the session and status.",
            },
            {
              tag: "VIEWPORT",
              title: "3D viewport",
              body: "Native rustcoin3d wgpu viewport with document tabs, undo / redo, display mode selector, and reset view actions.",
            },
            {
              tag: "DOCK",
              title: "Dock panel",
              body: "Switches between Inspector, Parameters, Workspace, Evaluation, and Runtime and tools without permanently occupying extra space.",
            },
            {
              tag: "TITLEBAR",
              title: "Help icon",
              body: "The ? icon in the titlebar, just before the window controls, opens the Help dialog at any time. It hosts Quick start, Tool reference, and the Design blueprint v2.0 topics; click the backdrop or press Esc to close.",
            },
          ],
        },
      ],
    },
    {
      id: "viewport",
      kicker: "03 / VIEWPORT & APPEARANCE",
      title: "Viewport controls and appearance",
      summary: "These actions run entirely locally and need no model provider.",
      blocks: [
        {
          kind: "bullets",
          items: [
            "Viewport controls: drag to orbit, scroll wheel to zoom, click a surface to pick an entity; the Inspector shows the current selection.",
            "Display modes: switch in the viewport toolbar between Shaded + Edges, Shaded, Wireframe, Hidden Line, Flat, and Flat + Edges.",
            "Undo and redo: toolbar buttons stay in sync with document history; each document tab keeps its own undo stack.",
            "Checkpoints and rewind: each agent turn creates a named checkpoint (CP-nn); checkpoint chips show the active turn and rewinding restores the conversation, timeline, and active document to the start of that turn, including after restart from sandbox/sessions/sessions.db (SQLite).",
            "Session history and archive: session snapshots, messages, timelines, multi-tab document workspaces, and checkpoints are stored in sandbox/sessions/sessions.db (SQLite), with checkpoint metadata in a dedicated relational index table and titles/message content searchable through FTS5. The History button in the Agent header opens the session history dialog to search active and archived sessions, archive the active conversation, workspace, and checkpoints as a database archive row, restore an archived session (conversation, tab models, and checkpoints together with viewport sync), delete one archive, or clear all archives; Delete active clears only the active conversation while keeping CAD documents, workspace, and checkpoints; Backup database writes a consistent VACUUM INTO snapshot to sandbox/exports/session-backup-*.db and verifies its integrity, and the backup list at the bottom of the dialog shows validation status and counts so a backup can be restored after confirmation (a session-pre-restore-*.db safety copy is created first and the session, workspace, and viewport are refreshed) or deleted; clicking New session also auto-archives a non-empty conversation so it is not lost; legacy JSON session, workspace, checkpoint, and archive files are migrated into SQLite on first launch and older databases are upgraded with index rebuilds.",
            "Query and views: query.measure returns volume/area/centroid/bounding box, query.topology lists face and edge indices, query.section slices with an axis plane; viewport.set_standard_view offers 7 presets and viewport.capture writes captures/capture-nnn.png and feeds the image into multimodal context.",
            "Appearance and language: Settings in the sidebar switches English / Simplified Chinese, Dark / Midnight / Light themes, and adjusts accent color, font size, and font family.",
            "Model tree and B-Rep properties: the Inspector dock shows the scene tree, feature list (with ids and names), volume, surface area, bounding box, topology counts, and mesh statistics.",
          ],
        },
      ],
    },
    {
      id: "faq",
      kicker: "04 / FAQ",
      title: "Frequently asked questions",
      summary: "When something stalls, check these four situations first.",
      blocks: [
        {
          kind: "cards",
          columns: 2,
          items: [
            {
              tag: "APPROVAL",
              title: "A tool row stays on approval required",
              body: "File import, export, and project save / load are marked confirmation required. Approve or reject in the bar above the composer or inside the tool row; a stale request reports that it is no longer pending.",
            },
            {
              tag: "ROLLBACK",
              title: "Why did a feature edit fail?",
              body: "Dimensions, radii, and heights must be valid positive numbers. If any replay step fails, the whole edit is rejected, the document and viewport keep their previous state, and the reason is returned.",
            },
            {
              tag: "LOCAL",
              title: "Chinese prompts do not work with the local planner",
              body: "The local deterministic fallback understands fixed English expressions only. Configure an OpenAI-compatible model such as DeepSeek for Chinese and open-ended requests.",
            },
            {
              tag: "IMPORT",
              title: "STEP / BREP import fails",
              body: "First copy the model into the sandbox imports folder with Import file in the Workspace dock, then ask the agent to import it. File access never leaves the sandbox directory.",
            },
          ],
        },
        {
          kind: "callout",
          tone: "accent",
          title: "Looking for the full design?",
          text: "The Design blueprint topic covers the AI CAD Agent Harness v2.0 visual language, agent collaboration model, parametric feature depth, named parameter expressions and feature bindings, sketch extrude/revolve (including multi-wire holes and cut/common booleans), sketch constraint solving, loft and path sweep, ecosystem extensions, and the R1–R4 implementation record; R1–R4 plus parameter expressions/bindings (scalar/vector/integer/axis/constraint dimensions) and sketch features are implemented and verified by the 97-scenario eval baseline.",
        },
      ],
    },
  ],
};

export function getHelpGuide(locale: Locale): HelpGuideContent {
  return locale === "zh-CN" ? zhCN : en;
}
