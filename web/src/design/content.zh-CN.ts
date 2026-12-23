import type { DesignDocumentContent } from "./types";

const content: DesignDocumentContent = {
  badge: "设计蓝图 / v2.0 / D1–D4 已确认",
  title: "3DExplorer · AI CAD Agent Harness",
  subtitle: "一个干净、整洁、辨识度高的专业工作台：模型负责规划，B-Rep 内核负责验证，每一轮建模都可回放。",
  meta: [
    { label: "产品定位", value: "AI CAD Agent Harness" },
    { label: "状态", value: "R1–R4 已全部实现并通过验证" },
    { label: "阅读时长", value: "约 8 分钟" },
    { label: "范围", value: "体验 / Agent / 特征 / 架构 / 评测" },
  ],
  tocLabel: "目录",
  figureLabel: "图",
  tableLabel: "表",
  recommendationLabel: "推荐",
  alternativesLabel: "备选",
  footerTitle: "后续演进",
  footerText:
    "D1–D4 已确认，R1–R4 以及命名参数表达式、特征参数绑定（标量/向量分量/整数/旋转轴/约束尺寸）、草图驱动拉伸/旋转/放样/路径扫掠、草图约束求解、多内孔闭环与切除/求交布尔均已落地，并通过 cargo check、前端构建、Release 构建与 97 场景评测基线验证。后续可继续扩展 3D 编辑手柄、圆弧/圆约束与 NURBS 曲面造型。",
  topLabel: "回到顶部",
  sections: [
    {
      id: "positioning",
      kicker: "01 / 产品定位",
      title: "为什么是 AI CAD Agent Harness",
      summary: "从“能跑通的原型”走向“有明确主张的产品”。",
      blocks: [
        {
          kind: "lead",
          text: "当前系统已经打通“自然语言 → 工具调用 → dogs B-Rep 内核 → 五项验证 → 原生 rustcoin3d 视口”的闭环，但整体仍像一套带 3D 窗口的开发调试台。下一步不是继续堆按钮，而是把它做成一个自洽的 Harness：Agent 可观察、几何可信、界面一眼就能认出是专业 CAD 工具。",
        },
        {
          kind: "pillars",
          items: [
            {
              glyph: "01",
              tag: "验证优先",
              title: "先有证据，再呈现结果",
              body: "模型可以提出任何几何意图，但只有通过五项验证的形状才能进入视口与文档。信任来自可检查的证据，而不是模型的自述。",
            },
            {
              glyph: "02",
              tag: "参数化事实源",
              title: "特征程序是唯一事实来源",
              body: "文档是一段可重放的特征历史，而不是网格快照。每一步都可编辑、可重放、可撤销，并可保存为跨会话工程文件。",
            },
            {
              glyph: "03",
              tag: "基座而非聊天",
              title: "受约束的执行基座",
              body: "模型提供方、工具、沙箱、审批与评测都是可替换部件。Agent 在明确权限内行动，关键决策权始终留在人手中。",
            },
          ],
        },
        {
          kind: "cards",
          columns: 2,
          items: [
            {
              tag: "现状",
              tone: "muted",
              title: "原型阶段特征",
              body: "开发调试台气质，19 个基础工具。固定三栏 + 底部小 Dock。单轮线性对话，缺少计划感、检查点与自纠错。界面没有 CAD 专属识别特征。",
            },
            {
              tag: "目标",
              tone: "accent",
              title: "Harness 形态特征",
              body: "专业仪器级工作台，分层工具集（查询 / 建模 / 视图 / IO / 文档 / 评测）。标题栏提供帮助图标打开帮助弹窗，设计文档作为“帮助”的一项内容；右侧 Dock 承载检查、参数、工作区、评测与运行时。Agent 具备模式、计划、检查点与验证印章。统一“精密蓝图”视觉语言。",
            },
          ],
        },
        {
          kind: "callout",
          tone: "accent",
          title: "核心论点",
          text: "当每个动作都可见、每个几何结论都经过验证、每一轮对话都可以撤销时，CAD Agent 才真正建立信任。",
        },
      ],
    },
    {
      id: "workbench",
      kicker: "02 / 识别度与工作台",
      title: "干净整洁、一眼可辨的工作台",
      summary: "设计不是换皮，而是让工作流在一眼之间被读懂。",
      blocks: [
        {
          kind: "lead",
          text: "“干净整洁、辨识度高”意味着用户在一秒内就能看清：任务在哪里发生、Agent 正在做什么、模型现在是什么样子。工作台保持三区结构：可折叠的左侧导航、带可见计划的 Agent 任务流，以及右侧视口 + 可切换 Dock；帮助不常驻占用 Dock，而是标题栏中的“?”图标，本设计文档作为帮助弹窗的一项内容。",
        },
        {
          kind: "figure",
          figure: "layout",
          caption:
            "目标工作台结构。标题栏窗口按钮前放置“?”帮助图标；点击后以弹窗打开帮助，本设计文档作为“设计蓝图”主题显示，不占用 Dock 与视口空间。",
          legend: [
            "左侧导航：会话、快捷提示、内核原始体、场景、提供方与设置；可折叠以让出画布。",
            "Agent 任务流：每回合一条轨道上的扁平条目、内联验证结果的工具行、检查点分隔线，以及固定在输入框上方的审批栏。",
            "原生视口：主画布；文档标签、标准视图、显示模式与撤销/重做位于它的边缘。",
            "右侧 Dock：检查器、参数、工作区、评测、运行时；标题栏右侧的“?”图标打开帮助弹窗，内含快速上手、工具参考与“设计蓝图”。",
          ],
        },
        {
          kind: "cards",
          columns: 2,
          items: [
            {
              tag: "设计原则",
              title: "画布优先",
              body: "视口是主角。左侧导航可折叠，Dock 仅在阅读时扩展；当模型发生变化时，界面装饰主动退让。",
            },
            {
              tag: "设计原则",
              title: "证据在流程中",
              body: "工具行内联展示验证结果、体积、包围盒与耗时，并默认折叠为一行摘要，按需展开。用户无需切到另一个面板确认某一步是否成功。",
            },
            {
              tag: "设计原则",
              title: "渐进披露",
              body: "推理过程、原始参数与历史默认折叠。首屏只呈现当前任务真正需要的信息。",
            },
            {
              tag: "设计原则",
              title: "CAD 专属视觉语言",
              body: "等宽数字、仅用于空画布与图解的蓝图网格、技术标注线，以及严格语义色：绿色=已验证，琥珀=待审批，红色=失败。",
            },
          ],
        },
        {
          kind: "table",
          caption: "界面分区职责与当前实现",
          headers: ["分区", "职责", "当前实现"],
          rows: [
            ["左侧导航", "会话、快捷提示、原始体、场景、设置", "可折叠为图标轨道（54px）；模型提供方与设置入口常驻"],
            ["Agent 任务流", "对话、计划、工具行、审批", "工作模式选择、计划确认、计划步骤、检查点分隔线与回退、内联验证结果、结构化提示"],
            ["视口", "原生 B-Rep 渲染", "文档标签、撤销/重做、显示模式、标准视图、相机复位与视口截图"],
            ["右侧 Dock", "检查与辅助工具", "检查器、参数（特征树表单）、工作区、评测、运行时；帮助改为标题栏图标弹窗"],
            ["状态栏", "渲染健康、帧数、拾取", "单位、体积/面积、最近验证摘要、显示模式与选中实体"],
          ],
        },
        {
          kind: "callout",
          tone: "accent",
          title: "视觉方向：精密蓝图 Precision Blueprint",
          text: "保留现有深色、午夜蓝与浅色三套主题。以单一钴蓝作为强调色，琥珀用于审批、绿色用于验证；蓝图网格只出现在空画布与设计图解中；所有 CAD 测量数字统一使用等宽字体。",
        },
      ],
    },
    {
      id: "agent",
      kicker: "03 / AGENT 协作模型",
      title: "Agent 协作模型 2.0",
      summary: "从“猜指令的聊天框”升级为“会规划、会验证、可回退的协作者”。",
      blocks: [
        {
          kind: "lead",
          text: "每轮迭代都读取工作区实时快照：活动文档、形状指标、带 1-based 索引的特征历史、视口模式与选中项，以及沙箱文件。Agent 应先形成计划，再逐步执行经过验证的动作；失败时依据结构化提示反思重试；在明确的闸门处把控制权交还用户。",
        },
        {
          kind: "figure",
          figure: "loop",
          caption: "CAD Agent 循环。验证与人工审批是循环内部的闸门，而不是循环结束后的附加步骤。",
        },
        {
          kind: "cards",
          columns: 2,
          items: [
            {
              tag: "问答 ASK",
              title: "只读回答",
              body: "查询模型、历史或验证报告，不修改文档。适合解释现状与审计结果。",
            },
            {
              tag: "规划 PLAN",
              title: "先计划，后执行",
              body: "输出明确的步骤计划与预计工具调用。用户确认之前不执行任何写操作。",
            },
            {
              tag: "建模 BUILD",
              title: "带审批的执行",
              body: "直接运行建模与编辑工具；文件 IO、工程保存与破坏性操作仍在审批栏暂停等待确认。",
            },
            {
              tag: "检查 INSPECT",
              title: "测量与检查",
              body: "测量距离、角度、半径；查询面、边与拓扑；生成验证报告或剖切报告。",
            },
          ],
        },
        {
          kind: "figure",
          figure: "turn",
          caption:
            "升级后的单轮对话解剖：计划轨、检查点、单动作工具卡、验证印章，以及带下一步建议的精炼总结。",
          legend: [
            "计划先行：一轮对话以可见、可勾选的步骤序列开场。",
            "单动作单卡片：参数、指标与错误始终附着在对应工具调用上。",
            "验证印章：任何修改型工具在生效前展示五项验证结果。",
            "检查点标记：每轮对话是一个命名恢复点，可整轮回退。",
            "折叠推理：推理过程按需展开，不挤占结果展示空间。",
          ],
        },
        {
          kind: "bullets",
          items: [
            "上下文协议：系统提示词 + 实时工作区快照 + 选中实体 + 最近时间线 + 可选的视口截图（面向多模态模型）。",
            "计划与审批闸门：规划模式不写入文档；高风险 IO 与破坏性调用固定在输入框上方的审批栏阻塞确认。",
            "检查点：每个 Agent 回合生成一个命名检查点；用户可整轮回退，也可只撤销单个特征。",
            "自纠错：工具错误与验证失败以结构化信封回填（失败原因、涉及特征、建议动作），并设置有限重试预算。",
            "视觉反馈（R4）：新增 viewport.capture 工具，把当前视口截图交给多模态模型，实现“先看结果再修模型”。",
          ],
        },
      ],
    },
    {
      id: "features",
      kicker: "04 / CAD 能力",
      title: "从原始体走向参数化特征",
      summary: "只在 dogs 已有真实内核支撑的地方加深能力，并始终受验证与重放约束。",
      blocks: [
        {
          kind: "lead",
          text: "原始体、布尔、变换与圆角验证了“验证优先”的流程。R3 沿 dogs 真实内核补齐楔形、倒角、抽壳、阵列、镜像与扫掠特征，引入稳定 FeatureId/名称与查询工具，并把工程格式升级到 v3；命名参数表达式（四则/乘方/pi/数学函数、依赖图与环路检测）与特征参数绑定引入工程格式 v4；最新阶段加入草图驱动拉伸与旋转、草图约束求解、放样与沿路径扫掠（复用 dogs 平面拉伸/旋转与 BRepOffsetAPI_ThruSections，含轮廓校验、活动模型融合、平面/轮廓/约束/内孔/截面/路径/高度/轴/角度编辑、angle_deg 与 constraint_<index>_value 参数绑定）以及工程格式 v5（兼容 v1/v2/v3/v4）；参数绑定进一步覆盖向量分量（平移/旋转）、整数（阵列数量/扫掠步数）与旋转轴选择器，共 21 项静态参数加约束尺寸动态绑定。所有新特征都遵循参数校验 → 重放 → 五项验证 → 失败原子回滚。",
        },
        {
          kind: "figure",
          figure: "capability",
          caption: "由 dogs 内核支撑的能力阶梯：每一级都引入真实几何内核，而不是界面占位。",
        },
        {
          kind: "table",
          caption: "工具域与已实现工具",
          headers: ["工具域", "用途", "已实现工具", "审批"],
          rows: [
            ["查询 Query", "测量与检查几何", "query.measure, query.topology, query.section", "自动"],
            [
              "建模 Model",
              "创建与修改 B-Rep 特征",
              "geometry.chamfer, geometry.shell, geometry.build_wedge, geometry.pattern, geometry.mirror, geometry.sweep, geometry.extrude, geometry.revolve",
              "自动",
            ],
            ["变换 Transform", "移动与定向实体", "geometry.transform", "自动"],
            ["参数 Parameters", "命名表达式与特征参数绑定（标量/向量分量/整数/旋转轴）", "parameter.set, parameter.list, parameter.delete, feature.bind, feature.unbind（只读模式允许 list）", "自动"],
            ["视图 View", "控制用户所见", "viewport.set_standard_view, viewport.capture（含显示模式与相机复位）", "自动"],
            ["文档 Document", "历史、编辑、检查点回退", "feature.edit（按索引/ID/名称）, document.history, document.undo/redo；检查点回退由宿主命令驱动", "自动"],
            ["文件 IO", "文件与工程", "file.import, file.export, project.save, project.load（工程 v5 含草图特征、参数与绑定，兼容 v1/v2/v3/v4）", "确认"],
            ["评测 Eval", "基准与报告", "harness-eval 97 场景（含草图约束、放样与路径扫掠）、基线对比与漂移报告；插件工具与外部 MCP stdio 工具由 Schema 动态注册", "自动/插件声明"],
          ],
        },
        {
          kind: "cards",
          columns: 3,
          items: [
            {
              tag: "数据模型",
              title: "稳定特征标识",
              body: "FeatureId + 名称 + 类型 + 参数 Schema。编辑与重放不再只依赖位置序号（1-based index）。",
            },
            {
              tag: "内核",
              title: "更多特征类型",
              body: "倒角、抽壳、阵列、镜像、扫掠与草图拉伸/旋转遵循同一流水线：参数校验 → 重放 → 五项验证 → 失败原子回滚。",
            },
            {
              tag: "工程格式",
              title: "工程格式 v5",
              body: "命名特征、版本迁移、命名参数表达式、特征参数绑定（21 项静态参数与 constraint_<index>_value 约束尺寸）与草图拉伸/旋转/放样/路径扫掠特征。现有 v1 / v2 / v3 / v4 工程继续可加载，并在保存时自动升级。",
            },
          ],
        },
        {
          kind: "callout",
          tone: "amber",
          title: "完成的定义",
          text: "新增特征必须同时具备：真实的 dogs 内核链路、验证覆盖、特征编辑重放、工程迁移，以及至少两个 harness-eval 场景。不实现“假装成功”的界面占位功能。",
        },
      ],
    },
    {
      id: "trust",
      kicker: "05 / 信任与评测",
      title: "信任与评测闭环",
      summary: "护城河不是工具数量，而是让不可靠的模型在可靠的约束内工作。",
      blocks: [
        {
          kind: "lead",
          text: "每次工具调用都经过策略与审批；每个几何结果先验证再呈现；每次失败都原子回滚，并把结构化错误交还模型。离线评测以确定性基线守护每一条工具链，防止回归。",
        },
        {
          kind: "figure",
          figure: "trust",
          caption: "信任闭环：策略闸门、内核验证、原子回滚，以及离线评测回路。",
        },
        {
          kind: "table",
          caption: "统一工具结果信封",
          headers: ["字段", "含义"],
          rows: [
            ["ok", "调用是否成功；驱动工具卡状态与时间线"],
            ["metrics", "体积、表面积、包围盒、拓扑计数与网格统计"],
            ["verification", "五项验证摘要：拓扑、边界、网格、体积、表面积"],
            ["history", "当前特征链与撤销/重做可用性"],
            ["hints", "面向模型的结构化下一步建议与纠错提示"],
            ["docs", "受影响的文档标签、检查点与未保存状态"],
          ],
        },
        {
          kind: "bullets",
          items: [
            "评测随能力同步扩展：外部模型兼容回归（文本工具调用、reasoning 回传、截断诊断）、多轮状态上下文、检查点与回退、新特征与查询、视觉截图路径。",
            "每个新工具进入基线前至少需要两个正向场景与一个故障恢复场景。",
            "基线漂移是发布信号：任何对 run_turn 或工具目录的改动都同步更新 benchmarks/baseline.json，并生成漂移报告。",
          ],
        },
      ],
    },
    {
      id: "architecture",
      kicker: "06 / 架构",
      title: "架构演进",
      summary: "在正确的接缝处加深模块，不做推倒重来。",
      blocks: [
        {
          kind: "lead",
          text: "现有分层保持不变：模型协议、Agent 编排、CAD 桥接、渲染桥接、评测与桌面宿主彼此解耦。新能力以模块形式加入，并定义清晰契约，避免 Agent 主循环退化成不断膨胀的条件分支。",
        },
        {
          kind: "figure",
          figure: "architecture",
          caption: "分层架构。所有模块均已实现；R2–R4 按需新增的能力落在既有接缝或独立插件模块中。",
        },
        {
          kind: "table",
          headers: ["模块", "实现内容"],
          rows: [
            ["harness-cad", "Feature 与 CadDocument：稳定 FeatureId/名称、楔形/倒角/抽壳/阵列/镜像/扫掠、草图约束求解、草图拉伸/旋转/放样/路径扫掠（约束、轮廓校验、内孔与组合）、表达式求值与参数依赖图（环路检测）、特征参数绑定（21 项静态参数与 constraint_<index>_value 约束尺寸）与原子重放、query 测量与拓扑/剖切 API、工程 v5。"],
            [
              "harness-agent",
              "Ask/Plan/Build/Inspect 工作模式、计划确认、CP-nn 检查点与回退、统一结果信封、上下文组装器（含实时参数与绑定）、结构化 hints 与有限自纠错、会话持久化、参数工具与草图约束/拉伸/旋转/放样/路径扫掠工具（40 个内置工具）。",
            ],
            ["harness-ai", "视觉消息内容块（ChatMessage::UserImage）、提供方配置档案与 DeepSeek 流式适配。"],
            ["harness-viz", "视口截图（离屏 PNG）、标准视图预设，以及选中实体回写到工作区状态。"],
            ["harness-eval", "97 个场景（含草图约束求解/编辑/绑定/守卫/恢复、相切约束、放样/放样编辑/带孔放样/放样恢复、路径扫掠/折线路径编辑/路径扫掠约束绑定、约束与放样工程往返、参数表达式重放、环路与绑定保护、参数绑定故障恢复、v5 工程往返、向量分量/整数/旋转轴绑定与非法值回滚、草图拉伸/旋转首特征/编辑/融合/多内孔/内孔编辑与清空/切除/求交/内孔恢复/带孔旋转/恢复/工程往返/参数绑定、会话归档、检查点恢复回滚、搜索索引与备份、备份列表校验/恢复/回滚/删除生命周期、外部 MCP stdio 工具/拒绝/错误恢复）、基线 JSON、漂移报告、插件与恢复路径覆盖。"],
            ["apps/desktop", "检查点/模式/计划确认/视图/截图与文档参数/绑定命令，检查点与会话落盘；保持平台抽象层。"],
            ["web", "精密蓝图令牌、标题栏帮助弹窗、模式切换、计划确认、计划轨、验证印章、检查点芯片与回退、设计蓝图内容，以及参数面板中的文档参数与绑定编辑器。"],
            [
              "新增模块",
              "harness-plugin（Schema 驱动工具与插件注册、MCP manifest 转换、外部 MCP stdio 客户端 initialize/tools/list/tools/call 与审批清理）；查询能力内聚于 harness-cad::query，会话持久化位于 harness-agent::persistence。",
            ],
          ],
        },
        {
          kind: "callout",
          tone: "accent",
          title: "可维护性红线",
          text: "Rust 单文件保持 ≤ 800 行，超过 1000 行必须拆分；前端组件同样按职责拆分。所有新工具通过 Schema 驱动定义注册，不新增硬编码分支。",
        },
      ],
    },
    {
      id: "roadmap",
      kicker: "07 / 路线图",
      title: "分阶段路线图",
      summary: "四个可独立交付的阶段，每一阶段都有明确退出闸门。",
      blocks: [
        {
          kind: "figure",
          figure: "roadmap",
          caption: "阶段顺序：R1–R4 均已实现并通过构建与 97 场景评测验证。",
        },
        {
          kind: "steps",
          items: [
            {
              index: "R1",
              tag: "已实现",
              title: "识别度与工作台外壳",
              body: "精密蓝图视觉令牌；左侧导航图标轨道折叠；计划轨、验证印章与检查点标记；状态栏单位与最近验证摘要；标题栏帮助图标与帮助弹窗；本设计文档作为应用帮助中的“设计蓝图”主题。",
            },
            {
              index: "R2",
              tag: "已实现",
              title: "Agent 协作模型 2.0",
              body: "问答 / 规划 / 建模 / 检查四种模式与写工具边界、计划确认与拒绝、CP-nn 命名检查点与整轮回退、统一工具结果信封、带选中实体与计划状态的上下文组装器、结构化自纠错提示。",
            },
            {
              index: "R3",
              tag: "已实现",
              title: "参数化特征扩展",
              body: "稳定特征 ID 与命名特征、楔形、倒角、抽壳、阵列、镜像、扫掠、草图拉伸/旋转、测量/拓扑/剖切查询、7 个标准视图预设、工程格式 v3/v4/v5 兼容迁移；每个新特征均有编辑重放、故障恢复与验证覆盖。",
            },
            {
              index: "R4",
              tag: "已实现",
              title: "生态与信任扩展",
              body: "会话、消息、时间线、工作区、CP-nn 检查点与归档统一持久化到 SQLite 会话数据库（sandbox/sessions/sessions.db），自动迁移旧版 JSON 文件并支持 schema v2 升级；独立检查点元数据索引与 FTS5 会话全文搜索，支持通过 VACUUM INTO 在线备份到 sandbox/exports，并在历史弹窗列出备份的有效性与计数，支持恢复前自动写入 session-pre-restore 安全备份、在线替换会话数据库并同步刷新会话/工作区/视口以及删除备份；viewport.capture 离屏截图与多模态上下文注入、Schema 驱动插件 SDK（sandbox/plugins）、外部 MCP stdio 客户端（confirm 审批、进程清理）与 97 场景评测及标准化漂移报告；命名参数表达式、特征参数绑定（标量/向量分量/整数/旋转轴/约束尺寸）、草图约束求解与草图拉伸/旋转/放样/路径扫掠（含多内孔闭环与切除/求交）通过工程格式 v5 纳入同一流水线。",
            },
          ],
        },
        {
          kind: "callout",
          tone: "accent",
          title: "当前状态",
          text: "R1–R4、参数表达式/绑定（标量/向量/整数/旋转轴/约束尺寸）、草图约束求解与草图拉伸/旋转/放样/路径扫掠（含多内孔与切除/求交）已全部闭环：cargo check --workspace、前端构建与桌面 Release 构建通过；harness-eval 97/97 全部通过，baseline 匹配且漂移报告零差异；内置工具总数 40。",
        },
      ],
    },
    {
      id: "decisions",
      kicker: "08 / 已确认决策",
      title: "已确认的决策",
      summary: "D1–D4 已按推荐方案确认，作为当前实现与后续阶段的基线。",
      blocks: [
        {
          kind: "lead",
          text: "以下选项已确认；如需调整，直接指出对应决策项即可。",
        },
        {
          kind: "decisions",
          items: [
            {
              id: "D1",
              question: "视觉方向：采用哪一种产品识别？",
              recommendation:
                "精密蓝图 Precision Blueprint：保留现有主题系统，强化 CAD 语义色与蓝图设计母题，不重做整个 UI 框架。",
              alternatives: "极简纸白（浅色工作室风）或工业高对比深色。",
            },
            {
              id: "D2",
              question: "优先级：哪条主线先做？",
              recommendation:
                "R1 → R2 → R3 → R4：先把 Agent 工作台做干净、可观察、可控制，再扩展特征深度。",
              alternatives: "特征优先（R3 先做），或生态与插件优先（R4 先做）。",
            },
            {
              id: "D3",
              question: "工作模式：是否引入 问答 / 规划 / 建模 / 检查？",
              recommendation: "引入；默认建模模式，规划模式确认后才执行，问答与检查模式只读。",
              alternatives: "保持单一建模模式，降低界面认知负担。",
            },
            {
              id: "D4",
              question: "帮助入口：把帮助改为标题栏的一个“?”图标并按需弹出帮助弹窗，设计文档作为其中“设计蓝图”的一项内容，是否接受？",
              recommendation:
                "接受；帮助不常驻占用 Dock 或侧栏，点击标题栏图标打开弹窗，设计文档作为“帮助 → 设计蓝图”条目，后续可迁移到独立文档中心。",
              alternatives: "Dock 常驻帮助标签，或独立全屏文档页 / 仅在 docs markdown 文件中维护设计。",
            },
          ],
        },
        {
          kind: "callout",
          tone: "accent",
          title: "实施状态",
          text: "D1–D4 对应的 R1–R4、参数表达式/绑定（标量/向量/整数/旋转轴/约束尺寸）、草图约束求解与草图拉伸/旋转/放样/路径扫掠（含多内孔与切除/求交）已全部实现并通过构建、Release 与 97 场景评测验证；后续演进不改变已验证的协作协议与验证门禁。",
        },
      ],
    },
  ],
  figures: {
    hero: {
      prompt: "提示",
      plan: "规划",
      act: "工具",
      verify: "验证",
      kernel: "dogs B-Rep",
      verified: "5/5 通过",
    },
    layout: {
      windowTitle: "3DExplorer / AI CAD Agent Harness",
      rail: "导航",
      agent: "Agent 任务流",
      viewport: "视口",
      dock: "右侧 Dock",
      tabs: ["检查器", "参数", "文件", "评测", "运行"],
    },
    loop: {
      center: "CAD Agent",
      centerSub: "迭代循环",
      nodes: ["理解", "规划", "执行", "验证", "反思", "汇报"],
      contextTitle: "每轮读取的上下文",
      contextItems: [
        "工作区状态快照",
        "特征历史与索引",
        "视口模式与选中项",
        "沙箱文件",
        "可选的视口截图",
      ],
      gatesTitle: "闸门与保证",
      gates: ["五项几何验证", "高风险 IO 人工审批", "失败原子回滚"],
    },
    turn: {
      userPrompt: "在安装板上开通孔，然后对外侧边做圆角。",
      planTitle: "计划 / 4 步",
      stepStateDone: "完成",
      stepStateRunning: "进行中",
      stepStateQueued: "排队",
      steps: ["构建带孔基板", "在凸台处切通孔", "外边缘圆角 r 0.4", "验证并总结变更"],
      checkpoint: "检查点 C1 / 回合开始",
      thought: "推理已折叠 / 142 tokens",
      toolName: "geometry.boolean",
      toolArgs: '{"operation":"cut","tool":"cylinder","radius":0.6}',
      metrics: ["体积 24.000", "包围盒 4 x 3 x 2", "拓扑 实体 / 7 面"],
      verification: "验证 5 / 5 通过",
      reply: "通孔已切出并通过验证。当前体积 24.000，外侧边现在可以添加圆角。",
      chips: ["外边缘圆角", "导出 STEP", "测量壁厚"],
      callouts: [
        "计划轨：任何几何变更之前，先给出可见、可核对的步骤。",
        "单动作单卡片：参数、指标与错误都附着在对应调用上。",
        "验证印章：变更被接受前，汇总五项验证结果。",
        "检查点标记：可整轮回退，也可只撤销单个特征。",
        "折叠推理：按需展开，不挤占结果展示空间。",
      ],
    },
    capability: {
      phases: ["基础", "特征", "查询", "生态"],
      stages: [
        {
          title: "基础能力",
          caption: "长方体、圆柱、球、圆锥、圆环、带孔板、布尔、变换、圆角、STEP/BREP 导入导出。",
        },
        {
          title: "特征建模",
          caption: "倒角、抽壳与加厚、楔形、线性/环形阵列、镜像，以及命名特征。",
        },
        {
          title: "查询与检查",
          caption: "测量距离/角度/半径；查询面/边/顶点；剖切、标准视图、选中同步。",
        },
        {
          title: "设计意图与生态",
          caption: "参数表达式与特征绑定（标量/向量分量/整数/旋转轴/约束尺寸）、草图约束求解、草图驱动拉伸/旋转/放样/路径扫掠、工具与插件 SDK、外部 MCP stdio 桥；下一阶段：3D 编辑手柄、圆弧/圆约束与 NURBS 曲面。",
        },
      ],
    },
    architecture: {
      layers: [
        "WebView2 工作台 / React + TypeScript",
        "Tauri v2 桌面宿主 / Rust",
        "Harness Crate 层 / 纯 Rust",
        "几何内核、渲染器与模型端点",
      ],
      current: "已实现",
      planned: "R2–R4 已实现",
    },
    trust: {
      stages: ["意图", "工具调用", "策略与审批", "dogs 内核", "五项验证", "提交与呈现"],
      failureTitle: "原子回滚",
      failureText: "状态保持不变；错误携带特征索引与修正提示",
      feedback: "反思并重试",
      evalTitle: "离线评测回路",
      evalSteps: ["确定性场景", "基线 JSON", "漂移报告"],
    },
    roadmap: {
      phases: [
        { code: "R1", title: "识别度与工作台", tag: "体验基座" },
        { code: "R2", title: "Agent 协作 2.0", tag: "循环与控制" },
        { code: "R3", title: "特征深度", tag: "CAD 内核" },
        { code: "R4", title: "生态与信任", tag: "可扩展性" },
      ],
      axisStart: "已完成",
      axisEnd: "后续演进",
    },
  },
};

export default content;
