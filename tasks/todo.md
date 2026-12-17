# 视觉参数统一与描边抗锯齿任务清单（方案 4）

实施计划与架构决策见 [plan.md](./plan.md)。每个任务完成即勾选本清单，并在 Checkpoint 处停下来复核。

## Phase 1: 渲染基础参数统一

## Task 1: 玻璃模糊与透镜参数改用设计单位

**Description:** 将 `GlassParams.density` 改名为 `unit`，`glass.rs` 的 `BLUR_RADIUS_DP`、`LENS_HEIGHT_DP`、`LENS_AMOUNT_DP` 改用 `p.unit`；Dock（`scene/dock.rs`）、浮层（`scene/pages.rs`）与顶栏（`scene/topbar.rs`）的 `GlassParams` 构造处传入 `l.unit`。`LENS_HEIGHT_LIMIT` 比例上限保持不变，继续钳制小尺寸面板的折射高度。

**Acceptance criteria:**
- [ ] `GlassParams` 与 `glass.rs` 中不再出现 `density`；模糊半径 = `12 × unit`，透镜折射高度 = `22 × unit` 且不超过面板高度的 30%
- [ ] Dock、快捷设置/选项面板、顶部栏玻璃参数构造均传 `l.unit`；三档模糊回退逻辑不变
- [ ] 模拟器 1920 × 1080 / density 2.75 下 Dock 模糊半径由 33px 降至 18px，面板玻璃仍清晰可读

**Verification:**
- [ ] Tests pass: `cd android/native; cargo test`
- [ ] Build succeeds: `cargo clippy --all-targets`；Android 目标 `cargo ndk --platform 24 -t x86_64 clippy --all-targets --locked`；`cd android; .\gradlew.bat assembleDebug -PabiFilters=x86_64`
- [ ] Manual check: 安装 APK，截取首页 Dock、快速设置面板、顶栏截图，与改动前对比玻璃模糊与折射观感

**Dependencies:** None

**Files likely touched:**
- `android/native/src/android/render/glass.rs`
- `android/native/src/android/render/scene/dock.rs`
- `android/native/src/android/render/scene/pages.rs`
- `android/native/src/android/render/scene/topbar.rs`

**Estimated scope:** Small（4 个文件）

## Task 2: 磁贴阴影、边缘与透视改用设计单位并补全边缘抗锯齿

**Description:** 把磁贴渲染中剩余的 `density` 统一为 `unit`：`TileUniform` 字段与 `tile.wgsl` 中的图标抬升位移改名使用 `unit`；`TilePainter::draw` 只接收 `unit`，`bake_face`/`bake_shadow`、阴影模糊与偏移、静止/抬升边缘宽度、倾斜透视距离全部按 `unit` 计算。抽出共享的 3-band 描边辅助函数（1 屏幕 px 羽化），为静止/抬升边缘补上内缘与外缘羽化，并让焦点环复用同一函数（按 `1 / tile.scale.value` 补偿聚焦缩放）。Dock 与网格调用处改为只传 `l.unit`。

**Acceptance criteria:**
- [ ] `tile.rs`、`tile.wgsl`、`uniform.rs` 与调用处不再有磁贴渲染相关的 `density` 引用；`TileUniform` 偏移断言更新为 `unit` 字段且 64 B 布局不变
- [ ] 阴影模糊/偏移、静止/抬升边缘宽度、透视距离、图标抬升位移均乘 `unit`；模拟器上磁贴阴影偏移由 27.5px 降至 15px，边缘描边由 1.4/2.75px 降至 0.75/1.5px
- [ ] 静止/抬升边缘带两端有 1 屏幕 px 羽化；焦点环几何、颜色与 1px 羽化与之前一致

**Verification:**
- [ ] Tests pass: `cd android/native; cargo test`
- [ ] Build succeeds: clippy host + Android 目标；`cd android; .\gradlew.bat assembleDebug -PabiFilters=x86_64`
- [ ] Manual check: 模拟器首页聚焦磁贴截图放大核对焦点环、内缘描边与阴影；打开应用库核对网格磁贴

**Dependencies:** None（与 Task 1 均修改 `scene/dock.rs`，按顺序执行）

**Files likely touched:**
- `android/native/src/android/render/tile.rs`
- `android/native/src/android/render/shaders/tile.wgsl`
- `android/native/src/android/render/gpu/uniform.rs`
- `android/native/src/android/render/scene/dock.rs`
- `android/native/src/android/render/grid.rs`

**Estimated scope:** Medium（5 个文件）

## Task 3: 网格入场与轻推位移改用设计单位

**Description:** 网格入场上升距离 `GRID_RISE_DP` 由 `l.density` 改为 `l.unit`；`GridItem::push_y` 与 `Tile::push` 弹簧仍以设计 dp 存储，应用到坐标时分别乘 `l.unit`（`r.y += item.push_y.value * l.unit`、`batch.transform` 的 shift 使用 `tile.push.value * unit`）。

**Acceptance criteria:**
- [ ] `grid.rs` 中 `GRID_RISE_DP` 不再乘 `l.density`；网格入场位移在模拟器上为 24px（16 × 1.5）
- [ ] 轻推位移在模拟器上为 21px（14 × 1.5），不再固定 14px；弹簧时长与曲线不变

**Verification:**
- [ ] Tests pass: `cd android/native; cargo test`
- [ ] Build succeeds: clippy host + Android 目标；`cd android; .\gradlew.bat assembleDebug -PabiFilters=x86_64`
- [ ] Manual check: 模拟器进入应用库观察入场动画；在 Dock 首项按左键触发轻推，确认位移约为 21px

**Dependencies:** Task 2（`tile.rs` 的 `push` 应用依赖 Task 2 的 `unit` 参数）

**Files likely touched:**
- `android/native/src/android/render/grid.rs`
- `android/native/src/android/render/tile.rs`

**Estimated scope:** Small（2 个文件）

## Checkpoint: Phase 1

- [ ] `cargo fmt --check`、`cargo test`、`cargo clippy --all-targets` 通过
- [ ] Android 目标 clippy 仅剩既有 4 条告警
- [ ] x86_64 Debug APK 构建并安装到模拟器，首页/应用库/快速设置/选项面板截图核对无明显回归

## Phase 2: 描边抗锯齿与阴影/高光统一

## Task 4: 圆角描边抗锯齿与面板高光改用设计单位

**Description:** 修改 `panels.rs`：`round_box` 的描边改为 3 条 band 的 1px 羽化（内缘从 `-width - 0.5` 渐入、外缘 `-0.5..0.5` 渐出，50% 覆盖保持在 `-width` 与 `0`），使快速设置卡片、选项列表聚焦行、状态条圆角描边内缘不再硬切；`panel_rim` 同样改为 3 条带内外羽化的高光带，宽度改为 `GLASS_RIM_WIDTH_DP * unit`；`panel_rim`/`draw_panel` 参数由 `density` 改名为 `unit`，Dock 过渡、浮层与选项预览调用处传 `l.unit`。

**Acceptance criteria:**
- [ ] 圆角描边内外缘各有 1 屏幕 px 羽化；模拟器选项面板聚焦行与快速设置聚焦卡片的像素剖面中，内缘存在 0 < α < 1 的过渡像素
- [ ] `panel_rim` 宽度 = `1.0 × unit`（模拟器 1.5px，原 2.75px）；`panels.rs` 与调用处不再传 `l.density`
- [ ] 所有 `round_box` 使用方（快速设置卡片、状态条、选项/编辑列表行、滚动条）除内缘更平滑外无几何变化

**Verification:**
- [ ] Tests pass: `cd android/native; cargo test`
- [ ] Build succeeds: clippy host + Android 目标；`cd android; .\gradlew.bat assembleDebug -PabiFilters=x86_64`
- [ ] Manual check: 模拟器打开快速设置与“模糊效果”选项面板截图，放大核对圆角描边内外缘与面板高光

**Dependencies:** Task 1（Dock 过渡已传 `unit`；无硬依赖，顺序执行）

**Files likely touched:**
- `android/native/src/android/render/panels.rs`
- `android/native/src/android/render/scene/dock.rs`
- `android/native/src/android/render/scene/pages.rs`
- `android/native/src/android/render/scene/settings.rs`
- `android/native/src/android/render/panels/options.rs`

**Estimated scope:** Medium（5 个文件）

## Task 5: Dock、顶栏与浮层阴影及玻璃外缘高光改用设计单位

**Description:** `scene.rs` 的 `rim()` 参数改名 `unit`，宽度改为 `GLASS_RIM_WIDTH_DP * unit`，顶栏与 Dock 调用处传 `l.unit`；`scene/dock.rs` 的 `dock_shadows` offset/spread 乘 `unit`；`scene/pages.rs` 的 `overlay_shadow` offset/spread 乘 `unit`，Dock 过渡、浮层与设置面板调用处传 `l.unit`。

**Acceptance criteria:**
- [ ] `scene.rs`、`scene/dock.rs`、`scene/pages.rs`、`scene/settings.rs`、`chrome.rs` 中阴影 offset/spread 与玻璃高光宽度均不再乘 `density`
- [ ] 模拟器上 Dock 阴影 spread 由 44/82.5px 降为 24/45px，浮层阴影 spread 由 99px 降为 54px，玻璃高光宽度由 2.75px 降为 1.5px
- [ ] `rim()` 的渐变分段与透明度参数不变

**Verification:**
- [ ] Tests pass: `cd android/native; cargo test`
- [ ] Build succeeds: clippy host + Android 目标；`cd android; .\gradlew.bat assembleDebug -PabiFilters=x86_64`
- [ ] Manual check: 模拟器首页（Dock 与顶栏玻璃）及快速设置/选项面板截图核对阴影范围和玻璃边缘高光

**Dependencies:** Task 4（`panel_rim` 调用处已在 Task 4 改为 `unit`）

**Files likely touched:**
- `android/native/src/android/render/scene.rs`
- `android/native/src/android/render/chrome.rs`
- `android/native/src/android/render/scene/dock.rs`
- `android/native/src/android/render/scene/pages.rs`
- `android/native/src/android/render/scene/settings.rs`

**Estimated scope:** Medium（5 个文件）

## Task 6: 顶部栏焦点环粗细调整

**Description:** 将 `effects::TOP_BAR_RING_WIDTH_DP` 由 3.0 调整为 2.0 设计 dp（占 42 设计 dp 顶部胶囊高度约 4.8%，与列表 3.8%、磁贴 3.3% 接近）；快捷设置卡片 `QUICK_RING_WIDTH_DP` 保持 3.0。

**Acceptance criteria:**
- [ ] 顶部栏时钟/设置胶囊聚焦环宽度为 2.0 设计 dp（模拟器约 2 × 1.5 × 1.06 ≈ 3.2px，原约 4.3px）
- [ ] 其他焦点环常量不变

**Verification:**
- [ ] Tests pass: `cd android/native; cargo test`
- [ ] Build succeeds: `cd android; .\gradlew.bat assembleDebug -PabiFilters=x86_64`
- [ ] Manual check: 模拟器首页按上键聚焦顶栏，截图核对设置按钮圆环粗细

**Dependencies:** Task 5（同改 `chrome.rs`，顺序执行）

**Files likely touched:**
- `android/native/src/android/theme/effects.rs`

**Estimated scope:** XS（1 个文件）

## Checkpoint: Phase 2

- [ ] 圆角描边内缘出现 1 px 羽化（像素剖面含半透明过渡像素）
- [ ] 全仓库仅剩触摸阈值与 `Layout` 自身按 `density` 换算
- [ ] 顶部栏焦点环截图比例与磁贴/列表焦点环接近

## Phase 3: 基线重建与验收

## Task 7: 重新生成参考帧基线并更新测试说明

**Description:** Task 1–6 改变了玻璃模糊/透镜、磁贴阴影与边缘、Dock/面板阴影、玻璃高光、顶部栏焦点环等画面，重新生成 `wgpu-baseline-manifest.txt` 的 45 张参考帧哈希（42 张 480 × 270 × 三档模糊 + 3 张 1280 × 720）。沿用上次流程：临时让 `WgpuPhaseTwoParityTest` 把 `compareBytes` 的输入写入设备 `/sdcard/Download/wgpu-baseline/rebaseline/`，运行该测试类拉取 45 张帧并计算 SHA-256，更新清单后还原测试文件（仅保留 KDoc 说明更新）。

**Acceptance criteria:**
- [ ] 清单 45 行格式与顺序保持不变，仅哈希更新（无增删帧）
- [ ] `WgpuPhaseTwoParityTest.kt` 中无临时捕获代码，KDoc 说明同步为本次调整
- [ ] `WgpuPhaseTwoParityTest`、`GlassTierParityTest`、`TileBakeTest` 全部通过

**Verification:**
- [ ] Tests pass: `cd android; .\gradlew.bat connectedDebugAndroidTest -PabiFilters=x86_64`（全量 34 项）
- [ ] Build succeeds: `cd android; .\gradlew.bat assembleDebugAndroidTest -PabiFilters=x86_64`
- [ ] Manual check: 对比清单变更统计（无焦点框/玻璃/阴影的帧按实际结果保持不变或变化）

**Dependencies:** Tasks 1–6

**Files likely touched:**
- `android/app/src/androidTest/assets/wgpu-baseline-manifest.txt`
- `android/app/src/androidTest/java/com/hydrogen/launcher/render/WgpuPhaseTwoParityTest.kt`

**Estimated scope:** Small（2 个文件）

## Task 8: 最终验收并提交 Git

**Description:** 确认 `git status` 仅含本次相关修改，执行最终检查与全量仪器测试，按 AGENTS.md 用中文 Conventional Commit 提交（如 `fix: 统一视觉参数缩放基准并补全描边抗锯齿`），提交信息末尾附 `Co-Authored-By: Claude Code <noreply@anthropic.com>`。

**Acceptance criteria:**
- [ ] 工作区干净，无未提交的临时文件或调试代码
- [ ] 所有检查通过，Android 目标 clippy 仅剩既有告警
- [ ] 提交信息符合 Conventional Commits 且只包含计划内文件

**Verification:**
- [ ] Tests pass: `cd android/native; cargo test`；`cd android; .\gradlew.bat connectedDebugAndroidTest -PabiFilters=x86_64`
- [ ] Build succeeds: `cargo fmt --check`、`cargo clippy --all-targets`、`assembleDebug -PabiFilters=x86_64`
- [ ] Manual check: `git show --stat HEAD` 仅包含计划内文件

**Dependencies:** Task 7

**Files likely touched:**
- 计划内全部修改文件

**Estimated scope:** Small（提交与验收）

## Checkpoint: Complete

- [ ] 全量 `connectedDebugAndroidTest` 34 项通过
- [ ] 45 张参考帧哈希已更新且与测试一致
- [ ] 工作区仅包含本次相关修改并已提交
