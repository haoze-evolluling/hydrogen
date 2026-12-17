# Implementation Plan: 视觉参数统一到设计单位并补全描边抗锯齿（方案 4）

来源：同类问题排查结论的方案 4（方案 1 + 方案 3）。现状依据：`android/native/src/android/render/**`、`android/native/src/android/theme/**`、`android/app/src/androidTest/**`、`README.md`。`docs/` 与旧 `tasks/` 已在 `3539ddb` 删除，本计划不恢复文档，新建 `tasks/` 仅用于记录本次计划。

## Overview

把除焦点框以外仍按设备密度 `density` 缩放（或完全未缩放）的视觉参数统一到设计单位 `unit = density × ui_scale`：网格入场与轻推位移、磁贴阴影/边缘/透视/图标抬升位移、Dock 与浮层阴影、玻璃模糊与透镜、玻璃边缘高光；同时补全圆角描边内缘与玻璃高光的抗锯齿，并把顶部栏焦点环从 3.0 调整为 2.0 设计 dp。完成后各效果相对界面元素的比例与 1280 × 720 基准一致，描边边缘统一为 1 屏幕 px 羽化。

不在范围：不改布局、交互状态机、配置格式与渲染管线结构；不改 `scene/input.rs` 的触摸拖拽阈值（沿用设备 dp 的平台约定）；不恢复已删除的 `docs/` 文档，也不处理 `README.md` 中指向已删除文档的链接；不调整快捷设置卡片焦点环宽度（3.0 设计 dp 占 108 设计 dp 卡片高度的 2.8%，与磁贴 3.3% 接近）。

**Definition of Done**：8 个任务的验收标准与全部 Checkpoint 勾满；`cargo fmt --check`、`cargo test`、`cargo clippy --all-targets`、Android 目标 clippy（仅剩既有 4 条告警）通过；x86_64 Debug 构建成功并在 MuMu 模拟器完成截图核对；45 张参考帧哈希重新生成；全量 `connectedDebugAndroidTest` 34 项通过；按 AGENTS.md 用中文 Conventional Commit 提交。

## Architecture Decisions

- **设计单位**：统一以 `Layout::unit = density × ui_scale` 换算设计 dp（1280 × 720、density 1.0 基准下为 1.0）。当前模拟器 1920 × 1080、density 2.75 下 `unit = 1.5`，`density / unit ≈ 1.83`，改为乘 `unit` 后相关效果相对界面缩小约 45%。
- **单位字段改名**：`GlassParams.density` 与 `TileUniform.density` 改名为 `unit`（Rust 与 WGSL 同步），避免同名不同义；`TilePainter::draw` 只接收 `unit`，不再同时传 `density` 与 `unit`。
- **抗锯齿**：描边统一使用 3 条 band 的 1 屏幕 px 羽化（50% 覆盖位于名义边界），磁贴内按 `1 / tile.scale.value` 补偿聚焦缩放；`panels.rs` 的 `round_box` 与 `panel_rim` 补齐内缘/外缘羽化，与 `chrome.rs::border`、`scene.rs::rim` 保持一致。
- **动效位移**：`Tile::push`、`GridItem::push_y` 等弹簧值保持设计 dp 语义，在应用到像素坐标时乘 `unit`（与 `GRID_LABEL_FOCUS_DROP` 经 `l.px` 换算的做法一致）。
- **顶部栏焦点环**：`TOP_BAR_RING_WIDTH_DP` 3.0 → 2.0（占 42 设计 dp 胶囊高度由 7.1% 降至 4.8%，接近列表 3.8% 与磁贴 3.3%）；`QUICK_RING_WIDTH_DP` 保持 3.0。
- **验证与基线**：Task 1–6 以 `cargo` 检查与模拟器截图验收；参考帧哈希在 Task 7 统一重建，中间阶段 `WgpuPhaseTwoParityTest` 预期失配，不作为门禁。
- **触摸阈值**：`scene/input.rs` 的 `density * 3.0` 为物理触摸容差，保留设备 dp。

## Task List

完整任务卡（验收标准、验证命令、依赖、文件、规模）见 [todo.md](./todo.md)。

### Phase 1: 渲染基础参数统一

- [ ] Task 1: 玻璃模糊与透镜参数改用设计单位
- [ ] Task 2: 磁贴阴影、边缘与透视改用设计单位并补全边缘抗锯齿
- [ ] Task 3: 网格入场与轻推位移改用设计单位

### Checkpoint: Phase 1

- [ ] `cargo fmt --check`、`cargo test`、`cargo clippy --all-targets` 通过
- [ ] Android 目标 clippy 仅剩既有 4 条告警
- [ ] x86_64 Debug APK 构建并安装到模拟器，首页/应用库/快速设置/选项面板截图核对无明显回归

### Phase 2: 描边抗锯齿与阴影/高光统一

- [ ] Task 4: 圆角描边抗锯齿与面板高光改用设计单位
- [ ] Task 5: Dock、顶栏与浮层阴影及玻璃外缘高光改用设计单位
- [ ] Task 6: 顶部栏焦点环粗细调整

### Checkpoint: Phase 2

- [ ] 圆角描边内缘出现 1 px 羽化（像素剖面含半透明过渡像素）
- [ ] 全仓库仅剩触摸阈值与 `Layout` 自身按 `density` 换算
- [ ] 顶部栏焦点环截图比例与磁贴/列表焦点环接近

### Phase 3: 基线重建与验收

- [ ] Task 7: 重新生成参考帧基线并更新测试说明
- [ ] Task 8: 最终验收并提交 Git

### Checkpoint: Complete

- [ ] 全量 `connectedDebugAndroidTest` 34 项通过
- [ ] 45 张参考帧哈希已更新且与测试一致
- [ ] 工作区仅包含本次相关修改并已提交

## Risks and Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| 统一到设计单位后阴影/模糊/玻璃高光在模拟器上明显变轻，观感变化较大 | Med | 每完成一个任务在模拟器截图对比；如某个效果变弱过多，优先调整该主题常量而不是回退单位换算 |
| `TileUniform` / `GlassParams` 字段改名遗漏 WGSL 或调用点 | Med | 编译器与 `uniform.rs` 的偏移断言兜底；完成后全局搜索 `density` 引用 |
| `round_box` 描边羽化改变全部列表/卡片边框的像素覆盖 | Low | 50% 边界保持原位，仅内缘增加半像素过渡；用选项面板与快速设置截图核对 |
| 中间阶段参考帧测试失配 | Low | 明确 Task 7 统一重建 45 张哈希；之前不把该测试作为门禁 |
| 顶部栏环宽属于设计调整，可能不符合预期 | Low | 单独作为 Task 6，便于回退或微调常量 |

## Open Questions

- 无阻塞问题。可选确认：顶部栏焦点环目标宽度 2.0 设计 dp 是否合适（若偏细可改为 2.5）。
