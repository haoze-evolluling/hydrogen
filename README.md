# Hydrogen

面向 Android TV 与电视盒子的第三方桌面启动器，视觉与交互参考 Apple tvOS：实景壁纸、横版圆角应用图标、玻璃质感 Dock 与细腻的焦点视差动画。

## 功能

- **沉浸式首页**：内置实景壁纸（慢速 Ken Burns 推镜），支持预览并应用本地图片，首屏只留壁纸、时钟与 Dock。
- **分时问候**：左上角按凌晨 / 早上 / 中午 / 下午 / 晚上显示对应问候语，同段内每 40 秒轮换一句；逗号后自动换行并缩小字号形成主副层次，下方附遥控器操作提示。
- **应用 Dock**：7 个 5:3 横版图标位，玻璃质感圆角底栏；焦点图标分层视差、光扫、缩放并显示对应名称。
- **应用库**：6 列 5:3 横版图标网格，支持方向键浏览与滚动、入场交错动画，也可以隐藏应用、按最近打开排序或更换应用封面。
- **快捷设置**：按菜单键、点击右上角设置按钮或 Dock 中的设置图标打开玻璃面板，可设置默认桌面、检查更新和调整桌面外观。
- **在线更新**：读取 GitHub Releases 的最新版本，在快捷设置内检查、下载并调起系统安装器；启动时静默检查，发现新版本在「检查更新」磁贴上提示。
- **待机时钟**：默认闲置 75 秒后进入，可自选间隔及壁纸或低亮度黑底样式。按任意键返回，点击右上角时钟可立即进入。
- **常用优先**：记录应用启动次数，Dock 自动优先排列常用应用。
- **Dock 场景**：家庭、观影和游戏场景分别保存 Dock 排列。
- **备份与恢复**：将桌面设置和自定义图片导出为 ZIP 文件，支持在另一台设备上恢复。
- **默认桌面提醒**：未设为默认桌面时顶部显示轻量提示；监听安装/卸载并自动刷新应用。
- **遥控器操作**：方向键导航、OK 启动、返回键回到桌面；绑定 HOME 后可作默认桌面。
- **原生渲染**：Rust 和 GLES 3.0 绘制各页面，使用弹簧动画，按 1280×720dp 设计等比缩放。

## 构建

构建需要 JDK 17+、Android SDK Platform 37、NDK 28.2.13676358、Rust 1.100.1 和 cargo-ndk 4.1.2。SDK 和 NDK 可通过 Android Studio 的 SDK Manager 安装。用 rustup 安装 Rust 工具链和四个 Android 目标。

```powershell
rustup toolchain install 1.100.1 --profile minimal --component rustfmt --component clippy
rustup target add --toolchain 1.100.1 aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android
cargo +1.100.1 install cargo-ndk --version 4.1.2 --locked
```

Debug APK 默认包含 `armeabi-v7a`、`arm64-v8a`、`x86` 和 `x86_64`。Release 默认编译 `arm64-v8a` 和 `armeabi-v7a`。用 `-PabiFilters=arm64-v8a,x86_64` 指定架构，或用 `-PabiFilters=all` 编译全部架构。运行设备需支持 GLES 3.0。

Gradle 工程位于 `android/`（Android Studio 请直接打开该目录）。推荐使用菜单式编译脚本（Debug / Release / Clean）：

```powershell
android\build_apk.bat
```

或手动构建：

```powershell
android\gradlew.bat -p android :app:assembleDebug
adb install -r android\app\build\outputs\apk\debug\app-debug.apk
adb shell cmd package set-home-activity com.hydrogen.launcher/.MainActivity
```

连接测试设备后，运行 `android\gradlew.bat -p android :app:connectedDebugAndroidTest` 验证桌面交互、应用数据、备份恢复和 GLES 渲染。

也可以手动安装调试包和测试包，再直接运行仪器测试。

```powershell
android\gradlew.bat -p android :app:assembleDebug :app:assembleDebugAndroidTest
adb install -r android\app\build\outputs\apk\debug\app-debug.apk
adb install -r -t android\app\build\outputs\apk\androidTest\debug\app-debug-androidTest.apk
adb shell am instrument -w com.hydrogen.launcher.test/androidx.test.runner.AndroidJUnitRunner
```

设备测试覆盖首页启动与系统返回、应用库滚动、壁纸预览、快捷设置、遥控器与触摸操作，以及 Dock 编辑后的焦点恢复。

在主机上运行 Rust 单元测试。

```powershell
Push-Location android/native
cargo test --locked
Pop-Location
```

Release 构建使用本地签名目录 `android/Hydrogen-keystore/`，其中包含密钥库 `hydrogen-release.jks` 与签名参数 `key.properties`（整个目录不随仓库提交，备份时一并复制即可）。APK 使用 v2 和 v3 签名。版本号统一在 `android/gradle.properties` 的 `hydrogen.versionName` / `hydrogen.versionCode` 中维护。

在线更新读取 GitHub 仓库的 latest Release。发布新版本时，先在 `android/gradle.properties` 提升版本号，构建 release APK，再以 `v<版本号>` 为标签创建 Release 并上传 `Hydrogen-release-v<版本号>.apk` 资产（多个 APK 时优先选用文件名含 `arm64-v8a` 的包）。

## 操作

| 按键 | 首页 | 应用库 |
| --- | --- | --- |
| ← / → | 切换 Dock 图标；右上角两按钮间移动 | 左右移动 |
| ↑ / ↓ | 在右上角按钮与 Dock 之间移动；在 Dock 上按 ↓ 打开全部应用 | 上下移动；在第一行按 ↑ 回到 Dock |
| OK | 打开应用或应用库；右上角时钟锁屏、设置按钮打开快捷设置 | 启动应用 |
| 返回 | 退出待机时钟 | 返回首页 |
| 菜单 | 打开快捷设置 | 打开应用菜单 |

## 个性化设置

| 想要做什么 | 操作入口 |
| --- | --- |
| 选择壁纸 | 快捷设置 → 壁纸 → 导入本地图片或内置图集。在预览中按 OK 应用，按返回键取消。 |
| 调整玻璃模糊 | 快捷设置 → 模糊效果。类模糊全版本可用，普通模糊需要 Android 12，高级模糊需要 Android 13。 |
| 调整待机时钟 | 快捷设置 → 待机时钟。选择闲置时间和显示样式，选择「手动开启」可关闭自动待机。 |
| 整理应用库 | 在应用上按菜单键或长按 OK 可隐藏应用。在「桌面管理 → 应用库设置」恢复隐藏或切换排序。「最近打开」根据从 Hydrogen 启动的应用排序。 |
| 更换应用封面 | 在应用菜单选择「更换封面」，确认 5:3 预览后应用。封面同时显示在该应用的 Dock 磁贴。 |
| 切换 Dock 场景 | 快捷设置 → 桌面管理 → Dock 场景。切换后长按 Dock 磁贴编辑当前场景。未编辑的场景沿用常用优先的自动排列。 |
| 跨设备恢复配置 | 快捷设置 → 桌面管理 → 备份与恢复。恢复使用当前版本导出的 ZIP（存储模式），会替换当前设置，尚未安装的应用占位在安装后重新可用。 |

本地图片导入和 ZIP 文件读写使用设备提供的文件选择器。已导入的图片存放在应用内，原文件移动后仍可显示。没有可用文件选择器时可使用内置图集。

内置「地球微光」取自 NASA / Reid Wiseman 的国际空间站照片，「土星环」取自 NASA / JPL-Caltech / Space Science Institute 的卡西尼号影像。两张图片为桌面裁切并转为 WebP。[地球微光原图](https://images.nasa.gov/details/iss040e090540) · [土星环原图](https://science.nasa.gov/photojournal/the-day-the-earth-smiled/)

## 结构

```
android/
├── native/
│   ├── src/
│   │   ├── pixels/          # 图标像素分析与处理
│   │   ├── geometry.rs      # 壁纸裁切与圆角几何
│   │   ├── desktop/         # 桌面配置和 ZIP 备份
│   │   ├── update.rs        # 版本比较与 APK 选择
│   │   └── android/
│   │       ├── data/       # 应用目录、磁贴生成与缓存、常用应用排行
│   │       └── render/     # GLES 场景、着色器、各页面与焦点状态
│   └── tests/              # Rust 主机测试
└── app/src/
    ├── main/java/com/hydrogen/launcher/
    │   ├── MainActivity.kt  # 沉浸式窗口、生命周期与 HOME 重置
    │   ├── render/          # GLSurfaceView、输入与无障碍、Canvas 文字栅格化
    │   └── data/            # Android 系统服务、文件选择和安装器适配
    └── androidTest/        # 渲染、配置备份与设备交互测试
```

整个桌面使用一个 `GLSurfaceView`。Kotlin 通过 JNI 调用 Rust 数据层和 GLES 渲染器，Gradle 通过 Cargo 构建 `libhydrogen.so` 并打包。内置壁纸位于 `android/app/src/main/assets/art/`，页面切换时保持固定。

## 环境

- Android Gradle Plugin 9.1.1 / Gradle 9.5.1 / Kotlin 2.4.20（AGP 内置集成）
- compileSdk 37，minSdk 24，targetSdk 36
- GLES 测试使用 API 24、32、33 的参数验证上下文重建后的渲染
