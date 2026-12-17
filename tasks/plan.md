# Implementation Plan: 修复 ponytail-audit 审查发现

来源：`/ponytail-audit` 审查报告（12 项发现：3 必须修、7 应修、2 可选）。旧 `tasks/` 已在 `444c5f9` 删除且无未完成任务，本次新建 `tasks/` 仅记录本计划。

## Overview

按报告优先级修复：渲染稳定性（表面暂时不可用导致桌面退出、GPU 销毁跑在错误线程、文字栅格化挂起异常导致渲染线程死亡）、更新流程安全与健壮性、备份归档测试缺口、README 失效引用、磁贴位图常驻内存，以及 GPU 模块死代码与 Release 库中的测试专用代码。不改界面布局与交互，不新增依赖。

**Definition of Done**：全部 Task 的验收标准与 Checkpoint 勾满；`cargo fmt --check`、`cargo test --locked`、`cargo clippy --all-targets --locked`（主机）与 Android 目标 clippy 通过且告警不超过当前 4 条；`cd android && .\gradlew.bat assembleDebug -PabiFilters=x86_64` 构建成功；`.\gradlew.bat connectedDebugAndroidTest -PabiFilters=x86_64` 全量通过；Release 库不再导出测试专用探针符号；每个 Task 完成后按 AGENTS.md 用中文 Conventional Commit 单独提交。

## Architecture Decisions

- **帧失败分三类**：`已提交`、`本帧跳过`、`致命失败`。Outdated（重试一次后）、Timeout、Occluded、Lost 属于跳过：丢弃本帧命令、仅在状态变化时记录日志、照常返回 `frame_reply(action)`，不触发 `MainActivity.renderFailed()`；只有上下文缺失或录制阶段失败才返回 `-1`。Lost 依赖下一次 `SurfaceHolder` 回调重建，不在原生层自行重建 Surface。
- **渲染线程独占 Surface 生命周期**：`detach`、`NativeBridge.surfaceDestroyed()` 与 `quitSafely()` 都 post 到渲染线程按队列顺序执行；主线程只等待线程退出，不读写 `SurfaceRenderer` 字段。旧线程未退出前不启动第二个渲染线程。
- **文字/图标栅格化失败降级为缺图**：`text.rs` 在 JNI 调用失败或入口已有挂起异常时清理异常并记录，返回空图且不写入缓存；删除三处用 `exception_check()` 让整帧失败的逻辑。
- **更新流程一致收紧**：下载地址只接受 `https://`（Rust 与 Kotlin 一致）；无法解析的数字点标签返回 `Failed`；响应体 512 KB 上限；`checking` 用 `try/finally` 复位并保留 `CancellationException`。
- **磁贴位图按需加载（方案 A，见 Open Questions）**：`TileArt` 从携带位图改为携带磁贴缓存路径；网格与 Dock 在需要上传纹理时才通过 `cache::lookup` 解码；常驻位图数量受 64 项内存 LRU 与可见行约束，不随应用数线性增长。
- **测试专用 GPU 代码用 `#[cfg(debug_assertions)]` 隔离（见 Open Questions）**：设备测试跑 Debug APK（`cargo build` 开启 debug assertions），Release（`--release`）不包含探针、自检与离屏入口；不改 Gradle 构建参数。
- **文档只做删除**：`docs/` 是 `3539ddb` 主动删除的，本次删掉 README 中失效引用而不是恢复旧文档（见 Open Questions）。

## Task List

完整任务卡（验收标准、验证命令、依赖、文件、规模）见 [todo.md](./todo.md)。

### Phase 1: 渲染稳定性（Must fix）

- [ ] Task 1: 渲染线程独占 Surface 生命周期与 GPU 销毁
- [ ] Task 2: 表面暂时不可用只跳过本帧，不退出桌面
- [ ] Task 3: 文字/图标栅格化失败不再挂起 Java 异常

### Checkpoint: Phase 1

- [ ] `cargo fmt --check`、`cargo test --locked`、主机与 Android 目标 clippy 通过
- [ ] `./gradlew.bat assembleDebug -PabiFilters=x86_64` 成功
- [ ] `SurfaceLifecycleTest` 与全量 `connectedDebugAndroidTest` 通过
- [ ] 模拟器息屏/亮屏、切走再返回桌面，桌面不退出、画面恢复

### Phase 2: 更新流程、备份测试与文档（Should fix）

- [ ] Task 4: 更新地址仅限 HTTPS，非数字标签报错
- [ ] Task 5: 更新检查异常不卡死且响应体有界
- [ ] Task 6: 备份归档主机测试
- [ ] Task 7: 清理 README 失效 docs 引用

### Checkpoint: Phase 2

- [ ] `cargo test --locked` 通过且测试数量增加（update.rs 与 archive.rs 新增用例）
- [ ] 模拟器“检查更新”正常与失败路径可重试
- [ ] `grep -n "docs/" README.md` 无结果

### Phase 3: 内存与发布体积（Should fix + Nice to have）

- [ ] Task 8: 应用磁贴位图按需加载
- [ ] Task 9: 删除空实现的磁贴批次上传
- [ ] Task 10: 清理 GPU 死代码并移除模块级 allow
- [ ] Task 11: 将测试专用 GPU 探针与自检移出 Release
- [ ] Task 12: Dock 槽位上限单一来源

### Checkpoint: Phase 3

- [ ] 应用库加载后 Java 堆不随应用数线性增长，滚出滚回磁贴正常
- [ ] `gpu/mod.rs` 无 `#![allow(dead_code, unused_imports)]`，主机与 Android 目标 clippy 无 dead_code/unused 告警
- [ ] Release `libhydrogen.so` 不再导出 `SurfaceProbeNative_*`、`GpuPhaseOneNative_*` 符号
- [ ] dock 编辑器与校验共用 `desktop::MAX_DOCK_SLOTS`

### Checkpoint: Complete

- [ ] 全部验收标准勾满，所有 Task 已按中文 Conventional Commit 单独提交
- [ ] 全量 `connectedDebugAndroidTest` 通过

## Risks and Mitigations

| 风险 | 影响 | 缓解 |
|------|------|------|
| 跳帧后画面停在旧帧直到下一次成功呈现 | 中 | 连续模式保持 16 ms 调度；只在状态变化时记日志；模拟器息屏/亮屏与切换应用手工验证 |
| SurfaceLost 后系统不再回调 `SurfaceHolder`，画面持续跳过 | 中 | 记录警告；模拟器息屏/切换应用验证；若复现再补主动重建任务 |
| 渲染线程阻塞超过等待时间时 `surfaceDestroyed` 无法及时返回 | 中 | 超时后保留旧线程状态，排队任务完成后自行退出；不创建第二个渲染线程 |
| 按需解码在快速滚动时增加帧耗时 | 中 | 命中 64 项内存 LRU 时零解码；`LibraryScrollTest` 240 项滚动回归；必要时空闲帧预取相邻一行 |
| `#[cfg(debug_assertions)]` 隔离导致设备测试缺符号 | 低 | Debug 构建包含全部入口；全量 `connectedDebugAndroidTest` 回归 |
| 移除 `allow(dead_code)` 暴露更多未使用代码 | 低 | 同一任务内逐项删除或加 cfg，不重新加回 allow |
| 磁贴加载阶段仍会临时生成全部位图 | 低 | 本次只修常驻内存；峰值在加载结束即释放，作为后续优化（方案 B）记录 |

## Open Questions

1. **发现 5（磁贴内存）实现方案**：计划按 **A** 编写。
   - A（推荐）按路径懒加载：`TileArt` 只存缓存路径，网格上传时经 `cache::lookup` 从 LRU/磁盘解码。常驻内存有界，改动集中在数据契约与网格上传。
   - B 延迟生成：目录扫描不生成磁贴，首次可见时才由 painter 生成。启动更快，但首次滚动每张几十毫秒且要处理并发生成，改动最大。
   - C 仅缩小位图：不改结构，按网格单元尺寸缩小位图。改动最小，但内存仍随应用数线性增长。
2. **发现 9（测试代码移出 Release）隔离方式**：计划按 `#[cfg(debug_assertions)]` 编写。
   - `#[cfg(debug_assertions)]`（推荐）：零构建配置改动，Debug 设备测试照常可用。
   - cargo feature：Gradle 仅对 debug 变体传 `--features test-hooks`，更显式但要改 `build.gradle.kts` 的 `BuildRust`。
3. **发现 10（README 失效引用）**：计划按删除引用编写。
   - 删除引用（推荐）：`docs/` 已在 `3539ddb` 主动删除。
   - 恢复文档：从 git 历史取回三份文档，但可能再次过期。
