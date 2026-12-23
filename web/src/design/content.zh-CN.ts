import type { DesignDocumentContent } from "./types";

const content: DesignDocumentContent = {
  badge: "设计蓝图 / v3.0",
  title: "OpusCAD · 可信 CAD Agent 工作台",
  subtitle:
    "视口优先的专业工作台：模型提出意图，B-Rep 内核与证据门禁验证，每次变更都有修订、检查点与审计可追溯。",
  meta: [
    { label: "产品定位", value: "面向 CAD 工程师与操作员的 Agent CAD 工作台" },
    { label: "状态", value: "需求/设计/架构 v3.0；M1–M5 实施" },
    { label: "阅读时长", value: "约 6 分钟" },
    { label: "范围", value: "契约 / 工作台 / 事务 / CAD / 安全 / 评测" },
  ],
  tocLabel: "目录",
  figureLabel: "图",
  tableLabel: "表",
  recommendationLabel: "推荐",
  alternativesLabel: "备选",
  footerTitle: "产品 v1 边界",
  footerText:
    "v3.0 聚焦单实体参数化 CAD 的可信闭环：显式 revision 与事务、会话/检查点/证据持久化、mm/inch 单位契约、导入隔离与取消、面级 select→act、OS 凭据库与数据出域治理、提示注入边界、独立评测门禁与视口优先工作台。装配/Mate/BOM、完整 GD&T/PMI、NURBS、边/顶点 select→act 与 3D 手柄、非 Windows 原生视口不在产品 v1 承诺内；实现状态以仓库 docs/implementation-plan.md 与发布门禁记录为准。",
  topLabel: "回到顶部",
  sections: [
    {
      id: "positioning",
      kicker: "01 / 产品定位",
      title: "视口优先、证据优先、人掌握最终控制权",
      summary: "v3.0 不再增加工具数量，而是把已有能力收束为一致、可控、可证、可恢复的工作台。",
      blocks: [
        {
          kind: "callout",
          tone: "accent",
          title: "v3.0 口径",
          text: "规划版本 v3.0、产品 v1、工程格式 v6、会话 schema v4（审计事件表为 schema v5）是不同维度；历史 R1–R4/A1–A28 仅作为归档证据保留在 docs/archive/，不再作为当前能力声明。",
        },
        {
          kind: "pillars",
          items: [
            {
              glyph: "01",
              tag: "视口优先",
              title: "CAD 是空间工作",
              body: "中栏留给大尺寸原生 3D 视口；Agent 默认位于右栏上下文 Dock，与属性/参数、验证/测量、文件共享右栏。左栏承载文档、特征树与检查点，窄窗与高缩放启用紧凑模式。",
            },
            {
              glyph: "02",
              tag: "证据优先",
              title: "几何有效与意图符合分开报告",
              body: "五项几何检查证明 B-Rep 有效、体积/拓扑与网格覆盖；意图断言基于测量与实际几何核对目标尺寸、孔位、体积与选择目标。五项通过不等于孔位、公差或设计意图正确。",
            },
            {
              glyph: "03",
              tag: "一致与可恢复",
              title: "每次变更都有修订与终态",
              body: "文档、视口、撤销栈、工作区与会话通过 revision 与 MutationCoordinator 保持一致；检查点 fail-closed、取消令牌贯穿模型/审批/工具/视口 ACK/worker，失败或取消原子回滚并释放锁。",
            },
            {
              glyph: "04",
              tag: "数据边界可见",
              title: "单位、凭据、出域与权限是产品功能",
              body: "文档单位显式 mm/inch；API Key 进入 OS 凭据库；出域清单与路径/邮箱脱敏可配置；插件与 MCP 默认最小能力；工具输出与外部描述按不可信内容包裹，高危动作需二次确认。",
            },
          ],
        },
        {
          kind: "cards",
          columns: 2,
          items: [
            {
              tag: "信任模型",
              tone: "accent",
              title: "混合拨盘",
              body: "Build 为默认：Agent 乐观执行，以检查点、撤销/重做、revision 过期检测与原子回滚兜底；Plan 在写入前展示完整工具、参数与目标并等待确认；Ask/Inspect 为硬只读，写工具在分发前拒绝。",
            },
            {
              tag: "本地权威",
              tone: "muted",
              title: "GUI 与 Agent 路径边界",
              body: "审批栏与 Plan 闸门只约束 Agent 工具路径；操作员在 GUI 中的直接特征编辑、Preview/Apply、撤销与文件操作属于本地权威操作，不经过 Agent 审批，但仍受修订、证据与破坏性确认保护。",
            },
          ],
        },
        {
          kind: "callout",
          tone: "accent",
          title: "核心论点",
          text: "当每个动作都可观察、每个几何结论都有证据、每次变更都可撤销与恢复、每份数据边界都可见时，CAD Agent 才真正建立工程信任。",
        },
      ],
    },
    {
      id: "workbench",
      kicker: "02 / 工作台",
      title: "三栏视口优先工作台",
      summary: "一秒看清任务、Agent 状态与模型；高级功能渐进披露。",
      blocks: [
        {
          kind: "figure",
          figure: "layout",
          caption:
            "视口优先工作台：中栏最大视口，左栏文档/特征/检查点，右栏上下文 Dock（Agent 默认），高级评测与运行时收在高级开关后。",
          legend: [
            "左侧栏：文档标签、特征树与检查点入口，底部提供模型提供方与设置。",
            "中央视口：文档标签栏、标准视图/显示模式/剖切/撤销重做工具栏、原生视口与任务状态条。",
            "右侧上下文：Agent（默认）、属性/参数、验证/测量、文件四个操作员标签；评测/运行时位于高级开关。",
            "标题栏与状态栏：帮助图标打开帮助弹窗；状态栏显示当前文档、修订、单位、选择、验证与保存状态。",
          ],
        },
        {
          kind: "cards",
          columns: 2,
          items: [
            {
              tag: "操作员主路径",
              title: "Agent 与上下文协作",
              body: "Agent 头部显示会话、模式与运行态，时间线扁平展示计划、折叠推理、工具行、验证印章与检查点；输入框上方的审批栏与选择芯片保持可见，运行中提供停止。",
            },
            {
              tag: "特征导航",
              title: "一级特征树",
              body: "特征树常驻左侧与属性 Dock，不藏在底部；支持按索引、FeatureId 或名称定位，编辑采用显式 Preview/Apply，替换现有几何或特征历史前需要本地确认。",
            },
            {
              tag: "渐进披露",
              title: "高级菜单与紧凑模式",
              body: "评测、运行时、插件与原始 JSON 默认折叠或隐藏在高级开关后；窄窗与高缩放通过媒体查询收紧三栏与内边距，弹窗具备焦点陷阱、Esc 关闭、焦点恢复与就地错误。",
            },
            {
              tag: "可访问性",
              title: "键盘与状态播报",
              body: "原生按钮与表单支持 Tab 导航；App 根节点提供 polite/assertive live region 播报通知、导入阶段与运行状态；三套主题保证对比度，支持 prefers-reduced-motion。",
            },
          ],
        },
        {
          kind: "bullets",
          items: [
            "1440×880 与 1080×680 视口始终可见，Agent 不占中间区域。",
            "帮助弹窗包含快速上手、工具参考与 v3.0 设计蓝图，不占用 Dock 与视口。",
            "中英文文案键对等，新增 UI 文案同步 en 与 zh-CN。",
          ],
        },
      ],
    },
    {
      id: "transactions",
      kicker: "03 / Agent 与事务",
      title: "一致的修订、锁窗口与可恢复终态",
      summary: "模型等待不持文档锁，每次提交以 expected_revision 防护并发覆写。",
      blocks: [
        {
          kind: "table",
          headers: ["模式", "行为", "写边界"],
          caption: "四种工作模式",
          rows: [
            ["Ask", "只读问答与解释，写意图需用户显式切换模式", "写工具在分发前拒绝"],
            ["Inspect", "只读测量、拓扑、剖切与视图控制", "写工具在分发前拒绝"],
            ["Plan", "只读调查后给出完整工具/参数/目标计划，确认后仅执行已批准计划", "未确认不写入"],
            ["Build", "默认乐观执行，以检查点/撤销/revision 检测/原子回滚兜底", "高危工具仍两步审批"],
          ],
        },
        {
          kind: "steps",
          items: [
            {
              index: "01",
              tag: "PREPARE",
              title: "在变更事务窗口获取操作锁",
              body: "模型请求、审批等待、只读轮询不持有 operation 锁；写工具只在 prepare→commit 窗口获取，并携带 expected_revision。",
            },
            {
              index: "02",
              tag: "VERIFY",
              title: "内核构建与双层验证",
              body: "在候选文档上重放特征并计算几何报告与意图断言，生成绑定 document/revision/unit 的 EvidenceBundle；失败不触碰在线文档。",
            },
            {
              index: "03",
              tag: "PRESENT",
              title: "视口 ACK 与 revision 校验",
              body: "向渲染线程发布 SetCadBuild(revision_id)，等待视口 ACK 且不持有文档 inner 锁；ACK 失败或过期则补偿并将旧 revision 重新呈现。",
            },
            {
              index: "04",
              tag: "COMMIT",
              title: "提交并持久化",
              body: "原子提交文档、撤销栈、工作区、证据与审计事件，再发布 UI 事件；任何阶段失败或取消都回滚到旧 revision 并在返回前释放锁。",
            },
          ],
        },
        {
          kind: "bullets",
          items: [
            "并发写防护：GUI 编辑推进 revision 后，Agent 下一次写事务返回结构化 stale_revision 恢复动作，不静默覆盖用户修改。",
            "取消与预算：取消令牌贯穿模型流、审批等待、工具调用、视口 ACK 与内核 worker；取消后不再执行后续工具、立即释放锁并输出收尾总结。",
            "检查点：按 tab/document/revision 作用域 fail-closed 保存，恢复时校验作用域并原子替换；启动时清理悬挂 running/approval/plan 状态。",
            "导入与长任务：queued/importing/meshing/ready/failed/cancelled 状态机，进度/取消/超时与资源预算齐全，启动对账，禁止永久 running。",
            "内核隔离：导入、网格化、重放由 Kernel Worker 进程执行；worker 不可响应时宿主可终止并恢复。",
          ],
        },
      ],
    },
    {
      id: "cad",
      kicker: "04 / CAD 与验证",
      title: "参数化特征真源与面级选择",
      summary: "几何、单位、证据与特征程序绑定在同一文档修订上。",
      blocks: [
        {
          kind: "table",
          headers: ["能力域", "已实现范围", "验证重点"],
          caption: "CAD 内核能力",
          rows: [
            [
              "特征建模",
              "基础体、带孔板、布尔、变换、圆角、倒角、抽壳、楔形、线性/环形阵列、镜像、扫掠、拉伸/旋转/放样/路径扫掠",
              "参数校验、原子重放、错误保留原状态",
            ],
            [
              "草图与基准",
              "基准面与偏移平面、局部坐标系、折线/圆弧/圆/样条草图、约束求解、内孔与组合布尔",
              "非原点平面建模、约束确定、重放与工程往返",
            ],
            [
              "参数与绑定",
              "命名表达式（依赖图与环路检测）、标量/向量分量/整数/旋转轴/约束尺寸绑定",
              "非法值回滚、解绑冻结、重放一致",
            ],
            [
              "查询与选择",
              "体积/面积/质心/包围盒、拓扑面边索引、轴对齐剖切、7 个标准视图、面级 SelectionTarget face_id",
              "文档/修订绑定、无选择或旧修订 fail-closed",
            ],
            [
              "单位与持久化",
              "显式 mm/inch 与 1 inch = 25.4 mm 容差换算；工程 v6（unit/revision_id/导入缓存）；兼容 v1–v5 默认 mm",
              "单位往返、STEP 转换、非法单位拒绝",
            ],
            [
              "文件交换",
              "STEP/BREP 导入与 STEP/STL/OBJ/BREP 导出；导入预览、目标文档、单位、覆盖确认、进度/取消/超时",
              "LFS 前置矩阵、网格完整覆盖、导入缓存 SHA-256 降级",
            ],
          ],
        },
        {
          kind: "callout",
          tone: "amber",
          title: "验证印章不是意图正确证明",
          text: "几何检查覆盖形状有效性、体积/拓扑回归与网格完整性；意图断言通过测量核对目标尺寸、位置、体积或选择目标。UI 分开展示“几何有效性”与“意图符合性”，二者可分别为通过/失败/未配置；证据束持久化到会话库并绑定文档修订与单位。",
        },
        {
          kind: "bullets",
          items: [
            "预览与提交分离：Preview 在内存克隆上重放并返回验证与体积/面积，不获取事务提交、不进入撤销栈；Apply 才提交并推进 revision。",
            "删除/替换保护：替换当前文档几何或特征历史时要求本地确认；失败、取消或非法参数不改文档与视口。",
            "参数绑定在特征编辑后重放并保留稳定 FeatureId；删除被绑定特征时解绑或拒绝策略明确，不允许悬空绑定。",
            "导出前展示当前文档验证状态；覆盖需确认；导出原子写入，失败不留半文件。",
          ],
        },
      ],
    },
    {
      id: "security",
      kicker: "05 / 安全与数据治理",
      title: "凭据、出域、路径、插件与审计边界",
      summary: "数据边界是产品功能，不是附录。",
      blocks: [
        {
          kind: "cards",
          columns: 2,
          items: [
            {
              tag: "CREDENTIALS",
              title: "OS 凭据库（DPAPI）",
              body: "API Key 写入 OS 凭据库（当前 Windows DPAPI 加密的独立凭据 blob），provider.json 仅保存 api_key_ref 引用与公开配置，启动时自动迁移旧明文并清理；UI 仅返回提示后缀，不在日志、审计或出域消息中记录明文凭据。",
            },
            {
              tag: "EGRESS",
              title: "出域治理",
              body: "发送给在线模型前按清单包含可选类别（文档摘要、特征列表、参数、选择、文件列表、截图），自动脱敏密码/Key/令牌、路径与邮箱，并保留 <untrusted_tool_output> 边界标签。",
            },
            {
              tag: "SANDBOX",
              title: "路径与导入隔离",
              body: "统一 path_policy 规范化沙箱根内的 imports/projects/exports/captures；拒绝目录穿越、绝对越界、符号链接/联接逃逸与 Windows 设备名；导入矩阵带 LFS 指针前置检查。",
            },
            {
              tag: "PLUGINS",
              title: "最小能力白名单",
              body: "插件与外部 MCP 必须声明 executable/args/env/cwd 与文件/网络/进程/环境变量能力；默认拒绝未声明能力，进程退出与超时由宿主清理。",
            },
            {
              tag: "INJECTION",
              title: "提示注入边界",
              body: "工具输出使用 untrusted 边界并中和内部闭合标记/控制字符；插件描述与外部元数据带不可信前缀；检测到注入模式写入审计；高风险导出/导入/工程保存/加载强制两步确认。",
            },
            {
              tag: "AUDIT",
              title: "可复现审计",
              body: "SQLite schema v5 audit_events 记录 session/turn/tool/mutation/revision 关联 ID、审批与导出等动作，凭据脱敏；支持 JSON/Markdown 审计报告导出，用于复现与门禁核验。",
            },
          ],
        },
        {
          kind: "bullets",
          items: [
            "出域清单与脱敏结果可在提供方设置中预览，默认最小化不必要字段。",
            "所有路径访问以规范沙箱根为边界，不依赖字符串前缀判断。",
            "安全套件覆盖路径/能力白名单、注入边界与回合策略、高风险二次确认、审计可复现性。",
          ],
        },
      ],
    },
    {
      id: "evaluation",
      kicker: "06 / 评测与交付",
      title: "分离基线、真实/模拟标注与发布门禁",
      summary: "不同证据回答不同问题，不能用单一 100/100 代替全部质量判断。",
      blocks: [
        {
          kind: "table",
          headers: ["评测", "回答的问题", "基线策略"],
          caption: "评测体系",
          rows: [
            [
              "100 场景工具回归",
              "确定性工具链与恢复行为是否漂移",
              "benchmarks/baseline.json 保持 100/100、match 零漂移",
            ],
            [
              "scripted-e2e",
              "离线脚本下北极星多步任务能否完成并产出证据",
              "独立 benchmarks/e2e-baseline.json，CI 必过",
            ],
            [
              "live-llm-e2e",
              "真实模型在报告版本/重复下表现如何",
              "独立报告、版本/重复/波动与失败分类；无 Key 跳过不硬阻断",
            ],
            [
              "意图与故障注入",
              "意图断言反例是否失败、检查点/视口/取消/导入故障能否收敛恢复",
              "独立报告，锁定 stale/missing 与锁释放语义",
            ],
            [
              "选择与草图实体",
              "面级 select→act 与基准面/圆弧/圆/样条建模是否闭环",
              "selection 4/4、sketch-entities 5/5 独立套件",
            ],
            [
              "视觉与安全",
              "视觉产物真实渲染还是显式 simulated 标签；安全边界是否拒绝越权",
              "视觉报告标注 real/simulated；security 5/5",
            ],
          ],
        },
        {
          kind: "steps",
          items: [
            {
              index: "M1",
              tag: "基础",
              title: "模式、事务、检查点、证据与安全基座",
              body: "Ask/Inspect 硬只读、revision 与 MutationCoordinator、锁窗口收窄、取消与预算、检查点作用域、证据持久化、单位与工程 v6、凭据与出域、渲染队列/终态/结构化日志。",
            },
            {
              index: "M2",
              tag: "导入与布局",
              title: "导入闭环、Worker 隔离与视口优先骨架",
              body: "导入矩阵与 LFS 门禁、Kernel Worker spike 与进程隔离、导入状态机/取消/超时、统一文件入口、导入缓存与视口优先三栏骨架。",
            },
            {
              index: "M3",
              tag: "任务与评测",
              title: "北极星任务、意图验证、双 E2E 与故障注入",
              body: "意图断言与反例、脚本 E2E、布局与真实性标注、面级选择前置、错误收敛与视口真实/模拟视觉评测。",
            },
            {
              index: "M4",
              tag: "选择",
              title: "面级 select→act 闭环",
              body: "射线→三角索引→CadPartRange→face_id，选择进入 Agent 上下文与 composer 芯片，面工具 fail-closed 与证据前后测量，选择 E2E 4/4。",
            },
            {
              index: "M5",
              tag: "加固",
              title: "工作台、编辑器、安全、草图与发布门禁",
              body: "视口优先布局与可访问性/i18n、完整特征编辑器与预览/破坏性确认、安全审计加固、文档/帮助/蓝图同步、基准面与圆弧/圆/样条草图、提示注入与二次确认、G5 发布候选门禁。",
            },
          ],
        },
        {
          kind: "callout",
          tone: "green",
          title: "发布门禁",
          text: "cargo check --workspace --all-targets、npm --prefix web run build、cargo build --release -p desktop、100 场景 baseline match 零漂移，以及 scripted E2E、故障注入、选择、安全、草图实体、导入矩阵与文档一致性检查共同构成 G5；发布报告记录版本、样本哈希与已知限制。",
        },
      ],
    },
  ],
  figures: {
    hero: {
      prompt: "提示",
      plan: "计划",
      act: "工具",
      verify: "验证",
      kernel: "dogs B-Rep",
      verified: "几何 + 意图证据",
    },
    layout: {
      windowTitle: "OpusCAD",
      rail: "文档 / 特征 / 检查点",
      agent: "Agent 任务流",
      viewport: "大尺寸 3D 视口",
      dock: "上下文 Dock",
      tabs: ["Agent", "属性/参数", "验证/测量", "文件", "高级"],
    },
    loop: {
      center: "CAD Agent",
      centerSub: "受限工具循环",
      nodes: ["理解", "规划", "执行", "验证", "审计", "汇报"],
      contextTitle: "每轮读取的版本化上下文",
      contextItems: [
        "文档、修订、模式与检查点",
        "特征树、参数与绑定",
        "选择目标与当前测量",
        "最近证据束与审计摘要",
        "沙箱文件与可选截图",
      ],
      gatesTitle: "硬边界与保证",
      gates: ["几何 + 意图双层验证", "高危两步审批", "revision 并发防护", "失败/取消原子回滚"],
    },
    turn: {
      userPrompt: "在 120×80×10 安装板上添加 4 个 Ø8 通孔并做 R3 圆角。",
      planTitle: "计划 / 4 步",
      stepStateDone: "完成",
      stepStateRunning: "进行中",
      stepStateQueued: "排队",
      steps: ["创建基板", "按目标位置切 4 个通孔", "外边缘圆角 R3", "验证几何与意图并总结"],
      checkpoint: "检查点 CP-01 / 回合开始",
      thought: "推理已折叠 / 可展开",
      toolName: "geometry.boolean",
      toolArgs: '{"operation":"cut","tool":"cylinder","radius":4}',
      metrics: ["体积 以证据为准", "包围盒 120 x 80 x 10", "单位 mm"],
      verification: "几何 5 / 5 + 意图断言",
      reply: "通孔与圆角已完成并通过几何与意图验证，证据已绑定修订与单位。",
      chips: ["测量壁厚", "导出 STEP", "验证意图"],
      callouts: [
        "计划轨：写入前展示工具、参数与目标，Plan 确认后才执行。",
        "单动作单卡片：参数、测量、证据与错误附着在对应调用上。",
        "双层印章：几何有效性与意图符合性分开显示。",
        "检查点：按标签、文档与修订作用域保存并原子恢复。",
        "取消与预算：停止后立即释放锁并输出收尾总结。",
      ],
    },
    capability: {
      phases: ["建模", "草图", "证据", "安全"],
      stages: [
        {
          title: "参数化特征",
          caption: "基础体、带孔板、布尔、变换、圆角、倒角、抽壳、楔形、阵列、镜像、扫掠与草图驱动特征。",
        },
        {
          title: "基准面与草图",
          caption: "基准面/偏移平面、局部坐标系、折线/圆弧/圆/样条草图、约束求解、内孔与组合布尔。",
        },
        {
          title: "查询与选择",
          caption: "测量、拓扑、剖切、标准视图、面级 face_id 选择与 composer 芯片、证据前后测量。",
        },
        {
          title: "数据与边界",
          caption: "显式 mm/inch 与工程 v6、导入缓存与 Kernel Worker、OS 凭据库、出域治理、插件最小能力、不可信边界与审计。",
        },
      ],
    },
    architecture: {
      layers: [
        "WebView2 / React 视口优先工作台",
        "Tauri 桌面宿主 / 命令边界 / MutationCoordinator",
        "harness-agent / harness-ai / harness-cad / harness-viz / harness-plugin / harness-eval",
        "Kernel Worker / dogs B-Rep / rustcoin3d wgpu / SQLite / 在线 LLM",
      ],
      current: "v3.0 目标架构",
      planned: "M1–M5 实施对齐",
    },
    trust: {
      stages: ["意图", "模式与审批", "expected_revision", "dogs 内核", "几何+意图证据", "视口 ACK", "提交与审计"],
      failureTitle: "原子回滚",
      failureText: "失败或取消恢复旧 revision，释放操作锁并给出可操作错误",
      feedback: "结构化恢复动作与重试",
      evalTitle: "分离评测门禁",
      evalSteps: ["100 工具回归", "scripted/live E2E", "选择/草图/故障/安全/视觉套件"],
    },
    roadmap: {
      phases: [
        { code: "M1", title: "契约、事务与安全基座", tag: "基础" },
        { code: "M2", title: "导入隔离与工作台骨架", tag: "IO/UI" },
        { code: "M3", title: "北极星任务与评测门禁", tag: "评测" },
        { code: "M4", title: "面级 select→act", tag: "交互" },
        { code: "M5", title: "编辑器、可访问性与发布加固", tag: "交付" },
      ],
      axisStart: "已实施",
      axisEnd: "产品 v1 后扩展",
    },
  },
};

export default content;
