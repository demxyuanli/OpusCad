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
  title: "OpusCAD 使用指南",
  summary:
    "OpusCAD 是基于 dogs B-Rep 内核与 rustcoin3d 视口的 AI CAD 智能体工作台。本页覆盖视口优先工作台、建模与预览、文件交换、验证口径与安全边界。",
  sections: [
    {
      id: "start",
      kicker: "01 / START",
      title: "六步完成一次完整建模",
      summary: "从配置模型到保存工程，每一步都对应工作台中的一个可见区域。",
      blocks: [
        {
          kind: "lead",
          text: "核心原则：自然语言由智能体转换为工具调用；每次写操作通过 revision 与 MutationCoordinator 提交，经几何与意图证据确认后才进入文档与视口，失败或取消原子回滚并释放操作锁。所有文件访问都限制在沙箱目录内；工具输出与外部描述按不可信内容包裹，不能绕过模式与审批。",
        },
        {
          kind: "steps",
          items: [
            {
              index: "01",
              tag: "配置",
              title: "配置模型提供方",
              body: "打开左侧栏底部的“模型提供方”，选择 OpenAI 兼容模式并填写 Base URL、模型与 API Key，可先用“测试连接”探测；Key 写入 OS 凭据库（Windows DPAPI 独立凭据 blob，配置仅存引用）并以提示后缀显示，不随工程或日志明文外泄。提供方设置中可配置数据出域范围（文档摘要、特征列表、参数、选择、文件列表、截图与路径/邮箱脱敏）。未配置时使用本地确定性回退，只解析固定英文提示，不构成离线中文建模。",
            },
            {
              index: "02",
              tag: "描述",
              title: "用自然语言描述任务",
              body: "在右侧 Agent 面板选择工作模式（问答 / 规划 / 建模 / 检查，默认建模），再在输入框描述模型或修改需求。规划模式先展示完整工具与参数计划，确认后才写入；运行中可随时停止，取消后不再执行后续工具并立即释放文档锁；时间线以扁平条目展示计划、折叠推理、检查点、工具调用与收尾总结。",
            },
            {
              index: "03",
              tag: "审批",
              title: "处理审批与高风险确认",
              body: "导入、导出、工程保存与加载属于高风险动作，需两步确认（1/2、2/2），并在输入框上方审批栏或工具行内批准/拒绝；确认开关不会关闭高风险二次确认。GUI 内的直接特征编辑、撤销与工程存取属于本地权威操作，不经过 Agent 审批。",
            },
            {
              index: "04",
              tag: "特征",
              title: "查看、预览并编辑参数化特征",
              body: "打开“属性/参数”Dock：特征树按索引、稳定 FeatureId 或名称定位特征，支持基础体、布尔、变换、圆角、倒角、抽壳、楔形、拉伸/旋转/放样/路径扫掠、阵列、镜像、扫掠与重命名；可编辑文档参数表达式并绑定标量、向量分量、整数、旋转轴与草图约束尺寸。编辑采用显式 Preview / Apply：Preview 只在内存中重放并显示验证与体积/面积且不提交文档，Apply 才提交到视口与撤销栈。替换已有几何或特征历史时会要求本地破坏性确认；失败保持原状态。基准面、局部坐标系与圆弧/圆/样条草图可在非原点平面建模。查询工具支持测量、拓扑与剖切，工具栏提供 7 个标准视图与截面统计。",
            },
            {
              index: "05",
              tag: "文件",
              title: "导入、保存、导出与重新加载",
              body: "在“文件”Dock 与文档工具栏导入 STEP / BREP、保存或加载 .opuscad 工程、导出 STEP/STL/OBJ/BREP。导入显示预览、目标文档、文档单位（mm / inch）与覆盖确认，并具备 queued/importing/meshing/ready/failed/cancelled 状态、进度、取消与超时。工程格式 v6 保存单位、revision_id、完整特征历史（含基准面/草图/参数表达式与绑定）及导入缓存元数据（源 SHA-256 与内嵌 B-Rep 缓存），兼容加载 v1–v5 并默认迁移为 mm；重载时按历史重放并在缓存缺失时提示降级。",
            },
            {
              index: "06",
              tag: "评测",
              title: "用评测门禁确认回归",
              body: "在高级菜单开启后进入“评测”Dock 运行离线基准，查看通过数、验证通过率、恢复率与工具调用统计并导出报告。100 场景是确定性工具回归基线，不代表真实 LLM 任务成功率；独立的 scripted-e2e 与 live-llm-e2e 基线分别报告，另有选择、草图实体、故障注入、视觉（标注 real/simulated）与安全套件。",
            },
          ],
        },
      ],
    },
    {
      id: "workbench",
      kicker: "02 / WORKBENCH",
      title: "视口优先工作台",
      summary: "视口是最大且稳定的区域；操作员标签与高级功能分层呈现。",
      blocks: [
        {
          kind: "cards",
          columns: 2,
          items: [
            {
              tag: "左侧栏",
              title: "文档 / 特征 / 检查点",
              body: "展示文档标签、当前特征与检查点入口，底部提供模型提供方与设置入口，并可折叠让出画布。",
            },
            {
              tag: "中央",
              title: "原生 3D 视口",
              body: "中栏占据最大区域：文档标签栏、视口工具栏（标准视图、显示模式、剖切、撤销/重做）、rustcoin3d wgpu 视口与当前任务状态条；Agent 不占用中间区域。",
            },
            {
              tag: "右栏",
              title: "上下文 Dock",
              body: "默认 Agent，另有属性/参数、验证/测量与文件标签；评测与运行时只在“高级 / 开发者”开关开启后出现，原始 JSON 默认折叠为高级披露。",
            },
            {
              tag: "标题栏与帮助",
              title: "按需帮助",
              body: "标题栏窗口按钮前的“?”图标打开帮助弹窗，包含快速上手、工具参考与 v3.0 设计蓝图；弹窗具备焦点陷阱、Esc 关闭与焦点恢复，错误在弹窗内就地显示。",
            },
          ],
        },
        {
          kind: "bullets",
          items: [
            "视口操作：拖拽旋转，滚轮缩放，点击面拾取并绑定文档与修订；选择目标进入 Agent 上下文与输入框选择芯片，无选择或旧修订时面工具 fail-closed。",
            "显示与剖切：切换着色 + 边线、着色、线框、隐藏线、平面着色、平面着色 + 边线；标准视图含 iso/top/bottom/front/back/left/right；按轴查询截面边数与周长。",
            "撤销与重做：工具栏按钮与文档历史同步；每个文档标签维护独立撤销栈、revision 与未保存状态。",
            "检查点与恢复：回合检查点按 tab/document/revision 作用域保存，fail-closed 写入，原子恢复；启动时清理悬挂运行/审批状态；检查点、证据束与审计事件持久化在 sandbox/sessions/sessions.db（SQLite schema v4/v5），支持会话归档、FTS5 搜索与一致性备份恢复。",
            "单位与验证：文档单位显式 mm/inch，几何检查与意图断言分开报告，测量与证据记录单位；五项几何通过不等于孔位、公差或设计意图正确。",
            "外观与语言：设置弹窗切换 English / 简体中文、深色 / 午夜蓝 / 浅色主题，并调整强调色、字号与字体族；保留键盘可达、焦点管理与屏幕阅读器状态播报，支持减少动效偏好。",
          ],
        },
      ],
    },
    {
      id: "faq",
      kicker: "03 / FAQ",
      title: "常见问题",
      summary: "遇到问题时先检查以下四种情况。",
      blocks: [
        {
          kind: "cards",
          columns: 2,
          items: [
            {
              tag: "APPROVAL",
              title: "工具行停在“需要审批”",
              body: "文件导入、导出与工程保存/加载默认需要确认，高风险动作需两步批准。请在输入框上方审批栏或工具行内处理；超时、已被处理或修订变化后会提示失效，不会静默执行。",
            },
            {
              tag: "ROLLBACK",
              title: "特征编辑或导入为什么失败？",
              body: "尺寸、半径、高度等参数必须为有效值；非法参数、内核失败、修订过期（stale_revision）、缺失网格或取消都会保持原文档与视口状态并返回明确原因。先用 Preview 检查再 Apply。",
            },
            {
              tag: "LOCAL",
              title: "中文提示没有响应本地规划器",
              body: "本地确定性回退只理解固定英文表达；请配置 OpenAI 兼容模型（如 DeepSeek）以处理中文与开放式需求。Local/Recovery Provider 用于评测与恢复基座。",
            },
            {
              tag: "IMPORT",
              title: "STEP / BREP 导入失败",
              body: "先执行 git lfs pull 获取样本；通过“文件”Dock 的导入按钮把模型放入沙箱（默认 imports 目录）。导入只允许沙箱规范根目录内的文件，拒绝目录穿越、越界路径与符号链接/联接逃逸。",
            },
          ],
        },
        {
          kind: "callout",
          tone: "accent",
          title: "想了解完整设计？",
          text: "“设计蓝图”主题描述 OpusCAD v3.0 的视口优先工作台、混合信任模型、revision 与 MutationCoordinator 事务、几何/意图两层验证、显式单位、导入隔离、面级 select→act、安全与数据出域治理以及分离的评测门禁；详细规范以仓库 docs/requirements.md、docs/design.md、docs/architecture.md 与 docs/implementation-plan.md 为准。",
        },
      ],
    },
  ],
};

const en: HelpGuideContent = {
  kicker: "App help / Quick start",
  title: "OpusCAD user guide",
  summary:
    "OpusCAD is an AI CAD agent workbench built on the dogs B-Rep kernel and the rustcoin3d viewport. This page covers the viewport-first workbench, modeling and preview, file exchange, verification, and security boundaries.",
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
          text: "Core principle: natural language becomes tool calls; every write commits through revision checks and the MutationCoordinator, and reaches the document and viewport only with geometry and intent evidence. Failures or cancellation roll back atomically and release the operation lock. All file access stays inside the sandbox; tool output and external descriptions are wrapped as untrusted content and cannot bypass modes or approvals.",
        },
        {
          kind: "steps",
          items: [
            {
              index: "01",
              tag: "SETUP",
              title: "Configure the model provider",
              body: "Open Model provider at the bottom of the sidebar, choose OpenAI-compatible, fill in Base URL, model, and API key, and use Test connection to probe. The key is kept in the OS credential store (a Windows DPAPI credential blob with only a reference in provider config) and shown only as a hint suffix, never in plaintext project files or logs. Egress controls select which categories (document summary, feature list, parameters, selection, file list, screenshots) may leave and redact paths and emails. Without configuration, the local deterministic fallback parses fixed English prompts only and is not offline Chinese modeling.",
            },
            {
              index: "02",
              tag: "PROMPT",
              title: "Describe the task in natural language",
              body: "Pick a work mode in the right-hand Agent panel (Ask / Plan / Build / Inspect, default Build) and describe the model or edit in the composer. Plan mode shows the full tool and parameter plan and waits for confirmation before writing; a running turn can be stopped at any time, after which no further tools run and the document lock is released immediately. The timeline shows flat entries for plans, collapsed reasoning, checkpoints, tool calls, and a closing summary.",
            },
            {
              index: "03",
              tag: "APPROVAL",
              title: "Handle approvals and high-risk confirmation",
              body: "Import, export, project save, and project load are high-risk actions with two-step confirmation (1/2, 2/2), handled in the approval bar above the composer or inside the tool row; disabling the risky-tool toggle cannot bypass the second confirmation. Direct GUI feature edits, undo/redo, and project file actions are local user authority and do not pass through agent approval.",
            },
            {
              index: "04",
              tag: "FEATURES",
              title: "Inspect, preview, and edit parametric features",
              body: "Open the Inspector / Parameters dock: select features by index, stable FeatureId, or name and edit primitive, boolean, transform, fillet, chamfer, shell, wedge, extrude/revolve/loft/path sweep, pattern, mirror, sweep, or rename features. Named document parameter expressions can bind scalar dimensions, vector components, integers, the revolve axis, and sketch constraint dimensions. Edits use explicit Preview and Apply: Preview replays in memory and shows verification with volume/area without committing, while Apply commits to the viewport and undo stack. Replacing existing geometry or feature history asks for local destructive confirmation; failures keep the previous state. Datum planes, local coordinate frames, and arc/circle/spline sketches support modeling off the origin plane. Query tools measure, list topology, and section; the toolbar offers 7 standard views and section statistics.",
            },
            {
              index: "05",
              tag: "FILES",
              title: "Import, save, export, and reload",
              body: "Use the Files dock and document toolbar to import STEP / BREP, save or load .opuscad projects, and export STEP/STL/OBJ/BREP. Import shows a preview, target document, document unit (mm / inch), and overwrite confirmation, with queued/importing/meshing/ready/failed/cancelled states, progress, cancel, and timeout. Project format v6 stores the unit, revision_id, full feature history (including datum planes, sketches, parameter expressions, and bindings), and import cache metadata (source SHA-256 and embedded B-Rep cache); it loads v1-v5 with a default mm migration and replays history on load with a downgrade notice when the cache is missing.",
            },
            {
              index: "06",
              tag: "EVAL",
              title: "Confirm regressions with evaluation gates",
              body: "Enable the advanced menu and open the Evaluation dock to run the offline benchmark, inspect passed scenarios, verification rate, recovery rate, and tool call counts, and save a report. The 100-scenario suite is a deterministic tool regression baseline, not a real LLM success rate; independent scripted-e2e and live-llm-e2e baselines are reported separately, alongside selection, sketch-entity, fault-injection, visual (labeled real/simulated), and security suites.",
            },
          ],
        },
      ],
    },
    {
      id: "workbench",
      kicker: "02 / WORKBENCH",
      title: "Viewport-first workbench",
      summary:
        "The viewport is the largest and most stable region; operator tabs and advanced tools are separated.",
      blocks: [
        {
          kind: "cards",
          columns: 2,
          items: [
            {
              tag: "LEFT RAIL",
              title: "Documents, features, and checkpoints",
              body: "Shows document tabs, current features, and checkpoint entries, with Provider and Settings at the bottom; it can collapse to free canvas space.",
            },
            {
              tag: "CENTER",
              title: "Native 3D viewport",
              body: "The center column holds document tabs, the viewport toolbar (standard views, display modes, sectioning, undo/redo), the rustcoin3d wgpu viewport, and the current task bar; the Agent never occupies the center.",
            },
            {
              tag: "RIGHT DOCK",
              title: "Context dock",
              body: "Defaults to Agent, with Inspector/Parameters, Verify/Measure, and Files tabs; Evaluation and Runtime appear only after enabling Advanced / dev, and raw JSON remains collapsed as advanced disclosure.",
            },
            {
              tag: "TITLEBAR & HELP",
              title: "Help on demand",
              body: "The ? icon before the window controls opens the Help dialog with Quick start, Tool reference, and the v3.0 design blueprint. Dialogs trap and restore focus, close with Esc, and show errors in place.",
            },
          ],
        },
        {
          kind: "bullets",
          items: [
            "Viewport controls: drag to orbit, wheel to zoom, click a face to pick with document and revision binding; the selection target enters the agent context and composer chip, and face tools fail closed when selection is missing or stale.",
            "Display and sectioning: switch between Shaded + Edges, Shaded, Wireframe, Hidden Line, Flat, and Flat + Edges; standard views include iso/top/bottom/front/back/left/right; query section edges and perimeter along an axis.",
            "Undo and redo: toolbar buttons stay in sync with document history; each document tab keeps its own undo stack, revision, and dirty state.",
            "Checkpoints and recovery: turn checkpoints are saved fail-closed with tab/document/revision scope and restored atomically; startup clears dangling running or approval state; checkpoints, evidence bundles, and audit events persist in sandbox/sessions/sessions.db (SQLite schema v4/v5) with session archive, FTS5 search, and consistent backup/restore.",
            "Units and verification: document units are explicit mm/inch; geometry checks and intent assertions report separately, and measurements and evidence carry the unit. Five geometry checks passing does not mean hole positions, tolerances, or design intent are correct.",
            "Appearance and language: Settings switches English / Simplified Chinese, Dark / Midnight / Light themes, accent color, font size, and font family, with keyboard reachability, focus management, screen-reader announcements, and reduced-motion support.",
          ],
        },
      ],
    },
    {
      id: "faq",
      kicker: "03 / FAQ",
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
              body: "File import, export, and project save/load require confirmation, and high-risk actions need two-step approval. Approve or reject above the composer or inside the tool row; timed-out, already-resolved, or revision-stale requests report failure and never execute silently.",
            },
            {
              tag: "ROLLBACK",
              title: "Why did a feature edit or import fail?",
              body: "Dimensions, radii, and heights must be valid; invalid parameters, kernel failures, stale_revision, missing meshes, or cancellation keep the document and viewport unchanged and return a clear reason. Preview first, then Apply.",
            },
            {
              tag: "LOCAL",
              title: "Chinese prompts do not work with the local planner",
              body: "The local deterministic fallback understands fixed English expressions only. Configure an OpenAI-compatible model such as DeepSeek for Chinese and open-ended requests; the local/recovery provider is an evaluation and recovery harness.",
            },
            {
              tag: "IMPORT",
              title: "STEP / BREP import fails",
              body: "Run git lfs pull to fetch samples, then use Import file in the Files dock to place the model in the sandbox (imports by default). Imports may only read files inside the canonical sandbox root; traversal, out-of-root paths, symlinks, and junctions are rejected.",
            },
          ],
        },
        {
          kind: "callout",
          tone: "accent",
          title: "Looking for the full design?",
          text: "The Design blueprint topic describes the OpusCAD v3.0 viewport-first workbench, hybrid trust model, revision and MutationCoordinator transactions, two-layer geometry/intent verification, explicit units, import isolation, face-level select-to-act, security and egress governance, and separated evaluation gates; the repository docs (requirements, design, architecture, implementation plan) are authoritative.",
        },
      ],
    },
  ],
};

export function getHelpGuide(locale: Locale): HelpGuideContent {
  return locale === "zh-CN" ? zhCN : en;
}
