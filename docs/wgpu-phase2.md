# wgpu 迁移 · Phase 2 画面子系统记录

日期：2026-12-17。设备与 Phase 0 基线相同：MuMu 模拟器，Android 12（API 32），x86_64，
Adreno (TM) 640 / OpenGL ES 3.2 V132，wgpu 31.0.1（`Backends::GL`）。

Phase 2 把 Scene 的全部绘制迁到 wgpu：磁贴离屏烘焙、玻璃 crop/blur/surface、页面裁剪与显式
跨 pass 顺序、文字/位图上传，以及 SurfaceView + 专用渲染线程宿主。旧的 GLSL 文件与 `gl.rs`
仍留在仓库中（Task 15 删除），但生产渲染路径已不再调用它们。

## Task 8：磁贴烘焙管线（tile）

- 新增 `shaders/tile.wgsl` 与 `shaders/fullscreen.wgsl`：GLSL `tile.frag` + 全屏三角形
  `panel.vert` 的 WGSL 版本；主题常量仍由 `wgsl_consts` 注入。
- `gpu/uniform.rs` 新增 `TileUniform`（64 B：size/motion/density/kind/hasBack/hasFore/foreAt）。
  `TilePipeline::create(ctx, texture_layout)`：group 0 为 dynamic uniform，group 1/2 为 back/fore
  纹理 bind group；无顶点缓冲，顶点由 fullscreen 三角生成。
- `TilePainter::bake_face` 不再走 FBO：以 `TextureStore::create_target` 的纹理为 color
  attachment，`Frame::push_tile_bake` 记录一个 Load Clear、视口 0..ww×hh 的 render pass，
  uniform 与 back/fore 绑定；`bake_shadow` 的 CPU 高斯积分保留，上传改为
  `Rgba8Unorm` (0,0,0,alpha)（`gpu::texture_rgba`）。
- 缓存字段 `baked_size/baked_lift/baked_lean` 与 `Tile::release/forget_context` 保持原逻辑：
  lift/lean 变化时重烘焙，静止时不重复。
- `tile.rs` 无 `gl::`/FBO 引用。`TileBakeTest` 通过（复用 480×270 参考帧，见下）。

## Task 9：玻璃模糊与透镜管线（glass）

- 新增 `shaders/glass-crop.wgsl`、`glass-blur.wgsl`、`glass-surface.wgsl`、
  `glass-surface-lens.wgsl`。`LIQUID_LENS` 两套变体分别建 module/pipeline，按 sdk 选择。
- `gpu/pipeline.rs::GlassPipelines::create(ctx, texture_layout, sdk)`：crop 常驻；blur 仅
  sdk≥31；lens 仅 sdk≥33。sdk 档位规则与原实现一致：<31 approximate、31–32 normal、
  ≥33 advanced 才折射。
- `glass.rs` 重写：`RenderTarget` 为 wgpu 纹理目标（懒创建、尺寸变即重建、`release`），
  `crop` 生成 `GlassCropUniform` 并 push `GlassCrop`（采样 wallpaper + previousWallpaper、
  覆盖率/饱和度/对比度），非 approximate 时横纵两次 `GlassBlur`，`surface` 生成
  `GlassSurfaceUniform` 并 push `GlassSurface`（tin/sheen/light/shade/透镜）。
  `BlurKernel` CPU 权重、reduction/sigma/尺寸上限、`last == p` 与 `invalidate` 保留。
- WGSL 的 uniform 数组按 16 字节 stride：`GlassBlurUniform.taps` 用 `array<vec4<f32>,6>`
  （x=offset, y=weight）。这是 wgpu 校验发现的唯一布局问题（原始 `array<vec2>` 的 stride 不等）。
- 所有 pass 同属一帧的同一个 CommandEncoder，`Glass` 的 slice/temp/output 三个 target 跨帧复用。
- `GlassTierParityTest` 通过：同一 42 帧序列在 sdk 24/32/33 的结果分别等于各自档位的基线
  （24 全近似、32 advanced→normal、33 三档独立），逐字节相等。

## Task 10：页面裁剪与跨 pass 绘制顺序

- `scene/pages.rs::grid_scissor` 改为返回 `Option<[u32;4]>`：GL 的
  `(0, H-bottom, w, bottom-top)` 换算为 wgpu 的 top-left `(0, top, w, bottom-top)`；
  `draw_grid` 用 `gpu::record_batch_scissored_current` 给该 BatchDraw 附带
  `BatchDraw.scissor`，在 `Frame::submit` 的对应 render pass 里 `set_scissor_rect`。
  空裁剪直接不提交。
- `gpu/frame.rs`：`FrameCommand = Clear | Batch | TileBake | GlassCrop | GlassBlur | GlassSurface`。
  `Scene::frame` 先 `gpu::begin_frame` + 清透明，逐层按原顺序调用 `push_*`；`Frame::submit`
  用一个 encoder 顺序编码：连续 Batch 合成一个 pass（LoadOp::Load 保留之前内容），其它
  命令各自 pass；非 Batch 命令用各自 uniform arena，一条 `queue.submit`，最后 present。
- `scene.rs` 的 `frame()` 改为 `gpu::begin_frame → frame_record → gpu::submit_frame`；
  失败 discard。`pages.rs` 无 `gl::`。`LibraryScrollTest` 通过。
- 42 帧参考（含 05/13 过渡、07/09 滚动、14 滚动末端）逐字节等于 GLES 基线。

## Task 11：文字缓存、位图上传与快照接口

- `gpu::texture_rgba(size,stride,pixels) -> u32`、`gpu::upload_bitmap(env,&Bitmap) -> u32`、
  `gpu::delete_textures(&[u32])`、`gpu::white_texture()` 统一走 `TextureStore`（u32 句柄）。
- `text.rs`：TextCache 的 clear/trim/delete 改 `gpu::delete_textures`；128 项/24MB 淘汰逻辑与
  文本 rasterizer 不变（stride padding 由 TextureStore 的 256B 行对齐处理）。
  `grid.rs`/`artwork.rs` 的 cover、fore/back、`render.rs` 的 wallpaper 全部改
  `gpu::upload_bitmap`/`gpu::texture_rgba`。生产路径无 `shader::*` 调用
  （只剩 `gpu/selftest.rs` 的旧 GLES 参考代码与将删除的 `shader.rs`）。
- 画面：42 帧中 10–14 覆盖 changedText/RTL，全部逐字节一致。
- `NativeBridge` 新增 `createOffscreen/readPixels` 等离屏测试入口（Task 14 前临时测试支架）。

## Task 12：SurfaceView + 专用渲染线程

- 新增 `render/RenderThread.kt`：带 `Looper` 的专用线程；`post/postDelayed/quit/isAlive`，
  start 前队列暂存，quit 用 `quitSafely` + join。
- `LauncherView.kt` 改为 `SurfaceView implements SurfaceHolder.Callback`：
  - `surfaceCreated → startRenderThread → renderer.attach(surface,w,h) →
    NativeBridge.surfaceCreatedSurface(surface,w,h,sdk)`；`surfaceChanged → resize`；
    `surfaceDestroyed → stopRenderThread + renderer.detach() + NativeBridge.surfaceDestroyed()`。
  - `queueEvent` 在 renderer ready 前排队到 pendingEvents，**attach 成功后才 flush**（否则早期
    snapshot 上传会在 runtime 安装前执行并触发 renderFailed）。
  - `requestRender` 用 `AtomicBoolean frameScheduled` 合并；连续模式每帧
    `scheduleFrame(16)`；`renderMode` 保留 0/1 常量并在 static clock 时 WHEN_DIRTY→唤醒
    CONTINUOUSLY。
  - 原有 snapshot/settings/blurMode/wallpaper/ambientSettings/defaultHint/firstFrame/onFirstFrame/
    onAction/onOption/route/showOptions/resumeInput/reloadWallpaper/resetHome/back 全保留。
- `MainActivity` 删除 `ActivityManager.deviceConfigurationInfo.reqGlEsVersion < 0x30000` 的
  GLES 3.0 前置检查（wgpu 初始化失败走既有 `renderFailed()`）。主代码 import 无
  `android.opengl`/`javax.microedition.khronos`/`GLSurfaceView`。
- `AmbientClockTest`、`LauncherNavigationTest`（4/4）、`LibraryScrollTest` 在 SurfaceView
  宿主通过；`SurfaceLifecycleTest` 做 CREATED↔RESUMED 20 次 pass（无崩溃、每轮 queueEvent 有响应）。

## Task 13：Scene 初始化、上下文重建与能力检测

- `Scene::init` 不再读 GL_VERSION/MAJOR_VERSION：只做 size 校验 → `reset_context` → `wallpaper`。
  新增 `Scene::reset_context(width,height)`：batch 全置 default、transition/deferred 清空、
  library_grid/picker_grid context_lost、tiles.clear、layout default、previous=-1、dirty、
  wallpaper=0、wallpaper_transition=None、options.cover=0、image=size、glass/tile painter
  全部 `new()`；输入状态保留。`surfaceCreatedSurface` 在 `gpu::install_surface` 成功后调用
  `scene.reset_context(w,h)` + `TextCache::default()`；`surfaceChanged → gpu::resize`
  （adapter limits：max_texture_dimension_2d=32768）。
- 上下文重建：`NativeRendererTest.recreatingContextsRendersWithSupportedGlassTiers` 通过；
  `SurfaceLifecycleTest` 20 轮重建后首帧、tile/text/glass 全量恢复，无旧句柄残留。
- MainActivity GLES 检查删除；无 adapter 时 `gpu::install_surface` 返回 false →
  `SurfaceRenderer.attach → fail() → onFailure → MainActivity.renderFailed()`。

## 验证结果

| 测试 | 结果 |
| --- | ---: |
| `WgpuPhaseTwoParityTest.referenceFramesMatchWithinThreshold`（3 档 ×14 帧） | 42/42，meanAbsDiff=0.0，maxChannelDiff=0，differing=0 |
| `WgpuPhaseTwoParityTest.hiResFramesMatchReference`（1280×720 3 帧） | 3/3，meanAbsDiff=0，maxChannelDiff=0 |
| `GlassTierParityTest`（sdk 24/32/33） | 通过，三档判定与基线一致 |
| `TileBakeTest` | 通过（复用参考帧） |
| `SurfaceLifecycleTest` | 20 轮 CREATED↔RESUMED 通过 |
| `AmbientClockTest` | 通过（WHEN_DIRTY→CONTINUOUSLY） |
| `LauncherNavigationTest` | 4/4 通过 |
| `LibraryScrollTest` | 通过 |
| `BatchParityTest`（改为 frozen GLES asset） | 通过，mean=0 max=0 |
| `GpuContextTest`（2）/`GpuTextureTest`（1） | 通过 |
| `NativeRendererTest`（改为 wgpu 离屏 harness） | 7/8；`nativePagesWalkScrollClampFocusAndPreserveTheEditingSlot` 在 HEAD 同样失败（既有测试断言过期，非本迁移回归） |

- `cd android/native; cargo test --locked`：13 host unit + 1 integration 全通过。
- `cd android/native; cargo clippy --all-targets --locked`：无告警。
- `cd android/native; cargo ndk --platform 24 -t x86_64 clippy --all-targets --locked`：通过；
  只剩 Phase 1 已有的 `field_reassign_with_default` ×2 与 gles 生成绑定 `upper_case_acronyms` ×4。
- `cd android; .\gradlew.bat assembleDebug -PabiFilters=x86_64`：BUILD SUCCESSFUL。
- `cd android; .\gradlew.bat assembleDebug -PabiFilters=all`：见 `.work/phase2-assemble-all.log`（BUILD SUCCESSFUL）。
- 合并运行 11 个测试类共 16 tests passed（`WgpuPhaseTwoParityTest`×2 / `GlassTierParityTest` /
  `TileBakeTest` / `SurfaceLifecycleTest` / `AmbientClockTest` / `LauncherNavigationTest`×4 /
  `LibraryScrollTest` / `NativeEditorTest` / `BatchParityTest` / `GpuContextTest`×2 /
  `GpuTextureTest`）；另 `NativeRendererTest` 8 个用例 7 过 1 既有失败（见下）。
- 日志扫描：`WgpuPhaseTwoParityTest` 的 42 帧 + hi-res 无任何 `Validation Error`；全流程无 panic。

### 已知遗留（属 Phase 3 范围）

- `RenderBaselineTest` 的旧 EGL14 pbuffer 采集脚本与 `SurfaceProbeTest` 尚未按 Task 14 重写；
  Phase 2 的验收入口是新 `WgpuPhaseTwoParityTest` / `GlassTierParityTest` / `TileBakeTest`。
- `NativeRendererTest` 的 `nativePagesWalkScrollClampFocusAndPreserveTheEditingSlot` 在未修改
  HEAD 同样在 `cellTop(0)` 断言失败（已用临时 HEAD worktree 复现），与 Phase 2 无关；其余 7 个
  用例均在 wgpu 离屏 harness 上通过（含 recreatingContextsRendersWithSupportedGlassTiers）。
- `shader.rs`/`gpu/selftest.rs` 的旧 GLES 参考代码继续保留到 Task 15 删除。
- 性能未在本 Phase 测量（Task 17）。

> 2026-12-17 图标库迁移（Lucide）后，Dock 磁贴与快捷设置面板图标按预期变化。
> `wgpu-baseline-manifest.txt` 中 30 张包含 Dock 或快捷设置的帧哈希已重新生成，
> Options/Picker 等 15 张不含图标的帧保持原值；上表 Phase 2 的 GLES 逐字节对账结果
> 保留为迁移当时的验收记录。

> 2026-12-17 焦点框按设计单位缩放、去掉外侧暗色描边并收紧聚焦阴影后，焦点框画面按预期变化。
> `wgpu-baseline-manifest.txt` 中 37 张包含焦点框的帧哈希已重新生成，其余 8 张保持原值；
> 上表 Phase 2 的 GLES 逐字节对账结果保留为迁移当时的验收记录。
