# wgpu 迁移验收记录

日期：2026-12-17。

设备：MuMu 模拟器，Android 12（API 32），x86_64，Adreno (TM) 640，4 个 ABI 的 Debug 构建与 2 个 ARM ABI 的 Release 构建均为本机产物。wgpu 31.0.1，后端为 `Backends::GL`。

## 最终架构

- **宿主**：`LauncherView` 是 `SurfaceView`；`RenderThread` 是带 `Looper` 的专用渲染线程。`surfaceCreated` 在渲染线程上创建 `GpuContext`（`android/native/src/android/render/gpu/context.rs`），`surfaceChanged`/`surfaceDestroyed` 走对应 resize/destroy；`queueEvent` 在渲染线程就绪前排队。
- **Rust 图形层**（`android/native/src/android/render/gpu/`）：`GpuContext`（wgpu Instance/Adapter/Device/Queue/Surface）、`TextureStore`、`Shader`/管线、`UniformArena`、`Frame` 命令列表与单次 encoder 提交。
- **一帧**：`Scene::frame` → `gpu::begin_frame` → 记录 `Clear | Batch | TileBake | GlassCrop | GlassBlur | GlassSurface` 命令 → 一个 `CommandEncoder`、一次 `queue.submit`，必要时 `present`。
- **着色器**：7 个 WGSL：`batch.wgsl`、`tile.wgsl`、`glass-crop.wgsl`、`glass-blur.wgsl`、`glass-surface.wgsl`、`glass-surface-lens.wgsl`、`fullscreen.wgsl`。旧 GLSL `.vert/.frag`、`gl.rs`、`shader.rs`、`build.rs` 的 `gl_generator` 段与 `Cargo.toml` 的 `[build-dependencies] gl_generator` 已删除；`Cargo.lock` 的 `hydrogen` 直接依赖列表中也已删去。`cargo tree --target x86_64-linux-android -i gl_generator` 无匹配（host target 的 `gl_generator` 是 wgpu-hal → glutin_wgl_sys 的 Windows 传递构建依赖，非本项目直接依赖），无 `cargo:rustc-link-lib=GLESv3`。
- **测试支架**：`androidTest/.../render/GpuTestHarness.kt` 封装 `NativeBridge.createOffscreen(width, height, sdk)` / `readPixels(x, y, w, h)`（RGBA8 自上而下、同一坐标约定）；`NativeRendererTest` 的 `withRenderer`/`pixels` 与 `AmbientClockTest` 的渲染模式常量均改走 wgpu/`LauncherView`。`RenderBaselineTest`（EGL14 pbuffer 的冻结基线脚本）已随 GLES 绑定删除，`androidTest` 无 `android.opengl` import。
- **测试隔离**：全量同进程跑时 `Scene` 的静态输入状态会从上个用例泄漏到 `WgpuPhaseTwoParityTest`（08-picker 失配）。新增 test-only 的 `NativeBridge.resetSceneState()`（`render.rs` 的 JNI 入口把 `Scene`/`TextCache` 置回 default），并由 `WgpuPhaseTwoParityTest.referenceFramesMatchWithinThreshold()` 开头调用；单独与全量复跑均为 32/32 通过。

## 验收结果

### 参考帧（Task 17 复跑）

- `WgpuPhaseTwoParityTest`：42 张 480×270 参考帧（14 个场景 × 3 个模糊档位）逐张 SHA-256 与 `wgpu-baseline-manifest.txt` 相等，逐字节一致；3 张 1280×720 补充帧同样一致。
- `GlassTierParityTest`：sdk 24 / 32 / 33 的档位退化语义与基线相同；`TileBakeTest` 通过。`BatchParityTest` 通过。
- 结论：**画面验收通过**（按 Task 1 确认的阈值，SHA-256 精确相等）。

### 性能（对照 Task 1 基线，同设备同条件）

Task 1 记录（`docs/wgpu-baseline.md` §2.5，EGL pbuffer 支架、`Debug.threadCpuTimeNanos` 口径）：

| 指标 | Task 1 基线 summary | Task 1 基线 +5% 门槛 |
| --- | ---: | ---: |
| init.medianMs | 15.619 | ≤ 16.400 |
| scroll.meanCpuMs | 2.317 | ≤ 2.433 |
| scroll.p95Ms | 10.998 | ≤ 11.548 |
| scroll.over16.67Pct | 1.75 | ≤ 2.75 |
| panel.meanCpuMs | 1.918 | ≤ 2.014 |
| panel.p95Ms | 6.277 | ≤ 6.591 |
| panel.over16.67Pct | 0.00 | ≤ 1.00 |

同机复测（Phase 0 commit `f35be0c`，09:44）：init 19.333 / scroll 2.012、12.962、1.75% / panel 1.479、5.876、0.00%，量级与 Task 1 记录一致。

wgpu 终态 `WgpuAcceptanceTest`（`WgpuAcceptanceTest.kt`，与 Task 1 同一场景脚本；`createOffscreen` 在计时外，`surfaceCreated(wallpaper, 33)` 计时）：

| 指标 | wgpu 终态 summary（10:34 重启后复跑） | 最好一轮 summary | 是否达门槛 |
| --- | ---: | ---: | --- |
| init.medianMs | 1.119 | 0.959 | 是（远低于） |
| scroll.meanCpuMs | 5.094 | 3.786 | **否**（>2.433） |
| scroll.p95Ms | 22.468 | 16.319 | **否**（>11.548） |
| scroll.over16.67Pct | 19.30 | 3.51 | **否**（>2.75） |
| panel.meanCpuMs | 4.813 | 3.678 | **否**（>2.014） |
| panel.p95Ms | 11.589 | 7.279 | **否**（>6.591） |
| panel.over16.67Pct | 2.22 | 1.11 | **否**（>1.00） |

全量 `connectedDebugAndroidTest` 同轮的 WgpuAcceptanceTest 值为 init 1.646 / scroll 4.795、24.554、15.79% / panel 4.230、9.720、1.11%，同样超门槛（波动大，不改变结论）。

**结论：性能门槛未通过，按 `tasks/plan.md`「任何不达标不得收尾」，Task 17 不能判为完成。** 已做的优化（帧级顶点缓冲复用、五个 uniform arena 共享一次上传、scissor 去重、移除每帧 `device.poll` 等）把 scroll meanCpu 从约 5.4–6.8 ms 降到约 3.8–5.1 ms，但相对 2.317 ms 基线仍约 1.6–2.2 倍，p95 与超 16.67 ms 占比同步超标；init 已大幅优于基线。数值在不同轮次有 20–30% 波动（已复跑多轮），即便取最好一轮也不达标。未解决风险：wgpu GL 后端的每帧提交/驱动调用固定开销（submit 本身约 3 ms 量级）仍是主要差距，需后续评估（例如减少 pass/draw 数或调整渲染后端），不应把本记录视为通过。

### 构建、静态检查与签名

- `cargo fmt --check`：通过（无输出）。
- `cargo clippy --all-targets`：通过，无告警。
- `cargo test`：13 个 unit + 1 个 integration 全过（0 failed）。
- `assembleDebug`（4 ABI）：成功，`app-debug.apk` 35,391,065 B。相对接入前 10,766,429 B：+24,624,636 B（+228.72%）。
- `assembleRelease`（arm64-v8a, armeabi-v7a）：成功，`app-release.apk` 10,831,678 B。相对接入前 3,271,198 B：+7,560,480 B（+231.12%）。
- Release 签名：`apksigner verify --verbose --print-certs`：v2=true、v3=true、v1=false、v3.1=false；Signer #1 CN=Hydrogen，证书 SHA-256 `ffa9c2ce16a080951f222e6b3b5fcb74462326eead382d161f9082d8494116c0`。
- `zipalign -c -P 16 -v 4 app-release.apk`：`Verification successful`（16 KiB 对齐通过）。
- 最终 APK SHA-256：debug `69D1E6C5004F6AE9EB85927B17728A0746A4D739FD361FBF5DE1E53110CF39B4`；release `BE64F0FEA6CCAB52423165B965CB4A7725EDBF14FB6A29610E211334D49F291F`。
- 仪器测试：全量 `connectedDebugAndroidTest` 32 项（17 个 suite）全部通过（tests=32 failures=0 errors=0 skipped=0，96.095 s）。其中 `NativeRendererTest` 8 项、`WgpuPhaseTwoParityTest` 2 项、`WgpuAcceptanceTest` 1 项、其余为原有数据/导航/纹理/生命周期用例。`RenderBaselineTest` 2 项随 EGL 基线脚本删除，新增 `WgpuAcceptanceTest` 1 项，总数从 33 降至 32。
- 设备覆盖：仅 MuMu Android 12 API 32 x86_64 模拟器（与 Task 1 基线同设备）；无真实 TV 设备/其他 API 级别的本轮实测，属遗留风险。

### 遗留事项

1. **性能门槛未通过（阻断收尾）**：见上表；`tasks/todo.md` Task 17 的「性能：达到已确认的性能门槛」未勾选，Checkpoint Complete 不能判定。
2. 未做真实 ARM 设备性能复测；Release 只做了构建与签名/对齐静态检查。
3. 重启模拟器后性能数字波动较大；应在稳定空载条件下复测并与同机 Phase 0 复测同轮对比。
