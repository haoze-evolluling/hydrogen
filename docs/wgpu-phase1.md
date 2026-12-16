# wgpu 迁移 · Phase 1 GPU 基础设施记录

日期：2026-12-17。设备与 Phase 0 基线相同：MuMu 模拟器，Android 12（API 32），x86_64，
Adreno (TM) 640 / OpenGL ES 3.2 V132，wgpu 31.0.1（`Backends::GL`）。

本阶段新增了 `android/native/src/android/render/gpu/` 下的 wgpu 基础设施，并用离屏测试
在真机上验证；生产 Scene 仍走旧 GLES 路径，按计划在 Phase 2 的 Task 10/12 接入这些
基础设施，因此本阶段不改动现有画面。

## Task 4：GpuContext

- `gpu/context.rs`：`GpuContext` 持有 Instance / Adapter / Device / Queue / Surface /
  SurfaceConfiguration / 当前像素尺寸 / adapter limits。
  - `GpuContext::from_surface(env, surface, w, h)`：ANativeWindow → `SurfaceTargetUnsafe::RawHandle`
    （复用 Task 3 的 `surface.rs` `NativeWindow`），`Backends::GL`，`request_adapter` →
    `request_device(required_limits = adapter.limits())` → `surface.configure`。
  - `GpuContext::offscreen(w, h)`：无 Surface 的离屏上下文，走同一套 adapter limits 路径。
  - Surface 格式选择 `choose_surface_format`：取第一个非 sRGB 的格式（实测 `Rgba8Unorm`）；
    `PresentMode::Fifo`；`RENDER_ATTACHMENT`。
  - `acquire_frame()` 把 wgpu 31 的 `CurrentSurfaceTexture::{Outdated,Lost,Timeout,Occluded,Validation}`
    映射为带 kind 的 `GpuError`（`is_retryable()` / `needs_surface_recreate()`），不崩溃；
    `Outdated` 会先 `reconfigure()`。
  - `resize(w,h)` 更新 `SurfaceConfiguration` 并重新 configure；上限用
    `limits().max_texture_dimension_2d`（实测 32768，而不是 `downlevel_defaults()` 的 2048）。
  - `with_error_scope(operation, work)` 与 `begin_error_scope()` / `check(operation) -> bool`
    是 wgpu 错误作用域版 `shader::check`：捕获 Validation 错误并以 `HydrogenRender` 标签
    带操作名输出；`gpu/shader.rs` 的错误带 shader/pipeline label。
  - `set_device_lost_callback` 记录 device lost 原因并写 `HydrogenRender`，
    `is_device_lost()` / `device_lost_message()` 供上层走 `renderFailed()`。
  - 所有失败都返回 `GpuError`（`gpu/error.rs`，带 kind、operation、message），不跨 FFI panic。
- `GpuContextTest`：`nativeContextSelfTest`（离屏 50 次创建/销毁、0 尺寸、limits）与
  `nativeContextLifecycle`（Surface 上 `from_surface`→resize→`acquire_frame`→50 次重建）都
  `RESULT=OK`。实测日志：`adapter name="Adreno (TM) 640" ... backend=Gl`，
  `max_texture_dimension_2d=32768 ... min_uniform_buffer_offset_alignment=256`，
  `format=Rgba8Unorm`。

## Task 5：TextureStore

- `gpu/texture.rs`：`TextureStore` 用 `u32` 不透明句柄持有 `wgpu::Texture` + `TextureView` +
  共享 sampler 的 `BindGroup`。`create_rgba(size, stride, pixels)`、`create_target(size)`、
  `create_mask(size)`（均 `Rgba8Unorm`，非 sRGB）、`read_pixels`、`delete(&[u32])`、
  `memory_bytes()` / `len()`。
- 上传按 `COPY_BYTES_PER_ROW_ALIGNMENT`（256 B）逐行补 padding，支持 3×2 stride 16 等
  宽度非 4 倍数的输入。`read_pixels` 返回 top-down、无 padding 的 RGBA8（与 GL 的
  `glReadPixels` bottom-up 约定相反，已用 3×2 实测）。
- sampler：`FilterMode::Linear` × 3 + `AddressMode::ClampToEdge` + `MipmapFilterMode::Nearest`
  （所有纹理单 mip，WGSL 用 `textureSampleLevel(..., 0.0)`）。
- `max_texture_dimension_2d` 来自 `GpuContext::limits()`；超限 `create_rgba` 返回 `InvalidSize`
  且内存计数不变。`create_target` 可做 color attachment，后续 pass 可采样（GpuTextureTest
  内的 clear→blit 例子验证）；`delete` 后 `contains=false`、`read_pixels` 返回 Err、内存
  精确回退到 0（`memoryFinal=0`）。
- `GpuTextureTest::textureStoreRoundTripTargetAndMemory` 通过。

## Task 6：WGSL 装配与 uniform 约定

- `src/wgsl.rs`（host 可编译的纯函数）：`wgsl_consts(floats, colors)` 把旧
  `style_defines` 的 `#define` 改为 `const NAME: f32 = ...;` /
  `const NAME: vec3<f32> = vec3<f32>(r, g, b);`；`with_consts` 拼到 WGSL 前。
  数值与旧 `style_defines` 的 `{value:?}` / 字节÷255 逐项一致。主机单测：
  - `float_consts_match_old_style_defines_values`
  - `color_consts_match_old_style_defines_values`
  - `generated_consts_are_valid_wgsl`（`wgpu::naga::front::wgsl::parse_str`）
- `gpu/shader.rs`：`create_module(device, label, source)` 经 Validation error scope 捕获错误，
  失败写 `HydrogenRender` 并返回 None（不 panic）；`create_themed_module` 注入主题常量。
  GpuShaderTest：合法 WGSL 创建成功、故意写错 WGSL 返回 None（日志有
  `shader selftest broken shader: Validation Error`，带 label）。
- `gpu/uniform.rs`：`#[repr(C, align(16))]` + bytemuck 的 `BatchUniform`（64 B，offset
  断言：viewport 0 / shift_y 8 / opacity 12 / crop 16 / clip_rect 32 / clip_radius 48）；
  `UniformArena` 是单 buffer 的动态 uniform 区，每 slot 256 字节对齐（`UNIFORM_ALIGNMENT`），
  `push` 返回 dynamic offset，`flush` 只做一次 `queue.write_buffer`。
- `gpu/pipeline.rs`：统一约定 group 0 = dynamic uniform（`uniform_bind_group_layout`，
  `has_dynamic_offset: true`），group 1 = `TextureStore` 的 texture+sampler bind group；
  `BatchPipeline::create` 建 `RenderPipeline`（`BatchVertex{pos,uv,color}` 32 B，blend
  One / OneMinusSrcAlpha，无 depth）。

## Task 7：2D 批次管线（batch）迁移

- `shaders/batch.wgsl`：`batch.vert` + `batch.frag` 的 WGSL 版本（BatchUniform 同
  `BatchUniform` 的 64 字节布局，`textureSampleLevel(..., 0.0)`，圆角 clip 仍在片元
  shader）。
- `gpu/frame.rs`：`Frame` 命令列表（`Clear` / `Batch`）；`submit` 一帧只开一个
  `CommandEncoder`、一次 `queue.submit`；连续 draw 在同一 render pass，后续用
  `LoadOp::Load` 串联；per-run 的 uniform 走 256B 对齐 arena，纹理绑定用
  `TextureStore` 的 bind group。`BatchDraw` 的顶点是 CPU 暂存，同帧多次 upload 会按
  命令顺序拼接到同一个 vertex buffer（不互相覆盖）；空 batch 不 push 命令。
- `gpu/batch.rs`：`record_batch` 把现有 `batch::Batch` 的 CPU 快照（顶点+按纹理分组的
  run）转成 `Frame` 命令，CPU 顶点/颜色/渐变/圆角/变换代码原样留在 `batch.rs`。
- `BatchParityTest` 的合成帧覆盖：垂直三段渐变、水平渐变、圆角 shape、band、圆角
  clip、纹理 uv crop、texA/texB/texA 多纹理 run 切换、opacity、shiftY；
  240×160 RGBA8 与同线程 EGL14 pbuffer 上的 GLES 3.0 参考对比：
  `meanAbsDiff=0.0000`（阈值 ≤1/255）、`maxChannelDiff=0`（阈值 ≤3/255）、
  differingChannels=0。`phase1-batch-parity.txt` 与两份原始 RGBA 保存在
  `.work/wgpu-phase1/`（不提交）。
- 说明：本阶段不删除 `batch.vert/batch.frag` 与旧 GLES 调用（旧 Scene 还要用），
  生产路径的显式 Frame 重排与旧 GLSL 删除按 Task 10/15 执行；本阶段新增的 wgpu
  batch 管线在 `gpu/pipeline.rs` / `gpu/frame.rs` / `gpu/batch.rs` 中完成并通过
  离屏 parity 验收。

## 运行记录

- `cd android/native; cargo test`：13 个 host 单测全部通过（原有 10 个 + 新增 3 个 WGSL 单测）。
- `cd android/native; cargo clippy --all-targets`：无告警。
- `cd android; .\gradlew.bat connectedDebugAndroidTest -Pandroid.testInstrumentationRunnerArguments.class=...GpuContextTest`：
  2 tests passed。
- 同命令 `GpuTextureTest`、`GpuShaderTest`、`BatchParityTest`：各 1 test passed；
  四类合并 5 tests passed。
- `cd android; .\gradlew.bat assembleDebug -PabiFilters=x86_64`：BUILD SUCCESSFUL。
- 日志扫描：除 GpuShaderTest 故意错误 WGSL 的 `Validation Error` 外，无 wgpu validation
  error，无未处理 panic。
