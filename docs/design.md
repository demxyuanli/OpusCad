# 3DExplorer 设计文档

| 项目 | 内容 |
| --- | --- |
| 文档版本 | 1.0 |
| 适用代码基线 | `3DExplorer` workspace `0.1.0` |
| 对应需求文档 | [requirements.md](./requirements.md) |
| 文档状态 | 与当前已实现系统对齐 |

## 1. 设计目标与原则

1. **单一事实来源**：CAD 文档由参数化特征程序（`Vec<Feature>`）定义，形状、元数据、验证结果与视口网格均由重放派生，避免“快照与历史不一致”。
2. **验证优先**：任何几何进入视口或文档前必须通过五项验证；失败即拒绝，且不产生部分状态。
3. **原子事务**：特征编辑、重放、工程加载与历史移动失败时完整回滚，错误携带特征索引与标签，供模型自纠正。
4. **关注点分层**：模型协议（`harness-ai`）、Agent 推理与工具编排（`harness-agent`）、几何内核桥接（`harness-cad`）、渲染桥接（`harness-viz`）、评测与回归基准（`harness-eval`）、桌面宿主与前端 UI（`apps/desktop`、`web`）相互独立。
5. **默认安全**：文件类工具位于沙箱目录并默认需要用户审批；所有路径解析执行规范化与包含性校验。
6. **可维护与可扩展**：模块化拆分为小文件（单个 Rust 文件 ≤ 800 行），JSON/Schema 驱动工具定义、工程文件与事件快照，新增原始体、工具或提供方可按既有模式扩展。

## 2. 总体架构

```mermaid
graph TD
    subgraph Renderer["WebView2 (React + TypeScript + Vite)"]
        UI["App.tsx 工作台"]
        TL["TimelineEntryView / InspectorDock / SandboxPanel / ParametersPanel / EvalPanel / ProviderSettings"]
        API["api.ts (Tauri invoke + event)"]
    end

    subgraph Host["Tauri v2 主进程 (apps/desktop)"]
        CMD["main.rs Tauri commands"]
        AGH["agent_host.rs 事件发布 / 提供方配置"]
        VT["viewport_tools.rs ToolExecutor 实现 / 审批注册表"]
        DOC["document.rs DocumentState (current + undo/redo)"]
        SBX["sandbox.rs 工作区与路径校验"]
        EVAL["eval_host.rs run_evaluation / save_eval_report"]
    end

    subgraph Core["Rust Workspace Crates"]
        AG["harness-agent: run_turn / tools / intent / policy / session"]
        AI["harness-ai: ProviderConfig / OpenAiProvider / SSE / Message"]
        CAD["harness-cad: spec / model / verify / feature / document / io"]
        EV["harness-eval: HeadlessExecutor / RecoveryProvider / scenarios / report"]
        VIZ["harness-viz: ViewportHost / scenes / cad / display"]
    end

    subgraph External["外部依赖"]
        DOGS["dogs (OCCT Rust port)"]
        RC3D["rustcoin3d (wgpu 30)"]
        LLM["OpenAI-compatible HTTP endpoint"]
    end

    UI --> TL --> API
    API -->|invoke| CMD
    CMD --> DOC
    CMD --> AGH
    CMD --> SBX
    CMD --> EVAL
    AGH -->|spawn thread| AG
    AG --> VT
    AG --> AI
    VT --> CAD
    VT --> DOC
    VT --> VIZ
    DOC --> CAD
    AI --> LLM
    CAD --> DOGS
    VIZ --> RC3D
    EVAL --> EV
    EV --> AG
    EV --> AI
    EV --> CAD
    AGH -->|"harness-event (snapshot)"| API
```

### 2.1 进程与线程模型

| 执行单元 | 所属 | 职责 | 同步/通信 |
| --- | --- | --- | --- |
| Tauri 主线程 / Win32 消息循环 | `apps/desktop` | 创建主窗口、原生视口宿主、文档与 Agent 状态；处理 Tauri 命令（`submit_prompt` 仅启动线程并立即返回） | `State<'_, _>`、`Arc<Mutex<...>>` |
| WebView2 渲染线程 | 前端 | React 渲染、事件订阅、300 ms 轮询、`requestAnimationFrame` 矩形同步 | Tauri `invoke` 与 `event.listen` |
| `harness-agent` 线程 | 每次 `submit_prompt` 创建 | 执行 `run_turn`：调用提供方流式接口、执行工具、请求审批、发布快照 | `Arc<Mutex<HarnessSnapshot / Vec<ChatMessage>>>`、`AppHandle::emit` |
| `harness-viz-render` 线程 | `ViewportHost::new` 创建一次 | winit 事件循环 + wgpu 渲染；处理 `SetRect` / `SetScene` / `SetCadBuild` / `SetDisplayMode` / `ResetCamera` / `Shutdown`；回调内 panic 捕获并重建引擎，保持事件循环存活 | `EventLoopProxy<UserEvent>` 与 `SharedStatus`（原子量 + 互斥锁） |

## 3. 代码库结构

```
3DExplorer/
├── Cargo.toml                      workspace: harness-ai / harness-agent / harness-cad / harness-eval / harness-viz / apps/desktop
├── .gitignore / .gitattributes     Git ignore rules, LF normalization, and LFS tracking for data/occ models
├── README.md                       项目总览、环境要求、快速开始、配置、使用、评测与开发约定
├── docs/
│   ├── requirements.md             需求文档（本文档关联）
│   └── design.md                   设计文档
├── benchmarks/
│   └── baseline.json               可复现评测基线报告（harness-eval 生成）
├── data/occ/                       STEP / OBJ 样本文件
├── crates/
│   ├── harness-ai/                 模型提供方适配层
│   │   └── src/{lib,config,message,provider,sse,openai}.rs
│   ├── harness-agent/              Agent 循环与工具系统
│   │   └── src/{lib,runner,tools,tool_defs,tool_args,policy,session,intent,intent_edit,local_provider,text_tool_calls,persistence,session_store,session_db}.rs (+ intent/{spec,lexer,intro}.rs, session_db/migrate.rs)
│   ├── harness-cad/                B-Rep 几何内核桥接
│   │   └── src/{lib,spec,model,verify,feature,document,io}.rs (+ document/replay/shell.rs)
│   ├── harness-eval/               无头评测与回归基准
│   │   └── src/{lib,main,executor,provider,scenarios,verification,report}.rs (+ verification/{helpers,envelopes,features,viewport}.rs, scenarios_ext/{plans,features,tools}.rs)
│   └── harness-viz/                渲染引擎桥接
│       └── src/{lib,viewport,platform,scenes,cad,display}.rs (+ viewport/render/{sync,capture}.rs)
├── apps/desktop/                   Tauri v2 桌面宿主
│   ├── tauri.conf.json
│   └── src/{main,document,document_commands,viewport_commands,viewport_tools,agent_host,eval_host,sandbox,platform,session_commands}.rs (+ document/store.rs, agent_host/{provider,jobs,export}.rs, viewport_tools/{checkpoint,state}.rs)
└── web/                            React + TypeScript 前端
    ├── package.json / vite.config.ts / index.html / tsconfig*.json
    └── src/
        ├── main.tsx / App.tsx / api.ts / types.ts / cad.ts / Icons.tsx
        ├── NavRail.tsx / ApprovalInbox.tsx / DocumentTabBar.tsx / TimelineEntryView.tsx / InspectorDock.tsx
        ├── ParametersPanel.tsx / FeatureEditor.tsx / featureEdit.ts
        ├── EvalPanel.tsx / SandboxPanel.tsx / ProviderSettings.tsx
        ├── AppearanceSettings.tsx / appearance.ts / labels.ts
        ├── i18n/{index.ts,locale.ts,I18nContext.tsx,en.ts,zh-CN.ts}
        └── styles.css + styles/{base,agent,approval,viewport,workspace,eval,params,provider,appearance}.css
```

### 3.1 Crate 依赖关系

| Crate | 依赖 | 说明 |
| --- | --- | --- |
| `harness-cad` | `occt-core`、`occt-topo`、`occt-exchange`（`../../../dogs/crates/*`）、`serde`、`serde_json` | 不依赖 UI/网络，可独立用于无头建模与测试 |
| `harness-viz` | `harness-cad`、`rc3d-core`、`rc3d-engine`、`rc3d-engine-api`、`rc3d-scene`、`rc3d-scene-api`（`../../../rustcoin3d/crates/*`）、`winit`；`windows` 仅目标平台为 Windows 时启用 | 视口宿主直接消费 `CadBuild`；平台挂载逻辑隔离在 `platform.rs` |
| `harness-ai` | `reqwest`（blocking + json）、`serde`、`serde_json` | 屏蔽模型厂商协议细节 |
| `harness-agent` | `harness-ai`、`harness-cad`、`serde`、`serde_json` | 不依赖 Tauri 或渲染引擎；通过 `ToolExecutor` trait 解耦宿主 |
| `harness-eval` | `harness-agent`、`harness-ai`、`harness-cad`、`serde`、`serde_json` | 纯无头评测；提供库 API 与 `harness-eval` CLI，可独立运行回归基线 |
| `desktop` | 五个 harness crate、`tauri`、`serde`、`serde_json`；`windows` 与 `raw-window-handle` 仅在目标平台为 Windows 时启用 | 组合根（composition root），唯一接触 Tauri 命令与文件系统的位置；平台句柄与对话框集中在 `platform.rs` |

依赖方向严格单向：`desktop -> harness-agent -> harness-ai / harness-cad`，`desktop -> harness-viz -> harness-cad`，`desktop -> harness-eval -> harness-agent / harness-ai / harness-cad`。

## 4. harness-cad 详细设计

### 4.1 模型规格（`spec.rs`）

- `CadKind`：`Box`、`Cylinder`、`Sphere`、`Cone`、`Torus`、`PlateHole`，支持 `parse` / `as_str` / `title` / `source`（标注对应的 `dogs` 原语调用）。
- `CadSpec`：扁平参数结构，所有类型共享字段：`kind`、`width`、`depth`、`height`、`radius`、`top_radius`、`major_radius`、`minor_radius`、`hole_radius`、`deflection`。
- `CadSpec::for_kind`：按类型提供默认值（box 4×3×2、cylinder r1.5 h3、cone r1.6/r0.6 h3、torus R1.6/r0.6、plate_hole 4×3×1 hole r0.8、deflection 0.05）。
- `CadSpec::validate`：按类型校验有限性、正数、偏导范围与几何约束（详见需求 FR-GEO-02）。
- `CadSpec::label`：生成如 `Box 4.00 x 3.00 x 2.00`、`Torus R=1.60 r=0.60` 的显示标签。

### 4.2 构建与三角化（`model.rs`）

处理管线：

1. `spec.validate()`。
2. `shape_from_spec(spec)`：调用 `dogs`（`occt_topo::primitives::BRepPrimBox / Cylinder / Sphere / Cone / Torus`）生成 `TopoShape`；`PlateHole` 构建长方体与高度 3 倍的圆柱，偏移至 `(width/2, depth/2, -height)` 后以 `BoolOp::Cut`、容差 `1e-6` 布尔切割。
3. `build_from_shape(shape, spec, meta)`：
   - 统计面/边/顶点数；
   - `mesh_shape(shape, deflection)` 三角化并 `compute_vertex_normals`；
   - 坐标转换 `to_render_point / to_render_direction`：`(x, y, z) -> (x, z, -y)`（OCCT Z-up 转视口 Y-up 的 -90° 绕 X 旋转）；
   - 组装 `CadMesh { positions, normals, indices, triangles }`，索引为 `u32`；
   - `brep_gprop::volume` 求体积，`shape_mesh_surface_area` 求网格面积，`compute_bounds` 求包围盒；
   - 生成 `VerificationReport`。
4. 返回 `CadBuild`：`spec`、`kind`、`title`、`source`、`label`、`mesh`、`volume`、`surface_area`、`bbox_min/max`、`face_count/edge_count/vertex_count`、`verification`。

### 4.3 几何验证（`verify.rs`）

`verify_shape` 生成 `Vec<CheckItem>`，`VerificationReport::from_checks` 要求非空且全部通过：

| 检查名 | 通过条件 | 详情格式 |
| --- | --- | --- |
| `topology` | `face_count > 0 && vertex_count > 0` | `F {faces} / E {edges} / V {vertices}` |
| `boundary` | `occt_topo::brep_check::is_valid(shape)` | `BRepCheck_Analyzer passed` 或 rejected |
| `mesh` | `triangles > 0` | `{n} triangles` |
| `volume` | 有限且 `> 0` | `{volume:.3}` |
| `surface_area` | 有限且 `> 0` | `{area:.3}` |

`summary()` 输出 `PASS (topology, boundary, mesh, volume, surface_area)` 或 `FAIL (...)`；`failures()` 返回失败项列表。

### 4.4 特征模型（`feature.rs`）

**枚举与序列化**（`#[serde(tag = "op", rename_all = "snake_case")]`）：

```json
{ "op": "primitive", "spec": { "kind": "box", "width": 4, "depth": 3, "height": 2, "radius": 1.5, "top_radius": 0.6, "major_radius": 1.6, "minor_radius": 0.6, "hole_radius": 0.8, "deflection": 0.05 } }
{ "op": "boolean", "operation": "cut", "operand": { "spec": { ... }, "translate": [2, 1.5, 0], "rotate_deg": [0, 0, 0] } }
{ "op": "transform", "translate": [1, 0, 0], "rotate_deg": [0, 0, 45] }
{ "op": "fillet", "radius": 0.2, "edges": [0] }
{ "op": "import", "label": "STEP a3n00 (part)", "source": "occt-exchange: STEPControl_Reader", "kind": "step_import", "title": "STEP Model", "path": "imports/a3n00.stp", "format": "step" }
```

- `BooleanOp`：`Cut` / `Fuse` / `Common`，`parse` 支持同义词（difference/subtract、union/join/merge/combine、intersect/intersection），`symbol` 分别为 `-` / `+` / `&`。
- `BooleanOperand::shape()`：校验规格、构建基形状，再按 `translate` / `rotate_deg` 应用 `transformed_copy`；`describe()` 生成定位描述。
- 变换合成顺序：`build_transform` 按 **X → Y → Z** 依次左乘旋转（`GpTrsf::multiply`），最后设置平移分量；所有数值必须有限。
- `Feature::Fillet { radius, edges }`：`validate_fillet(radius, edges)` 要求半径有限且为正、边索引列表非空、索引互不重复；重放时调用 `occt_topo::fillet_edge::fillet_edge_chain(&shape, edges, radius)`，结果必须包含面；元数据 `kind = "fillet"`、`title = "Fillet"`、`source = "dogs: BRepFilletAPI_MakeFillet"`，标签追加 ` (fillet r={radius:.2})`。`edges` 使用 0-based 边索引；`#[serde(default)]` 兼容缺省为空列表后由校验拒绝。
- `Feature::apply_edit(&mut self, edit)`：
  - `Primitive`：仅接受尺寸字段，拒绝 operation/operand_kind/translate/rotate_deg/edges；
  - `Boolean`：可改 `operation`；改 `operand_kind` 时若类型变化则以 `CadSpec::for_kind` 重置操作数规格并保留 deflection；可改操作数尺寸、`translate`、`rotate_deg`；校验有限性、规格与变换；
  - `Transform`：可改 `translate` / `rotate_deg`，不允许全零；
  - `Fillet`：可改 `radius` / `edges`（均保留旧值作为默认），编辑后调用 `validate_fillet` 校验；
  - `Import`：返回 `import features cannot be edited`。
- `Feature::kind()` / `label()` / `editable()`：`editable = !Import`，用于历史列表展示。
- `FeatureEdit`：可选字段补丁结构（`operation`、`operand_kind`、8 个尺寸字段、`translate`、`rotate_deg`、`radius`、`edges`），`is_empty()` 用于拒绝空编辑。
- `HistoryFeature { index, kind, label, editable, detail: Option<Feature> }` 与 `DocumentHistory { can_undo, can_redo, features }` 为历史状态传输对象；`detail` 携带特征的完整序列化结构，供前端特征树表单回填 primitive 规格、boolean 运算/操作数、transform 平移旋转、fillet 半径/边列表与 import 只读信息。
- `Feature` v3 扩展：`Wedge`、`Chamfer`、`Shell`、`Pattern`、`Mirror`、`Sweep` 与稳定 `FeatureId`（`F-nnn`）/ 名称元数据。`FeatureTarget { Index, Id, Name }` 支持按索引、ID 或名称编辑；`feature_edit` 仅提供 `name` 时重命名。
- `ProjectFile { format, version, deflection, features, feature_ids, feature_names, next_feature_id }`，常量 `PROJECT_FORMAT = "3dexplorer-cad-project"`、`PROJECT_VERSION = 3`、`MIN_PROJECT_VERSION = 1`；`ProjectInfo { path, bytes, feature_count }`。加载接受 v1/v2/v3，缺失的 ID/名称自动补齐，保存统一写 v3。

### 4.5 参数化文档（`document.rs`）

**内部状态**：

```text
CadDocument {
    features: Vec<Feature>,   // 单一事实来源
    deflection: f64,
    base_shape: TopoShape,    // 首特征基形状（导入文档用于编辑时缓存）
    shape: TopoShape,         // 重放结果
    spec: CadSpec,            // 元数据参数（导入文档为带 deflection 的 Box 基规格）
    meta: BuildMeta { kind, title, source, label }
}
```

**重放算法 `replay(features, deflection, import_root, cached_import_shape)`**：

1. 校验 `deflection ∈ (0, 1]`；特征列表为空返回 `feature history is empty`。
2. 处理首特征：
   - `Primitive`：校验规格 → `shape_from_spec` → 必需有面；元数据取自规格。
   - `Import`：若提供 `cached_import_shape` 直接复用（编辑场景）；否则要求特征带 `path` 与 `import_root`，`resolve_relative_import` 禁止绝对路径与 `..`/根/前缀，检查文件存在，按可选 `format`（或扩展名推断）解析并导入。
   - 其他类型：`the first feature must be a primitive or an import`。
3. 依次处理 `features[1..]`：
   - `Primitive` / `Import`：不允许出现在首特征之后。
   - `Boolean`：构建操作数形状 → `boolean(&shape, &tool, op.to_occt(), 1e-6)`；结果面无面时报错提示操作数可能不相交；更新形状与元数据：`kind = boolean_{op}`、`title = op.title()`、`source = op.source()`、`label = "{base_label} {symbol} {operand.describe()}"`。
   - `Transform`：拒绝全零变换 → `build_transform` → `transformed_copy` → 必需有面；元数据标签追加 ` (transformed)`。
   - `Fillet`：`validate_fillet` → `fillet_edge_chain` → 必需有面；元数据 `kind = "fillet"`、`label = "{label} (fillet r={radius:.2})"`。
4. 任何步骤错误统一以 `feature {position} ({feature.label()}): {message}` 包装后返回；调用方状态不变，实现**原子回滚**。
5. 返回 `Replayed { base_shape, shape, spec, meta }`，并写入 `spec.deflection = deflection`。

**公共 API**：

| 方法 | 行为 |
| --- | --- |
| `from_spec(spec)` | 以单个 `Primitive` 特征创建文档（使用 `spec.deflection`）。 |
| `from_import(imported, deflection, stored_path, format)` | 以单个 `Import` 特征创建文档，使用已解析形状作为缓存基形状。 |
| `from_project(project, import_root)` | 校验格式与版本范围（`1 <= version <= 2`）后重放特征；导入特征从 `import_root` 解析。 |
| `to_project()` / `save_project(path)` | 序列化 JSON（pretty + 末尾换行），自动建父目录，返回 `ProjectInfo`。 |
| `load_project(path, import_root)` | 读取 JSON → `from_project`，错误包含文件路径上下文。 |
| `apply_boolean(op, operand)` / `apply_transform(t, r)` / `apply_fillet(radius, edges)` | 克隆特征列表、追加特征后调用 `replace_features`，失败时原文档不变。 |
| `edit_feature(index, edit)` | 校验 1-based 索引与空补丁；克隆特征、`apply_edit`（错误附 `feature {index} ({label})`）、`replace_features`；失败时原文档不变。 |
| `replace_features(features)` | 若首特征为 `Import`，携带 `self.base_shape` 作为缓存基形状重放，成功后才覆盖所有字段。 |
| `features()` / `deflection()` / `spec()` / `meta()` / `shape()` | 只读访问。 |
| `history_entries()` | 映射为 `Vec<HistoryFeature>`，每条附带 `detail: Some(feature.clone())`。 |
| `to_build()` | `build_from_shape(&self.shape, &self.spec, self.meta.clone())` 生成可呈现的 `CadBuild`（含重新三角化、指标与验证）。 |
| `export(format, path, deflection)` | 委托 `io::export_shape`。 |

### 4.6 文件交换（`io.rs`）

- `ExportFormat`：`Step` / `Stl` / `Obj` / `Brep`；`parse` 大小写不敏感并支持 `stp` 作为 STEP 别名；`extension()` 即格式名。
- `ImportFormat`：`Step` / `Brep`；`from_path` 按扩展名推断。
- `export_shape`：校验 deflection；自动建父目录；STEP 优先 `write_step_with_name(shape, label)`，失败回退 `write_shape_step`；BREP 用 `write_brep_file`；STL/OBJ 使用 `occt_exchange::brep_exchange::{brep_write_stl, brep_write_obj}`；返回字节数。
- `import_shape`：STEP 读取 `read_step_file`，多形状时 `model.as_compound()`，标签格式 `STEP {file} ({name})` 或 `STEP {file} ({n} shapes)`；BREP 读取 `read_brep_file`；校验拓扑非全空；返回 `ImportedShape`（形状、kind、title、source、label、面/边/点计数）。

## 5. harness-viz 详细设计

### 5.1 视口宿主（`viewport.rs` / `viewport/render.rs`）

- `ViewportHost` 持有 `EventLoopProxy<UserEvent>`、缩放因子、`Arc<SharedStatus>`、渲染线程 `JoinHandle` 与停止标志；事件循环与引擎生命周期代码拆分到 `viewport/render.rs`，窗口矩形应用、标准视图映射与状态同步迁入 `viewport/render/sync.rs`（87 行），离屏截图 `handle_capture`（含 panic 隔离与 PNG 编码）迁入 `viewport/render/capture.rs`（56 行）。
- `ViewportHost::new(parent_hwnd)`：非 Windows 编译路径直接返回 `embedded viewport is only supported on Windows`；Windows 上创建通道等待渲染线程回传 proxy（10 秒超时），渲染线程 `run_render_loop` 以 `with_any_thread(true)` 构建 winit 事件循环，交给 `ViewportApp`。winit 全局只允许每个进程创建一个事件循环，因此渲染线程必须长期存活：只有 `Shutdown` 事件才调用 `event_loop.exit()`，`CloseRequested` 不再终止子窗口事件循环；窗口创建失败时保留重试机会，后续 `user_event`/`redraw` 重新尝试创建窗口与引擎。
- 崩溃隔离：`window_event`、`user_event` 与离屏 `Capture` 均以 `catch_unwind` 包裹；引擎/渲染器 panic 时记录 `SharedStatus.error`，丢弃旧 `Engine` 并在下一次事件按当前场景与 CAD 构建重建（连续两次渲染 panic 后回退到默认 `pbr_showcase` 场景，避免死循环）。因此 `viewport_capture` 等操作抛出 panic 不会再杀死渲染线程，后续 `reset_camera` / `viewport_load_example` / `geometry_*` 仍可继续执行。
- 其他线程通过 `send(UserEvent)` 投递事件，不直接阻塞等待执行结果：
  - `SetRect(PendingRect)`：逻辑坐标乘缩放因子（`>= 0.1`）并四舍五入为物理像素，`visible = rect.visible && width > 0 && height > 0`；
  - `SetScene(SceneId)`：清空 CAD 构建与状态，加载示例场景；
  - `SetCadBuild(Arc<CadBuild>)`：清空拾取，`cad::apply_cad_scene`，同步 CAD 状态；
  - `ClearCad`：清空 CAD 构建与状态并恢复当前示例场景（用于新建或切换到空文档标签）；
  - `SetDisplayMode(DisplayMode)`：设置引擎渲染器显示模式；
  - `ResetCamera`：CAD 模型存在时按模型复位相机，否则按示例场景复位；
  - `Shutdown`：退出事件循环并 join 线程（`Drop` 亦触发）。
- `ViewportApp`：
  - `create_window` / `install_engine` / `rebuild_engine`：通过 `crate::platform::attach_parent` 挂载父窗口（Windows 下使用 `RawWindowHandle::Win32(Win32WindowHandle::new(parent))` + `with_parent_window`；非 Windows 返回明确 unsupported 错误），创建无边框、不可缩放、初始不可见的子窗口并保存为 `Window`；`install_engine` 创建 `rc3d_engine_api::Engine::new(&window)`，应用显示模式、注册 `on_pick` 回调写入 `selection`，按 `cad_build` 或 `scene` 恢复场景并应用待处理标准视图；首次失败或 panic 后由 `ensure_ready` 重试。
  - `window_event`：`RedrawRequested` 执行 `engine.render()` 并记录帧数与可见三角形数；`Resized` 调用 `engine.resize`；鼠标左键按下清空拾取；其余事件交给 `engine.handle_window_event`，按 `redraw || camera_changed || scene_consumed` 决定重绘。
  - `about_to_wait`：`continuous_redraw`（动画场景）或 `dirty` 时请求重绘。
  - `apply_window_rect`：设置外层位置、内部尺寸、可见性，并在可见时通过 `SetWindowPos(HWND_TOP, SWP_NOACTIVATE | SWP_SHOWWINDOW)` 提升子窗口层级。
- `SharedStatus` 用原子量存 `running`、`frame_count`、`width/height`、`triangles`，用互斥锁存储字符串与 `CadStatus`。

### 5.2 CAD 场景桥接（`cad.rs`）

- `status_from_build`：生成 `CadStatus`（active、kind、title、source、shape、volume、surface_area、bbox 字符串、topology 字符串、mesh 字符串、deflection、各参数、error=None）。
- `error_status`：视口引擎未就绪时生成带错误消息的非活动状态。
- `build_scene`：
  - 相机：目标为包围盒中心，方向 `Vec3(0.72, 0.58, 1.0).normalize()`，视距 `radius * 3.4`（半径下限 0.25），`PerspectiveCamera::look_at`，FOV 45°、宽高比 800/600；
  - 灯光：主方向光 `(-0.55, -0.85, -0.45)` 强度 1.45，冷色补光 `(0.65, -0.35, 0.55)` 强度 0.55 颜色 `(0.62, 0.72, 1.0)`，点光源位于 `center + (1.4r, 2.0r, 1.6r)` 强度 16 颜色 `(1.0, 0.95, 0.88)`；
  - 网格：`Mesh::from_raw(&positions, &indices).with_normals(normals)`，PBR 材质 `base_color (0.74, 0.78, 0.84)`、`metallic 0.35`、`roughness 0.32`。
- `apply_cad_scene`：清空脚本引擎 `engines = None`，关闭 `continuous_redraw`，加载场景并复位相机。

### 5.3 示例场景与显示模式（`scenes.rs` / `display.rs`）

| 场景 ID | 标题 | 来源示例 | 相机（target / eye） | 动画 |
| --- | --- | --- | --- | --- |
| `pbr_showcase` | PBR Sphere Grid | `rc3d-examples/examples/pbr_scene.rs` | `(8.75, 0.8, 8.75)` / `(21.86, 13.72, 27.11)` | 否 |
| `rotating_cube` | Rotating Cube | `rc3d-examples/examples/rotating_cube.rs` | `(1.0, 0.0, 0.0)` / `(5.0, 4.0, 8.0)` | 是（ElapsedTime / Sine / Gate / Calculator / Compose / Decompose / Concatenate 引擎图） |
| `hello_scene` | Hello Scene | `rc3d-examples/examples/hello_scene.rs` | `(0, 0, 0)` / `(2.0, 2.0, 4.0)` | 否 |

- `pbr_showcase` 构建 7×7 球体网格（间距 2.5），行索引控制粗糙度 0→1、列索引控制金属度 0→1，颜色随金属度/粗糙度经 HSL 转换生成，并带地面方块。
- `set_camera` 将目标点与观察点转换为引擎相机控制器的 `target`、`distance`、`yaw`、`pitch`、`up = Vec3::Y`，并标记 `position_changed`。
- 显示模式集合 `DISPLAY_MODES` 与 `parse_display_mode` / `display_mode_name` 一一对应 `rc3d_core::DisplayMode` 的 6 个变体。

## 6. harness-ai 详细设计

### 6.1 提供方配置（`config.rs`）

- 模式常量：`MODE_OPENAI = "openai"`、`MODE_LOCAL = "local"`；`normalize_mode` 兼容 `openai_compatible`、`compatible`、`fallback`、`offline` 等写法。
- 默认配置：`mode = local`、`base_url = https://api.openai.com/v1`、`model = gpt-4o-mini`、`temperature = 0.2`、`max_tokens = 8192`、`timeout_secs = 120`、`max_iterations = 24`、`confirm_risky_tools = true`。
- 环境变量初始化 `from_env`：
  1. API Key：`THREED_EXPLORER_API_KEY` 或 `OPENAI_API_KEY`；若均缺失且存在 `DEEPSEEK_API_KEY`，则采用 DeepSeek Key 并将 `base_url` 设为 `https://api.deepseek.com`、`model` 设为 `deepseek-flash`（对应模型版本 `DeepSeek-V4.1-Flash-1214`）；
  2. `base_url`：`THREED_EXPLORER_BASE_URL` 或 `OPENAI_BASE_URL`；
  3. `model`：`THREED_EXPLORER_MODEL` 或 `OPENAI_MODEL`；
  4. `mode`：`THREED_EXPLORER_MODE`；未显式指定时若 Key 非空则 `openai`，否则 `local`。
- 已保存配置与环境变量合并 `apply_env_fallback(saved, env)`：已保存 `api_key` 非空时完全以已保存配置为准；若已保存 Key 为空且环境变量提供了 Key，则补入环境 Key，并在已保存的 `base_url` / `model` 仍为默认 OpenAI 值时替换为环境预设（DeepSeek 环境 Key 对应 `https://api.deepseek.com` 与 `deepseek-flash`），且若已保存配置仍为默认的 `local` 回退则切换为环境模式（`openai`）；`normalize_legacy_settings` 在加载时把指向 `api.deepseek.com` 的旧模型名（`deepseek-chat` / `deepseek-reasoner` / `deepseek-v4-flash` / `deepseek-v4-flash-vision-exp`）迁移为 `deepseek-flash`，并把 DeepSeek 配置中 `> 0 且 ≤ 1024` 的旧默认 `max_tokens` 提升为 8192（思考模式推理令牌耗尽会截断工具调用）。
- `validate`：模式合法；`temperature ∈ [0, 2]`；`max_tokens ≤ 32768`；`timeout_secs ∈ [5, 600]`；`max_iterations ∈ [1, 32]`；openai 模式要求 `base_url` 以 `http://` 或 `https://` 开头且 `model` 非空。
- `endpoint` / `chat_completions_url`：去除末尾斜杠，若已以 `/chat/completions` 结尾则原样返回，否则追加 `/chat/completions`。
- `merge_input`：空 `api_key` 输入保留旧 Key；`clear_api_key` 清空；`to_public` 返回脱敏提示（长度 ≤ 4 显示 `****`，否则 `...` + 末四位）与 `api_key_set` 标志。

### 6.2 消息协议（`message.rs`）

- `ChatMessage` 枚举：`System`、`User`、`Assistant { content, tool_calls, reasoning }`、`Tool { tool_call_id, name, content }`；`assistant()` / `assistant_with_reasoning()` 构造 assistant 消息并保留模型返回的 `reasoning_content`；`to_openai()`（等价于 `to_openai_with_reasoning(false)`）映射为 OpenAI Chat Completions 消息格式：带工具调用的 assistant 消息将空 `content` 置为 `null`，`tool_calls[].function.arguments` 原样传递字符串；`tool` 消息仅序列化 `role` / `tool_call_id` / `content`（内部 `name` 不发送，保证严格校验的 OpenAI 兼容端点可接受）；当 `include_reasoning` 为真时为所有 assistant 消息（含带工具调用与最终答复）写入 `reasoning_content` 字段（即使为空字符串也保留），满足 DeepSeek 思考模式在携带 `tools` 时对全部历史回合的回传要求。
- `ToolDefinition` 映射为 `{ type: "function", function: { name, description, parameters } }`。
- `ChatRequest { model, messages, tools, temperature, max_tokens }`。
- `StreamDelta`：`Text(String)`、`Reasoning(String)`、`ToolCall { index, id, name, arguments }`；`ChatResponse` 聚合 `content`、`reasoning`、`tool_calls`、`finish_reason`。

### 6.3 流式提供方（`openai.rs` / `sse.rs`）

- `OpenAiProvider::new`：连接超时 15 秒，总超时按配置（裁剪到 5–600 秒）。
- `request_body`：`model`（请求优先，否则配置）、`messages`、`stream: true`；存在工具时添加 `tools` 与 `tool_choice: "auto"`；当端点或模型名为 DeepSeek / Reasoner 系列时消息转换启用 `reasoning_content` 回传；对 DeepSeek 模型及推理模型（名称含 `deepseek` / `reasoner` / `r1` / `thinking` 或 `o1`/`o3`/`o4` 前缀）省略思考模式不支持的 `temperature`；按需写入 `max_tokens`（>0 时）。
- `send_request`：POST JSON，`Accept: text/event-stream`，有 Key 时加 Bearer 认证；非 2xx 时从响应体提取 `error.message` / `message` / 截断文本返回 `provider returned HTTP {status}: {msg}`。
- `probe_openai(config)`（供桌面 `test_provider` 使用）：校验配置后向 `/chat/completions` 发送最小非流式请求（`max_tokens = 16`、`Reply with exactly: OK`，推理模型同样省略 `temperature`），成功返回 `ProviderProbe { ok, endpoint, model, latency_ms, message }`，失败复用相同的 HTTP/错误提取逻辑返回明确错误。
- 响应分流：
  - `Content-Type` 含 `application/json` → `parse_non_stream`：解析 `choices[0].message` 的 `content`、`reasoning_content`/`reasoning`、`tool_calls`，逐项触发 `StreamDelta`；
  - 否则按 SSE 读取（`read_sse` 支持 `event:` / `data:` 行、注释行、空行分隔；事件名 `error` 直接报错；`[DONE]` 忽略；解析每个 chunk 的 `error`、`choices[0].finish_reason` 与 `delta`）。
- `ToolCallAccumulator`：按 `index` 用 `BTreeMap` 聚合分片；ID 取首个非空值；名称拼接去重（已有名称不重复追加后缀）；参数分片顺序拼接；缺失 ID 生成 `call_{index}`，空参数补 `{}`。
- 推理字段同时兼容 `reasoning_content` 与 `reasoning`。

## 7. harness-agent 详细设计

### 7.1 回合状态机（`runner.rs`）

`run_turn(snapshot, history, config, provider, prompt, executor, on_snapshot)`：

1. 校验提示非空；设置 `busy = true`、规划器标签、`prompt_count += 1`，首条提示生成会话标题（截断至 42 字符）；追加 `user` 时间线条目与用户消息；推送快照。
2. 创建 `plan` 时间线条目，步骤 1 为 `Route prompt to {provider_label}`（done）。
3. 迭代 `0..config.max_iterations`：
   - 追加“Stream model response”（首轮）或“Reason over tool results and stream response”步骤（running）。
   - 组装请求：每轮调用前通过 `executor.state_summary()` 获取实时工作区状态，`build_messages(history, &state)` 在最前加入 `SYSTEM_PROMPT` 与 “Live workspace state” 段落，携带 `tool_definitions()`、`temperature`、`max_tokens`。
   - 调用 `provider.chat_stream`，通过 `StreamState::apply` 实时维护：`text_entry`（assistant 流式条目）、`thought_entry`（thought 条目）、按工具调用 index 维护 `tool_entries` 与参数累积；每次变化推送快照。
   - 模型请求失败：标记流失败、步骤 error、追加失败助手条目、`busy = false`、推送并正常返回。
   - 若响应无原生 `tool_calls`，先调用 `extract_text_tool_calls(content)` 尝试从文本中解析工具调用；成功时以剩余文本替换 `content` 并填充 `tool_calls`，随后进入正常工具循环。`stream.finish` 在 `has_tools` 且最终 `content` 为空时移除流式文本条目；文本条目的 `body` 无条件同步为最终 `content`。
   - `stream.finish`：确定文本/推理条目最终状态（`has_tools` → `done/tool calls`；失败且无工具 → `error/failed`；否则 `done/completed`）；`finish_reason = length` 且无工具时标记错误并追加明确提示引导在提供方设置中提高 `Max tokens`；无工具、无文本且未截断时追加 “The model returned an empty response.” 错误条目；当最终答复或推理非空时将 `ChatMessage::assistant_with_reasoning(content, reasoning, [])` 写回历史以支持下一轮对话（供 DeepSeek 回传 `reasoning_content`），随后完成回合并 `finished = true` 跳出。
   - 规范化工具调用名并写入历史 assistant 消息（arguments 为空则 `{}`，同时保留本轮 `reasoning_content`）。
   - 逐个工具调用：
     - 复用流式阶段创建的条目或新建 tool 条目；写入参数、风险等级、`running` 状态；追加计划步骤（`tool_step_label`）。
     - 若开启 `confirm_risky_tools` 且风险为 `confirm`：条目置 `pending`（`approval_id = entry_id`），计划步骤改为 `Awaiting approval for {display}`，调用 `executor.request_approval(ApprovalRequest { id, tool, arguments, reason, timeout_secs: 300 })`。批准后恢复 running 并继续；拒绝或审批错误则记录 `denied_reason`。
     - 拒绝处理：步骤 error，条目 `denied`，输出 `Denied: {reason}`，历史追加 `error: tool call denied: {reason}`，继续下一个工具。
     - 执行工具（参数 JSON 解析失败直接返回失败结果），记录耗时；成功/失败写入条目与步骤；历史追加 `tool` 消息（失败附 `error: ` 前缀）；若失败置 `tool_failed = true` 供最终无工具文本判定。
   - 模型流中残留未消费的工具条目统一标记为失败并提示未完成。
4. 达到最大迭代未完成：追加 error 计划步骤与说明条目。
5. `busy = false`，推送最终快照。

### 7.2 时间线条目模型（`session.rs`）

- `TimelineEntry`：`id`、`kind`（`user` / `checkpoint` / `plan` / `tool` / `thought` / `assistant`）、`title`、`body`、`status`（`info` / `streaming` / `running` / `pending` / `done` / `error` / `denied`）、`meta`、`tool`、`args`、`output`、`duration_ms`、`approval_id`、`risk`、`steps`、`checkpoint`（回合检查点编号 `CP-nn`，每回合起始插入 `checkpoint` 标记并写入本回合条目）。
- `PlanStep { id, label, status }`；`HarnessSnapshot::update_plan` 根据步骤状态自动推导计划条目状态（含 error → error；含 running/pending → running；否则 done）。
- `HarnessSnapshot`：`session_id`（固定 `session-1`）、`title`（默认 `New session`，首条提示截断生成）、`prompt_count`、`mode`（`AgentMode`，默认 `build`）、`timeline`、`tools`（31 个内置 `ToolDescriptor` 加插件工具）、`runtime`（agent/planner/kernel/renderer/sandbox/sessions 描述）、`busy`、`pending_plan`、`checkpoints`、`last_capture`、私有 `next_id`。
- 初始时间线包含一条欢迎助手条目。

### 7.3 工具分发与参数处理（`tools.rs` / `tool_defs.rs` / `tool_args.rs`）

- `ToolExecutor` trait 将工具执行与宿主解耦，方法覆盖：`build_cad`、`set_display_mode`、`reset_camera`、`load_example`、`boolean`、`transform`、`fillet`、`export_file`、`import_file`、`history`、`undo`、`redo`、`edit_feature`、`save_project`、`load_project`、`request_approval`，以及默认返回空串的 `state_summary`（桌面与无头执行器可按需覆写，用于系统提示词实时上下文）。
- `normalize_tool_name`：小写化、`.`/`-`/空格转 `_`、合并连续 `_`，并映射别名表到规范名。
- `display_tool_name`：规范名首个 `_` 替换为 `.`。
- `parse_tool_args`：空字符串视为 `{}`；必须是 JSON 对象。
- `execute_tool`：返回 `ToolOutcome { ok, output }`，从不 panic；原始体类工具复用 `tool_kind` / `spec_from_args` / `spec.validate`；其余工具按规范名分支解析参数。
- 参数辅助：
  - `read_number` 接受 JSON 数字或可解析字符串，过滤非有限值；
  - `read_string` 去除首尾空白，空串视为 `None`；
  - `read_vec3` 要求长度恰为 3 的数字/字符串数组，全部有限；
  - `read_index` 接受数字或字符串，要求整数且 `>= 1`；
  - `read_deflection` 默认 `0.05`，校验 `(0, 1]`；
  - `parse_fillet_args` 解析圆角参数：`radius` 为必填正数，`edges` 默认 `[0]`，要求边索引为非空非负整数数组并在解析后由内核校验唯一；
  - 布尔/特征编辑操作数类型过滤掉 `PlateHole`。
- 桌面端 `edit_document_feature` 与 `feature_edit` 工具共享 `CadDocument::edit_feature` 的实现与错误文本；区别仅在宿主呈现、提交与响应结构（附加验证报告）。
- 输出格式：
  - `build_output`：`shape / volume / mesh_area / bbox / topology / mesh / verification / status: submitted to rustcoin3d viewport`；
  - `feature_edit` 在其后追加 `edited_feature: {index}`；
  - `history_output`：`undo_available / redo_available / features`，逐条 `{index}. [{kind}] {label}{ (editable)}`；
  - 导出：`exported / format / path / bytes`；保存工程：`saved_project / path / features / bytes`。

### 7.4 工具目录

| 规范名 | 主要参数 | 风险 | 执行器方法 | 输出 |
| --- | --- | --- | --- | --- |
| `geometry_build_box` | `width`、`depth`、`height`、可选 `deflection` | auto | `build_cad(Box)` | `CadBuild` 指标文本 |
| `geometry_build_cylinder` | `radius`、`height`、可选 `deflection` | auto | `build_cad(Cylinder)` | 同上 |
| `geometry_build_sphere` | `radius`、可选 `deflection` | auto | `build_cad(Sphere)` | 同上 |
| `geometry_build_cone` | `radius`、`top_radius`、`height`、可选 `deflection` | auto | `build_cad(Cone)` | 同上 |
| `geometry_build_torus` | `major_radius`、`minor_radius`、可选 `deflection` | auto | `build_cad(Torus)` | 同上 |
| `geometry_build_plate_hole` | `width`、`depth`、`height`、`hole_radius`、可选 `deflection` | auto | `build_cad(PlateHole)` | 同上 |
| `geometry_boolean` | `operation`、`operand_kind`、操作数尺寸、`translate`、`rotate_deg` | auto | `boolean` | `CadBuild` 指标文本 |
| `geometry_transform` | `translate`、`rotate_deg`（至少一项非零） | auto | `transform` | `CadBuild` 指标文本 |
| `geometry_fillet` | `radius`（必填正数）、`edges`（0-based 边索引数组，默认 `[0]`） | auto | `fillet` | `CadBuild` 指标文本 |
| `viewport_set_display_mode` | `mode` 六选一 | auto | `set_display_mode` | 确认文本 |
| `viewport_reset_camera` | 无 | auto | `reset_camera` | 确认文本 |
| `viewport_load_example` | `scene` 三选一 | auto | `load_example` | 确认文本 |
| `file_export` | `format`（step/stl/obj/brep）、`filename`、可选 `deflection` | confirm | `export_file` | 导出摘要 |
| `file_import` | `path`、可选 `format`、可选 `deflection` | confirm | `import_file` | `CadBuild` 指标文本 |
| `document_history` | 无 | auto | `history` | 历史摘要 |
| `document_undo` | 无 | auto | `undo` | `CadBuild` 指标文本 |
| `document_redo` | 无 | auto | `redo` | `CadBuild` 指标文本 |
| `feature_edit` | `index` + `operation`/`operand_kind`/尺寸/`translate`/`rotate_deg`/`radius`/`edges` | auto | `edit_feature` | 指标文本 + `edited_feature` |
| `project_save` | `filename` | confirm | `save_project` | 保存摘要 |
| `project_load` | `filename` | confirm | `load_project` | `CadBuild` 指标文本 |

所有带 `deflection` 的原始体/布尔/导入/导出工具共享同一 JSON Schema 片段定义。

### 7.5 风险与审批（`policy.rs`）

- `ToolRisk::{Auto, Confirm}`。
- `tool_risk`：`file_export`、`file_import`、`project_save`、`project_load` → `Confirm`；其余 → `Auto`。
- `tool_risk_reason` 为每个高危工具提供英文审批原因文本。
- 审批等待由宿主 `ViewportTools::request_approval` 通过 `ApprovalRegistry`（`HashMap<u64, Sender<ApprovalDecision>>`）实现：Agent 线程 `recv_timeout(300s)`；前端 `confirm_tool_call(approval_id, approved, reason)` → `resolve` 发送决策；超时/断连/过期 ID 均安全拒绝。

### 7.6 本地回退与意图解析（`local_provider.rs` / `intent.rs` / `intent_edit.rs`）

- `LocalProvider` 实现 `ModelProvider`：
  - 若最后一条用户消息之后存在 `Tool` 消息，则调用 `summarize_tools`：错误输出以 `I could not complete the request.` 汇总；成功输出取首行（`shape:` 时补充第二行体积/指标）拼成 `Done. ...`；
  - 否则解析最后一条用户消息为 `Intent { actions, intro }`，并通过 `StreamDelta::Text` / `StreamDelta::ToolCall` 发出介绍文本与多个工具调用（ID 形如 `local_call_{turn}_{index}`）。
- 词法分析 `lex`：识别 ASCII 单词（含 `_`）与小数字（支持负号、小数点，`m/c/i/n/f/t` 单位后缀不当作词尾错误）；非 ASCII 字符被忽略，因此本地回退只对英文提示生效。
- 动作类型：`Build`、`Boolean`、`Transform`、`Fillet`、`Export`、`Import`、`EditFeature`、`SaveProject`、`LoadProject`、`SetDisplayMode`、`ResetCamera`、`LoadExample`、`Undo`、`Redo`、`History`、`Explain`。
- 结构指令优先（`intent_edit.rs`）：
  - 保存工程：同时出现 `project` 与 `save`/`store`，取 `as <name>` 或 `project <name>`，否则默认 `project`；
  - 加载工程：同时出现 `project` 与 `load`/`open`/`read`，取 `project` 后的首个路径词（剥离 `from/file/as/to` 前缀与引号）；
  - 特征编辑：出现 `edit/modify/change/update/set` 与 `feature`，紧随其后的整数为 1-based 索引，尾部解析布尔运算、操作数类型、尺寸键值、`offset/move/at/translate` 与 `rotate/rotation` 三元组，以及 `radius` 与 `edges`（逗号/空格分隔的 0-based 边索引）。
  - 圆角：`detect_fillet` 解析含 `fillet` 的提示，提取 `edge/edges <indices>` 与 `radius/r <value>`（半径数值必填，边默认 `[0]`）。
  - 识别为结构指令时不再解析原始体/布尔/导入导出动作，仅继续处理示例场景、显示模式、相机复位、撤销/重做/历史等独立指令。
- 常规解析顺序：检测导入 → 否则布尔（`detect_kind` 取操作数类型，定位关键词 `with` 等之后的类型）→ 否则原始体；随后导出、示例场景、显示模式、相机复位、undo/redo/history；动作列表为空时 `Explain`。
- 词法分析、向量参数解析与开场说明构建分别位于 `intent/lexer.rs`（140 行，`Token` / `lex` / `strip_transform_tokens` / `strip_quotes` / `parse_vec3_after` / `word_at`）、`intent/intro.rs`（74 行，`build_intro`）与 `intent/spec.rs`；`intent.rs` 保留 `Action` / `Intent`、`parse` 主流程与关键词检测并重导出原 `pub(crate)` 接口。
- 参数解析 `parse_spec`（位于子模块 `intent/spec.rs`，`intent.rs` 重导出 `Field` / `key_field`）：先按键名匹配（`width/w`、`depth/d`、`height/h`、`radius/r`、`top_radius/top`、`major_radius/major`、`minor_radius/minor`、`hole_radius/hole`、`base_radius/base`、`deflection/def/tolerance`，允许 `top radius` 等双词形式），再按类型字段顺序消费剩余自由数字。
- `build_intro` 为每个动作生成英文规划说明，`Explain` 给出示例提示清单。

### 7.7 文本工具调用回退（`text_tool_calls.rs`）

- 当外部 OpenAI 兼容模型不支持原生函数调用、只把工具意图输出为文本时，`extract_text_tool_calls(content)` 在响应无 `tool_calls` 时运行：
  - 识别三种载体：`<tool_call>...</tool_call>` 标签、Markdown 围栏代码块（```` ``` ```` 起止行）与未被前两者覆盖的裸 JSON 对象/数组；前后扫描使用括号配对与字符串/转义状态机，避免截断嵌套 JSON。
  - 识别四种调用对象形状：`{"name":...,"arguments":...}`（亦接受 `tool`、`args`、`parameters`、`input` 键）、Anthropic 风格 `{"type":"tool_use","name":...,"input":{...}}`、OpenAI 风格 `{"type":"function","function":{"name":...,"arguments":...}}` 与 `{"tool_calls":[...]}` / `{"calls":[...]}` 包装。
  - 名称经 `normalize_tool_name` 规范化并必须命中 `tool_definitions()` 注册表；参数为对象时序列化 JSON，为字符串时保留原文，缺省补 `{}`；调用 ID 使用全局原子计数生成 `text_call_{base}_{index}`，保证跨回合唯一。
  - 仅当至少解析出一个调用时返回 `{ calls, remaining }`；剩余文本去除已消费的标签/围栏/JSON 后规整空行与首尾空白，作为助手可见文本保留。
- 该模块由 `runner.rs` 在每轮模型响应后调用，降级路径与原生工具调用共用后续历史写入、审批、执行与结果回填逻辑。

## 8. desktop 宿主设计

### 8.1 应用启动与状态注册（`main.rs`）

- `main` 构建 Tauri 应用，启动恢复按以下固定顺序执行：
  1. 通过 `platform::viewport_parent_handle(app.handle())` 获取 `main` 窗口父句柄（Windows 下读取 `RawWindowHandle::Win32` HWND；非 Windows 或非 Win32 返回明确错误）；
  2. `ViewportHost::new(parent_hwnd)` 启动渲染线程；
  3. `DocumentState::load_or_new(sessions, sandbox_root)` 通过 SQLite 会话数据库 `sessions/sessions.db` 恢复多标签文档、标题与活动标签：读取 `workspaces` 表 `slot = "active"` 的工作区快照；缺失时回退到 `checkpoints` 表 `scope = "active"` 中编号最大且重放与五项验证通过的检查点，并以种子工作区写回 `workspaces`；解析失败的标签降级为空标签并记录日志，不阻断其余标签恢复；随后把活动标签文档重建并推送到视口（验证失败或构建失败仅记录日志并跳过呈现，活动标签为空时保持默认示例场景）。后续每次提交、撤销/重做、回退检查点、标签操作、改名或恢复归档后写回 `workspaces`；
  4. `load_provider_config` 读取环境变量与已保存配置；
  5. `harness_agent::persistence::load_session(sessions)` 从 SQLite `sessions`/`messages` 恢复活动会话快照与消息（`session_db::parse_snapshot` 调用 `normalize` 复位 `busy`、将悬挂待确认计划标记为 `error`，并运行 `sanitize_tool_history`）；无活动会话时创建新会话，读取或解析失败时记录日志并创建新会话；
  6. 依次 `app.manage(ViewportState)`、`app.manage(documents)` 与 `app.manage(agent_state)`。
- `session_db::open` 在打开 `sessions.db` 时创建/补齐表结构：`meta`、`sessions`、`messages`、`timeline_entries`、`workspaces`、`checkpoints`、`checkpoint_index`（会话检查点元数据：`session_id`、`checkpoint_id`、`turn`、`label`、`timeline_len`、`history_len`，外键级联删除并按 `(session_id, turn)` 建索引）与 `sessions_fts`（FTS5 `trigram` 分词虚表：`session_id UNINDEXED`、`title`、`content`）。首次打开（`meta.schema_version` 缺失）时在单一事务中把旧版 JSON 文件（`session.json`、`workspace.json`、`checkpoints/CP-*.json`、`archive/<id>/` 与旧版 `<id>.json`）迁移进 SQLite，提交后删除已迁移的旧文件并写入 `schema_version = 2`；已存在的 v1 数据库自动升级到 v2 并在事务中重建 `checkpoint_index` 与 `sessions_fts`（按 `sessions` 快照与 `messages` 重建，损坏快照跳过并记录日志）。归档行在 `sessions` 表中以 `archived_at IS NOT NULL` 区分，工作区与检查点通过 `slot`/`scope = 归档 id` 隔离，启动恢复只读取活动会话与 `active` 作用域，不触碰归档行。
- 窗口 `CloseRequested` / `Destroyed` 时调用 `shutdown_viewport` 取走宿主并 `shutdown()`。

### 8.2 Tauri 命令清单

视口/标签页/历史命令实现在 `viewport_commands.rs`，文档/特征/工程命令实现在 `document_commands.rs`，`main.rs` 仅保留模块装配、`ViewportState`、启动恢复与 `invoke_handler` 注册。

| 命令 | 参数 | 返回 | 行为要点 |
| --- | --- | --- | --- |
| `set_viewport_rect` | `rect: {x,y,width,height,visible,scale}` | `()` | 更新缩放因子并转发 `host.set_rect`。 |
| `get_viewport_status` | — | `ViewportStatusResponse` | 合并视口宿主状态、活动标签 `DocumentHistory` 与 `DocumentWorkspace` 标签页列表。 |
| `get_document_workspace` | — | `DocumentWorkspace` | 查询标签页列表、活动标签、每标签特征数与撤销/重做可用性。 |
| `create_document_tab` | — | `DocumentWorkspace` | 新建空标签并设为活动，清除视口 CAD 显示并恢复当前示例场景。 |
| `activate_document_tab` | `id: u64` | `DocumentWorkspace` | 切换活动标签；有文档时重建验证并呈现到视口，空标签时清除视口 CAD。 |
| `close_document_tab` | `id: u64` | `DocumentWorkspace` | 关闭标签（最后一个标签拒绝关闭）；若关闭的是活动标签则呈现相邻标签或清除视口；关闭非活动标签不扰动当前视口。 |
| `get_document_history` | — | `DocumentHistory` | 查询活动标签的文档历史。 |
| `undo_document` | — | `DocumentHistory` | 经 `step_document_history` 执行撤销、重建、验证、呈现，失败回滚历史。 |
| `redo_document` | — | `DocumentHistory` | 同上，方向为重做。 |
| `edit_document_feature` | `index`, `edit: FeatureEdit` | `FeatureEditResponse` | 取活动标签文档克隆 → `edit_feature(index, &edit)` 重放 → `to_build()` → 校验 `verification.passed` → `present_restored` 推送视口 → `documents.commit`（进入活动标签撤销栈）；任一步失败保持原文档与视口不变。返回 `{ edited_feature, shape, volume, surface_area, verification, history, workspace }`。 |
| `save_project_file` | `name` | `SandboxListing` | 校验工程名并保存活动标签文档到 `projects`，活动标签标题更新为工程文件名（不含扩展名）（UI 直接操作）。 |
| `load_project_file` | `name` | `DocumentHistory` | 解析工程路径、加载重放（兼容 v1/v2）、验证、呈现并提交到活动标签，标签标题更新为工程文件名（UI 直接操作）。 |
| `set_cad_shape` | `spec: CadShapeInput` | `()` | 校验规格，以单特征文档重建，验证后呈现并提交（可撤销）。 |
| `set_scene` | `scene` | `()` | 切换示例场景。 |
| `set_display_mode` | `mode` | `()` | 切换显示模式。 |
| `reset_camera` | — | `()` | 复位相机。 |
| `get_harness_state` | — | `HarnessSnapshot` | 返回当前 Agent 快照。 |
| `submit_prompt` | `prompt` | `HarnessSnapshot` | 校验非空/不忙/配置合法，构建提供方（openai 或 local），置 `busy`，推送初始快照并启动 `harness-agent` 线程执行 `run_turn`，捕获 panic 并保证 `busy` 复位与消息历史回写。 |
| `new_session` | — | `HarnessSnapshot` | 忙碌时拒绝；清空消息、重建快照并推送。 |
| `get_provider_config` | — | `PublicProviderConfig` | 返回脱敏配置。 |
| `configure_provider` | `input: ProviderConfigInput` | `PublicProviderConfig` | 忙碌时拒绝；合并、校验、保存到 `provider.json`、更新内存配置与快照规划器并推送。 |
| `test_provider` | `input: ProviderConfigInput` | `ProviderProbe` | 不保存、不修改当前配置；合并输入（空 Key 沿用已保存 Key）并校验，`local` 模式直接返回本地就绪信息，`openai` 模式经 `spawn_blocking` 调用 `probe_openai` 探测端点、认证与模型并返回延迟或明确错误。 |
| `confirm_tool_call` | `input: ApprovalInput` | `bool` | 解析审批决策并发送给等待中的 Agent 线程。 |
| `list_sandbox_files` | — | `SandboxListing` | 扫描 `exports` / `imports` / `projects`。 |
| `delete_sandbox_file` | `dir`, `name` | `SandboxListing` | 校验目录与文件名后删除并返回最新列表。 |
| `pick_import_file` | — | `Option<SandboxListing>` | 通过 `platform::open_file_dialog` 在阻塞线程池打开原生文件对话框（Windows 为 `GetOpenFileNameW`，非 Windows 返回明确错误），复制选中文件至 `imports` 并返回最新列表。 |
| `open_sandbox_folder` | `dir` | `()` | 通过 `platform::open_folder` 用系统文件管理器打开对应沙箱子目录（Windows 为 `explorer`）。 |
| `run_evaluation` | — | `BenchmarkReport` | 在阻塞线程池执行 `harness_eval::run_benchmark()`，不启动 Tauri 窗口或 GPU 视口。 |
| `save_eval_report` | `name`, `report: BenchmarkReport` | `String` | 校验报告名（非法字符、保留设备名、末尾点/空格，自动补 `.json`），将报告 JSON 写入 `sandbox/exports` 并返回 `exports/<file>`。 |

### 8.3 多标签文档存储与恢复（`document.rs`）

- `DocumentState { inner: Mutex<Workspace> }`，`Workspace { tabs: Vec<TabSlot>, active: usize, next_id: u64 }`；`TabSlot { id, title, current: Option<CadDocument>, undo: Vec<CadDocument>, redo: Vec<CadDocument> }`；`MAX_UNDO_DEPTH = 64`。标签存储结构、工作区快照编解码与 SQLite 检查点恢复（`restore_workspace` / `parse_workspace` / `saved_from` / `restore_latest_checkpoint` / `persist_workspace`）位于子模块 `apps/desktop/src/document/store.rs`（284 行），工作区快照写读 `workspaces` 表，活动检查点从 `checkpoints` 表 `scope = "active"` 读取；`document.rs` 保留公开 `DocumentState` API（410 行）。初始标签 id=1、标题 `Document 1`，后续标签默认标题 `Document {id}`，首次提交后取最新特征标签作为标题；加载/保存工程后标题更新为工程文件名（不含扩展名）。
- `DocumentWorkspace { active_id, tabs: Vec<DocumentTabInfo> }` 与 `DocumentTabInfo { id, title, active, has_document, feature_count, can_undo, can_redo }` 为序列化工作区视图，`get_viewport_status` 每 300 ms 带回前端。
- `create_tab()`：分配递增 id、追加空标签并设为活动。
- `activate_tab(id)`：定位标签、切换活动索引并返回该标签当前文档 `Option<CadDocument>`；主命令据此呈现或清除视口。
- `close_tab(id)`：最后一个标签时返回 `cannot close the last document tab`；移除标签后若关闭的是活动标签则选择原位置或前一标签为活动；关闭非活动标签时调整活动索引；返回新活动标签当前文档。
- `commit(document)`：仅作用于活动标签，替换 `current`，旧文档压入该标签 `undo`（超限移除最旧），清空该标签 `redo`。
- `history()`：将活动标签当前文档特征映射为 `DocumentHistory`，附带该标签撤销/重做可用性。
- `save_project(path)`：在单次锁内保存活动标签文档，并把该标签标题更新为文件名主干（不含扩展名）。
- `step_with(direction, present)`：
  1. 对活动标签 `shift(direction)` 弹出目标文档并移动栈；
  2. `to_build()` → 校验 `verification.passed` → 调用 `present(&build)`（由宿主实现为 `host.set_cad_build`）；
  3. 任一步失败则反向 `shift` 恢复该标签历史栈并返回错误。
- `present_restored`（`viewport_commands.rs`，`pub(crate)`）在宿主未就绪时返回 `viewport host is not ready`；`present_active_tab` 在活动标签为空时调用 `host.clear_cad()` 恢复示例场景；`clear_viewport_cad` 在宿主尚未创建时静默成功。

### 8.4 Agent 宿主（`agent_host.rs` + `agent_host/{provider,jobs,export}.rs`）

- `AgentState`：`snapshot: Arc<Mutex<HarnessSnapshot>>`、`messages: Arc<Mutex<Vec<ChatMessage>>>`、`config: Arc<Mutex<ProviderConfig>>`、`seq: Arc<AtomicU64>`、`approvals: Arc<ApprovalRegistry>`。
- 事件发布 `publish`：更新共享快照，递增序号并 `app.emit("harness-event", { seq, snapshot })`。
- `submit_prompt` 细节：
  - 从配置构建 `Box<dyn ModelProvider>`：`is_openai()` 时 `OpenAiProvider::new(config)`，否则 `LocalProvider::new()`；
  - 克隆消息历史传入线程，线程结束后回写共享历史；
  - 线程内创建 `ViewportTools`（共享宿主、沙箱根、审批注册表、文档状态），每轮快照变化通过 `publish` 推送；
  - 用 `catch_unwind` 包裹 `run_turn`，失败/panic 统一转为 `Agent loop failed: ...` / `Agent loop panicked: ...` 错误条目，随后 `busy = false` 并推送；
  - 线程创建失败时回滚 `busy` 并推送恢复后的快照。
- 提供方配置存储：`app_config_dir()/provider.json`（pretty JSON）；启动时 `load_provider_config` 先读取环境变量，再加载已保存且校验通过的配置，并通过 `apply_env_fallback` 在已保存 Key 为空时采用环境变量 Key 与对应的 DeepSeek 预设。`configure_provider` 在忙碌时返回 `cannot change the model provider while the agent is running`。
- 子模块拆分：提供方配置读写与 `build_provider` 迁入 `agent_host/provider.rs`；后台 Agent 线程 `AgentJob` / `spawn_agent_job` 与 panic 隔离迁入 `agent_host/jobs.rs`；对话 Markdown 导出 `ConversationExport` 与写文件逻辑迁入 `agent_host/export.rs`；`agent_host.rs` 保留 `AgentState`、事件发布与 Tauri 命令入口并重导出 `load_provider_config`、`ConversationExport`。

### 8.5 视口工具执行器（`viewport_tools.rs` + `viewport_tools/{checkpoint,state}.rs`）

- `ApprovalRegistry`：`register` / `resolve` / `cancel`；`request_approval` 创建 `mpsc` 通道并 `recv_timeout`，超时返回 `approval timed out after {n} seconds`，断连返回 `approval channel closed`。
- `ViewportTools` 组合宿主、文档状态、沙箱根与审批注册表：
  - `present`：`host.set_cad_build(Arc::new(build.clone()))`；
  - `ensure_verified`：验证失败返回 `geometry verification failed: {summary}`；
  - `commit_and_present`：先 `to_build()` 再 `present_verified`，最后 `documents.commit`；呈现失败不提交；
  - `current_document`：无文档时返回 `no active CAD model; build or import a shape first`；
  - `build_cad`：`CadDocument::from_spec` → 提交并呈现（新原始体替换文档为单特征历史）；
  - `boolean` / `transform` / `fillet` / `edit_feature`：基于活动标签当前文档克隆修改后提交呈现；`fillet` 调用 `CadDocument::apply_fillet(radius, edges)`；
  - `undo` / `redo`：`documents.step_with(direction, present)`；
  - `history`：查询文档状态；
  - `export_file`：`sanitize_filename` 校验文件名（非法字符、保留设备名、末尾点/空格），补齐扩展名后写入 `exports`，返回摘要；
  - `import_file`：`ensure_sandbox` → `resolve_import_path` → 推断格式 → 计算相对沙箱路径 → `harness_cad::import_shape` → `CadDocument::from_import` → 提交呈现；
  - `save_project` / `load_project`：工程名校验/路径解析后调用 `CadDocument` 的保存/加载；
  - `set_display_mode` / `reset_camera` / `load_example`：转发视口宿主；
  - `state_summary`：汇总标签页列表与活动标签、活动模型标签/类型/偏导、最多 40 条特征历史（含 1-based 索引与 editable 标记）、视口场景/显示模式/选择/当前模型体积与包围盒、沙箱根与 `imports` / `projects` / `exports` 文件列表（每类最多 20 项），供每次模型调用的系统提示词注入。
- `resolve_import_path`：空路径拒绝；绝对路径直接使用，相对路径先拒绝 `ParentDir`/`RootDir`/`Prefix` 组件再拼接沙箱根；规范化后必须 `starts_with(root)` 且为普通文件。

### 8.6 沙箱管理（`sandbox.rs`）

- `sandbox_root(app)`：`app_data_dir()/sandbox`，回退到系统临时目录 `3DExplorer-sandbox`。
- `ensure_dirs`：创建根与 `exports`/`imports`/`projects` 并返回规范化根路径。
- `list`：扫描三个子目录，忽略非文件与非 UTF-8 名称，按名称小写排序；返回 `SandboxListing { root, exports, imports, projects }`，去除 Windows `\\?\` 前缀显示。
- `project_file_name`：校验非空、非法字符、末尾点/空格、`.`/`..`、Windows 保留设备名；自动追加 `.3dxproj`。
- `resolve_project_path`：单段名称在 `projects` 下解析；带路径的相对路径在沙箱根下解析并拒绝遍历组件；支持无扩展名时补 `.3dxproj`；规范化后必须位于 `projects` 目录内且为文件。
- `delete`：校验目录名、单段文件名、拒绝符号链接与非普通文件，规范化包含性校验后删除。
- `copy_into_imports`：仅允许 `.step`/`.stp`/`.brep`，`unique_target` 在重名时生成 `stem-{n}.ext`（1..9999，最终回退 `stem-copy.ext`）。
- 平台相关能力已迁移至 `apps/desktop/src/platform.rs`：`viewport_parent_handle`（Windows 获取主窗口 HWND，非 Windows 返回 `native embedded viewport is only supported on Windows`）、`open_file_dialog`（Windows：`GetOpenFileNameW`，过滤器为 STEP/BREP、STEP、BREP、All files；`OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_HIDEREADONLY`；缓冲区 32768 个 UTF-16 单元；处理取消与 `CommDlgExtendedError`；非 Windows 返回 `native file dialog is only supported on Windows`）、`open_folder`（Windows：`explorer`；非 Windows 返回 `opening the sandbox folder is only supported on Windows`）。
- 前端 `SandboxPanel` 实现工程浏览器增量刷新：每 4 秒（页面可见时）、窗口 `focus` 及 Agent 回合结束后调用 `list_sandbox_files`，通过 `sameFiles` / `sameListing` 比较 `name`、`relative_path`、`size`、`modified_ms`，无差异时保留旧引用避免重渲染；删除文件改为共享应用内确认栏：`useInlineConfirm<PendingDelete>({ disabled: Boolean(busy) })` 管理 `pendingDelete: { dir, file } | null`，行内“删除”通过 `requestDelete` 记录目标，`InlineConfirmBar` 渲染 `.inline-confirm.sandbox-confirm`（保留 `sandbox-confirm-text` / `sandbox-confirm-cancel` / `sandbox-confirm-action` 作用域类名），显示 `sandbox.confirmDelete` 文案及共享 `confirm.cancel` / `confirm.delete` 按钮，`confirmDelete` 才调用 `deleteSandboxFile` 并设置 `busy`；`Escape`（hook 捕获阶段拦截并关闭确认栏）、取消、`busy` 变化（hook `disabled` 自动清除）或目标文件不再出现在列表中时自动清除确认状态，不再调用 `window.confirm`。

### 8.7 评测模块（`harness-eval` 与 `eval_host.rs`）

- **`executor.rs`**：
  - `HeadlessExecutor` 实现 `harness_agent::ToolExecutor`，不依赖 Tauri/视口；构造时为每个场景创建独立临时沙箱（`%TEMP%/3dexplorer-eval-{pid}-{seq}`，含 `exports`/`imports`/`projects`），`Drop` 时清理。
  - 内部状态与 `ViewportTools` 对齐：`current: Option<CadDocument>`、`undo_stack`/`redo_stack`（上限 64）、`last_build`、`verification_failures`、`approval_policy`、`approval_requests`/`denied_approvals`。
  - `commit_and_present` 先 `to_build()` 并校验 `verification.passed`，失败递增 `verification_failures` 且不提交；撤销/重做失败时反向恢复历史栈。
  - 路径与命名校验复刻桌面实现：导入路径限定沙箱根内、工程路径限定 `projects` 目录内且支持无扩展名补全、导出/工程文件名拒绝非法字符与 Windows 保留设备名。
  - `FaultSpec { target, message, remaining }` + `FaultTarget::{Build, Boolean, Transform, Fillet, EditFeature, SaveProject, LoadProject}`：`take_fault(target)` 在匹配操作最前递减 `remaining` 并返回 `injected fault: {message}`，同时递增 `faults_injected`；`fillet` 实现与桌面一致并支持 `Fillet` 故障目标。
- **`provider.rs`**：
  - `ScenarioProvider::{Local, Recovery(RecoveryPlan)}` 创建 `LocalProvider` 或 `RecoveryProvider`。
  - `RecoveryProvider` 只读当前最后一条 User 之后的 `Tool` 消息数量：0 条时发出 `plan.first`；恰有 1 条且以 `error:` 开头时发出 `plan.retry`；否则输出 `Done.` 结束。通过 `StreamDelta::Text` + `StreamDelta::ToolCall` 正常走 Agent 流式聚合路径。
- **`scenarios.rs` / `verification.rs`**：
  - `Scenario { id, title, prompts, provider, approval, faults, preload, recovery, verify }`；`execute_scenario` 创建执行器、应用审批策略与故障，按提示顺序调用 `run_turn`，统计时间线中 `kind == "tool"` 的已完成调用/失败/拒绝数，并调用场景验证函数。为保持单文件规模（< 800 行），验证断言拆分为 `verification.rs` 与子模块 `verification/{helpers,envelopes,features,viewport}.rs`（`scenarios.rs` 532 行，`session_archive.rs` 464 行，`verification.rs` 319 行，`envelopes.rs` 175 行，`features.rs` 201 行，`viewport.rs` 97 行）。
  - 验证辅助：`expect_verified`（验证失败数为 0 且最终形状 verification PASS）、`expect_volume`（带容差）、`expect_features`、`expect_max_calls`、`expect_tool_failure`、`expect_denied`、`expect_tool_output_contains`，以及圆角、变换、撤销/重做、v1 工程迁移、导入工程重放与圆角故障恢复的专用验证函数。
  - 内置 58 个场景 = 18 个基础场景（下述 1–18）+ 32 个 R3/R4 扩展场景（`scenarios_ext.rs`：倒角/抽壳/楔形/阵列/镜像/扫掠的正向、编辑重放与参数恢复；按 FeatureId/名称编辑；测量/拓扑/剖切查询及恢复；标准视图与截图及恢复；插件工具与参数恢复）+ 5 个会话存储场景（`session_archive.rs`：`session_archive_roundtrip`、`session_checkpoint_restore_rollback`、`session_archive_legacy_guards`、`session_search_index_backup`、`session_backup_restore_lifecycle`）+ 3 个 MCP stdio 场景（`mcp_scenarios.rs`：`mcp_stdio_tools`、`mcp_stdio_denied`、`recovery_mcp_args`）：
    1. `primitive_box`：4×3×2 长方体，调用 ≤ 1。
    2. `boolean_cut`：切割 r0.8/h4 圆柱，体积 19.979 ± 0.05，调用 ≤ 2。
    3. `feature_edit_replay`：编辑特征 1 高度 5 后体积 51.958 ± 0.1，含 `edited_feature: 1`，调用 ≤ 3。
    4. `failed_edit_rollback`：编辑特征 2 半径为 0 失败，文档保持 51.958、2 特征，错误含 `feature 2` 与 `radius must be positive`。
    5. `project_save_load`：保存 `bench`、替换为球体、加载 `bench`，恢复 2 特征与 19.979，工程文件存在且可撤销。
    6. `export_step_roundtrip`：导出 `exports/model.step` 再导入，1 个导入特征、标签 `STEP model ...`、体积 24 ± 1。
    7. `denied_export_blocked`：审批策略 `DenyAll`，导出被拒绝且不生成文件，模型保持 24.000。
    8. `recovery_invalid_radius`：首次圆柱 radius 0 参数校验失败，重试 r1/h3 成功，体积 9.425，失败 1 次。
    9. `recovery_injected_build_fault`：Build 注入 1 次内核瞬时故障，重试 2×2×2 长方体成功，体积 8.000。
    10. `recovery_boolean_empty_cut`：预加载 4×3×2 长方体；首次用覆盖盒切割产生空结果（`may not intersect`），重试圆柱切割成功，体积 19.979。
    11. `fillet_feature`：4×3×2 长方体后对边 0 加圆角 r0.2，体积约 23.983、特征数 2、验证 PASS。
    12. `fillet_edit_replay`：在圆角文档上编辑圆角半径为 0.3，体积约 23.961，特征历史与验证保持一致。
    13. `failed_fillet_edit_rollback`：编辑圆角半径为 0 被拒绝（`fillet radius must be a positive`），原圆角与几何不变。
    14. `geometry_transform`：对立方体应用平移/旋转变换，验证体积不变与特征数正确。
    15. `undo_redo_cycle`：连续构建/撤销/重做循环，验证撤销栈与重做栈及最终形状一致。
    16. `legacy_project_v1_migration`：预置 v1 工程文件加载成功，保存后升级为 v2。
    17. `import_project_replay`：导入 STEP 后保存工程并重新加载，验证导入几何从相对路径重放。
    18. `recovery_fillet_fault`：Fillet 故障注入 1 次（r0.2）后以修正半径 r0.3 重试成功，最终体积约 23.961、验证 PASS 且恢复计数正确。
  - 4 个 `recovery = true` 场景的成功即计入恢复率（`recovered`）。
- **`report.rs`**：
  - `ScenarioResult` 与 `BenchmarkReport`（`format = "3dexplorer-eval-report"`、`version = 1`）字段见需求 FR-EVL-05；报告不含时间戳、耗时或临时沙箱路径，保证字节级可复现。
  - `BenchmarkReport::write/load` 负责创建父目录、pretty JSON 与格式/版本校验；`compare_reports` 比较汇总指标及逐场景 `passed`/`verification_passed`/`recovered`/`tool_calls`/`tool_failures`/`feature_count`/`final_shape`/`final_volume`（三位小数），返回差异列表。
  - 基线漂移报告：`BaselineComparison { format, version, matches, differences, metrics, scenarios }`，常量 `DRIFT_REPORT_FORMAT = "3dexplorer-eval-drift-report"`、`DRIFT_REPORT_VERSION = 1`；`MetricDrift { metric, current, baseline, delta }` 与 `ScenarioDrift { id, passed, tool_calls_delta, tool_failures_delta, feature_count_delta, volume_delta, changed }` 构成结构化差异，`to_json`/`write` 输出 pretty JSON。
- **CLI（`main.rs`）**：`harness-eval [--report PATH] [--baseline PATH] [--drift-report PATH] [--update-baseline PATH]`；`--drift-report` 必须同时指定 `--baseline`；默认报告写入 `target/eval-report.json`；逐场景打印 `PASS/FAIL` 行与汇总行；存在失败场景或基线差异时退出码为 1，参数/IO 错误退出码为 2；成功对比时打印 `baseline: match` 及漂移报告路径/指标数/场景数。
- **桌面集成（`eval_host.rs`）**：`run_evaluation` 经 `tauri::async_runtime::spawn_blocking` 调用 `run_benchmark`；`save_eval_report` 复用沙箱根 `ensure_dirs` 并写入 `exports`，命名规则与导出文件名一致。
- **基线产物**：`benchmarks/baseline.json` 为当前 58 场景全通过基线（passed=58/58、verification_rate=0.879、recovery_rate=1.000、avg_tool_calls=2.379、total_tool_calls=138、total_tool_failures=21）。

## 9. 前端设计

### 9.1 组件树

```
main.tsx (React.StrictMode)
└── App.tsx
    ├── Titlebar (header.titlebar)    无边框标题栏：可拖拽品牌区（data-tauri-drag-region="deep"）+ 帮助图标按钮（窗口控制前）+ 窗口控制按钮
    ├── NavRail (aside.nav-rail)      New session + Hide sidebar / 10 quick prompts / 6 primitives / 3 scenes / rail-footer（Provider 与 Settings 入口、内核/渲染芯片、运行状态）；折叠时渲染 54px 紧凑图标轨道 .nav-rail-compact（新建会话、展开侧栏、6 个原始体、3 个场景、模型提供方、设置）
    ├── section.agent-pane            agent-header / chat-scroll (TimelineEntryView[]) / error / ApprovalInbox（固定审批栏） / composer / agent-checkpoint（当前回合检查点） / foot
    ├── main.viewport-pane            DocumentTabBar / viewport-toolbar (Undo/Redo/display mode/Reset view)
    │   ├── DocumentTabBar            文档标签（标题/特征数/空标签指示/关闭 x/新建 +）
    │   ├── .viewport-stage > .stage-surface   原生子窗口对齐锚点
    │   └── InspectorDock             Dock 标签页
    │       ├── InspectorTab          模型树（含特征列表）+ B-Rep 属性
    │       ├── ParametersPanel       左侧特征树 + 内核原始体芯片；右侧 New primitive 表单或 FeatureEditor
    │       │   ├── Feature tree      编号/标签/类型/editable 状态，点击选中特征
    │       │   └── FeatureEditor     按特征类型生成参数表单（primitive/boolean/transform/fillet），Apply edit / Reset + 验证结果卡
    │       │       └── featureEdit.ts 表单初值、默认规格、尺寸/圆角/边索引补丁与 FeatureEditInput 构造
    │       ├── SandboxPanel          Imports / Exports / Projects + 保存工程表单 + 增量自动刷新
    │       ├── EvalPanel             基准运行 / 汇总卡片 / 场景结果 / 保存报告
    │       └── RuntimeTab            运行时属性 + GPU 状态 + 工具注册表
    ├── footer.statusbar              渲染状态 / 帧数 / 分辨率 / 三角形 / 适配器 / 单位 / 体积 V / 面积 A / 最近验证印章 / 拾取 / 显示模式
    ├── HelpDialog (条件渲染)         帮助弹窗：标题栏“?”图标打开，内部 HelpPanel 主题导航（快速上手 help/content.ts / 工具参考 / 设计蓝图 DesignDocPanel）；点击遮罩或 Esc 关闭
    ├── ProviderSettings (条件渲染)    提供方设置弹窗
    ├── I18nProvider                  按 activeAppearance.locale 提供 locale 与 t(key, params) 翻译函数
    └── AppearanceSettings (条件渲染)  设置弹窗（语言 / 主题 / 强调色 / 字号 / 字体族 / 预览）
```

`main.tsx` 在挂载 React 前调用 `applyAppearance(loadAppearance())`，将主题、字号比例、字体族、`lang` 与自定义强调色写入 `document.documentElement`，避免首帧闪烁。`appearance.ts` 定义 `AppearanceSettings { theme, accent, fontSize, fontFamily, locale }`、主题 / 强调色 / 字体族预设、`sanitizeAppearance`（含 locale 校验与默认 en 回退）、`deriveAccentPair`（由主强调色色相偏移派生渐变副色）、`loadAppearance` / `saveAppearance`（`3dexplorer.appearance.v1`）与 `applyAppearance`。`i18n/en.ts` 为英文字典并导出 `MessageKey`，`i18n/zh-CN.ts` 以 `Record<MessageKey, string>` 对齐全部键；`i18n/locale.ts` 提供 `createTranslator`、`tr` 动态键回退与 `LOCALE_OPTIONS`；`labels.ts` 封装规划器、显示模式、场景标题、CAD 字段、工具描述等数据标签的翻译回退。`App` 计算 `activeAppearance = appearancePreview ?? appearance`，弹窗内草稿变化通过 `onPreview` 回调即时更新全局语言与外观预览，`Cancel` / `Escape` 还原打开前快照，`Save` 持久化并更新 `App` 状态。

`i18n` 覆盖范围：标题栏（含帮助图标）、NavRail 全部入口与状态、Agent 面板、视口工具栏、显示模式选项、DocumentTabBar、InspectorDock 五个标签页及其子面板、HelpDialog / HelpPanel（帮助主题导航与工具参考）、FeatureEditor、SandboxPanel、EvalPanel、StatusBar、ProviderSettings 与设置弹窗；后端返回的计划步骤、已知默认标题、风险/审批状态、工具描述与运行时值通过 `TimelineEntryView` / `labels.ts` 映射，未知的技术性输出保持原文。

### 9.2 状态与数据流

| 状态 | 来源 | 更新方式 |
| --- | --- | --- |
| `status: ViewportStatus` | `get_viewport_status` | 挂载时立即拉取，之后每 300 ms 轮询；包含 `history`（活动标签）与 `workspace`（标签页列表） |
| 文档标签操作 | `create_document_tab` / `activate_document_tab` / `close_document_tab` | `App.applyWorkspace` 更新 `status.workspace` 并立即刷新状态；`sendingRef` 为真（Agent 运行中）时忽略操作 |
| `harness: HarnessSnapshot` | `get_harness_state` + `harness-event` | 挂载时拉取；订阅 Tauri 事件实时覆盖；`sending` 与 `snapshot.busy` 同步 |
| `provider: PublicProviderConfig` | `get_provider_config` | 挂载时拉取；保存设置后回调更新 |
| `ProviderSettings` 本地状态：`form` / `saving` / `testing` / `probe` / `testError` / `error` | `configure_provider` / `test_provider` | 表单编辑或切换预设时清空探测结果；Test connection 经 `test_provider` 探测当前草稿（不落盘）并显示 `Connection OK` 卡片或错误；Save provider 保存并关闭 |
| `displayMode` | `set_display_mode` / 状态轮询 | 用户选择后乐观更新，随后由 `status.display_mode` 校正 |
| `dockTab` / `prompt` / `providerOpen` / `appearanceOpen` / `actionError` / `approvalBusyId` | 本地 UI 状态 | 组件事件 |
| `appearancePreview: AppearanceSettings \| null` | 设置弹窗草稿 | 由 `AppearanceSettings` 的 `onPreview` 写入，`activeAppearance = appearancePreview ?? appearance` 同时驱动 `applyAppearance` 与 `I18nProvider` 的语言，实现语言/外观即时预览；关闭或保存后清空并回落到已保存状态 |
| `railCollapsed` | `localStorage` (`3dexplorer.rail.collapsed.v1`) | 初始值由 `loadRailCollapsed` 读取；点击侧栏 `Hide sidebar` 或紧凑轨道顶部 `Show sidebar` 通过 `toggleRail` 切换并持久化；为真时 `.harness-body` 附加 `rail-collapsed` 类（三列网格变为 `54px / Agent / 视口`），`NavRail` 以 `collapsed` 紧凑图标模式渲染 |
| `appearance: AppearanceSettings` | `localStorage` (`3dexplorer.appearance.v1`) | 首帧前 `loadAppearance` 读取并应用；保存时由 `applyAppearance` + `saveAppearance` 写入并更新状态（含 `locale`）；弹窗草稿通过 `appearancePreview` 仅作即时预览 |
| `EvalPanel` 本地状态：`report` / `running` / `reportName` / `saving` / `savedPath` | `run_evaluation` / `save_eval_report` | 点击 Run benchmark 拉取 `BenchmarkReport`；点击 Save report 写入 `exports` 并显示保存路径 |
| `ParametersPanel` 本地状态：`selectedIndex` | `status.history.features` | 特征树点击设置选中索引；点击内核原始体芯片清除选择并调用 `set_cad_shape`；选中特征被移除时自动清除选择 |
| `FeatureEditor` 本地状态：`form` / `busy` / `result` / `failure` | `edit_document_feature` | `form` 由 `feature.detail` 初始化并在轮询到的 `detail` 结构变化时重置（含 fillet 的 `radius` 与 `edgesText`）；Apply edit 构造 `FeatureEditInput` 调用命令；成功保存 `FeatureEditResponse` 渲染验证卡，失败清空结果并显示错误；组件以 `feature.index` 为 key 在切换选中特征时重建状态 |
| `SandboxPanel` 本地状态：`listing` / `busy` / `projectName` / `pendingDelete` | `list_sandbox_files` 及保存/删除/选择对话框返回 | 挂载、4 秒可见轮询、窗口 `focus`、Agent 回合结束后拉取；`sameListing` 逐文件比较 `name`/`relative_path`/`size`/`modified_ms`，无变化保持原引用；`pendingDelete` 记录待确认删除的文件，确认后才调用 `delete_sandbox_file` |
| 视口矩形 | `stageRef.getBoundingClientRect()` × `devicePixelRatio` | `ResizeObserver`、`window resize/scroll`、`visualViewport resize` 经 `requestAnimationFrame` 合并后调用 `set_viewport_rect`；`providerOpen || appearanceOpen || helpOpen` 为真时 `overlayOpenRef` 使 `visible = false` 以隐藏原生子窗口，关闭弹窗后重新发送可见矩形；组件卸载时发送不可见零矩形 |

- `sendingRef` 作为同步发送闸门，防止连续点击重复提交；`submitPrompt` 失败时复位。
- 错误聚合：界面显示 `actionError || status.error || status.cad.error`。
- 视口模式判定：`cadMode = status.cad.active || status.scene.startsWith("cad")`；标题与来源在 CAD 与示例场景之间切换。
- Workspace 文件加载：`projects` 目录的 `.3dxproj` 直接调用 `load_project_file`；`imports`/`exports` 中的 STEP/BREP 通过 `onSendPrompt("Import imports/xxx")` 交给 Agent（保留审批流程）。

### 9.3 样式

`styles.css` 依次导入 `styles/base.css`（设计令牌与主题、布局/顶栏/标题栏帮助图标/导航/状态栏/Dock 基础）、`styles/agent.css`（时间线/回合/计划轨）、`styles/agent-tools.css`（工具卡/验证印章/指标芯片/输入中动画）、`styles/approval.css`（审批卡片、输入框上方固定审批栏与 Awaiting approval 芯片）、`styles/viewport.css`（文档标签栏/视口工具栏/舞台/检查器）、`styles/workspace.css`（工作区/沙箱与模型芯片）、`styles/eval.css`（评测面板）、`styles/params.css`（参数面板与特征编辑器）、`styles/provider.css`（提供方弹窗、表单与连接探测卡片）、`styles/appearance.css`（外观设置弹窗）、`styles/design.css`（帮助内设计蓝图文档排版与步骤卡）、`styles/design-blocks.css`（图框、表格、提示框与决策卡）、`styles/design-svg.css`（设计蓝图 SVG 图元）、`styles/design-turn.css`（回合解剖示意）与 `styles/help.css`（帮助弹窗、主题导航、指南与工具参考）。

时间线滚动容器 `.chat-scroll` 为定高纵向 flex 布局，其直接子项统一设置 `flex: 0 0 auto` 禁止收缩，避免内容超过容器高度时工具卡（`overflow: hidden`）被压缩到约 1px 导致审批区不可见；当存在 `status = pending && approval_id > 0` 的工具条目时，`App` 在输入框上方渲染固定的 `.approval-inbox`（显示工具名、参数与 Approve/Reject，并复用 `confirm_tool_call`），同时将回合状态芯片切换为 `Awaiting approval`。

样式系统以 CSS 自定义属性为单一令牌来源：

- 无边框外壳：`apps/desktop/tauri.conf.json` 设置 `decorations: false`、`shadow: true`、`backgroundColor: "#151517"`；`Titlebar.tsx` 以 `data-tauri-drag-region="deep"` 标记拖拽区（双击最大化交由 Tauri 内置脚本处理），自定义窗口按钮调用 `@tauri-apps/api/window` 的 `minimize` / `toggleMaximize` / `close`，并通过 `onResized` 同步最大化状态以切换 Maximize/Restore 图标；capabilities 显式声明 `core:window:allow-minimize`、`allow-toggle-maximize`、`allow-close` 与 `allow-start-dragging`。
- 主题：`:root` 为 Dark 默认主题（参照 DeepSeek Harness：中性蓝黑表面 `#151517` / `#1b1b1c` / `#232324`、强调色 `#5686fe`、40px 标题栏、圆角令牌与 `corner-shape: superellipse(1.5)`、胶囊控件与 5px 滚动条），`:root[data-theme="midnight"]` 与 `:root[data-theme="light"]` 覆盖表面、边框、文字、状态色与 `color-scheme`；表面变量包括 `--bg`、`--panel*`、`--rail-bg`、`--statusbar-bg`、`--viewport-bg`、`--stage-bg`、`--stage-surface-bg`、`--dock-tabs-bg`、`--input-bg`、`--code-bg`、`--modal-bg`、`--backdrop`、`--user-bubble-bg`，淡化叠层统一通过 `rgba(var(--tint-rgb), alpha)` 适配明暗主题。
- 强调色与状态色：`--accent` / `--accent-rgb` / `--accent-2` / `--accent-2-rgb` 由 `appearance.ts` 内联写入根元素，`--accent-soft` 及所有强调边框/阴影使用 `rgba(var(--accent-rgb), alpha)` 派生；`--green-rgb`、`--amber-rgb`、`--red-rgb` 同理驱动状态色叠层；`--accent-ink*`、`--danger-ink*`、`--warning-ink*` 保证浅色主题对比度。
- 精密蓝图令牌（R1）：三套主题提供 `--blueprint-grid` / `--blueprint-grid-major`（仅用于空视口 `.stage-surface` 与设计图解 `.design-figure-frame`）、`--dim-line`、`--seal-pass-bg` / `--seal-pass-border`、`--seal-fail-bg` / `--seal-fail-border`、`--seal-warn-bg` / `--seal-warn-border`；工具卡验证印章（`.verification-strip` / `.verification-seal` / `.check-chip` / `.metric-chip`）、计划轨（`.plan-rail` / `.step-index`）、检查点标记（`.entry-checkpoint` / `.cp-chip` / `.checkpoint-chip`）与状态栏 `.status-seal` 均复用这些语义令牌，验证类数值统一使用 `--mono`。
- 排版：`--font-scale`（`fontSize / 13`）乘到所有字号声明的 `calc(Npx * var(--font-scale))`，`--font-ui` 由字体族预设写入 `body`，等宽区域继续使用 `--mono`。

## 10. 数据模型与接口协议

### 10.1 工程文件 `.3dxproj`

```json
{
  "format": "3dexplorer-cad-project",
  "version": 2,
  "deflection": 0.05,
  "features": [
    {
      "op": "primitive",
      "spec": {
        "kind": "box",
        "width": 4.0,
        "depth": 3.0,
        "height": 2.0,
        "radius": 1.5,
        "top_radius": 0.6,
        "major_radius": 1.6,
        "minor_radius": 0.6,
        "hole_radius": 0.8,
        "deflection": 0.05
      }
    },
    {
      "op": "boolean",
      "operation": "cut",
      "operand": {
        "spec": {
          "kind": "cylinder",
          "width": 4.0,
          "depth": 3.0,
          "height": 4.0,
          "radius": 0.8,
          "top_radius": 0.6,
          "major_radius": 1.6,
          "minor_radius": 0.6,
          "hole_radius": 0.8,
          "deflection": 0.05
        },
        "translate": [2.0, 1.5, 0.0],
        "rotate_deg": [0.0, 0.0, 0.0]
      }
    }
  ]
}
```

导入首特征示例（`path` 为相对沙箱根的 POSIX 路径，`format` 为 `step` 或 `brep`）：

```json
{
  "op": "import",
  "label": "STEP a3n00 (part)",
  "source": "occt-exchange: STEPControl_Reader",
  "kind": "step_import",
  "title": "STEP Model",
  "path": "imports/a3n00.stp",
  "format": "step"
}
```

圆角特征示例（追加在 primitive/boolean 之后）：

```json
{
  "op": "fillet",
  "radius": 0.2,
  "edges": [0]
}
```

### 10.2 Agent 事件负载

事件名：`harness-event`，负载为 `{ seq: number, snapshot: HarnessSnapshot }`，其中 `snapshot` 包含 `session_id`、`title`、`prompt_count`、`timeline[]`、`tools[]`、`runtime`、`busy`。

### 10.3 视口状态 `ViewportStatusResponse`

`running`、`frame_count`、`width`、`height`、`triangles`、`adapter`、`renderer`（`rustcoin3d`）、`scene`、`scene_title`、`scene_source`、`display_mode`、`selection`、`cad: CadStatusResponse`、`history: DocumentHistory`、`workspace: DocumentWorkspace`、`error`。

`DocumentWorkspace` 字段：`active_id`、`tabs[]`；每个 `DocumentTabInfo` 包含 `id`、`title`、`active`、`has_document`、`feature_count`、`can_undo`、`can_redo`。

`CadStatusResponse` 字段：`active`、`kind`、`title`、`source`、`shape`、`volume`、`surface_area`、`bbox`、`topology`、`mesh`、`deflection`、8 个参数值、`error`。

### 10.4 工具结果文本约定

```text
shape: Box 4.00 x 3.00 x 2.00
volume: 24.000
mesh_area: 52.000
bbox: 4.00 x 2.00 x 3.00
topology: F 6 / E 12 / V 8
mesh: V 24 / T 12
verification: PASS (topology, boundary, mesh, volume, surface_area)
status: submitted to rustcoin3d viewport
```

- `feature_edit` 追加 `edited_feature: <index>`。
- 历史查询：`undo_available: true/false`、`redo_available: true/false`、`features: none` 或数量与逐条条目 `1. [primitive] Create Box ... (editable)`。
- 导出/保存工程使用 `key: value` 多行文本；失败输出由 `execute_tool` 直接返回错误文本，Agent 循环回填时加 `error: ` 前缀。

### 10.5 提供方配置 `provider.json`

保存位置：`app_config_dir()/provider.json`，字段与 `ProviderConfig` 一致（含明文 `api_key`）。回传给前端的 `PublicProviderConfig` 以 `api_key_set` / `api_key_hint` 替代明文 Key。

DeepSeek 接入：预设仅提供 `DeepSeek 4.1 Flash 1214`（`https://api.deepseek.com` / `deepseek-flash`，由 DeepSeek-V4.1-Flash-1214 提供服务，旧预设 `DeepSeek Reasoner` 已移除）；`test_provider` 使用最小非流式 `POST /chat/completions` 验证认证、端点与模型并回报延迟；运行时 DeepSeek 端点的请求会为全部 assistant 消息（含最终答复）回传 `reasoning_content`，DeepSeek 模型省略 `temperature`，默认 `max_tokens = 8192` 且旧 1024 配置自动迁移。配置优先级为：已保存的非空 `api_key` 优先；已保存 Key 为空时 `apply_env_fallback` 采用 `DEEPSEEK_API_KEY` / `OPENAI_API_KEY` / `THREED_EXPLORER_API_KEY`，并在字段仍为默认值时切换到 DeepSeek 预设与 `openai` 模式；也可由 `THREED_EXPLORER_*` 环境变量初始化；旧 DeepSeek 模型配置在加载时迁移为 `deepseek-flash`。

## 11. 安全设计

| 威胁 | 防护措施 |
| --- | --- |
| 路径遍历读写沙箱外文件 | 相对路径拒绝 `..`/根/驱动器前缀；拼接后 `canonicalize` 并 `starts_with` 目标目录；拒绝符号链接与非常规文件。 |
| 非法文件名覆盖/触发设备 | 拒绝非法字符、路径分隔符、末尾点/空格、`.`/`..` 与 Windows 保留设备名；自动补扩展名。 |
| 未授权的文件读写 | `file_export` / `file_import` / `project_save` / `project_load` 默认 `Confirm`，时间线审批卡片由用户显式批准；拒绝原因回填模型；300 秒超时自动拒绝。 |
| API Key 泄漏到 UI 或日志 | 后端仅返回脱敏提示；错误消息不回显 Key。 |
| 提供方配置被运行中篡改 | Agent 忙碌时拒绝切换提供方与新建会话。 |
| 恶意/异常几何参数导致内核崩溃或无效模型 | 规格/变换/参数类型与范围校验；验证门禁；Agent 线程 `catch_unwind` 与互斥锁错误处理。 |
| 工具参数注入或超大数值 | JSON Schema `additionalProperties: false`（模型侧约束）；参数解析过滤非有限值；数组长度精确校验。 |

说明：Workspace 面板中的“Save current / Load”是本地用户显式触发的 Tauri 命令，不经过 Agent 审批机制，但仍执行完整的名称与路径校验；Agent 工具通道始终受审批控制。

## 12. 可靠性与回滚语义

| 场景 | 失败时的行为 |
| --- | --- |
| 原始体/布尔/变换构建 | `CadDocument` 基于克隆特征重放；失败不修改原文档，返回带 `feature {i} ({label})` 的错误。 |
| `feature_edit` | 克隆特征列表并应用补丁后重放；任何参数校验或重放错误都不覆盖 `self`。 |
| 工具提交 `commit_and_present` | 先构建校验并推送视口，再 `DocumentState::commit`；校验/呈现失败不产生历史记录。 |
| 工程加载 | 加载→重放→验证→呈现→提交；任一步失败不提交，当前文档保持。 |
| 撤销/重做 | `step_with` 失败时执行反向 `shift` 恢复栈与 `current`。 |
| 模型请求/流失败 | 标记流式条目 error、计划步骤 error、追加失败助手条目、`busy = false`。 |
| Agent 线程 panic | `catch_unwind` 转为错误助手条目，强制 `busy = false`，回写消息历史。 |
| 审批超时/断连/无效 ID | 返回拒绝决策或 `false`，工具不执行。 |
| 视口引擎未就绪 | 呈现返回 `viewport host is not ready`，CAD 状态标记错误。 |

## 13. 关键设计决策

| 决策 | 选择 | 理由与权衡 |
| --- | --- | --- |
| 3D 视口嵌入方式 | 原生 winit/wgpu 子窗口叠加于 WebView2 透明舞台区域下方，前端只同步矩形与缩放 | 避免 WebGL/WebGPU 与 Tauri 桥接的双重渲染栈，直接复用 rustcoin3d 引擎与输入事件处理；代价是平台绑定 Windows HWND 且需处理子窗口层级与显隐。 |
| 几何内核运行位置 | 进程内 Rust `dogs` 库，不经外部可执行文件或 IPC | 低延迟、类型安全、单进程部署；拓扑对象随文档克隆，内存占用受撤销栈深度限制。 |
| 文档表示 | 参数化特征程序重放，而非仅保存最终形状快照 | 支持特征编辑、稳定持久化与错误定位；代价是每次编辑需重放全链并对导入模型缓存基形状。 |
| 几何验证位置 | 内核桥接层统一生成 `VerificationReport`，宿主在呈现/提交前强制检查 | 所有入口一致受保护，模型能直接读取验证摘要并自我纠正。 |
| 模型提供方抽象 | `ModelProvider` trait + 配置驱动，本地确定性提供方与 OpenAI 兼容提供方共用同一 Agent 循环与事件通道 | 离线可演示、可测试；切换提供方无需改动工具或前端。 |
| 工具执行解耦 | `ToolExecutor` trait 定义在 `harness-agent`，宿主 `ViewportTools` 实现 | `harness-agent` 可脱离 Tauri 复用；审批通过 trait 方法回调宿主阻塞等待。 |
| 审批机制 | 时间线条目 ID 作为审批 ID，`mpsc` 通道阻塞等待，超时 300 秒 | 实现简单且与 UI 条目一一对应；超时保证不会永久挂起 Agent 线程。 |
| 工程文件格式 | 人类可读 JSON（`format` + `version` + `deflection` + `features`），当前写 v2 并兼容加载 v1 | 易于检查、迁移与版本校验；圆角特征引入后通过 `MIN_PROJECT_VERSION` 保持旧工程可加载并在重存时升级。 |
| 多文档模型 | 单进程多标签 `TabSlot`，每个标签独立文档与撤销/重做栈，共享单一原生视口并只呈现活动标签 | 避免多窗口/多 GPU 上下文的复杂度，同时隔离不同模型的编辑历史；切换标签按需重放活动标签文档。 |
| 平台抽象 | `harness-viz::platform` 与 `desktop::platform` 集中封装 Win32 句柄/对话框，并以 `cfg(target_os)` 提供非 Windows 显式错误分支 | 避免 Win32 细节散落业务模块，保证 Windows 行为不回归并为后续平台实现保留清晰替换点。 |
| 坐标约定 | 内核保持 Z-up，仅在三角化输出转换到 Y-up；变换参数使用内核坐标 | 与 OCCT 习惯和 rustcoin3d 视口一致；转换集中在一处降低出错概率。 |
| 本地意图解析 | 基于英文关键词与数字词法规则的确定性解析 | 无网络依赖且可预测；不含中文解析，中文场景依赖 LLM 提供方。 |

## 14. 已知限制与演进方向

**已知限制**

1. 运行时仍仅支持 Windows 视口子窗口、原生文件对话框与打开目录；平台抽象层已就位，非 Windows 路径返回明确的 unsupported 错误。
2. 多标签共享单一原生视口（仅显示活动标签的模型）；标签页的文档、标题与活动标签持久化到 SQLite 会话数据库 `sandbox/sessions/sessions.db` 的 `workspaces` 表，撤销/重做栈不落盘。
3. 本地回退提供方仅解析英文提示；非 ASCII 词被忽略。
4. 导入模型在无头重放时依赖 `imports` 下原始文件仍存在；若文件被删除则工程加载失败（编辑场景使用缓存基形状不受影响）。
5. 视口相机与拾取状态不随工程持久化；工程仅保存特征与 deflection。
6. 评测套件目前仅覆盖本地确定性提供方与脚本化恢复提供方，不评测真实远程 LLM 的非确定性输出；`run_turn` 行为变化需同步更新 `benchmarks/baseline.json`。
7. Parameters 面板特征编辑直接提交到文档，没有独立的草稿历史；可借助活动标签的 Undo/Redo 回退。

**演进方向**

1. 扩展更多参数化特征（旋转/扫掠/倒角/抽壳），并将新特征类型纳入版本迁移。
2. 3D 视口内的直接特征编辑与拖拽手柄。
3. 扩展评测场景覆盖 UI 特征编辑链路与更多混合故障注入，并持续维护结构化漂移报告。
4. 基于现有 `platform` 抽象实现非 Windows 平台视口嵌入、文件对话框与资源管理器打开。

### 14.1 分阶段开发任务与目标

| 阶段 | 任务 | 目标与验收证据 | 状态 |
| --- | --- | --- | --- |
| P1 | 参数化特征扩展：`Feature::Fillet`（dogs `BRepFilletAPI_MakeFillet` 链路）、重放/编辑、工程版本迁移、`geometry_fillet` Agent 工具、本地意图解析、FeatureEditor 表单、评测场景 | 盒体加圆角后五项验证 PASS；编辑圆角半径/边列表重放下游；v1 工程可加载、新工程写 v2；Agent 本地提示与 UI 表单均可创建/编辑圆角；`harness-eval` 含圆角场景并全通过 | 已完成 |
| P2 | 评测与基线增强：新增 `geometry_transform`、撤销/重做、导入工程重放、混合故障注入场景；结构化基线漂移报告（`--drift-report`）与基线更新 | 18/18 场景全通过；重复运行报告一致；基线差异可生成 JSON 漂移报告并在 CLI 输出差异摘要；`benchmarks/baseline.json` 更新为 18 场景基线（total_tool_calls=51、total_tool_failures=7） | 已完成 |
| P3 | 多文档工作区：文档标签页、独立撤销栈与活动文档切换、Workspace 工程浏览器刷新 | `DocumentState` 多标签隔离文档与撤销/重做栈；`DocumentTabBar` 支持新建/切换/关闭并同步视口；空标签清除 CAD 恢复示例场景；工程保存/加载绑定活动标签并更新标题；Workspace 4 秒/聚焦/回合结束增量比对刷新 | 已完成 |
| P4 | 跨平台抽象：平台句柄/文件对话框接口分层，非 Windows 编译路径返回明确错误 | `harness-viz::platform` 与 `desktop::platform` 分层完成；`windows`/`raw-window-handle` 依赖限定 Windows 目标；Windows 行为通过 `cargo check --workspace`、前端构建与评测回归 | 已完成 |
| R1–R4 | AI CAD Agent Harness 演进：工作台外壳、Agent 协作模型 2.0、参数化特征深度与查询、会话检查点持久化、视口截图、插件 SDK、58 场景评测 | 见 16.5–16.9；`cargo check --workspace`、前端构建、Release 构建与 `harness-eval` 58/58 + `baseline: match` + 零漂移 | 已完成 |

## 15. 构建与运行

- Rust 全量检查：`cargo check --workspace`
- 前端构建：在 `web` 目录执行 `npm run build`（`tsc --noEmit && vite build`，产物输出到 `web/dist`，Tauri 配置 `frontendDist: ../../web/dist`）
- 发布构建：`cargo build --release -p desktop`（可附加 `--parallel`），产物为 `target/release/3dexplorer.exe`
- 评测与回归基线：`cargo run --release -p harness-eval -- --report target/eval-report.json --baseline benchmarks/baseline.json`；生成基线漂移报告附加 `--drift-report target/eval-drift.json`；更新基线使用 `--update-baseline benchmarks/baseline.json`。桌面端可在 Evaluation 标签页运行同一套场景并将报告保存到 `sandbox/exports`。
- 外部依赖路径：`crates/harness-cad/Cargo.toml` 指向 `../../../dogs/crates/{occt-core,occt-topo,occt-exchange}`，`crates/harness-viz/Cargo.toml` 指向 `../../../rustcoin3d/crates/{rc3d-core,rc3d-engine,rc3d-engine-api,rc3d-scene,rc3d-scene-api}`
- 运行数据：沙箱位于应用数据目录 `com.explorer.threed/sandbox`（`exports` / `imports` / `projects` / `captures` / `plugins` / `sessions`），会话快照、消息、时间线、多标签文档工作区、检查点与归档会话统一存储在 `sandbox/sessions/sessions.db`（SQLite，WAL 模式），提供方配置位于应用配置目录 `com.explorer.threed/provider.json`
- 可选调试：设置环境变量 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222` 后启动 release 可执行文件，可通过 WebView2 DevTools 协议检查前端状态

## 16. AI CAD Agent Harness 演进设计 v2.0（D1–D4 已确认）

> 状态：**D1–D4 已确认；R1–R4 全部实现并通过构建、Release 与 58 场景评测验证**。本轮评审的权威载体是常驻在 Cursor 右侧栏的图文设计蓝图 Canvas：`C:\Users\85332\.cursor\projects\d-source-repos-3DExplorer\canvases\ai-cad-agent-harness.canvas.tsx`（中文，含 7 幅图解、能力阶梯表与 D1–D4 决策表）。应用内帮助不常驻占用 Dock 或侧栏，而是标题栏窗口控制按钮之前的一个“?”图标；点击后打开帮助弹窗（`HelpDialog`，内部为 `HelpPanel`），包含“快速上手”“工具参考”“设计蓝图 v2.0”三个主题。其中“设计蓝图”是应用内嵌设计文档（`web/src/design/`、`web/src/DesignDocPanel.tsx`），作为应用帮助的一项内容呈现。

### 16.1 定位升级

- 从“带 3D 视口的开发调试台”演进为 **AI CAD Agent Harness**：Agent 可观察、几何可信、界面一眼可辨。
- 三大支柱：验证优先（证据先于呈现）、参数化事实源（特征程序可编辑 / 重放 / 撤销 / 持久化）、受约束的执行基座（提供方、工具、沙箱、审批、评测均可替换）。
- 视觉方向“精密蓝图 Precision Blueprint”：保留现有 Dark / Midnight / Light 主题系统，以单一钴蓝强调色、琥珀审批、绿色验证构成语义色；等宽数字用于所有 CAD 测量；蓝图网格仅用于空画布与设计图解。

### 16.2 关键演进点

1. **工作台外壳**：左侧导航可折叠为图标态；Agent 任务流增加计划轨、验证印章与检查点标记；状态栏补充单位 / 最近验证摘要。设计评审蓝图常驻 Cursor 右侧栏 Canvas；应用内通过标题栏的“?”图标按需打开帮助弹窗，承载快速上手、工具参考与设计蓝图（设计文档为其中一项内容），帮助不常驻占用 Dock。
2. **Agent 协作模型 2.0**：Ask / Plan / Build / Inspect 工作模式；计划确认；每回合命名检查点与整轮回退；统一工具结果信封（`ok` / `metrics` / `verification` / `history` / `hints` / `docs`）；上下文组装器纳入选中实体与可选视口截图；结构化自纠错提示与有限重试预算。
3. **CAD 能力扩展**：沿用 dogs 真实内核，按“基础能力 → 特征建模（倒角 / 抽壳 / 楔形 / 阵列 / 镜像）→ 查询与检查（测量 / 面边查询 / 剖切 / 标准视图）→ 设计意图与生态（草图拉伸旋转 / 参数表达式 / 插件 SDK / MCP stdio 桥）”推进；特征引入稳定 `FeatureId`、命名与参数 Schema；工程格式升级 v3 并兼容 v1 / v2。
4. **信任与评测**：新工具至少 2 个正向场景 + 1 个故障恢复场景后进入基线；评测覆盖外部模型兼容、多轮状态上下文、检查点回退、新特征与查询、视觉截图路径；基线漂移与 `benchmarks/baseline.json` 同步。
5. **架构演进**：保持 `harness-ai` / `harness-agent` / `harness-cad` / `harness-viz` / `harness-eval` / `apps/desktop` / `web` 分层；按需新增 `harness-query`、`harness-session`、`harness-plugin` 模块；延续 Rust 单文件 ≤ 800 行与前端按职责拆分约束。

### 16.3 阶段划分（D1–D4 已确认）

| 阶段 | 主题 | 退出闸门 |
| --- | --- | --- |
| R1 | 识别度与工作台外壳（视觉令牌、导航图标态折叠、计划轨、验证印章、检查点标记、状态栏单位与最近验证摘要）；设计文档改由标题栏帮助弹窗承载 | 视觉评审通过；现有功能与 18 场景评测无回归 |
| R2 | Agent 协作模型 2.0（工作模式、计划确认、命名检查点与回退、统一结果信封、上下文组装器、结构化自纠错） | 中英文多轮任务完成“计划 → 执行 → 修改 → 验证”；每轮可回退 |
| R3 | 参数化特征扩展（稳定特征 ID、倒角 / 抽壳 / 阵列 / 镜像、测量与查询、标准视图与剖切、工程 v3 迁移） | 每个新特征五项验证 PASS、编辑可重放、进入评测基线 |
| R4 | 生态与信任（会话与检查点持久化、视口截图视觉反馈、插件 / 工具 SDK、评测与漂移报告扩展、外部 MCP stdio 桥） | 新工具注册不改动 Agent 主循环；评测覆盖完整并生成漂移报告 |

### 16.4 已确认决策

| 编号 | 决策 | 确认方案 | 备选 |
| --- | --- | --- | --- |
| D1 | 视觉方向 | 精密蓝图（保留主题系统并强化 CAD 语义色与蓝图母题） | 极简纸白 / 工业高对比深色 |
| D2 | 优先级 | R1 → R2 → R3 → R4 | 特征优先 / 生态优先 |
| D3 | 工作模式 | 引入 Ask / Plan / Build / Inspect，默认 Build | 保持单一 Build 模式 |
| D4 | 设计文档位置 | Cursor 右侧栏 Canvas 常驻评审；应用内作为“帮助 → 设计蓝图”的一项内容 | 独立全屏文档页 / 仅保留 Markdown |

### 16.5 R1 实施记录

- **精密蓝图令牌**：`web/src/styles/base.css` 在 Dark / Midnight / Light 三套主题中增加 `--blueprint-grid`、`--blueprint-grid-major`、`--dim-line`、`--seal-pass-*`、`--seal-fail-*`、`--seal-warn-*`；空视口 `.stage-surface` 与设计图解 `.design-figure-frame` 使用蓝图网格；状态栏、验证印章、检查项、指标芯片与计时统一使用等宽字体。
- **导航图标态折叠**：`NavRail.tsx` 新增 `collapsed` 紧凑模式（`.nav-rail-compact`、`.rail-icon-button`），折叠时保留 54px 图标轨道（新建会话、展开、6 个原始体、3 个场景、模型提供方、设置），展开 / 折叠状态沿用 `RAIL_STORAGE_KEY` 持久化。
- **计划轨**：`TimelineEntryView.tsx` 将执行计划渲染为 `.plan-rail` 编号节点与连接线，头部显示 `done/total` 进度与 `CP-n` 芯片。
- **验证印章**：新增 `web/src/verification.ts` 解析工具输出中的 `verification: PASS/FAIL (...)` 与 `volume` / `mesh_area` / `bbox` / `topology` / `mesh` / `edited_feature`；工具卡内联 `.verification-strip`，PASS 印章显示 `5/5`，FAIL 印章显示失败项数量，并列出五项检查与指标。
- **检查点标记**：`harness-agent` 的 `TimelineEntry` 新增 `checkpoint` 字段；每回合起始插入 `kind = "checkpoint"` 的 `CP-n` 标记并写入本回合计划、工具与助手条目；任务流显示菱形检查点标记，提交器下方显示当前回合检查点。
- **状态栏摘要**：显示 `单位 mm`、`V` 体积、`A` 面积与最近一次验证印章摘要（通过 `n/5` 或失败数），无验证记录时显示“尚无验证”。
- **验证状态**：`npm --prefix web run build`、`cargo check --workspace`、`cargo build --release -p desktop` 通过；`harness-eval` 58/58 通过且 `baseline: match`、漂移报告零差异。

### 16.6 R2 实施记录（Agent 协作模型 2.0）

- **工作模式**：`crates/harness-agent/src/mode.rs` 定义 `AgentMode::{Ask, Plan, Build, Inspect}`（默认 Build）、只读工具集合、Plan 模式写工具延迟确认判定与 `mode_denial_hint`；`runner.rs` 在工具执行前执行模式/计划门槛，桌面命令 `set_agent_mode` 持久化当前模式。若持久化的 Ask/Inspect 只读模式收到明确的建模/编辑请求（中英文写操作关键词，问题式询问除外），`auto_escalate_read_only_mode` 会在回合开始时自动切换到 Build 并写入时间线提示，避免遗留的只读模式阻断建模。
- **计划确认**：Plan 模式把写工具调用存入 `PendingPlan { checkpoint, plan_id, content, reasoning, calls }`，时间线计划条目状态为 `pending`；`confirm_plan` / `reject_plan` 与桌面 `confirm_plan_command` / `reject_plan_command` 驱动确认后执行或丢弃；会话持久化恢复时把悬挂计划标记为 `error` 并提示重新提交。
- **命名检查点与回退**：`runner.rs` 每回合按 `prompt_count` 生成 `CP-nn`，写入 `CheckpointInfo { id, turn, label, timeline_len, history_len }` 与时间线 `checkpoint` 标记；`rewind_to_checkpoint` 截断时间线/消息并调用执行器恢复文档快照；桌面 `rewind_checkpoint` 推送到视口并持久化会话。
- **统一结果信封**：`crates/harness-agent/src/envelope.rs` 输出 `version = 1` JSON 信封（`tool` / `ok` / `message` / `metrics` / `verification` / `history` / `hints` / `docs` / `checkpoint`，失败附 `error`）；`parse_metrics` 解析数值/布尔/字符串指标（含 `capture_path`），`parse_verification` 解析五项摘要，`error_hints` 按错误类别生成纠错建议；时间线工具条目的 `output` 保存信封 JSON，前端验证印章兼容解析。
- **动态上下文与自纠错**：`context.rs` 将系统提示、模式规则、活动检查点、计划摘要、最新截图路径与实时工作区状态拼装为系统消息；`runner.rs` 追加 `selection_summary`（选中实体）；工具失败信封回填模型，系统提示声明最多 2 次修正尝试；超预算时改为发起一次无工具的收尾总结请求，让模型说明已完成与未完成的部分；桌面 Agent 线程用 `catch_unwind` 捕获 panic 并复位 `busy`。

### 16.7 R3 实施记录（参数化特征深度与查询）

- **稳定特征标识**：`CadDocument` 维护 `feature_ids: Vec<String>`（`F-001` 起递增）、`feature_names: Vec<Option<String>>` 与 `next_feature_id`；`to_project` / `from_project` 读写并兼容迁移；`resolve_feature` 支持 `FeatureTarget::Index / Id / Name`；`HistoryFeature` 暴露 `id` / `name` 与 `detail`。
- **特征类型扩展**：`Feature` 新增 `Wedge`（首特征，`MakeWedge::new_right_angular`）、`Chamfer`（`MakeChamfer::add_with_dist` / `build`）、`Shell`（`primitive_shell_inner` 构建内偏移体；`BRepOffsetApiMakeOffsetShape` 处理通用形状；布尔差得空心体；`opening_cutter` 沿轴对齐开口面法向生成单一切割盒，开口提交前验证 `BRepCheck_Analyzer`）、`Pattern` / `Sweep`（复用 `transformed_copy` 与 `fuse_copy` 融合多实例）、`Mirror`（`build_mirror_transform`，可选 `fuse_copy`）。`feature.rs` 提供各特征参数校验与 `FeatureEdit` 补丁应用。
- **抽壳几何修复**：早期 `BRepOffsetApiMakeThickSolid` 在盒体锐角处产生 `InvalidSameParameterFlag` / `UnorientableShape` / `InvalidMultiConnexity`；改为“内偏移体 + 布尔差 + 按开口面法向单次切割（`margin = max(thickness * 0.001, 1e-4)` 消除共面）”后，4×3×2 盒体 t=0.2 开口面 0 输出 13 面、体积 8.192 的有效开口抽壳。
- **查询与视图工具**：`crates/harness-cad/src/query.rs` 实现 `measure_shape`（体积/面积/质心/包围盒/拓扑计数）、`topology_report`（面边索引、面周界边数、边长、边曲线类型与闭合标记；fillet/chamfer 对闭合圆边前置拒绝并提示改用直边）、`section_report`（轴对齐切盒与 `brep_algo_api_section::section` 求交）；`tool_query.rs` 分发 `query_measure` / `query_topology` / `query_section` / `viewport_set_standard_view` / `viewport_capture`；`tool_defs_extra.rs` 声明 11 个扩展工具 Schema。
- **工程 v3**：`PROJECT_VERSION = 3`、`MIN_PROJECT_VERSION = 1`，保存写 `feature_ids` / `feature_names` / `next_feature_id`；加载 v1/v2 缺失元数据时调用 `normalize_feature_metadata` 补齐并升级保存。

### 16.8 R4 实施记录（生态与信任）

- **会话持久化（SQLite）**：`crates/harness-agent/src/session_db.rs`（501 行）、子模块 `session_db/migrate.rs`（254 行）、`session_db/index.rs`（299 行）与 `session_db/backup.rs`（416 行）使用 `rusqlite 0.44`（`bundled`）在 `sandbox/sessions/sessions.db` 中建立 `meta`（`schema_version = 2`、`active_session_id`）、`sessions`（`id`、`title`、`mode`、`prompt_count`、`timeline_len`、`message_count`、`snapshot_json`、`archived_at`、`authoritative_checkpoints`、`created_at`、`updated_at`，按 `(archived_at, updated_at)` 建索引）、`messages`（`session_id`、`seq`、`role`、`content_json`，外键级联删除）、`timeline_entries`（`session_id`、`seq`、`entry_json`）、`workspaces`（`slot`、`workspace_json`、`updated_at`）、`checkpoints`（`scope`、`checkpoint_id`、`payload_json`、`updated_at`）、`checkpoint_index`（`session_id`、`checkpoint_id`、`turn`、`label`、`timeline_len`、`history_len`，外键级联删除，按 `(session_id, turn)` 建索引）与 `sessions_fts`（FTS5 `trigram` 分词虚表：`session_id UNINDEXED`、`title`、`content`）表；连接启用 WAL、`foreign_keys = ON` 与 5s busy timeout，写入使用 SQLite 事务。`upsert_session_row` 在写入会话行的同时刷新 `checkpoint_index` 与 `sessions_fts`（索引内容包含标题、消息文本与时间线标题/正文，排除 system 消息）；升级 v1 数据库时 `migrate::ensure_migrated` 在事务中重建两张索引并写入 `schema_version = 2`。`persistence.rs`（93 行）保留 `3dexplorer-harness-session` v1 JSON 编解码供数据库编解码、迁移与归档使用：`load_session` 从活动会话行恢复快照、消息与时间线，调用 `snapshot.normalize()` 复位 `busy` 并将悬挂计划改为错误提示，再用 `sanitize_tool_history` 修复历史。桌面 `main.rs` 启动时恢复快照与消息。
- **会话历史与归档（SQLite）**：`crates/harness-agent/src/session_store.rs`（402 行）在 `sessions.db` 上实现归档、恢复、列表、删除与清空：工作区快照由 `DocumentState::snapshot_workspace_json` 生成并存入 `workspaces` 表 `slot = 归档 id`，检查点由 `snapshot.checkpoints` 引用复制到 `checkpoints` 表 `scope = 归档 id`（id 仅允许 ASCII 字母数字与 `-`/`_`）；归档行以 `archived_at IS NOT NULL` 区分并记录 `authoritative_checkpoints`（目录归档迁移行与新建归档为 1，旧版单文件 `<id>.json` 迁移行为 0）。`SessionSummary` 通过 `checkpoint_index` 子查询返回 `checkpoint_count`；`delete_archived` / `clear_archived` / 活动会话删除同时清理 `sessions_fts` 并级联删除 `checkpoint_index`。`session_db::search_sessions(sessions_dir, query)` 对 3 字符及以上查询使用 FTS5 `MATCH`（短语转义，按 `bm25` 与更新时间排序），短查询回退 `LIKE`（转义 `%`/`_`/`\`），返回 `SessionSearchHit { id, title, mode, prompt_count, timeline_len, message_count, updated_ms, archived, snippet }`；`session_db::list_session_checkpoints` 返回 `CheckpointRecord` 列表。`session_commands.rs` 提供 `list_session_history`（返回活动会话元数据、按更新时间倒序的 `SessionSummary` 列表与 `sessions.db` 路径）、`search_session_history`、`backup_session_database`（`VACUUM INTO` 写入 `sandbox/exports/session-backup-<stamp>.db`，校验 `PRAGMA integrity_check` 与会话/归档/检查点计数，返回 `SessionBackup`）、`archive_current_session`（在 `IMMEDIATE` 事务中抢占唯一 id 并写入会话、消息、时间线、工作区与检查点副本）、`restore_archived_session`（读取归档行与消息、调用 `DocumentState::restore_workspace_json` 重放并替换多标签工作区、把恢复后的活动模型提交到视口、`session_store::prepare_checkpoint_restore` 在事务中把活动检查点作用域替换为归档集合并保留回滚备份、调用 `DocumentState::clear_checkpoints` 清空内存检查点缓存后按需从数据库重放、写回活动会话行并发布事件；任一提交步骤失败时 `rollback` 恢复备份、工作区与视口）、`delete_archived_session`、`clear_archived_sessions`、`delete_active_session`（在事务中删除活动会话行及其消息/时间线、清理 `sessions_fts`，清空消息并发布空白快照，保留活动工作区与检查点作用域），`list_session_backups`（扫描 `exports/session-backup-*.db` 与 `session-pre-restore-*.db`，逐文件校验完整性、必需表、schema 版本不高于当前版本与会话/归档/检查点计数，返回 `BackupInfo` 列表，无效备份标记 `valid = false` 与错误原因）、`restore_session_backup`（先只读预览备份的有效性与活动工作区/会话快照，经 `DocumentState::prepare_workspace_json` 与构建验证后方可替换；`restore_backup` 通过 `VACUUM INTO` 生成 `session-pre-restore-<stamp>.db` 安全备份，再用 `rusqlite::backup::Backup` 以 SQLite 在线备份 API 将备份页写入活动数据库，执行 schema 补齐与 `migrate::ensure_migrated`（支持旧版备份升级）并复核完整性；随后从数据库重新加载会话快照/消息、提交或重放工作区、清空检查点缓存、呈现活动模型并发布事件；应用阶段失败时回滚到安全备份并恢复原工作区/视口，返回恢复统计与安全备份文件名）、`delete_session_backup`（严格校验文件名为备份前缀且不含路径分隔符，删除后返回最新列表），且均在 Agent 忙碌时拒绝写操作；`new_session` 在重置前自动归档 `prompt_count > 0` 的当前会话（附带工作区快照）。`DocumentState::reload_workspace` 支持在数据库替换后按活动工作区或最新合法检查点重建工作区。前端 `SessionHistoryDialog.tsx`（500 行）由 Agent 头部“历史”按钮打开，支持搜索（180ms 防抖，活动/归档徽章与命中片段）、归档当前会话、删除当前会话、刷新、恢复、单个删除、清空归档（均走共享 `InlineConfirmBar` 确认栏）、“备份数据库”以及底部“数据库备份”列表（有效性徽章、会话/归档/检查点/字节数与更新时间，恢复与删除均需确认），状态由 `useSessionHistory.ts`（354 行）管理，新命令 `search_session_history` / `backup_session_database` / `list_session_backups` / `restore_session_backup` / `delete_session_backup` 注册于 `main.rs`；归档/删除/清空/备份/恢复/删除备份成功后在 Agent 区显示状态提示。
- **工具调用历史修复**：`crates/harness-agent/src/context.rs` 的 `sanitize_tool_history` 在每次构造模型请求及恢复会话时运行，保证每条带 `tool_calls` 的 assistant 消息后紧跟与每个 `tool_call_id` 对应的 tool 消息（缺失时补合成错误结果），并丢弃无主的 tool 消息；`run_turn` 在新请求取代待确认计划时也会先为旧计划调用补写拒绝结果，避免提供方返回 HTTP 400 `insufficient tool messages following tool_calls message`。
- **检查点持久化（SQLite）**：`apps/desktop/src/viewport_tools/checkpoint.rs`（76 行）在 `save_checkpoint` 时除内存快照外写入 `checkpoints` 表 `scope = "active"`（`3dexplorer-checkpoint` v1，`document: Option<ProjectFile>`）；`rewind_checkpoint` 在内存未命中时从数据库读取并重放恢复文档、提交到 `DocumentState`，再同步视口；`document/store.rs` 的工作区快照读写 `workspaces` 表 `slot = "active"`，缺失时从 `checkpoints` 表 `scope = "active"` 选择编号最大且重放与五项验证通过的检查点。工作区/视口状态摘要格式化位于 `apps/desktop/src/viewport_tools/state.rs`（100 行），`viewport_tools.rs` 保持 529 行且命令与工具行为不变。
- **对话 Markdown 导出**：`crates/harness-agent/src/transcript.rs` 的 `render_markdown(snapshot, messages)` 输出会话元信息、检查点表、完整时间线条目（含工具参数/输出、计划步骤、耗时）与模型消息历史（System / User / UserImage / Assistant 含推理折叠块与工具调用 / Tool 结果信封，JSON 自动格式化，base64 图片数据以占位说明省略）；桌面命令 `export_conversation_markdown` 将结果写入 `sandbox/exports/conversation-<UTC 时间戳>-<轮次>.md`（重名由 `unique_target` 追加序号），返回 `ConversationExport { file, relative_path, path, bytes, listing }`；Agent 头部“导出对话”按钮调用该命令并在对话区显示导出路径提示，文件同时出现在工作区 Exports 列表。
- **视觉反馈**：`harness-viz` / `apps/desktop` / `harness-eval` 的执行器通过 rustcoin3d 离屏渲染生成 PNG，写入 `sandbox/captures/capture-nnn.png`，返回 `capture_path` 指标；`runner.rs` 在成功截图后将 `ChatMessage::user_image`（base64 data URL）追加到消息历史并记录 `last_capture` 路径供下一轮系统上下文引用。rustcoin3d `Renderer::render_to_image` 在离屏渲染期间临时切换为截图尺寸的深度/HZB 纹理并关闭与交换链尺寸绑定的 LDR FXAA、HDR 后处理与 HUD，渲染后恢复原交换链资源，避免渲染通道附件尺寸不一致的 wgpu 校验失败。
- **插件与工具 SDK**：`crates/harness-plugin/src/lib.rs`（351 行）定义 `PluginManifest` / `PluginToolSpec` / `PluginRegistry`，校验格式与 `auto` / `confirm` 风险，实现 `echo` 与 `sum` 处理器、重名拒绝、`load_dir` 加载 `sandbox/plugins/*.json`（按 `format` 区分 manifest 与 MCP server 配置）与 `manifest_from_mcp_tools` MCP 工具元数据转换；`tool_definitions_with_plugins` 与工具执行分发将插件工具并入目录，不改动 Agent 主循环；桌面与评测执行器均加载插件目录。`crates/harness-plugin/src/mcp.rs`（461 行）实现外部 MCP stdio 客户端：`McpServerConfig` 声明 `format = "3dexplorer-mcp-server"`、`name`、`command`（`{exe}` 展开为当前可执行文件）、`args`、`env`、`cwd`、`risk`（默认 `confirm`）与 `timeout_ms`（100–60000 ms，默认 8000）；`McpClient::connect` 以 piped stdin/stdout 启动子进程并启动读取线程，按 newline-delimited JSON-RPC 2.0 发送 `initialize` 与 `notifications/initialized`，`list_tools` 支持 `nextCursor` 分页并转换为 `inputSchema` 参数 Schema，`call_tool` 调用 `tools/call`、拼接文本/资源内容并将 `isError` 映射为 `Err`，`shutdown` 关闭 stdin 并在 250 ms 内等待退出否则 kill，`Drop` 自动清理；`PluginRegistry::register_mcp_server` 以 `mcp_<server>_<tool>` 规范名注册工具并保存 `server` / `remote_name` 绑定，`invoke` 的 `mcp` 处理器转发到对应共享客户端，`shutdown_mcp_servers` 显式关闭全部连接；`mcp/server.rs` 提供内置 `serve_stdio_echo` 参考服务器（`--mcp-echo-server`，工具 `echo` / `sum`），桌面与 `harness-eval` 入口在启动 GUI/评测前识别该参数。
- **评测扩展**：`crates/harness-eval/src/scenarios_ext.rs` 增加 32 个扩展场景，覆盖 R3/R4 工具域及故障恢复；`verification.rs` 增加对应断言与错误信封详情提取；`crates/harness-eval/src/session_archive.rs`（726 行）增加 5 个会话存储场景（`session_archive_roundtrip`、`session_checkpoint_restore_rollback`、`session_archive_legacy_guards`、`session_search_index_backup`、`session_backup_restore_lifecycle`，覆盖归档往返、检查点事务回滚、旧版 JSON 迁移与索引、FTS/短查询搜索、检查点元数据索引计数、在线备份目标防覆盖与删除索引清理，以及备份列表与非法备份校验、工作区/会话预览、恢复前安全备份、在线恢复后会话/检查点/全文索引完整性、安全回滚到恢复前状态、非法文件名/缺失/损坏备份拒绝与备份删除），并验证迁移后的会话可被全文搜索；`crates/harness-eval/src/mcp_scenarios.rs`（173 行）增加 3 个 MCP stdio 场景（`mcp_stdio_tools` 将 `{ "format": "3dexplorer-mcp-server", "name": "demo", "command": "{exe}", "args": ["--mcp-echo-server"] }` 写入沙箱 `plugins` 并通过 `load_dir` 启动子进程，验证握手/工具列表/调用/默认 confirm 审批/关闭后拒绝调用；`mcp_stdio_denied` 在 `DenyAll` 下确认拒绝且服务器未执行；`recovery_mcp_args` 验证 `isError` 失败信封与修正参数重试恢复），`HeadlessExecutor::drop` 调用 `shutdown_mcp_servers`；`benchmarks/baseline.json` 更新为 58 场景基线。

### 16.9 R1–R4 最终验证记录

- `cargo check --workspace`：通过。
- `npm --prefix web run build`：通过（0 错误）。
- `cargo build --release -p desktop`：通过，产物 `target/release/3dexplorer.exe`。
- `cargo run --release -p harness-eval -- --report target/eval-report.json --baseline benchmarks/baseline.json --drift-report target/eval-drift.json`：`passed=58/58`、`verification_rate=0.879`、`recovery_rate=1.000`、`avg_tool_calls=2.379`、`total_tool_calls=138`、`total_tool_failures=21`、`baseline: match`、漂移报告零差异。
- 文档与界面同步：`docs/requirements.md`、`docs/design.md`、应用内帮助设计蓝图（`web/src/design/content.zh-CN.ts` / `content.en.ts`）、快速上手与工具参考（`web/src/help/content.ts` / `web/src/i18n/*.ts`）及 Cursor 右侧栏 Canvas 状态均更新为 R1–R4 已实现。
- 源文件规模治理：`crates/harness-cad/src/document.rs` 的特征重放与壳体几何辅助函数拆分为 `document/replay.rs`；`crates/harness-cad/src/feature.rs`（791 行）将 `Feature::apply_edit` 与 `reject_disallowed` / `reject_disallowed_except` / `assign_spec_edit` 拆分为子模块 `feature/edit.rs`（310 行），`feature.rs` 降至 490 行并保持类型、校验逻辑、错误文案与可见性不变，`feature/ops.rs`（142 行）不变；`crates/harness-eval/src/executor.rs`（784 行）将 `ToolExecutor for HeadlessExecutor` 实现、`sanitize_filename` / `project_file_name` 与相关常量迁入子模块 `executor/tools.rs`（407 行），`executor.rs` 降至 389 行并保持执行器状态、故障注入、审批策略与工具行为不变；`crates/harness-agent/src/runner.rs` 的回合收尾（`stop_after_retry_limit`）与工具调用执行（`execute_calls`）拆分为 `runner/execution.rs`；前端 `web/src/App.tsx` 将头部、对话区、输入区、视口工具栏与弹窗挂载拆分为 `AgentHeader.tsx`、`ChatTimeline.tsx`、`AgentComposer.tsx`、`ViewportToolbar.tsx`、`AppDialogs.tsx`（`App.tsx` 由 794 行降至 660 行），保持原 DOM 结构、类名、回调与状态初始化不变；超出 800 行的样式文件按顶层规则边界顺序拆分：`base.css`（863 行）拆为 `base.css`（256 行，tokens/reset）、`base-shell.css`（519 行，应用外壳/标题栏/侧栏）、`base-status.css`（88 行，状态栏）；`agent.css`（1048 行）拆为 `agent.css`（402 行，对话时间线/回合/计划轨）、`agent-tools.css`（303 行，工具卡/验证印章/指标芯片/输入中动画）、`agent-composer.css`（106 行，输入区/检查点/页脚）、`agent-actions.css`（237 行，思考卡/头部动作/计划与提示）；`design.css`（1610 行）拆为 `design.css`（744 行，文档排版与组件）、`design-svg.css`（607 行，SVG 图元）、`design-turn.css`（259 行，回合解剖示意）；`web/src/styles.css` 在各自原位置按原顺序导入子模块以保持层叠顺序，拆分前后构建产物 `web/dist/assets/index-1pqOPhA4.css` SHA-256 完全一致（`69CBE61C...`）；拆分保持逻辑与初始化不变，仓库内所有自研 `.rs` / `.ts` / `.tsx` / `.css` 源文件均低于 800 行。拆分后复验：`cargo check --workspace`、`npm --prefix web run build`、`cargo build --release -p harness-eval -p desktop` 均通过，评测 `passed=53/53` 且 `baseline: match`；`feature.rs` 拆分后复验：`cargo check --workspace` 通过（无新增警告）、`cargo run --release -p harness-eval` 输出 `passed=53/53 verification_rate=0.925 recovery_rate=1.000 avg_tool_calls=2.472 total_tool_calls=131 total_tool_failures=21`、`baseline: match` 且漂移报告零差异、`cargo build --release -p desktop` 通过；`executor.rs` 拆分后复验同一组命令结果一致（`cargo check --workspace` 无新增警告、`passed=53/53`、`baseline: match`、`cargo build --release -p desktop` 通过）；WebView2 CDP 复验拆分后的桌面 Release：会话头部（标题/摘要/历史与导出按钮/模式下拉/状态芯片）、对话区 48 条时间线、输入区（发送禁用态/提示/检查点 CP-01/页脚）、视口工具栏（撤销重做禁用态/6 个显示模式/标签页 `Restored CP-21`）及帮助、提供方、设置、会话历史弹窗的打开与关闭均与原行为一致；CSS 拆分后 CDP 复验计算样式（`.harness-body` 三栏网格 `248px 404px 788px`、`.titlebar` 40px、`.agent-header` flex、`.composer` 圆角面板、`.statusbar` 24px），并在帮助弹窗“设计蓝图”中验证 8 个章节、7 个图与 SVG、`.dd-turn` flex/gap 9px、`.dd-panel` fill 与 1px 描边均生效，测试后已终止进程并还原原会话数据（22 个检查点、0 归档）。
- 共享应用内确认栏抽离：`web/src/InlineConfirmBar.tsx` 统一渲染 `alertdialog` 根节点与取消/确认按钮，`web/src/useInlineConfirm.ts` 统一管理 `pending` 状态、`disabled` 自动清除与捕获阶段 `Escape` 关闭；`SessionHistoryDialog` 与 `SandboxPanel` 复用两者并保留原作用域类名（`session-confirm*` / `sandbox-confirm*`），布局样式收敛到 `web/src/styles/confirm.css`，标题/取消/确认文案收敛到 `confirm.title` / `confirm.cancel` / `confirm.delete` / `confirm.clear`，删除两份重复的确认栏 CSS 与 i18n 键；`npm --prefix web run build`、`cargo build --release -p desktop` 通过，WebView2 CDP 复验：会话与沙箱确认栏根节点分别为 `inline-confirm session-confirm` / `inline-confirm sandbox-confirm`，`Escape` 仅关闭确认栏且弹窗/文件保留，取消保留目标，确认后归档条目/沙箱临时文件删除；复验后已还原原会话数据（22 个检查点、0 归档）并清理临时测试文件。
- `session_store` 与 SQLite 迁移后的桌面 Release 冒烟验证（WebView2 CDP）：启动自动把旧版 `session.json`、`workspace.json`、`checkpoints/CP-*.json` 与 `archive/` 迁移进 `sandbox/sessions/sessions.db` 并清理旧文件（实测表 `checkpoints`/`messages`/`meta`/`sessions`/`timeline_entries`/`workspaces`，活动会话 `session-1` 标题“创建一把精细的榔头”、48 条时间线、43 条消息、活动工作区 7919 字节、22 个检查点 `CP-01`..`CP-22`，`meta` 含 `schema_version = 1` 与 `active_session_id = session-1`）；重启后加载原会话（体积 `377354.032`、验证通过 5/5）；点击“历史”打开弹窗并显示数据库路径 `sessions.db` 与活动会话元数据（`build 模式 / 1 轮 / 48 条时间线`）；点击“归档当前会话”在 `sessions` 表生成归档行（含工作区副本与 `scope` 为归档 id 的检查点副本）并提示“当前会话已归档到会话数据库”，列表刷新为 1 条；应用内确认栏回归：点击归档行“删除”显示确认文案与“取消 / 确认删除”，点击“确认删除”后归档行与其工作区、消息、检查点作用域数据删除、列表归零并提示“已删除归档会话。”；测试后进程完全退出且仅保留 `sessions.db`，原活动会话数据完整。`cargo run --release -p harness-eval -j 4 -- --baseline benchmarks/baseline.json --report target/eval-report.json`：`passed=53/53`、`verification_rate=0.925`、`recovery_rate=1.000`、`baseline: match (benchmarks/baseline.json)`；`web` 前端构建与桌面 Release 构建通过。
- 剩余大文件拆分（< 800 行余量治理）：`crates/harness-agent/src/intent.rs`（732 行）将 `Field` 与 `parse_spec` / `assign_keys` / `key_field` / `set_field` 迁入子模块 `intent/spec.rs`（163 行），`intent.rs` 降至 579 行并 `pub(crate) use spec::{key_field, Field}` 保持 `intent_edit.rs` 导入不变；`web/src/styles/design.css`（744 行）按顶层规则边界拆为 `design.css`（452 行，文档排版/卡片/步骤）与 `design-blocks.css`（292 行，图框/表格/提示框/决策卡/页脚），`web/src/styles.css` 在原位置依次导入两者；拆分前后 `npm --prefix web run build` 产物 CSS SHA-256 一致（`69CBE61C...`），`cargo check --workspace` 通过，`cargo run --release -p harness-eval -- --baseline benchmarks/baseline.json` 输出 `passed=53/53` 且 `baseline: match`。
- 桌面 Agent 宿主拆分与 README：`apps/desktop/src/agent_host.rs`（690 行）将提供方配置读写与 `build_provider` 迁入 `agent_host/provider.rs`（51 行）、后台 Agent 线程 `AgentJob` / `spawn_agent_job` 迁入 `agent_host/jobs.rs`（121 行）、对话 Markdown 导出 `ConversationExport` 与写文件逻辑迁入 `agent_host/export.rs`（51 行），`agent_host.rs` 降至 514 行并保持 Tauri 命令签名与行为不变；新增根目录 `README.md` 汇总架构、环境要求、快速开始、模型配置、模式与提示示例、沙箱目录、插件 manifest、评测与开发约定；`cargo check --workspace` 通过。
- 视口工具执行器拆分：`apps/desktop/src/viewport_tools.rs`（689 行）将检查点文件读写（`CheckpointFile` / `checkpoint_path` / `persist_checkpoint` / `load_checkpoint`）迁入 `viewport_tools/checkpoint.rs`（79 行）、`state_summary` 格式化迁入 `viewport_tools/state.rs`（100 行），`viewport_tools.rs` 降至 529 行并保持 `ToolExecutor` 签名与行为不变；`cargo check --workspace` 通过。
- 视口渲染线程拆分：`crates/harness-viz/src/viewport/render.rs`（686 行）将标准视图映射 `view_preset`、场景/CAD 状态同步 `sync_scene_status` / `sync_cad_status`、窗口矩形应用 `apply_window_rect` 与子窗口置顶 `raise_child_window` 迁入子模块 `crates/harness-viz/src/viewport/render/sync.rs`（87 行），`render.rs` 降至 614 行并保持事件循环、渲染线程启动、崩溃隔离与事件处理逻辑不变；`cargo check -p harness-viz`、`cargo build --release -p desktop` 通过，`cargo run -p harness-eval --release -- --baseline benchmarks/baseline.json` 输出 `passed=53/53` 且 `baseline: match`。
- 桌面文档存储拆分：`apps/desktop/src/document.rs`（678 行）将 `SavedTab` / `SavedWorkspace` / `WorkspaceStorage` / `TabSlot` / `Workspace` 及其方法、工作区解析/保存/检查点恢复函数迁入子模块 `apps/desktop/src/document/store.rs`（282 行），`document.rs` 降至 412 行并保持 `DocumentState` 公开命令签名、撤销重做与持久化逻辑不变；`cargo check --workspace`、`cargo build --release -p desktop` 通过，`cargo run -p harness-eval --release -- --baseline benchmarks/baseline.json` 输出 `passed=53/53` 且 `baseline: match`。
- 参数化重放壳体辅助拆分：`crates/harness-cad/src/document/replay.rs`（649 行）将壳体开口面法向 `face_outward_normal`、原始体壳体内腔 `primitive_shell_inner`、包围盒 `shape_bounds3` 与开口切割体 `opening_cutter` 迁入子模块 `crates/harness-cad/src/document/replay/shell.rs`（137 行），`replay.rs` 降至 523 行并保持特征重放顺序、校验与错误文案不变；`cargo check --workspace`、`cargo build --release -p desktop` 通过，`cargo run -p harness-eval --release -- --baseline benchmarks/baseline.json` 输出 `passed=53/53` 且 `baseline: match`。
- 评测场景拆分：`crates/harness-eval/src/scenarios_ext.rs`（633 行）拆分为模块根 `scenarios_ext.rs`（13 行，组合入口）、`scenarios_ext/plans.rs`（178 行，脚本/恢复计划与预载辅助）、`scenarios_ext/features.rs`（304 行，倒角/抽壳/楔形/阵列/镜像/扫掠/命名特征场景）、`scenarios_ext/tools.rs`（197 行，查询/视口/插件场景），保持 53 个评测场景 ID、提示、验证函数与基线结果完全不变；`cargo check --workspace`、`cargo build --release -p desktop` 通过，`cargo run -p harness-eval --release -- --baseline benchmarks/baseline.json` 输出 `passed=53/53` 且 `baseline: match`。
- 视口截图逻辑拆分：`crates/harness-viz/src/viewport/render.rs`（614 行）将 `UserEvent::Capture` 分支的离屏渲染、`catch_unwind` 隔离、错误回写与 PNG 编码迁入 `crates/harness-viz/src/viewport/render/capture.rs`（56 行，`ViewportApp::handle_capture`），`render.rs` 降至 572 行并保持事件循环、崩溃恢复与截图行为不变；`cargo check --workspace`、`cargo build --release -p desktop` 通过，`cargo run -p harness-eval --release -- --baseline benchmarks/baseline.json` 输出 `passed=53/53` 且 `baseline: match`。
- 桌面入口命令拆分：`apps/desktop/src/main.rs`（589 行）将视口、工作区标签页与历史命令（`set_viewport_rect`、`get_viewport_status`、`get_document_workspace`、`create_document_tab`、`activate_document_tab`、`close_document_tab`、`get_document_history`、`undo_document`、`redo_document`、`set_scene`、`set_display_mode`、`reset_camera`）及 `present_restored` / `shutdown_viewport` 迁入 `apps/desktop/src/viewport_commands.rs`（344 行），将文档/特征/工程命令（`edit_document_feature`、`save_project_file`、`load_project_file`、`set_cad_shape`）及 `FeatureEditResponse` / `CadShapeInput` 迁入 `apps/desktop/src/document_commands.rs`（143 行）；`main.rs` 降至 125 行，仅保留模块注册、`ViewportState`、启动恢复与 `invoke_handler` 路由（命令顺序、参数、返回值与错误文案不变）；`cargo check --workspace`、`cargo build --release -p desktop` 通过，`cargo run -p harness-eval --release -- --baseline benchmarks/baseline.json` 输出 `passed=53/53` 且 `baseline: match`。
- 意图解析拆分：`crates/harness-agent/src/intent.rs`（579 行）将 `Token`、`lex`、`is_word_alpha` / `is_unit_alpha`、`word_at`、`strip_transform_tokens`、`strip_quotes`、`parse_vec3_after` 迁入 `intent/lexer.rs`（140 行），将 `build_intro` 迁入 `intent/intro.rs`（74 行），`intent.rs` 降至 374 行并重导出 `Token`、`word_at`、`strip_quotes`、`parse_vec3_after` 以保持 `intent_edit.rs` 导入不变；`cargo check --workspace`、`cargo build --release -p desktop` 通过，`cargo run -p harness-eval --release -- --baseline benchmarks/baseline.json` 输出 `passed=53/53` 且 `baseline: match`。

- 会话数据库索引与在线备份扩展（schema v2）：`session_db` 新增子模块 `index.rs`（检查点元数据关联索引 `checkpoint_index` 与 FTS5 trigram 全文索引 `sessions_fts`，含短语转义、bm25 排序、短查询 LIKE 回退、命中片段与索引重建）与 `backup.rs`（`VACUUM INTO` 在线快照 + `PRAGMA integrity_check` 与计数校验、目标存在拒绝覆盖）；`migrate::ensure_migrated` 支持 v1 数据库事务升级重建索引；`session_store` 在归档列表返回 `checkpoint_count` 并在删除/清空时清理全文索引；桌面新增 `search_session_history` 与 `backup_session_database` 命令，历史弹窗新增防抖搜索框、活动/归档徽章、命中片段与“备份数据库”按钮（中英文 i18n 同步）；`harness-eval` 新增 `session_search_index_backup` 场景并更新 54 场景基线。`cargo check --workspace`、`npm --prefix web run build`、`cargo build --release -p desktop` 通过；`harness-eval` 54/54 通过、`baseline: match`、漂移报告零差异；桌面 Release WebView2 CDP 实测 v1→v2 数据库自动升级、搜索命中与空结果提示、在线备份文件完整性与界面提示正常。
- 会话备份生命周期闭环（`crates/harness-agent` 启用 `rusqlite` `backup` 特性）：`session_db::backup` 扩展 `list_backups`（扫描导出目录并逐个校验完整性/必需表/schema 版本与计数，损坏文件标记 `valid = false` 与错误原因）、`preview_backup_active_workspace`（恢复前只读校验活动快照、消息与工作区）、`restore_backup`（先 `VACUUM INTO` 写 `session-pre-restore-<stamp>.db` 安全备份，再用 `rusqlite::backup::Backup` 在线写入活动数据库，补齐 schema 并调用 `migrate::ensure_migrated` 支持旧版备份升级，复核完整性后返回统计；失败时回滚安全备份）、`rollback_to_safety` 与 `delete_backup`（严格备份文件名校验，拒绝路径穿越、非备份前缀、缺失与损坏文件）；桌面 `restore_session_backup` 在替换前预览并验证工作区与活动模型构建，替换后重新加载会话/消息、提交或重放工作区、清空检查点缓存、同步视口并发布事件，应用失败时回滚数据库与工作区/视口；`DocumentState::reload_workspace` 支持从恢复后的数据库或最新合法检查点重建工作区；历史弹窗底部新增“数据库备份”列表（有效性徽章、会话/归档/检查点/字节数与更新时间、恢复与删除均走 `InlineConfirmBar` 确认），`useSessionHistory` 管理备份列表与操作；`harness-eval` 新增 `session_backup_restore_lifecycle` 场景并更新 58 场景基线。验证：`cargo check --workspace`、`npm --prefix web run build`、`cargo build --release -p desktop` 通过；`harness-eval` 58/58 通过、`baseline: match`、漂移报告零差异（`matches: true`）；桌面 Release WebView2 CDP 实测：损坏文件 `session-backup-badtest.db` 列表显示“无效”徽章与完整性错误且恢复按钮禁用；点击“备份数据库”生成 `session-backup-20261222-050157.db`（593920 字节）并刷新列表与提示；恢复确认栏提示将写入安全备份，确认后生成 `session-pre-restore-20261222-050157.db` 并提示恢复统计，会话标题“创建一把精细的榔头”、标签 `Restored CP-21`、验证体积 `377354.032` 保持一致；依次删除新建备份、安全备份与损坏测试文件后列表仅保留原 `session-backup-20261222-044006.db`；重启应用恢复标题、标签与 `dogs: BOPAlgo_BOP BoolOp::Cut` 模型，`PRAGMA integrity_check = ok`、`schema_version = 2`、活动会话 1 条、检查点索引 1 条且 FTS 1 条。
- 外部 MCP stdio 客户端传输闭环：`harness-plugin` 新增 `mcp.rs` 与 `mcp/server.rs`（`serve_stdio_echo`），`PluginRegistry` 增加 `mcp_clients`、`register_mcp_server`、`shutdown_mcp_servers` 与 `mcp` handler 路由；`load_file`/`load_dir` 按 `format` 识别 MCP server 配置；桌面与评测入口支持 `--mcp-echo-server` 参考服务器；`harness-eval` 新增 `mcp_scenarios.rs` 的 3 个场景（工具调用与清理、审批拒绝不执行、`isError` 参数错误恢复）并更新 58 场景基线。验证：`cargo check --workspace`、`cargo build --release --workspace -j 4` 通过；`cargo run --release -p harness-eval -j 4 -- --report target/eval-report.json --baseline benchmarks/baseline.json` 输出 `passed=58/58`、`verification_rate=0.879`、`recovery_rate=1.000`、`avg_tool_calls=2.379`、`total_tool_calls=138`、`total_tool_failures=21` 且 `baseline: match`；`target/release/3dexplorer.exe --mcp-echo-server` 经 stdin 管道实测返回 `initialize`、`tools/list` 与 `tools/call`（`mcp echo: hi`）JSON-RPC 响应。
