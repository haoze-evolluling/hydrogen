# GLES 3.0 → wgpu 任务清单

实施计划与架构决策见 [plan.md](./plan.md)。每个任务完成即勾选本清单，并在 Checkpoint 处停下来复核。

## Phase 0: 基线与可行性

## Task 1: 冻结 GLES 3.0 参考帧与性能基线

**Description:** 不改任何生产代码。把 `NativeRendererTest` 里现有的 EGL14 pbuffer 支架扩成可重复的抓帧程序：固定壁纸、时钟文本、视口与 density，复刻历史口径的三档模糊各 14 帧，共 42 张 480×270 RGBA 帧，覆盖首页（默认/焦点/按下）、应用库滚动、设置面板、选项面板、选择器、RTL；另抓 1280×720 的首页、玻璃面板、应用库各 1 张。提交 SHA-256 清单与采集参数到 `docs/wgpu-baseline.md`，完整帧放 `.work/wgpu-baseline/`（不提交）。同时记录同机性能基线：surfaceCreated 初始化中位数、每帧渲染线程 CPU、绘制回调 P95、超 16.67 ms 占比、提交帧数。

**Acceptance criteria:**
- [x] 两次运行同一输入得到完全相同的 42 张帧 SHA-256 清单；覆盖 sdk=24/32/33 的三档玻璃行为
- [x] 1280×720 的 3 张补充帧已保存，能定位纹理坐标与缩放问题
- [x] `docs/wgpu-baseline.md` 写明采集设备（MuMu Android 12 API 32 x86_64）、场景、参数和全部基线数字

**Verification:**
- [x] Tests pass: `cd android; .\gradlew.bat connectedDebugAndroidTest -Pandroid.testInstrumentationRunnerArguments.class=com.hydrogen.launcher.render.RenderBaselineTest`
- [x] Build succeeds: `cd android/native; cargo test`
- [x] Manual check: 复跑后逐张比对清单哈希与首跑一致

**Dependencies:** None

**Files likely touched:**
- `android/app/src/androidTest/java/com/hydrogen/launcher/render/RenderBaselineTest.kt`（新增）
- `docs/wgpu-baseline.md`（新增）

**Estimated scope:** Medium（2 个文件）

## Task 2: 接入 wgpu 31.0.1 依赖并通过四 ABI 构建

**Description:** 在 `android/native/Cargo.toml` 增加 `wgpu = "=31.0.1"`（`default-features = false`，features 仅 `std`、`vulkan`、`gles`、`wgsl`）及 `bytemuck`（derive 特性）。先不调用，只验证依赖能在 cargo-ndk 的四个 Android 目标上编译链接，并记录 `cargo tree` 中只有一个 wgpu 版本、APK/so 体积差。此时 `gl_generator` 仍保留。

**Acceptance criteria:**
- [x] `Cargo.toml`/`Cargo.lock` 固定 wgpu 31.0.1，无重复版本，未引入任何窗口库
- [x] Debug 的 arm64-v8a、armeabi-v7a、x86、x86_64 与 Release 的两个 ARM ABI 全部编译链接成功
- [x] 记录接入前后的 APK 大小差（接入前实测 3,271,198 B）

**Verification:**
- [x] Tests pass: `cd android/native; cargo test`（主机测试不受影响）
- [x] Build succeeds: `cd android; .\gradlew.bat assembleDebug -PabiFilters=all` 与 `.\gradlew.bat assembleRelease -PabiFilters=arm64-v8a,armeabi-v7a`
- [x] Manual check: `cargo tree -i wgpu` 仅一行；记录体积变化

**Dependencies:** None

**Files likely touched:**
- `android/native/Cargo.toml`
- `android/native/Cargo.lock`

**Estimated scope:** Small（2 个文件）

## Task 3: 验证 ANativeWindow 上的 wgpu Surface 与设备生命周期

**Description:** 做一个最小探针（不接生产渲染）：`SurfaceView`/`SurfaceHolder` 的 Java `Surface` 经 JNI 交给 Rust，用 `ANativeWindow_fromSurface` 得到 `ANativeWindow*`，构 `SurfaceTargetUnsafe::RawHandle { raw_window_handle: RawWindowHandle::AndroidNdk(...), raw_display_handle: Some(RawDisplayHandle::Android(...)) }` 建 `wgpu::Surface`；依次尝试 `Backends::VULKAN`、`Backends::GL`，`request_adapter` + `request_device`，以 `PresentMode::Fifo`、`Limits::downlevel_defaults()` `configure`，清屏到已知颜色并 present。记录 adapter 信息、后端名与失败原因；再验证 surface lost/outdated 与暂停→恢复的 Surface 重建（20 次）。把最终后端策略写进 `docs/wgpu-baseline.md`。注意 `downlevel_defaults()` 的 `max_texture_dimension_2d` 为 2048，Phase 1 的 `GpuContext` 必须按 `adapter.limits()` 申请 device limits。

**Acceptance criteria:**
- [x] MuMu API 32 x86_64 上 logcat 打出选中后端、adapter 与 driver，截图是预期的纯色
- [x] 暂停→恢复 20 次不崩溃、无 surface 泄漏；surfaceCreated 之前不创建 Surface
- [x] Vulkan 与 wgpu GLES 后端在该机的可用性都有记录（MuMu 上 Vulkan 无适配器，wgpu GLES 可用）

**Verification:**
- [x] Tests pass: `cd android; .\gradlew.bat connectedDebugAndroidTest -Pandroid.testInstrumentationRunnerArguments.class=com.hydrogen.launcher.render.SurfaceProbeTest`
- [x] Build succeeds: `cd android; .\gradlew.bat assembleDebug -PabiFilters=x86_64`
- [x] Manual check: `adb logcat -s HydrogenRender` 查看 adapter/backend 行；重复 20 次重建

**Dependencies:** Task 2

**Files likely touched:**
- `android/native/src/android/render/gpu/mod.rs`（新增）
- `android/native/src/android/render/gpu/surface.rs`（新增）
- `android/app/src/androidTest/java/com/hydrogen/launcher/render/SurfaceProbeTest.kt`（新增）

**Estimated scope:** Medium（3 个文件）

### Checkpoint: 基线与可行性

- [x] Task 1-3 的验收标准全部满足
- [x] 参考帧复现、四 ABI 构建通过、Surface 探针通过
- [x] 用户已确认全部待决事项，可进入 Phase 1
- [x] Review with human before proceeding

## Phase 1: GPU 基础设施

## Task 4: 建立 wgpu 设备上下文与错误/丢失处理

**Description:** 在 `render/gpu/` 建立 `GpuContext`：持有 Instance、Adapter、Device、Queue、Surface、SurfaceConfiguration、当前像素尺寸与适配器 limits；从 Surface 创建（复用 Task 3 的实现），选 surface 首选非 sRGB 格式，处理 `SurfaceError::Lost/Outdated/Timeout/OutOfMemory` 与 `DeviceLost`。提供 resize/reconfigure、`limits().max_texture_dimension_2d`、设备错误作用域的 `check(operation) -> bool`（替换 `shader::check` 的日志语义），全部日志用 `HydrogenRender` 标签。失败一律返回 Result 走既有 `renderFailed()`，不抛过 FFI。

**Acceptance criteria:**
- [ ] 能连续新建/销毁 GpuContext 50 次且无 panic/泄漏；宽度或高度为 0 时返回失败
- [ ] resize 后 `SurfaceConfiguration` 生效；收到 Lost/Outdated 时返回可重试状态而不是崩溃
- [ ] 设备与 adapter 信息、limits 写入日志；错误消息带操作名与管线 label

**Verification:**
- [ ] Tests pass: `cd android; .\gradlew.bat connectedDebugAndroidTest -Pandroid.testInstrumentationRunnerArguments.class=com.hydrogen.launcher.render.GpuContextTest`
- [ ] Build succeeds: `cd android/native; cargo clippy --all-targets` 与 `cargo test`
- [ ] Manual check: 旋转/改分辨率后画面不丢，日志无 validation warning

**Dependencies:** Task 3

**Files likely touched:**
- `android/native/src/android/render/gpu/mod.rs`
- `android/native/src/android/render/gpu/context.rs`（新增）
- `android/native/src/android/render/gpu/surface.rs`
- `android/native/src/android/render/gpu/error.rs`（新增）
- `android/native/src/android/render.rs`

**Estimated scope:** Medium（5 个文件）

## Task 5: 实现 GPU 纹理存储、上传与读回

**Description:** 新增 `gpu::TextureStore`：以 `u32` 不透明句柄保存 `wgpu::Texture` + `TextureView` + 共享 sampler 的 BindGroup，提供 `create_rgba(size, stride, pixels)`、`create_target(size)`、`create_mask`、`read_pixels`、`delete(&[u32])` 与内存计数；全部颜色格式 `Rgba8Unorm`（非 sRGB），sampler 为 Linear + ClampToEdge。上传要按 `COPY_BYTES_PER_ROW_ALIGNMENT` 给每行补 padding；宽度不必是 4 的倍数。最大尺寸来自 `Adapter::limits().max_texture_dimension_2d`（替换 `gl::MAX_TEXTURE_SIZE`）。旧 `shader::texture_rgba/upload_bitmap` 先改为转调 `TextureStore`，保持原 u32 调用方不变。

**Acceptance criteria:**
- [ ] 3×2（stride 16）等非 256 对齐宽度的上传→读回与原字节一致
- [ ] create_target 可作 color attachment 并可在后续 pass 被采样；delete 后句柄不可再用且无泄漏
- [ ] 超过 `max_texture_dimension_2d` 的尺寸被拒绝；内存计数随创建/删除准确变化

**Verification:**
- [ ] Tests pass: `cd android; .\gradlew.bat connectedDebugAndroidTest -Pandroid.testInstrumentationRunnerArguments.class=com.hydrogen.launcher.render.GpuTextureTest`
- [ ] Build succeeds: `cd android/native; cargo test` 与 `cargo clippy --all-targets`
- [ ] Manual check: 逐项核对 readback 的行序为自顶向下，与旧 `glReadPixels` 的 y 翻转约定区分

**Dependencies:** Task 4

**Files likely touched:**
- `android/native/src/android/render/gpu/texture.rs`（新增）
- `android/native/src/android/render/gpu/mod.rs`
- `android/native/src/android/render/shader.rs`

**Estimated scope:** Medium（3 个文件）

## Task 6: 把着色器装配改为 WGSL 与主题常量注入

**Description:** 把 `render/shader.rs` 的 GLSL 编译/链接/uniform 查询 API 换成 wgpu 版本：`ShaderModuleDescriptor { label, source: wgpu::ShaderSource::Wgsl }`，错误经 error scope 捕获并带 label 写 `HydrogenRender`；把 `style_defines` 的 `#define` 文本改为 WGSL `const NAME: f32 = ...;` / `const NAME: vec3<f32> = ...;` 的生成器（同一组 theme 参数、同一数值）；定义统一的 pipeline 约定（uniform buffer + sampler + texture 的 bind group layout、`#[repr(C)]` bytemuck uniform、动态偏移 256 字节对齐的 arena）。增加 shader 装配的纯函数主机单测。暂不迁移具体管线。

**Acceptance criteria:**
- [ ] 每个 style 常量生成结果与旧 `style_defines` 的数值逐项相等，输出能被 WGSL 解析
- [ ] 成功用 wgpu 创建一条测试 ShaderModule；故意写错的 WGSL 能带 label 报错并返回 None（不 panic）
- [ ] uniform 结构大小与 WGSL 侧偏移一致（含 16 字节对齐断言）

**Verification:**
- [ ] Tests pass: `cd android/native; cargo test`（新增 theme 常量单测）
- [ ] Build succeeds: `cd android/native; cargo clippy --all-targets`
- [ ] Manual check: 对比生成的 const 文本与原 `style_defines` 的逐项值

**Dependencies:** Task 4

**Files likely touched:**
- `android/native/src/android/render/shader.rs`
- `android/native/src/android/render/gpu/shader.rs`（新增）
- `android/native/src/android/render/gpu/uniform.rs`（新增）

**Estimated scope:** Small（3 个文件）

## Task 7: 迁移 2D 批次渲染管线（batch）

**Description:** 把 `batch.vert` + `batch.frag` 改写为 `batch.wgsl`，并重写 `batch.rs` 的 GPU 部分：原有 CPU 顶点/颜色/渐变/圆角/变换代码原样保留；`Batch::init` 创建 wgpu RenderPipeline（顶点缓冲 Vertex{pos,uv,color}、blend One/OneMinusSrcAlpha、无深度）；`upload()` 把顶点写进可复用显存缓冲；`draw_inner` 为每个 run（按纹理分组）提交 draw。uniform 包含 viewport、crop、shiftY、opacity、clipRect、clipRadius（动态 arena）；每纹理 BindGroup 由 TextureStore 提供。`draw_clipped` 的圆角裁剪仍走片元 shader。删除旧 GLSL。

**Acceptance criteria:**
- [ ] 合成帧（渐变、圆角 shape、band、clip 圆角、纹理 uv crop、多纹理 run 切换）与 GLES 参考逐像素在阈值内一致
- [ ] 混合/透明度结果正确；空 batch 不产生 draw；顶点缓冲在同一帧多次 upload 不互相覆盖
- [ ] 该文件不再出现任何 `gl::` 调用

**Verification:**
- [ ] Tests pass: `cd android; .\gradlew.bat connectedDebugAndroidTest -Pandroid.testInstrumentationRunnerArguments.class=com.hydrogen.launcher.render.BatchParityTest`
- [ ] Build succeeds: `cd android/native; cargo clippy --all-targets`
- [ ] Manual check: 逐项对照基线合成帧的 max/mean 像素差

**Dependencies:** Task 5, Task 6

**Files likely touched:**
- `android/native/src/android/render/batch.rs`
- `android/native/src/android/render/shaders/batch.wgsl`（新增）
- `android/native/src/android/render/gpu/frame.rs`（新增）
- `android/native/src/android/render/gpu/pipeline.rs`（新增）

**Estimated scope:** Medium（4 个文件）

### Checkpoint: GPU 基础设施

- [ ] Task 4-7 验收标准全部满足
- [ ] 离屏 wgpu 设备可创建/重建/读回，batch 管线的合成帧通过阈值比对
- [ ] 运行日志无 wgpu validation error；无未处理 panic
- [ ] Review with human before proceeding

## Phase 2: 画面子系统

## Task 8: 迁移磁贴烘焙管线（tile）

**Description:** 把 `tile.frag` 与 `panel.vert`（全屏三角形）改写为 WGSL；重写 `TilePainter::bake_face`：以 `TextureStore::create_target` 的纹理为 color attachment 开一个 render pass（Load Clear，Viewport 0..ww×hh），绑定 kind/size/motion/density/hasBack/hasFore/foreAt 的 uniform 与 back/fore 纹理，绘制三角形。`bake_shadow` 的 CPU 高斯积分不动，只把 R8+swizzle 上传改为 `Rgba8Unorm`（0,0,0,alpha）并在 batch 中正确相乘。缓存条件（baked_size/baked_lift/baked_lean）与 `Tile::release/forget_context` 保留。

**Acceptance criteria:**
- [ ] Library/Settings/App 三类磁贴的烘焙输出与 GLES 基线在阈值内一致（含 hasBack→hasFore 合成、label 字体图、圆角）
- [ ] 动画中 lift/lean 变化会触发重烘焙，静止后不重复烘焙；阴影（含 offset/lift）正确
- [ ] `tile.rs` 无 `gl::`/FBO/CreateFramebuffer 引用

**Verification:**
- [ ] Tests pass: `cd android; .\gradlew.bat connectedDebugAndroidTest -Pandroid.testInstrumentationRunnerArguments.class=com.hydrogen.launcher.render.TileBakeTest`
- [ ] Build succeeds: `cd android/native; cargo clippy --all-targets`
- [ ] Manual check: 对照参考帧的磁贴区域与焦点态差异

**Dependencies:** Task 7

**Files likely touched:**
- `android/native/src/android/render/tile.rs`
- `android/native/src/android/render/shaders/tile.wgsl`（新增）
- `android/native/src/android/render/shaders/fullscreen.wgsl`（新增，替代 panel.vert）
- `android/native/src/android/render/gpu/target.rs`（新增）

**Estimated scope:** Medium（4 个文件）

## Task 9: 迁移玻璃模糊与透镜管线（glass）

**Description:** 把 `glass-crop.frag`、`glass-blur.frag`、`glass-surface.frag` 改写为 WGSL（含 LIQUID_LENS 的两套变体），重写 `glass.rs` 的 Target（FBO → wgpu 纹理目标）与 `update`/`crop`/`blur_pass`：crop（采样 wallpaper + previousWallpaper、覆盖率/饱和度/对比度）、横纵两次 12-tap 高斯模糊、surface（tint/sheen/light/shade，sdk>=33 的折射透镜）。保留 `BlurKernel` 的 CPU 权重计算、reduction/sigma/尺寸上限、`last == p` 缓存与 `invalidate`；按 sdk 的档位降级规则（<31 只有 approximate；31-32 有 normal；>=33 有 lens）不变。全部 pass 在同一个 CommandEncoder 内顺序编码。

**Acceptance criteria:**
- [ ] 原 `NativeRendererTest.recreatingContextsRendersWithSupportedGlassTiers` 的三档判定完全成立（sdk<31 approximate==normal，sdk≥31 不同，sdk≥33 advanced 不同，approximate 柔化条纹）
- [ ] sdk=24/32/33 × 六类画面的玻璃区域与基线阈值内一致（含折射、previousWallpaper 交叉淡入、焦点光斑）
- [ ] 三次模糊 target 尺寸复用正确、无泄漏；`glass.rs` 无 gl/FBO 调用

**Verification:**
- [ ] Tests pass: `cd android; .\gradlew.bat connectedDebugAndroidTest -Pandroid.testInstrumentationRunnerArguments.class=com.hydrogen.launcher.render.GlassTierParityTest`
- [ ] Build succeeds: `cd android/native; cargo clippy --all-targets`
- [ ] Manual check: 核对三档模糊截图差与 prev 交叉淡入

**Dependencies:** Task 7

**Files likely touched:**
- `android/native/src/android/render/glass.rs`
- `android/native/src/android/render/shaders/glass-crop.wgsl`（新增）
- `android/native/src/android/render/shaders/glass-blur.wgsl`（新增）
- `android/native/src/android/render/shaders/glass-surface.wgsl`（新增）
- `android/native/src/android/render/gpu/target.rs`

**Estimated scope:** Medium（5 个文件）

## Task 10: 迁移页面裁剪与跨 pass 绘制顺序

**Description:** 把 `pages.rs` 的 `gl::Enable(SCISSOR_TEST)/gl::Scissor` 改为 wgpu `RenderPass::set_scissor_rect`（注意 GL 左下原点 → wgpu 左上，换算 `y = viewport.height - bottom`）。把目前隐式 GL 状态机的绘制顺序改成 `gpu::Frame` 的显式命令序列：background → chrome → dock_contents → page_chrome/grid（裁剪）→ overlay/settings → picker → ambient → 过渡层；确保 `draw_clipped`、`draw_grid`、`draw_card_transition`、`draw_dock_transition` 与同帧 glass 输出的采样关系在同一个 encoder 中按原顺序执行，`LoadOp::Load` 不丢之前画面。删除对应 gl 引用。

**Acceptance criteria:**
- [ ] 应用库上下滚动的裁剪边界像素与 GLES 一致，无越界绘制
- [ ] overlay 快速设置/选项/选择器的 z-order 与过渡（dock/card/page slide）帧在阈值内一致
- [ ] `pages.rs` 无 gl:: 调用，所有 pass 的 load/store 操作符合预期

**Verification:**
- [ ] Tests pass: `cd android; .\gradlew.bat connectedDebugAndroidTest -Pandroid.testInstrumentationRunnerArguments.class=com.hydrogen.launcher.render.LibraryScrollTest`
- [ ] Build succeeds: `cd android/native; cargo clippy --all-targets`
- [ ] Manual check: 滚动边界和三个过渡中间帧对照

**Dependencies:** Task 7, Task 9

**Files likely touched:**
- `android/native/src/android/render/scene/pages.rs`
- `android/native/src/android/render/scene.rs`
- `android/native/src/android/render/gpu/frame.rs`
- `android/native/src/android/render/scene/settings.rs`

**Estimated scope:** Medium（4 个文件）

## Task 11: 迁移文字缓存、位图上传与快照接口

**Description:** 跟踪并替换所有仍经 `shader::upload_bitmap`/`texture_rgba` 的纹理创建：`text.rs`（TextCache 的 clear/trim/delete）、`grid.rs`（upload_cover）、`artwork.rs`、`render.rs`（surfaceCreated 的壁纸）。统一改走 `TextureStore`：texture 句柄类型保持 u32；`TextCache::clear/trim` 释放句柄并保留 128 项/24MB 的淘汰逻辑；确认 `Bitmap` stride 的 padding 处理。`NativeBridge` 的 JNI 签名先不变（由 Task 12 再改 surfaceCreated 的签名）。补文字/位图缓存的验证。

**Acceptance criteria:**
- [ ] 所有 `shader::texture_rgba`/`upload_bitmap` 的调用点不再有 GL 上传语义，改走 TextureStore 且返回值可被 Batch 采样
- [ ] 文本缓存命中/淘汰/清空不泄漏；修改文本后画面与 GLES 基线一致
- [ ] 封面、壁纸、图标 fore/back 上传在阈值内一致，无纹理泄漏

**Verification:**
- [ ] Tests pass: `cd android; .\gradlew.bat connectedDebugAndroidTest -Pandroid.testInstrumentationRunnerArguments.class=com.hydrogen.launcher.render.NativeRendererTest`
- [ ] Build succeeds: `cd android/native; cargo test` 与 `cargo clippy --all-targets`
- [ ] Manual check: 文本变化/字体缩放/RTL 的参考帧比对

**Dependencies:** Task 5

**Files likely touched:**
- `android/native/src/android/render/text.rs`
- `android/native/src/android/render/grid.rs`
- `android/native/src/android/render/artwork.rs`
- `android/native/src/android/render.rs`

**Estimated scope:** Medium（4 个文件）

## Task 12: 用 SurfaceView + 专用渲染线程替换 GLSurfaceView

**Description:** 重写 `LauncherView.kt`：继承 `SurfaceView` 并实现 `SurfaceHolder.Callback`，新建 `RenderThread`（带 Looper 的专用线程，`queueEvent` 队列、requestRender 语义、连续/按需 `renderMode` 及静态时钟切换、帧调度）。`surfaceCreated` → `NativeBridge.surfaceCreated(surface, width, height, sdk)`（Rust 用 JNI 的 Surface 取 ANativeWindow）；`surfaceChanged` → resize；`surfaceDestroyed` → 先停线程再销毁。保留所有现有公开属性/回调（snapshot、settings、blurMode、wallpaper、ambientSettings、defaultHint、firstFrame、onFirstFrame、onAction、onOption、route、showOptions、resumeInput、reloadWallpaper、resetHome、back、queueEvent、renderMode）。删除 `android.opengl` 和 `javax.microedition.khronos` import。

**Acceptance criteria:**
- [ ] MuMu 启动能显示首帧（`LauncherDevice.awaitCatalogue` 通过），输入、route、showOptions 等 API 与旧行为一致
- [ ] `renderMode` 仍能在静态暗屏时钟时切到 WHEN_DIRTY、唤醒回到 CONTINUOUSLY（提供与 GLSurfaceView 常量等价的对外常量）
- [ ] 主代码无 `GLSurfaceView`/EGL/GLES import；暂停→恢复 20 次稳定；无线程泄漏

**Verification:**
- [ ] Tests pass: `cd android; .\gradlew.bat connectedDebugAndroidTest -Pandroid.testInstrumentationRunnerArguments.class=com.hydrogen.launcher.render.AmbientClockTest`
- [ ] Build succeeds: `cd android; .\gradlew.bat assembleDebug -PabiFilters=x86_64`
- [ ] Manual check: 使用真实 MainActivity 走暂停/恢复、旋转、按来源键唤醒

**Dependencies:** Task 4, Task 11

**Files likely touched:**
- `android/app/src/main/java/com/hydrogen/launcher/render/LauncherView.kt`
- `android/app/src/main/java/com/hydrogen/launcher/render/RenderThread.kt`（新增）
- `android/app/src/main/java/com/hydrogen/launcher/render/NativeBridge.kt`
- `android/native/src/android/render.rs`

**Estimated scope:** Medium（4 个文件；实施中若超 5 个文件，先拆出 RenderThread 与 LauncherView 两步）

## Task 13: 迁移 Scene 初始化、上下文重建与能力检测

**Description:** 改 `Scene::init` 的入口契约：不再 `gl::GetString(VERSION)`/`MAJOR_VERSION` 判断，而是接收 `GpuContext` 是否可用的结果；保留「新上下文就丢弃旧 GPU 名并重建全部纹理/管线」的 reset 顺序（batch 置 default、grid.context_lost、tiles.clear、text cache 清空、wallpaper 重传、glass/tile painter 重建）。`MainActivity` 删除 `ActivityManager.deviceConfigurationInfo.reqGlEsVersion < 0x30000` 的 GLES 检查，改由 wgpu 初始化失败走既有 `renderFailed()`（可以加 `NativeBridge.gpuAvailable()` 前置探测）；`render.rs` 的 JNI 入口签名与返回保持一致（除 surfaceCreated）。处理尺寸变化与 adapter limits。

**Acceptance criteria:**
- [ ] 冷启动不再依赖 GLES 3.0 前置检查；无 wgpu 适配器时仍 Toast「无法启动桌面渲染」并 finish
- [ ] 上下文重建后首帧正确（原 `recreatingContextsRendersWithSupportedGlassTiers` 场景），tile/text/glass 全量恢复，不残留旧句柄
- [ ] 尺寸/密度变更、旋转、重入后首帧正确；`Scene::init` 不再引用 gl

**Verification:**
- [ ] Tests pass: `cd android; .\gradlew.bat connectedDebugAndroidTest -Pandroid.testInstrumentationRunnerArguments.class=com.hydrogen.launcher.render.NativeRendererTest`
- [ ] Build succeeds: `cd android; .\gradlew.bat assembleDebug -PabiFilters=all`
- [ ] Manual check: 模拟/真机冷启动、切后台再回、改分辨率

**Dependencies:** Task 12, Task 9, Task 8

**Files likely touched:**
- `android/native/src/android/render/scene.rs`
- `android/native/src/android/render.rs`
- `android/app/src/main/java/com/hydrogen/launcher/MainActivity.kt`
- `android/native/src/android/render/scene/wallpaper.rs`

**Estimated scope:** Medium（4 个文件）

### Checkpoint: 画面子系统

- [ ] Task 8-13 验收标准全部满足
- [ ] 六类画面 × 三档模糊的参考帧比对通过
- [ ] SurfaceView 宿主上首帧、滚动、面板、RTL、待机时钟可用
- [ ] 暂停/恢复 20 次无崩溃、无纹理泄漏
- [ ] Review with human before proceeding

## Phase 3: 测试、清理与验收

## Task 14: 重写 Android 仪器测试的 wgpu 离屏支架

**Description:** 替换 `NativeRendererTest` 中 EGL14 pbuffer 的 `withRenderer`（约 50 行）和 `GLES30.glReadPixels` 的 `pixels` 辅助：新增 NativeBridge 的 wgpu 离屏测试入口（`createOffscreen(width,height,sdk)`，在无 Surface 的 GpuContext 上建可读回的目标纹理），`readPixels(x,y,w,h) -> ByteArray` 返回与旧测试相同坐标约定（旧 helper 的 `viewHeight - y - h` 翻转要改写）。`AmbientClockTest` 的 `GLSurfaceView.RENDERMODE_*` 改 `LauncherView` 的等价常量。保证既有 20 个仪器测试（NativeRendererTest 8 个）全过；无 android.opengl import 留在 androidTest。

**Acceptance criteria:**
- [ ] `androidTest` 不再 import EGL14/GLES30/GLSurfaceView；`withRenderer` 全部走 wgpu 离屏设备
- [ ] 全量 `connectedDebugAndroidTest` 通过（与迁移前同数量），新增的像素比对/阈值检查也通过
- [ ] 离屏设备的创建/销毁可重复（每用例独立），无跨用例泄漏

**Verification:**
- [ ] Tests pass: `cd android; .\gradlew.bat connectedDebugAndroidTest`
- [ ] Build succeeds: `cd android; .\gradlew.bat assembleDebug -PabiFilters=all`
- [ ] Manual check: 抽查一个原用例的断言数值与迁移前一致

**Dependencies:** Task 12, Task 13

**Files likely touched:**
- `android/app/src/androidTest/java/com/hydrogen/launcher/render/NativeRendererTest.kt`
- `android/app/src/androidTest/java/com/hydrogen/launcher/render/AmbientClockTest.kt`
- `android/app/src/androidTest/java/com/hydrogen/launcher/render/GpuTestHarness.kt`（新增）
- `android/app/src/main/java/com/hydrogen/launcher/render/NativeBridge.kt`
- `android/app/src/main/java/com/hydrogen/launcher/render/LauncherView.kt`

**Estimated scope:** Medium（5 个文件）

## Task 15: 删除 GLES 3.0 绑定、GLSL 与旧管线代码

**Description:** 在全部测试通过后清理：删除 `android/native/src/android/render/gl.rs`、`build.rs` 的 gl_generator 生成段（乃至整个 build.rs 与 `[build-dependencies] gl_generator`）、`Cargo.lock` 相关；确保无 `cargo:rustc-link-lib=GLESv3`；删除所有旧 GLSL 文件（各管线任务已用 `.wgsl` 替代）；删除 `shader.rs` 的 GL 编译 API 与全局 gl 引用；清理注释里的 EGL 说法；`HydrogenGL` 日志标签统一为 `HydrogenRender`。

**Acceptance criteria:**
- [ ] `rg -n "gl::|gl_generator|GLESv3|GLSurfaceView|EGL14|GLES30|#version 300" android/app/src/main android/native` 无匹配（文档/历史记录除外）
- [ ] 不存在 `gl.rs`、旧 `.vert/.frag` 与 `build.rs` 的 GL 段；`cargo tree` 无 gl_generator
- [ ] 清理后全量主机测试与仪器测试仍通过、四 ABI 构建通过

**Verification:**
- [ ] Tests pass: `cd android/native; cargo test`；`cd android; .\gradlew.bat connectedDebugAndroidTest`
- [ ] Build succeeds: `cd android; .\gradlew.bat assembleDebug -PabiFilters=all`
- [ ] Manual check: grep 无残留、`cargo build --locked` 可离线恢复

**Dependencies:** Task 14

**Files likely touched:**
- `android/native/src/android/render/gl.rs`（删除）
- `android/native/build.rs`（删除/清空）
- `android/native/Cargo.toml`
- `android/native/src/android/render/shader.rs`（清理）
- 各 render 模块的 `use ... gl` 残留

**Estimated scope:** Medium（批量删除为主）

## Task 16: 更新文档与迁移验收记录

**Description:** 更新 `README.md` 中所有 GLES 3.0 表述（简介、技术架构分层表、运行流程、目录结构、构建说明、调试要点「设备必须支持 GLES 3.0」→ wgpu 的说明）；新增 `docs/wgpu-migration.md`，记录最终架构、参考帧对比、性能对照（对照 Task 1 基线）、设备覆盖、遗留事项；在 `docs/rust-migration.md` 注明 GLES 3.0 字样已被 wgpu 取代的历史语境。不要改 `docs/ui-design.md` 的规范内容（只在其引用 shader 的路径若变化时校正）。

**Acceptance criteria:**
- [ ] README 的 GLES 3.0、GLSurfaceView、gl_generator 等描述全部改为 wgpu 事实，且无过期命令
- [ ] `docs/wgpu-migration.md` 含迁移后性能/画面对照表、测试数量与设备清单、未解决风险
- [ ] 所有文档链接可用，术语一致（wgpu 小写）

**Verification:**
- [ ] Tests pass: N/A（文档）
- [ ] Build succeeds: N/A
- [ ] Manual check: grep 全文无过期「GLES 3.0 渲染器」表述；链接逐条打开

**Dependencies:** Task 15

**Files likely touched:**
- `README.md`
- `docs/wgpu-migration.md`（新增）
- `docs/rust-migration.md`

**Estimated scope:** Small（3 个文件）

## Task 17: 全量回归与性能验收

**Description:** 跑终检并写结果报告：`cargo fmt --check`、`cargo clippy --all-targets`、`cargo test`；`gradlew assembleDebug`（4 ABI）、`assembleRelease`（2 ARM）、`connectedDebugAndroidTest` 全量；`apksigner verify` 与 16 KiB zip 对齐检查；逐条重跑 Task 1 的参考帧比对与性能测量（同设备同条件）；核对 APK 体积。把阈值结果附 `docs/wgpu-migration.md` 末节。任何不达标不得收尾。

**Acceptance criteria:**
- [ ] 全量测试通过（Rust 主机 + Android 仪器测试），clippy/fmt 无告警，构建成功
- [ ] 画面：42 帧在确认阈值内；性能：达到已确认的性能门槛；APK 体积差已在记录中
- [ ] 生成签名 Release 的 v2/v3 签名与 16 KiB ZIP 对齐检查结果
- [ ] 所有任务完成、工作区干净、按 AGENTS.md 用中文 Conventional Commit 提交

**Verification:**
- [ ] Tests pass: `cd android/native; cargo test`；`cd android; .\gradlew.bat connectedDebugAndroidTest`
- [ ] Build succeeds: `cd android; .\gradlew.bat assembleDebug`；`.\gradlew.bat assembleRelease`
- [ ] Manual check: 复跑参考帧 manifest 与性能表；`git status` 仅含相关改动

**Dependencies:** Task 16

**Files likely touched:**
- `docs/wgpu-migration.md`

**Estimated scope:** Small（1 个文件）

### Checkpoint: Complete

- [ ] Task 1-17 验收标准全部满足
- [ ] 全量测试、构建、签名对齐与性能验收通过
- [ ] 生产代码中无 GLES/EGL/GLSurfaceView，`gl_generator` 已移除
- [ ] 用户复核后提交
