# Hydrogen 界面设计规范

Hydrogen 面向电视遥控器和触摸屏。桌面以连续壁纸为背景，Dock、顶部栏和浮层从其所在的壁纸区域取样。焦点通过描边、亮度和缩放表示，正文通过字号、字重和透明度建立层级。

## 参数入口

编译期主题位于 [`android/native/src/android/theme/`](../android/native/src/android/theme/)。修改参数后重新构建 APK。

| 文件 | 参数 | 单位 |
| --- | --- | --- |
| [`layout.rs`](../android/native/src/android/theme/layout.rs) | 视口、间距、尺寸、圆角和图标比例 | 设计 dp 或比例 |
| [`typography.rs`](../android/native/src/android/theme/typography.rs) | 字体族、字重、字号、字距、行高和文字阴影 | sp、字重、屏幕 px |
| [`color.rs`](../android/native/src/android/theme/color.rs) | 前景色、状态色、调色板、遮罩渐变和透明度 | RGB、ARGB 或 0–1 |
| [`effects.rs`](../android/native/src/android/theme/effects.rs) | 模糊、饱和度、对比度、折射、描边和阴影 | 设计 dp、设备 dp、比例或 0–1 |
| [`motion.rs`](../android/native/src/android/theme/motion.rs) | 过渡时长、弹簧和焦点缩放 | 按字段使用秒、毫秒或比例 |

设计 dp 以 1280 × 720 为基准，经视口缩放和设备密度换算。焦点框描边与间距按设计 dp 换算，使描边与组件的比例在不同设备密度下保持一致；焦点框的抗锯齿羽化固定为 1 屏幕 px。设备 dp 只乘设备密度，用于玻璃边缘发丝描边、模糊和部分阴影。字体保留 Android 的系统字形回退和字号缩放，文字阴影距离使用屏幕 px。素材颜色按 Android 位图 API 使用 ARGB。

## 组件默认值

| 组件 | 视觉规则 |
| --- | --- |
| Dock 与顶部栏 | 共用玻璃材质，暗化系数为 0.30。顶部按钮为胶囊形，Dock 延续磁贴的连续圆角。 |
| 快捷设置、选项面板和 Dock 编辑 | 外框圆角为 28 设计 dp，玻璃暗化系数为 0.82，常规遮罩透明度为 0.40。壁纸预览展示浮层外的壁纸。 |
| 选项和编辑操作行 | 面板内边距为 24 设计 dp，行内文字缩进为 16 设计 dp，行间距为 10 设计 dp，最小行高为 52 设计 dp，圆角为 14 设计 dp。行高随内容实测。 |
| 面板排版 | 列表标题为 19 sp、字重 600，操作文字为 15 sp、字重 500，导航提示为 11 sp、字重 400。 |
| 列表状态 | 默认填充和描边透明度为 0.05、0.12，聚焦时为 0.18、0.92。启用操作文字透明度为 0.94，禁用时为 0.43。 |
| 磁贴 | Dock、网格和通用磁贴位图共用 5:3 宽高比。布局和预加载尺寸使用同一视口缩放。聚焦磁贴绘制 2.5 设计 dp 的白色焦点环，距磁贴 4.5 设计 dp，不叠加暗色外描边。 |
| 图标 | 界面图标统一取自 Lucide（24 × 24 线性圆角描边），路径数据位于 [`icons.rs`](../android/native/src/android/render/icons.rs)，由 Android Canvas 栅格化为白色纹理，绘制时通过顶点色着色；许可声明见 [`THIRD_PARTY_NOTICES.md`](../THIRD_PARTY_NOTICES.md)。 |

玻璃色调可独立调整饱和度、对比度和暗化。默认饱和度为 1.5，对比度增益为 1.0。模糊的三个档位按平台能力回退，高级档位通过折射突出玻璃边缘。

## 修改样式

- 调整浮层圆角时编辑 `layout::panel::RADIUS`。面板绘制、玻璃折射和容器过渡均引用它。相同用途的组件优先复用现有参数。
- 调整焦点框粗细时编辑 `effects` 中的 `*_RING_WIDTH_DP`（设计 dp）；磁贴焦点环的间距与高亮在 `effects::tile` 中定义。
- 布局尺寸和文字测量应由组件提供给绘制、命中区域和无障碍节点。核对 RTL、大字体、明暗壁纸，以及默认、聚焦和禁用状态。
- 修改会写入磁贴磁盘缓存的位图样式时，递增 `effects::artwork::CACHE_REVISION`，使下次加载使用新样式生成位图。包专属配方、品牌图稿和用户壁纸作为素材输入，Android 启动窗口由 `Theme.Hydrogen` 管理。
