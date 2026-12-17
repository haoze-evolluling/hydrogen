# 审查发现修复任务清单

实施计划与架构决策见 [plan.md](./plan.md)。每个任务完成即勾选本清单、按 AGENTS.md 用中文 Conventional Commit 单独提交，并在 Checkpoint 处停下来复核。

## Phase 1: 渲染稳定性（Must fix）

## Task 1: 渲染线程独占 Surface 生命周期与 GPU 销毁

**Description:** `LauncherView.stopRenderThread()`（`LauncherView.kt:173-180`）在主线程调用 `renderer.detach()` 与 `NativeBridge.surfaceDestroyed()`，但 `RUNTIME` 是渲染线程的 `thread_local`（`gpu/runtime.rs:218-220`），主线程调用是空操作；3 秒 `join` 超时后 `RenderThread.quit()`（`RenderThread.kt:71-88`）清空 `handler/thread/pending`，主线程还会与仍在 `GpuContext::from_surface` 中阻塞的渲染线程竞争 `SurfaceRenderer` 字段。改为把 `renderer.detach()`、`NativeBridge.surfaceDestroyed()` 与 `Looper.myLooper()?.quitSafely()` 作为一个任务 post 到渲染线程执行；主线程只等待退出，不直接碰渲染器字段。旧线程未退出前不启动第二个渲染线程：新的 `surfaceCreated` 排在旧线程退出之后启动。

**Acceptance criteria:**
- [ ] 主线程不再调用 `SurfaceRenderer.detach()` 或 `NativeBridge.surfaceDestroyed()`；渲染器清理全部在渲染线程执行，顺序在已排队的 `attach` 之后
- [ ] 渲染线程在 `attach` 中阻塞超过等待时间时，`quit()` 不清空 `handler/thread/pending`，排队任务仍按序执行并最终退出
- [ ] 同一时刻最多一个渲染线程存活；`surfaceDestroyed` 后立即 `surfaceCreated` 时，新线程在旧线程退出后才启动并完成 `attach`

**Verification:**
- [ ] Tests pass: `cd android/native && cargo test --locked`；`cd android && .\gradlew.bat connectedDebugAndroidTest -PabiFilters=x86_64 -Pandroid.testInstrumentationRunnerArguments.class=com.hydrogen.launcher.render.SurfaceLifecycleTest`
- [ ] Build succeeds: `cd android && .\gradlew.bat assembleDebug -PabiFilters=x86_64`
- [ ] Manual check: 模拟器上反复暂停/恢复、息屏/亮屏 10 次，`adb logcat` 无 `GpuRuntime` 重复初始化或崩溃，桌面不退出

**Dependencies:** None

**Files likely touched:**
- `android/app/src/main/java/com/hydrogen/launcher/render/LauncherView.kt`
- `android/app/src/main/java/com/hydrogen/launcher/render/RenderThread.kt`
- `android/app/src/androidTest/java/com/hydrogen/launcher/render/SurfaceLifecycleTest.kt`

**Estimated scope:** Small（2–3 个文件）

## Task 2: 表面暂时不可用只跳过本帧，不退出桌面

**Description:** `GpuRuntime::submit_frame`（`gpu/runtime.rs:184-215`）只在第一次 Outdated 时重试，随后 Outdated/Timeout/Occluded/Lost 都返回 `false`；`Scene::frame`（`scene.rs:576-595`）将其与录制失败合并，`NativeBridge_frame`（`render.rs:202-239`）返回 `-1`，`LauncherView.drawFrame`（`LauncherView.kt:475-480`）调用 `fail()`，`MainActivity.renderFailed()` 结束 Activity。改为把提交结果分为 `Presented`/`Skipped`/`Failed`：Outdated（重试一次后）、Timeout、Occluded、Lost 归为 `Skipped`，丢弃本帧命令并照常返回 `frame_reply(action)`；无运行时上下文、录制阶段失败仍为 `Failed`（`-1`）。可跳过错误只在状态变化时记录日志。

**Acceptance criteria:**
- [ ] 表面返回 Outdated（重试后）、Timeout、Occluded、Lost 时，`NativeBridge.frame` 返回非负的动作回复，`LauncherView` 不调用 `fail()`，Activity 不结束
- [ ] 无 GPU 运行时或 `frame_record` 失败（如纹理句柄无效、uniform 缓冲不足）时仍返回 `-1` 并走 `renderFailed()`
- [ ] 跳过帧不逐帧刷日志；连续渲染模式下继续每 16 ms 调度，条件恢复后下一帧正常呈现

**Verification:**
- [ ] Tests pass: `cd android/native && cargo test --locked && cargo clippy --all-targets --locked`；`cargo ndk --platform 24 -t x86_64 clippy --all-targets --locked`
- [ ] Build succeeds: `cd android && .\gradlew.bat assembleDebug -PabiFilters=x86_64`
- [ ] Manual check: 模拟器上 `adb shell input keyevent 26` 息屏再亮屏、切到其他应用再返回桌面，桌面不退出、画面恢复

**Dependencies:** Task 1（同改 `LauncherView.kt`，顺序执行）

**Files likely touched:**
- `android/native/src/android/render/gpu/runtime.rs`
- `android/native/src/android/render/gpu/error.rs`
- `android/native/src/android/render/scene.rs`
- `android/native/src/android/render.rs`
- `android/app/src/main/java/com/hydrogen/launcher/render/LauncherView.kt`

**Estimated scope:** Medium（5 个文件）

## Task 3: 文字/图标栅格化失败不再挂起 Java 异常

**Description:** `TextPainter::fit` 与 `icon`（`text.rs:115-197`、`199-253`）在 Kotlin 侧 `rasterize`/`rasterizeIcon` 抛异常（如 `Bitmap.createBitmap` OOM）时用 `unwrap_or_default()`/`unwrap_or(0)` 吞掉错误，但 Java 异常留在 `JNIEnv`；之后每次调用都因 `exception_check()` 提前返回空图，`record_pages`/`record_home` 末尾的 `!env.exception_check()`（`scene/pages.rs:248,347`、`scene.rs:573`）让 `frame_record` 返回 `false`，`NativeBridge.frame` 返回 `-1` 时异常仍挂起，JVM 在渲染线程的 `drawFrame()` 抛出它，`Looper.loop()` 退出导致画面冻结。改为统一清理并记录异常后返回空图（不缓存失败结果），并删除三处让整帧失败的 `exception_check()` 判断。

**Acceptance criteria:**
- [ ] `fit`/`icon` 的每次 JNI 调用失败（包括入口检测到挂起异常）都会 `exception_clear` 并记录一次带操作名的日志，返回空图且不写入 `TextCache`
- [ ] 渲染路径不再存在由 `exception_check()` 决定整帧失败的返回（`scene.rs`、`scene/pages.rs` 三处移除）；`NativeBridge.frame` 返回前 `JNIEnv` 无挂起异常
- [ ] 一次栅格化失败后同一帧继续绘制其余内容，后续帧正常重试失败的文本/图标

**Verification:**
- [ ] Tests pass: `cd android/native && cargo test --locked && cargo clippy --all-targets --locked`；`cargo ndk --platform 24 -t x86_64 clippy --all-targets --locked`
- [ ] Build succeeds: `cd android && .\gradlew.bat assembleDebug -PabiFilters=x86_64`
- [ ] Manual check: 模拟器正常浏览首页、应用库、设置面板无缺图回归；临时让 `TextRasterizer.rasterize` 抛 `OutOfMemoryError` 验证后还原，确认桌面卡住/退出不再发生

**Dependencies:** None（与 Task 2 同改 `scene.rs`，顺序执行）

**Files likely touched:**
- `android/native/src/android/render/text.rs`
- `android/native/src/android/render/scene.rs`
- `android/native/src/android/render/scene/pages.rs`

**Estimated scope:** Small（3 个文件）

## Checkpoint: Phase 1

- [ ] `cargo fmt --check`、`cargo test --locked`、主机与 Android 目标 clippy 通过
- [ ] `cd android && .\gradlew.bat assembleDebug -PabiFilters=x86_64` 成功
- [ ] `SurfaceLifecycleTest` 与全量 `connectedDebugAndroidTest` 通过
- [ ] 模拟器息屏/亮屏、切走再返回桌面，桌面不退出、画面恢复

## Phase 2: 更新流程、备份测试与文档（Should fix）

## Task 4: 更新地址仅限 HTTPS，非数字标签报错

**Description:** `parse_latest`（`update.rs:63-89`）接受 `http://` 地址（第 80 行），无法解析的标签（`latest`、`0.2.x`）因 `is_newer` 返回 `false` 被当成 `UpToDate`；`UpdateClient.download`（`UpdateClient.kt:81`）同样允许 `http:`。改为下载地址只接受 `https://`，标签无法解析为数字点分段时返回 `ReleaseLookup::Failed`（如“最新版本号无效”），并更新主机测试。

**Acceptance criteria:**
- [ ] `parse_latest` 对 `http://` 下载地址返回 `Failed("安装包下载地址无效")`，`https://` 行为不变；`UpdateClient.download` 拒绝 `http:` 且提示仅支持 HTTPS
- [ ] `parse_latest` 对 `tag_name` 为 `latest`、`0.2.x`、`v` 返回 `Failed`；`v0.2.0`、`0.2.0-beta`、`1.0.0.1` 与当前版本比较的行为不变
- [ ] `update.rs` 主机测试覆盖以上两种情况；`UpdateReleaseTest` 仍通过

**Verification:**
- [ ] Tests pass: `cd android/native && cargo test --locked && cargo clippy --all-targets --locked`
- [ ] Build succeeds: `cd android && .\gradlew.bat assembleDebug -PabiFilters=x86_64`
- [ ] Manual check: 模拟器“检查更新”在无新版本与发现新版本时显示正常

**Dependencies:** None

**Files likely touched:**
- `android/native/src/update.rs`
- `android/app/src/main/java/com/hydrogen/launcher/data/updater/UpdateClient.kt`
- `android/app/src/androidTest/java/com/hydrogen/launcher/data/updater/UpdateReleaseTest.kt`

**Estimated scope:** Small（2–3 个文件）

## Task 5: 更新检查异常不卡死且响应体有界

**Description:** `AppUpdateManager.check()`（`AppUpdateManager.kt:81-105`）在 `fetchLatest` 抛出非 `IOException` 时协程失败，`checking` 永远为 `true`，后续检查与自动检查都被挡住；`fetchLatest` 读取成功响应与 403 错误体都无上限（`UpdateClient.kt:38,46`）。改为用 `try/finally` 复位 `checking`（`CancellationException` 重新抛出），其他异常映射为 `UpdateState(stage = Failed, message = …)`；响应体改为 512 KB 上限的有界读取，超限返回失败文案。

**Acceptance criteria:**
- [ ] `fetchLatest` 抛出任何非取消异常时 `checking` 复位、状态进入 `Failed`，之后可再次触发检查
- [ ] 成功响应与 403 错误体读取超过 512 KB 即中止并返回 `Failed`，不整段读入内存；`CancellationException` 不被吞
- [ ] 正常检查、下载、安装流程与文案不变

**Verification:**
- [ ] Tests pass: `cd android && .\gradlew.bat assembleDebug -PabiFilters=x86_64`（Kotlin 编译通过）
- [ ] Manual check: 模拟器飞行模式下点“检查更新”，显示失败；恢复网络后再次点击可正常检查

**Dependencies:** Task 4（同改 `UpdateClient.kt`，顺序执行）

**Files likely touched:**
- `android/app/src/main/java/com/hydrogen/launcher/data/updater/AppUpdateManager.kt`
- `android/app/src/main/java/com/hydrogen/launcher/data/updater/UpdateClient.kt`

**Estimated scope:** Small（2 个文件）

## Task 6: 备份归档主机测试

**Description:** 为 `desktop/archive.rs` 增加 `#[cfg(test)] mod tests`：覆盖 `export`/`extract` 正常往返、缺少 `desktop.json`、配置引用不存在图稿、归档缺少图稿（`Incomplete backup`）、重复条目、非法条目名、超限配置/图稿与导出时图稿过大或缺失。使用 `std::env::temp_dir()` 下唯一目录并在结束时清理，不新增依赖。

**Acceptance criteria:**
- [ ] 上述正常与拒绝场景均有测试；每个测试自清理临时目录，可重复运行
- [ ] 不新增依赖；`cargo test --locked` 通过且测试数量增加

**Verification:**
- [ ] Tests pass: `cd android/native && cargo test --locked`
- [ ] Build succeeds: `cd android/native && cargo clippy --all-targets --locked`

**Dependencies:** None

**Files likely touched:**
- `android/native/src/desktop/archive.rs`

**Estimated scope:** Small（1 个文件）

## Task 7: 清理 README 失效 docs 引用

**Description:** README 第 72、118、217–218 行引用 `docs/ui-design.md`、`docs/rust-migration.md`、`docs/wgpu-migration.md`，`docs/` 已在 `3539ddb` 删除。删除这些链接与目录树条目（若选择恢复文档则改为建文件，见 plan.md 的 Open Questions）。

**Acceptance criteria:**
- [ ] `grep -n "docs/" README.md` 无结果，且 README 无其他失效相对链接
- [ ] 除删除的引用外 README 内容不变

**Verification:**
- [ ] Manual check: 通读修改后的行文连贯，无残留空行或悬空括号

**Dependencies:** None

**Files likely touched:**
- `README.md`

**Estimated scope:** Small（1 个文件）

## Checkpoint: Phase 2

- [ ] `cargo test --locked` 通过且测试数量增加（update.rs 与 archive.rs 新增用例）
- [ ] 模拟器“检查更新”正常与失败路径可重试
- [ ] `grep -n "docs/" README.md` 无结果

## Phase 3: 内存与发布体积（Should fix + Nice to have）

## Task 8: 应用磁贴位图按需加载

**Description:** `NativeData.load`（`repository.rs:169-206`）为每个已安装应用返回带 `Bitmap` 的 `TileArt`，Kotlin 的 `LauncherApps.items` 常驻全部位图（`AppRepository.kt:11-17`、`NativeBridge.kt:39-42`）。改为 `TileArt` 只携带磁贴缓存路径（`TileArt.kt`）；`NativeData.load` 仍生成并落盘全部磁贴，但返回路径（`repository.rs` 不再调用 `Tile::java` 构造位图）；`NativeTile` 暴露 `tilePath` 并移除 `back/fore/at` 字段（`NativeBridge.kt`）；`NativeBridge_grid`/`dock`（`artwork.rs:63-125`）只读取路径；`GridItem`（`grid.rs:40-109`）不再长期持有位图 `GlobalRef`，在 `upload` 时通过 `cache::lookup`（`cache.rs:108-124`，64 项内存 LRU）从内存或磁盘 `.tile` 解码并上传纹理，滚出驻留区释放；`foreAt` 来自缓存中的 placement。`LibraryScrollTest` 的夹具改为写入 PNG 缓存文件。按方案 A 实施（见 plan.md 的 Open Questions）。

**Acceptance criteria:**
- [ ] 加载完成后 Java 堆不持有全部应用位图：常驻位图引用只来自 64 项内存 LRU 与正在上传的可见项，不随已安装应用总数线性增长
- [ ] Dock、应用库、选择器网格显示与自定义封面优先级不变（自定义封面仍优先）；首次进入应用库与滚动后的磁贴正常显示，无空白
- [ ] 滚出驻留区的项不保留位图引用，滚回时从 LRU 或磁盘缓存重新解码；`LibraryScrollTest`、`NativeDataTest`、`NativeRendererTest` 通过

**Verification:**
- [ ] Tests pass: `cd android/native && cargo test --locked && cargo clippy --all-targets --locked`；`cargo ndk --platform 24 -t x86_64 clippy --all-targets --locked`
- [ ] Build succeeds: `cd android && .\gradlew.bat assembleDebug -PabiFilters=x86_64`
- [ ] Manual check: 模拟器准备 100+ 应用，`adb shell dumpsys meminfo com.hydrogen.launcher` 对比应用库加载前后 Java 堆（不再增加几十 MB），滚动到末尾再返回顶部磁贴均正常

**Dependencies:** None（在 Phase 1 稳定性修复之后执行）

**Files likely touched:**
- `android/native/src/android/data/repository.rs`
- `android/native/src/android/render/grid.rs`
- `android/native/src/android/render/artwork.rs`
- `android/native/src/android/data/cache.rs`
- `android/app/src/main/java/com/hydrogen/launcher/data/TileArt.kt`
- `android/app/src/main/java/com/hydrogen/launcher/render/NativeBridge.kt`
- `android/app/src/androidTest/java/com/hydrogen/launcher/render/LibraryScrollTest.kt`

**Estimated scope:** Large（约 7 个文件；若实施中发现超出一次会话，可先完成 Rust 按路径取图与 Kotlin 契约切换再单独提交测试适配，但每一步必须可构建）

## Task 9: 删除空实现的磁贴批次上传

**Description:** `Batch::upload()`（`batch.rs:322`）是 GL 迁移遗留的空函数，在 `scene.rs:505,535,536,572` 与 `scene/pages.rs:344` 共 5 处调用。删除该函数与全部调用点。

**Acceptance criteria:**
- [ ] `Batch::upload` 定义与全部 5 处 `.upload()` 调用不再存在（`grep -rn "\.upload()" android/native/src/android/render` 无结果）
- [ ] 渲染行为不变，设备测试通过

**Verification:**
- [ ] Tests pass: `cd android/native && cargo test --locked && cargo clippy --all-targets --locked`；`cargo ndk --platform 24 -t x86_64 clippy --all-targets --locked`
- [ ] Build succeeds: `cd android && .\gradlew.bat assembleDebug -PabiFilters=x86_64`
- [ ] Manual check: 首页、应用库、面板显示与修改前一致

**Dependencies:** None（Task 8 之后执行，避免同改 `scene.rs`）

**Files likely touched:**
- `android/native/src/android/render/batch.rs`
- `android/native/src/android/render/scene.rs`
- `android/native/src/android/render/scene/pages.rs`

**Estimated scope:** Small（3 个文件）

## Task 10: 清理 GPU 死代码并移除模块级 allow

**Description:** `gpu/mod.rs:5` 的 `#![allow(dead_code, unused_imports)]` 掩盖了一批无调用方的旧接口：`UniformArena::flush`（`uniform.rs:251`）、`TextureStore::create_mask`（`texture.rs:284`）、`Frame::take_commands`（`frame.rs:184`）、`GpuContext::begin_error_scope`/`check` 与 `VALIDATION_SCOPES`（`context.rs:23,393-417`）、`GpuContext::device_lost_message`（`context.rs:323-328`）、`GpuError::is_device_lost`（`error.rs:87-89`）、`runtime::is_available`/`is_offscreen`（`runtime.rs:228-238`）、`RenderTarget::release`（`target.rs:53-60`）。删除这些函数与对应导出/无用 import，移除模块级 `allow`，让编译器继续守门；顺带修复 `frame.rs:230` 的 needless_borrow 告警。仅设备测试使用的 `GpuContext::is_device_lost`、`GpuError::needs_surface_recreate` 留待 Task 11 处理。

**Acceptance criteria:**
- [ ] `gpu/mod.rs` 不再有 `#![allow(dead_code, unused_imports)]`；主机与 Android 目标 clippy 无 dead_code/unused 告警
- [ ] 上述列出的无调用方函数已删除；`with_error_scope`/`report_error`（pipeline.rs 使用）保留
- [ ] 渲染与 GPU 行为不变，Android 目标 clippy 告警数不超过既有 4 条

**Verification:**
- [ ] Tests pass: `cd android/native && cargo test --locked && cargo clippy --all-targets --locked`；`cargo ndk --platform 24 -t x86_64 clippy --all-targets --locked`
- [ ] Build succeeds: `cd android && .\gradlew.bat assembleDebug -PabiFilters=x86_64`
- [ ] Manual check: 模拟器首页与面板渲染正常

**Dependencies:** Task 9（顺序执行，避免交叉改动 scene 文件）

**Files likely touched:**
- `android/native/src/android/render/gpu/mod.rs`
- `android/native/src/android/render/gpu/context.rs`
- `android/native/src/android/render/gpu/error.rs`
- `android/native/src/android/render/gpu/frame.rs`
- `android/native/src/android/render/gpu/runtime.rs`
- `android/native/src/android/render/gpu/target.rs`
- `android/native/src/android/render/gpu/texture.rs`
- `android/native/src/android/render/gpu/uniform.rs`

**Estimated scope:** Medium（8 个文件，多为小段删除）

## Task 11: 将测试专用 GPU 探针与自检移出 Release

**Description:** `gpu/selftest.rs`（780 行）、`gpu/surface.rs` 中的探针会话代码，以及 `gpu/mod.rs:130-265` 的 `SurfaceProbeNative_*`/`GpuPhaseOneNative_*` JNI 导出只在 `androidTest` 使用，却无条件编译进 `libhydrogen.so`。把 `mod selftest`、这些 JNI 导出、`surface.rs` 中仅探针使用的 `Session`/`create_session`/`clear_frame`/`probe_*`/`lifecycle_*` 用 `#[cfg(debug_assertions)]` 包住（保留生产使用的 `NativeWindow` 与 `block_on`）；同时把仅设备测试使用的 `install_offscreen`、`read_offscreen_pixels`（`runtime.rs:291-347`）、`GpuRuntime::offscreen_target` 分支、`TextureStore::read_pixels`、`GpuContext::is_device_lost`、`GpuError::needs_surface_recreate` 与 `render.rs` 的 `createOffscreen`/`readPixels`/`resetSceneState`/旧 `surfaceCreated` 入口置于同一 cfg 下。

**Acceptance criteria:**
- [ ] Debug 构建（`cargo build`）保留全部设备测试入口，全量 `connectedDebugAndroidTest` 通过
- [ ] Release 构建（`cargo ndk ... build --release`）的 `libhydrogen.so` 不再导出 `Java_com_hydrogen_launcher_render_SurfaceProbeNative_*` 与 `Java_com_hydrogen_launcher_render_GpuPhaseOneNative_*` 符号，也不再包含 `install_offscreen`/`read_offscreen_pixels`
- [ ] `NativeBridge.kt` 的外部声明与签名不变，Debug 设备测试无需改动；Release 编译无 dead_code 告警

**Verification:**
- [ ] Tests pass: `cd android && .\gradlew.bat connectedDebugAndroidTest -PabiFilters=x86_64`
- [ ] Build succeeds: `cd android && .\gradlew.bat assembleRelease -PabiFilters=x86_64`；用 NDK `llvm-nm -D --defined-only` 检查 `libhydrogen.so` 无探针/自检符号，体积较修改前减小
- [ ] Manual check: Release APK 安装到模拟器启动桌面、进入应用库与面板正常

**Dependencies:** Task 10（避免删除与 cfg 交叉）

**Files likely touched:**
- `android/native/src/android/render/gpu/mod.rs`
- `android/native/src/android/render/gpu/selftest.rs`
- `android/native/src/android/render/gpu/surface.rs`
- `android/native/src/android/render/gpu/runtime.rs`
- `android/native/src/android/render.rs`

**Estimated scope:** Medium（5 个文件）

## Task 12: Dock 槽位上限单一来源

**Description:** Dock 上限 8 在 `desktop.rs:7`（`MAX_DOCK_SLOTS`）、`panels/editor.rs:33`（字面量 `count < 8`）与 `DockSlot.kt:10`（`MAX = 8`）三处各写一份。Rust 编辑器改用 `crate::desktop::MAX_DOCK_SLOTS`；Kotlin 侧保留 `DockSlot.MAX` 并在注释中标注与 Rust 常量对应（跨语言常量不新增 JNI 接口）。

**Acceptance criteria:**
- [ ] `panels/editor.rs` 不再出现字面量 `8`，改用 `desktop::MAX_DOCK_SLOTS`
- [ ] 其余行为不变；`DockSlot.kt` 注释说明与 `desktop.rs::MAX_DOCK_SLOTS` 一致

**Verification:**
- [ ] Tests pass: `cd android/native && cargo test --locked && cargo clippy --all-targets --locked`；`cargo ndk --platform 24 -t x86_64 clippy --all-targets --locked`
- [ ] Build succeeds: `cd android && .\gradlew.bat assembleDebug -PabiFilters=x86_64`
- [ ] Manual check: Dock 已有 8 项时编辑菜单“添加应用”仍禁用

**Dependencies:** None

**Files likely touched:**
- `android/native/src/android/render/panels/editor.rs`
- `android/app/src/main/java/com/hydrogen/launcher/data/DockSlot.kt`

**Estimated scope:** Small（2 个文件）

## Checkpoint: Phase 3

- [ ] 应用库加载后 Java 堆不随应用数线性增长，滚出滚回磁贴正常
- [ ] `gpu/mod.rs` 无 `#![allow(dead_code, unused_imports)]`，主机与 Android 目标 clippy 无 dead_code/unused 告警
- [ ] Release `libhydrogen.so` 不再导出 `SurfaceProbeNative_*`、`GpuPhaseOneNative_*` 符号
- [ ] dock 编辑器与校验共用 `desktop::MAX_DOCK_SLOTS`

## Checkpoint: Complete

- [ ] 全部 Task 的验收标准勾满
- [ ] `cargo fmt --check`、`cargo test --locked`、主机与 Android 目标 clippy 通过
- [ ] 全量 `connectedDebugAndroidTest` 通过；Release 构建成功
- [ ] 每个 Task 已按中文 Conventional Commit 单独提交，工作区干净
