# Implementation Plan: Hydrogen GLES 3.0 → wgpu 渲染迁移

来源：用户请求「将 GLES 3.0 迁移到 WGPU」。现状依据：`README.md`、`docs/ui-design.md`、`android/native/src/android/render/**`、`android/app/src/main/java/com/hydrogen/launcher/render/LauncherView.kt`。

## Overview

把 Hydrogen 的整个渲染栈从 GLES 3.0 迁到 wgpu 31.0.1：Rust 渲染器（10 个 CPU 批次、玻璃与磁贴两类离屏烘焙、5 组玻璃实例、7 个 GLSL 着色器）改写成 wgpu 的 Device/Queue、RenderPipeline 与 WGSL；Kotlin 侧用 SurfaceView 与专用渲染线程取代 GLSurfaceView 的 EGL 上下文。对外不改变界面、布局、动画、输入状态机、配置格式或业务逻辑。迁移按「先冻结基线 → 打通最小 wgpu 路径 → 逐管线替换 → 宿主与测试改造 → 删除 GLES → 全量验收」推进，每个阶段都能用参考帧和自动化测试对照。

不在范围：不改主题参数与视觉设计（遵守 `docs/ui-design.md`）、不改输入/焦点状态机、不改应用目录/壁纸/更新逻辑、不引入 winit 等窗口库。

**Definition of Done**：17 个任务的验收标准与全部 Checkpoint 勾满；`cargo test`、`cargo clippy`、四 ABI Debug 与双 ARM Release 构建、全量 `connectedDebugAndroidTest` 通过；参考帧与性能达到用户确认的阈值；生产代码无 GLES/EGL 依赖；文档更新并按 AGENTS.md 用中文 Conventional Commit 提交。

## Architecture Decisions

- **后端与版本**：固定 `wgpu = "=31.0.1"`（2026-12-05 发布，MSRV 1.87，满足本机 Rust 1.100.1），`default-features = false`，只开 `std`、`vulkan`、`gles`、`wgsl`。后端策略已确认（MuMu-only 修订 A）：只在 MuMu Android 12 API 32 x86_64 测试，wgpu 单栈，以 `Backends::GL` 为唯一验收后端，Vulkan 路径不列入本机验收。业务代码只依赖 wgpu，不再直接调用 GLES/EGL。
- **线程与宿主**：保留「全部状态只属于一个渲染线程」的模型和 `thread_local! RENDER`。`LauncherView` 从 `GLSurfaceView` 改为 `SurfaceView` + 自建 `RenderThread`（带 Looper 的专用线程，负责事件队列、requestRender/连续渲染两种节奏、尺寸与生命周期）；`SurfaceHolder.Callback` 的 surfaceCreated / surfaceChanged / surfaceDestroyed 驱动 wgpu Surface 的生命周期。Rust 用 `ANativeWindow_fromSurface` 拿到窗口指针，以 `SurfaceTargetUnsafe::RawHandle` + `RawWindowHandle::AndroidNdk(AndroidNdkWindowHandle::new(ptr))`（`raw_display_handle: Some(RawDisplayHandle::Android(AndroidDisplayHandle::new()))`）建 Surface，并保证窗口指针不活过 Java Surface。
- **命令录制**：Scene/Batch/Glass/Tile 的几何计算、绘制顺序和动画完全保留；新增 `render/gpu` 取代 `render/gl`，提供 `GpuContext`（Instance/Adapter/Device/Queue）、`TextureStore`（沿用 `u32` 不透明句柄，内部持 Texture/View/BindGroup）和 `Frame` 命令列表。一帧只开一个 `CommandEncoder`、一次 `queue.submit`、一次 `get_current_texture().present()`；录制阶段不调用任何 GPU API。玻璃、磁贴烘焙等换目标在同一个 encoder 里用多个 render pass 表达，主画布用 `LoadOp::Load` 串联各批次。per-draw 常量走 256 字节对齐的动态 uniform arena，不能每个 draw 新建 buffer/bind group。
- **着色器**：7 个 GLSL 文件逐个改写为 WGSL（batch、tile、glass-crop、glass-blur、glass-surface、fullscreen 顶点）。原 `style_defines` 的 `#define` 改为生成 WGSL `const` 导言，仍从同一组 `theme` 参数取值；`LIQUID_LENS` 的 `#ifdef` 改为两套 ShaderModule/管线变体。uniform 用 `#[repr(C)]` + bytemuck 固定布局。对非一致控制流里的采样用 `textureSampleLevel(..., 0.0)`（所有纹理都无 mipmap）；每个管线创建都要经 wgpu 校验并把带 label 的错误写入日志。
- **格式与坐标**：所有颜色纹理和 Surface 都用非 sRGB 的 `Rgba8Unorm`/`Bgra8Unorm`（保持现在 GL 不做 sRGB 解码的混合语义）；共用 `FilterMode::Linear` + `AddressMode::ClampToEdge` 采样器。`MAX_TEXTURE_SIZE` 改读 `Adapter::limits().max_texture_dimension_2d`；纹理上传处理 `COPY_BYTES_PER_ROW_ALIGNMENT` 的行对齐。混合固定 `One / OneMinusSrcAlpha`，无深度。`glScissor` 改为 `set_scissor_rect` 并做 y 轴翻转（GL 原点左下，wgpu 左上）；把 GL 的 R8 + swizzle 阴影纹理改为 `Rgba8Unorm`（alpha=mask）。
- **淘汰顺序**：逐管线落地并通过参考帧比对后才删除对应 GLSL/GL 代码；全部通过后删除 `gl_generator` build 脚本、`libGLESv3` 链接、`gl.rs` 和 `GLSurfaceView`/EGL import。中间不保留运行时双后端开关（Task 3 的探针除外）。
- **验证策略**：Task 1 先用现有 EGL pbuffer 支架冻结 GLES 参考帧（42 张 480×270）和同机性能基线；每个管线迁移完成就跑与基线比对的离屏测试；最后跑全量 `cargo test`、`connectedDebugAndroidTest`、四 ABI 构建与性能复测。跨后端不可能逐字节一致，判定阈值见「已确认决策」2。

## Task List

完整任务卡（验收标准、验证命令、依赖、文件、规模）见 [todo.md](./todo.md)。

### Phase 0: 基线与可行性

- [x] Task 1: 冻结 GLES 3.0 参考帧与性能基线
- [x] Task 2: 接入 wgpu 31.0.1 依赖并通过四 ABI 构建
- [x] Task 3: 验证 ANativeWindow 上的 wgpu Surface 与设备生命周期

### Checkpoint: 基线与可行性

- [x] 参考帧可复现，SHA-256 清单与性能数字落盘
- [x] `assembleDebug`（4 ABI）与 `assembleRelease`（2 ARM ABI）通过
- [x] MuMu API 32 x86_64 上 wgpu 设备与 Surface 探针通过，后端策略已确认
- [x] 已与用户确认全部待决事项，可进入 Phase 1

### Phase 1: GPU 基础设施

- [x] Task 4: 建立 wgpu 设备上下文与错误/丢失处理
- [x] Task 5: 实现 GPU 纹理存储、上传与读回
- [x] Task 6: 把着色器装配改为 WGSL 与主题常量注入
- [x] Task 7: 迁移 2D 批次渲染管线（batch）

### Checkpoint: GPU 基础设施

- [x] 离屏 wgpu 设备可创建、重建、读回
- [x] batch 管线与 GLES 参考帧在容差内一致
- [x] 无 wgpu validation error 日志

### Phase 2: 画面子系统

- [x] Task 8: 迁移磁贴烘焙管线（tile）
- [x] Task 9: 迁移玻璃模糊与透镜管线（glass）
- [x] Task 10: 迁移页面裁剪与跨 pass 绘制顺序
- [x] Task 11: 迁移文字缓存、位图上传与快照接口
- [x] Task 12: 用 SurfaceView + 专用渲染线程替换 GLSurfaceView
- [x] Task 13: 迁移 Scene 初始化、上下文重建与能力检测

### Checkpoint: 画面子系统

- [x] 六类画面 × 三档模糊的参考帧比对通过
- [x] SurfaceView 宿主上首帧、滚动、面板、RTL、待机时钟可用
- [x] 暂停/恢复 20 次不崩溃，无纹理泄漏

### Phase 3: 测试、清理与验收

- [x] Task 14: 重写 Android 仪器测试的 wgpu 离屏支架
- [x] Task 15: 删除 GLES 3.0 绑定、GLSL 与旧管线代码
- [x] Task 16: 更新文档与迁移验收记录
- [ ] Task 17: 全量回归与性能验收

### Checkpoint: Complete

- [ ] 所有任务验收标准满足，全量测试通过，构建与签名/对齐检查通过
- [x] 生产代码中无 GLES/EGL/GLSurfaceView 引用，`gl_generator` 已移除
- [ ] 性能与参考帧结果达到确认后的阈值
- [ ] 待用户复核后按仓库约定提交（中文 Conventional Commit）

## Risks and Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| MuMu 上 wgpu 后端适配失败或驱动有缺陷 | High | Task 3 已实测 MuMu 上 Vulkan 无适配器、wgpu GLES 后端成功；已确认以 `Backends::GL` 为唯一验收后端，适配失败走既有 `renderFailed()` 路径，不默默改走旧 GLES |
| GLES 与 wgpu 的坐标、sRGB、混合、纹素舍入差异 | High | Task 1 冻结 42 帧基线 + 探针点；先定全非 sRGB 与坐标约定；每个管线先过离屏像素比对再接线（阈值见「已确认决策」2） |
| per-draw bind group/uniform 分配导致每帧 CPU 退化 | High | 一帧一个 CommandEncoder/一次 submit；动态 uniform arena；缓存 pipeline 与 bind group；Task 17 以 Task 1 基线为门槛 |
| WGSL 校验与一致性规则（textureSample 须一致控制流、fwidth 等） | Medium | 改用 `textureSampleLevel(..., 0.0)`；每管线一任务、创建立即校验并带 label 报错；naga 失败即停 |
| wgpu 首次管线编译拉长冷启动（现初始化中位 11.45 ms） | Medium | 合并共享 pipeline layout；只建实际用到的管线变体；Task 17 量初始化中位数与首帧时间 |
| ANativeWindow 悬空 / Surface 回调竞态 | High | 只在 `SurfaceHolder` 回调序列内建/毁 Surface；surfaceDestroyed 先停渲染线程并 drop Surface；20 次暂停恢复回归 |
| APK 体积（接入前签名 Release 实测 3,271,198 B）与依赖膨胀 | Medium | `default-features=false` 只留 vulkan/gles/wgsl/std；LTO 与 strip 已开；记录体积差，超阈值需说明 |
| 迁移期测试一直依赖 EGL，无法提前验证新路径 | Medium | Task 1 先建 GLES 基线；Task 14 重写为 wgpu 离屏支架；中间每个任务都留单测入口 |
| 误改视觉/动画参数造成走样 | Medium | 不动 `theme/*` 与 `docs/ui-design.md` 的参数；参考帧逐像素比对作为硬门槛 |
| 文件超过 1000 行 | Low | 新 `gpu/` 按 context/texture/shader/frame/target 拆文件，单文件保持 < 1000 行（现最大 scene.rs 815） |

## 已确认决策（2026-12-16）

1. **后端策略**：采用 MuMu-only 修订 A——后续只在 MuMu Android 12 API 32 x86_64 测试；wgpu 单栈，以 `Backends::GL` 为唯一验收后端，Vulkan 路径不列入本机验收。
2. **参考帧的判定阈值**：全帧平均绝对差 ≤1/255、最大通道差 ≤3/255，探针点/结构一致。
3. **性能门槛**：不劣于 Task 1 同机基线——surfaceCreated 初始化中位数 ≤1.05× 基线，滚动/面板每帧渲染线程 CPU 与 P95 不高于基线 +5%，超 16.67 ms 回调占比不增加超过 1 个百分点。
4. **旧 GLES 代码的删除时机**：全部验收通过后在同一变更中删除。
