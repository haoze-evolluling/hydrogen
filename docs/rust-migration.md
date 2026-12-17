# Hydrogen Rust 迁移验收记录

> 注：本文记录 wgpu 迁移之前的历史状态，其中「GLES 3.0 渲染」字样均指已被 wgpu 渲染器取代的旧实现；当前架构见 [wgpu-migration.md](wgpu-migration.md)。

采用 Rust 核心与 Kotlin Android 适配层。Rust 负责图标与应用数据、GLES 3.0 渲染与焦点状态、桌面配置和备份规则、更新版本与安装包选择。Kotlin 负责 Activity 和 View 生命周期、系统服务、文件选择器、文字栅格化及无障碍节点。Gradle 负责编译、签名和打包 APK。

## 迁移时的验证结果

当前构建和测试命令见 [README](../README.md#构建)。

- Rust 主机测试 8 项通过。MuMu Android 12（API 32）x86_64 仪器测试 30 项通过，覆盖应用数据、逐像素图标比对、遥控器输入、应用库滚动、GL 上下文重建、备份恢复和更新解析。对照了 8 张 1600×900 页面截图。
- Debug 默认的四种 ABI、Debug 单 ABI 覆盖和 Release 默认的两种 ARM ABI 均完成构建。各 APK 在目标 ABI 下打包 `libhydrogen.so`，Release 通过签名和 16 KiB ZIP 对齐检查。
- 使用双 ARM Release APK 在 MuMu 的 ARM64 转译模式下确认了默认桌面、地球微光壁纸、游戏 Dock 场景和玻璃模糊偏好。

| 同一 MuMu 实例的 Debug 对照 | C++ 基线 | Rust |
| --- | ---: | ---: |
| 进程冷启动中位数，3 次测量 | 1,332 ms | 1,291 ms |
| 300×180 图标去底色中位数 | 0.56 ms | 0.67 ms |
| 600×360 图标去底色中位数 | 2.05 ms | 3.45 ms |
| 1200×720 图标去底色中位数 | 8.62 ms | 13.30 ms |
| 256×256 图标分析中位数 | 0.69 ms | 1.15 ms |

签名 Release APK 从 2.80 MB 增至 3.94 MB。ARM 真机回归仍待进行。GitHub API 在实测时返回限流，应用内实际下载和安装待验证。
