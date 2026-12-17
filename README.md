# Hydrogen

Hydrogen 是一款面向 Android TV 与电视盒子的桌面启动器（Launcher）。应用注册为系统的 HOME、LAUNCHER 与 LEANBACK_LAUNCHER 入口，可设为默认桌面。界面以遥控器操作为主，同时支持触摸屏。

项目采用 Rust 核心与 Kotlin Android 外壳的混合架构：应用目录、图标磁贴、wgpu 渲染、输入与焦点状态机、桌面配置模型、备份归档和更新版本解析由 Rust 实现，编译为 `libhydrogen.so`；Activity 与 View 生命周期、PackageManager 访问、文件选择器、文字栅格化、无障碍节点以及更新下载与安装由 Kotlin 实现。

版本号定义在 `android/gradle.properties`。

## 功能

### 桌面与 Dock

- 横向全屏、隐藏系统栏的沉浸式界面；启动时在专用渲染线程创建 wgpu 上下文，失败时提示并退出。
- 首页包含底部 Dock、按时段轮换的问候语、右上角时间与设置入口；未设为默认桌面时显示提示文字。
- Dock 最多 8 个槽位，可放置应用库、设置与任意已安装应用；应用库与设置槽位在同一个 Dock 中各至多出现一次。
- 长按 Dock 项打开编辑菜单：替换应用、添加应用、左移、右移、从 Dock 移除。应用库项不可替换或移除，Dock 至少保留 1 项，达到 8 项时不能继续添加。
- 提供三个 Dock 场景：家庭、观影、游戏，各自保存独立排列。未保存排列的场景按启动次数自动生成：应用库、最常用的 5 个应用、设置；未安装的应用自动跳过，保存的排列全部失效时回退到自动排列。
- 方向键移动焦点，OK 确认；菜单键打开快速设置；返回键关闭当前面板或回到首页。首页中从 Dock 按下方向键或点击空白区域可进入应用库。

### 应用库

- 6 列网格，可通过方向键或触摸拖动滚动；在首行按上方向键返回首页。
- 支持两种排序：默认顺序（第三方应用在前、系统应用在后，各组内按名称排序）与最近打开优先（按启动历史排序，未使用过的应用保持原顺序）。
- 长按 OK 或按菜单键打开所选应用的管理菜单：应用信息、更换封面、恢复默认封面、从应用库隐藏、应用库设置。
- 隐藏的应用不显示在应用库中，可在“桌面管理 > 应用库设置 > 恢复隐藏应用”中恢复。
- 扫描声明 `CATEGORY_LAUNCHER`、`CATEGORY_LEANBACK_LAUNCHER` 与 `CATEGORY_INFO` 的应用（部分电视应用仅以 INFO 声明入口），排除 Hydrogen 自身并按包名去重。
- 监听应用安装、卸载、替换与变更广播并刷新列表；替换过程中的中间事件会被忽略，避免出现短暂的空列表。
- 应用标签、图标与版本修订（APK 与分包路径的时间戳）写入索引缓存，未发生变化时复用缓存，发生变化时重新扫描并生成磁贴。

### 图标磁贴与封面

- 磁贴比例为 5:3。应用提供足够宽度的横幅时优先使用横幅，否则处理图标：自适应图标分离前景与背景图层；检测并去除纯色底板；对常见电视应用使用内置配方（渐变底色、白色化、保留原色、图层整合等）；无法识别的图标使用应用名首字母底板兜底。
- 磁贴由 Rust 生成并缓存：内存缓存与磁盘缓存两级，缓存键包含包名、版本修订、目标宽度与资源键（语言、密度、UI 模式）。
- 磁盘缓存异步写入，按修改时间清理最旧条目，上限为 200 项或 64 MB。
- 自定义封面以 JPEG 保存为 640×384（5:3），在 Dock 与应用库中统一使用，可随时恢复默认封面。

### 壁纸与模糊效果

- 内置壁纸：海岸列车（coast，默认）与必应每日壁纸（bing）。必应壁纸按系统语言选择图片源：中文系统使用中国必应，其他语言使用国际必应。
- 必应壁纸选中后下载当天图片并缓存；默认开启每日自动更新，启动或回到桌面时若缓存超过 6 小时会在后台拉取新图并淡入切换，可在壁纸面板关闭自动更新，也可随时手动“刷新必应壁纸”。下载失败时继续使用缓存；没有缓存时显示默认壁纸。
- 可从设备或 U 盘导入本地图片：读取时按 EXIF 方向校正，长边限制为 2048 像素，按 5:3 中心裁剪封面，压平为不透明 JPEG；应用前可预览，也可恢复默认壁纸。
- 壁纸会随焦点与页面变化产生缩放和位移；面板的玻璃效果从同一壁纸区域取样，保证视觉连续。
- 模糊效果分为三档：类模糊（Android 7.0+，颜色近似）、普通模糊（Android 12 / API 31+）、高级模糊（Android 13 / API 33+）。设备不支持所选档位时按“高级 → 普通 → 类模糊”回退，设置面板中不可用的档位置灰。
- 面板、浮层与设置卡片使用玻璃裁剪、模糊与高光着色器绘制。

### 待机时钟

- 闲置时间可选 30 秒、1 分钟、75 秒（默认）、3 分钟、5 分钟或手动。
- 超时后自动进入待机时钟；也可点击右上角时间手动进入。
- 提供壁纸时钟与低亮度黑底时钟两种样式，待机时显示当前时间与日期，按任意键或触摸唤醒。

### 应用更新

- 从 GitHub Releases 检查最新版本，仓库地址为 `haoze-evolluling/hydrogen`。
- 启动首帧后静默检查一次；距上次成功检查不足 6 小时时跳过，检查失败不更新时间戳，下次启动可重试。
- 设置面板中的“检查更新”可手动触发；状态包括检查中、已是最新、发现新版本、下载中、已下载与失败。下载时显示进度，发现新版本时显示首行更新说明。
- 版本号按数字点分段比较，忽略 `v` 前缀与预发布后缀；选择安装包时优先名称包含 `arm64-v8a` 的 APK，否则使用第一个 APK。
- 下载写入应用私有目录，先写 `.part` 临时文件，字节数完整后原子重命名；安装前校验 APK 包名与当前应用一致，再通过 FileProvider 交给系统安装器。
- 需要 `INTERNET` 与 `REQUEST_INSTALL_PACKAGES` 权限，实际安装由系统安装器确认。

### 系统集成与无障碍

- 注册 HOME、LAUNCHER 与 LEANBACK_LAUNCHER，作为桌面时使用 `singleTask` 启动模式，固定横屏，并在常见配置变化时避免重建。
- 每次回到前台检测当前是否为默认桌面，未设置时在首页显示提示。
- 分辨率、密度、语言或 UI 模式变化时，按新的磁贴宽度重新加载应用并预生成图标。
- 界面图标统一取自 Lucide（ISC 许可），由 Rust 内嵌路径数据、Kotlin `TextRasterizer` 经 Android Canvas 栅格化为纹理并缓存。
- 通过 `ExploreByTouchHelper` 暴露虚拟无障碍节点，覆盖问候语、时间、设置按钮、Dock 图标、网格项与设置行；支持无障碍点击与长按，节点几何与绘制、命中测试共用同一套数据。
- 界面文案为中文，文本方向与对齐跟随系统布局方向，应用名称跟随系统语言。

## 技术架构

界面参数和组件规范见 [UI 设计规范](docs/ui-design.md)。

### 分层与职责

| 层 | 主要位置 | 职责 |
| --- | --- | --- |
| Kotlin 外壳 | `android/app` | Activity 与 View 生命周期、SurfaceView 宿主与专用渲染线程、JNI 调用、PackageManager 封装、文件选择与备份导入导出流程、文字栅格化、无障碍节点、更新网络请求与安装器交接 |
| Rust 核心 | `android/native` | 应用目录扫描与索引缓存、图标磁贴生成与缓存、wgpu 渲染器与 WGSL 着色器、焦点与输入状态机、页面路由、桌面配置模型与校验、备份 ZIP 读写、GitHub Release 解析与版本比较、像素分析 |
| JNI 边界 | `NativeBridge`、`NativeData`、`NativeDesktop`、`ReleaseDocument` | Kotlin 调用原生方法；Rust 在需要时回调 `AndroidData`、`AndroidTileCanvas`、`TextRasterizer` 与 `NativeTile` 完成平台操作 |

### 运行流程

- 启动：`MainActivity` 创建 `LauncherView`（SurfaceView，专用渲染线程在 Surface 就绪后创建 wgpu 上下文）。应用列表由 `AppRepository` 在 IO 线程通过 `NativeData.load` 加载；Rust 经 `AndroidData` 查询 PackageManager，经 `AndroidTileCanvas` 完成图标栅格化与裁剪，生成磁贴后组装为 `AppItem` 数组返回。
- 快照：Kotlin 将应用、Dock、应用库与封面组合为 `NativeSnapshot`，连同设置面板数据 `NativeOptions` 一起投递到渲染线程；Rust 上传纹理并保存当前状态。
- 输入：按键、触摸与无障碍点击事件经队列投递到渲染线程，由 Rust 的焦点和页面状态机处理。Rust 以位打包的整数返回结果（动作、索引、待机标志与编辑来源），Kotlin 据此启动应用、修改 Dock、打开系统设置或文件选择器等。
- 渲染：Rust 每帧使用 wgpu 绘制壁纸、Dock、网格、面板与玻璃效果。文字由 Kotlin 的 `TextRasterizer` 使用 Android `StaticLayout` 栅格化为位图，Rust 缓存纹理并绘制；时钟每分钟刷新。
- 配置：Rust 负责桌面配置的校验、序列化与迁移，Kotlin 使用 `AtomicFile` 原子写入 `desktop.json`。备份与恢复由 Rust 生成、解析 ZIP，Kotlin 负责系统文件选择与图稿落盘。
- 更新：Kotlin 使用 `HttpURLConnection` 检查与下载，Rust 解析 Release JSON 并比较版本，安装由系统安装器完成。

## 目录结构

```text
hydrogen/
├── android/
│   ├── app/                              Android 应用模块
│   │   ├── src/main/java/com/hydrogen/launcher/
│   │   │   ├── MainActivity.kt           Activity 入口、应用重扫、默认桌面检测
│   │   │   ├── data/                     应用数据、桌面配置与存储、图稿、更新
│   │   │   └── render/                   SurfaceView 宿主、JNI 桥、设置流程、无障碍
│   │   ├── src/main/assets/art/          内置壁纸
│   │   ├── src/main/res/                 图标、横幅、主题与字符串
│   │   ├── src/androidTest/              设备仪器测试
│   │   └── build.gradle.kts              构建变体、签名、Rust 构建、APK 归档
│   ├── native/                           Rust crate，产物为 libhydrogen.so
│   │   ├── src/desktop.rs                桌面配置模型、校验与排序规则
│   │   ├── src/desktop/archive.rs        备份 ZIP 导出与解包
│   │   ├── src/update.rs                 Release JSON 解析与版本比较
│   │   ├── src/pixels/                   图标底板、裁剪等像素分析
│   │   ├── src/geometry.rs               布局几何与壁纸裁剪
│   │   ├── src/android/                  JNI 入口、应用目录、磁贴绘制、wgpu 渲染
│   │   └── tests/                        主机测试
│   ├── build_apk.bat                     交互式 APK 构建脚本
│   ├── gradle.properties                 版本号单一来源
│   ├── gradlew / gradlew.bat             Gradle Wrapper（9.5.1）
│   └── settings.gradle.kts
├── artwork/                              项目美术资源
├── docs/rust-migration.md                Rust 迁移与验收记录
├── AGENTS.md                             开发约定
├── THIRD_PARTY_NOTICES.md                第三方图标库许可声明
├── LICENSE                               GPL-3.0
└── README.md
```

## 构建

### 环境要求

- JDK 17 或更高版本。
- Android SDK：`compileSdk 37`、`targetSdk 36`、`minSdk 24`，NDK `28.2.13676358`。在 `android/local.properties` 中配置 `sdk.dir`（该文件不提交），或设置 `ANDROID_HOME`。
- Rust `1.100.1`（由 `android/native/rust-toolchain.toml` 指定，包含 rustfmt 与 clippy）。
- `cargo-ndk` 已加入 PATH；构建全部 ABI 时还需通过 rustup 安装 `aarch64-linux-android`、`armv7-linux-androideabi`、`i686-linux-android`、`x86_64-linux-android` 目标。
- Gradle 由 Wrapper 自动下载（9.5.1）；构建使用 AGP 9.1.1 与 Kotlin 2.4.20。

可直接用 Android Studio 打开 `android/` 目录。Gradle 会为每个变体调用 `cargo ndk` 编译 Rust 并把生成的 `jniLibs` 打包进 APK；Rust 侧使用 wgpu 31.0.1 的 GL 后端与 WGSL 着色器（着色器在编译时嵌入）。

### 构建命令

```powershell
cd android
.\gradlew.bat assembleDebug
```

```powershell
cd android
.\gradlew.bat assembleRelease
```

默认 ABI：

- Debug：`arm64-v8a`、`armeabi-v7a`、`x86`、`x86_64`，便于在模拟器上运行设备测试。
- Release：`arm64-v8a`、`armeabi-v7a`。

可用 `-PabiFilters=arm64-v8a,x86_64` 指定 ABI，或用 `-PabiFilters=all` 构建全部支持的目标。

### 签名配置

Release 必须配置签名，否则构建在 `preReleaseBuild` 阶段报错。签名信息有两种来源：

- `android/Hydrogen-keystore/key.properties`，包含 `storeFile`、`storePassword`、`keyAlias`、`keyPassword`。`storeFile` 可为相对 `key.properties` 所在目录、`android/` 根目录或 `app/` 目录的路径。密钥库目录已被 `.gitignore` 忽略。
- 环境变量 `HYDROGEN_KEYSTORE_FILE`、`HYDROGEN_KEYSTORE_PASSWORD`、`HYDROGEN_KEY_ALIAS`、`HYDROGEN_KEY_PASSWORD`。

签名启用 V2 与 V3 方案，关闭 V1。Debug 变体在存在 Release 签名时默认使用 Release 密钥签名，可用 `-PsignDebugWithRelease=false` 改用调试密钥。

### 版本与产物

- 版本号统一在 `android/gradle.properties` 中维护：`hydrogen.versionName` 与 `hydrogen.versionCode`；`build_apk.bat` 也读取该版本号。
- 原始产物位于 `android/app/build/outputs/apk/<debug|release>/`。
- 构建完成后会自动复制带版本号的副本到 `android/app/build/outputs/apk/versioned/<debug|release>/`，文件名为 `Hydrogen-<type>-v<version>.apk`。
- Release 变体启用 R8 混淆与资源收缩。

### 交互式构建脚本

`android/build_apk.bat` 提供菜单式构建：

- `1`：Debug + 调试密钥。
- `2`：Debug + Release 密钥。
- `3`：Release + Release 密钥（默认选项）。
- `4`：执行 `gradlew clean`。
- `0`：退出。

脚本需在 `android/` 目录运行，会检查 JDK、工程结构与签名配置，并在成功后打印 APK 路径、大小、版本与签名证书信息。

## 运行与调试

1. 安装 APK：`adb install -r android/app/build/outputs/apk/debug/app-debug.apk`（或对应的 Release 包）。
2. 回到系统桌面或在系统设置中选择默认桌面，将 Hydrogen 设为 HOME 应用。
3. 使用遥控器方向键、OK、菜单键与返回键操作，也可直接触摸屏幕。

调试要点：

- 设备需支持 wgpu 的 GL 后端；无法创建 GPU 上下文时提示“无法启动桌面渲染”并退出。
- 日志标签：`HydrogenRender`（渲染与 GPU 错误）、`HydrogenDesktop`（设置保存与备份）、`AppRepository`（应用加载失败）。
- 更新功能需要网络可访问 GitHub API；接口限流或网络失败会在设置面板中显示对应提示。
- 模拟器可使用 Debug 默认包含的 `x86_64` ABI；电视盒子使用 Release 的 ARM ABI。

## 测试

Rust 主机测试（不需要 Android 设备）：

```powershell
cd android/native
cargo test
```

覆盖桌面配置的校验、序列化与旧格式迁移，Dock 与排序规则，Release JSON 解析与版本比较，图标底板检测，以及壁纸裁剪几何。

Android 设备仪器测试：

```powershell
cd android
.\gradlew.bat connectedDebugAndroidTest
```

需要一台 API 24 以上、支持 wgpu GL 后端的设备或模拟器（Debug 默认包含模拟器所需的 ABI）。测试覆盖应用目录缓存与自动 Dock、桌面配置与图片备份的往返、GPU 上下文重建与模糊档位、遥控器导航与返回、应用库滚动与行复用、Dock 编辑流程、设置面板层级以及更新解析。

Rust 迁移与验收背景见 [docs/rust-migration.md](docs/rust-migration.md)。
wgpu 迁移的最终记录见 [docs/wgpu-migration.md](docs/wgpu-migration.md)。

## 数据与配置

### 存储位置

| 位置 | 内容 |
| --- | --- |
| `filesDir/desktop.json` | 桌面配置，由 Rust 校验并序列化 |
| `filesDir/desktop-art/<id>.jpg` | 导入的壁纸与自定义封面，`id` 为 32 位十六进制字符串 |
| `filesDir/desktop-art/bing.jpg` | 必应每日壁纸缓存 |
| `filesDir/app-update/` | 下载的更新安装包 |
| `cacheDir/launcher-apps.json` | 应用目录索引缓存（标签与版本修订） |
| `cacheDir/tileart/*.tile` | 图标磁贴磁盘缓存 |
| SharedPreferences `recent_apps` | 最近启动的应用包名，换行分隔，最多 1024 条 |
| SharedPreferences `launch_stats` | 各应用的成功启动次数，用于自动 Dock 排序 |
| SharedPreferences `app_update` | 上次成功检查更新的时间 |

### 桌面配置字段

`desktop.json` 由 Rust 定义并校验，格式版本为 1：

| 字段 | 默认值 | 说明 |
| --- | --- | --- |
| `wallpaper` | `coast` | 内置壁纸 `coast`、`bing`，或 32 位图稿 ID；旧配置中的 `earth`、`saturn` 会自动迁移为 `coast` |
| `bingAutoUpdate` | `true` | 必应壁纸是否每日自动更新（缓存超过 6 小时时刷新） |
| `idleSeconds` | `75` | 待机等待秒数，取值 30、60、75、180、300；0 表示手动进入 |
| `darkClock` | `false` | 待机时钟是否使用低亮度黑底样式 |
| `hidden` | 空 | 从应用库隐藏的包名集合 |
| `recentFirst` | `false` | 应用库是否按最近打开排序 |
| `scene` | `family` | 当前 Dock 场景：`family`、`movies`、`games` |
| `docks` | 空 | 各场景保存的 Dock 排列，槽位为 `library`、`settings` 或 `app:<package>`，每个场景 1 至 8 个且不重复 |
| `covers` | 空 | 包名到封面图稿 ID 的映射 |
| `blurMode` | `advanced` | `approximate`、`normal`、`advanced`；兼容旧的布尔值 `blur` 字段 |
| `version` | `1` | 配置格式版本 |

配置损坏或校验失败时回退为默认配置，不会阻止启动。

### 备份格式

- 导出为 ZIP，包含 `desktop.json` 与 `art/<id>.jpg`，条目以不压缩方式存储。
- 大小限制：归档不超过约 130 MB，配置不超过 512 KB，单张图稿不超过 12 MB，最多 1024 张图稿，解压内容总量不超过 128 MB。
- 恢复时校验配置与图稿命名，导入图稿并重映射 ID，替换当前壁纸、封面与桌面设置；引用了未安装应用的配置会保留，并在恢复后提示缺失数量。
- 未引用的图稿在保存或恢复后会被清理。

## 开发约定

- 单个代码文件不得超过 1000 行。
- 修改 UI 前须遵循项目整体设计规范，保持界面风格与布局统一。
- 提交信息使用中文，遵循 Conventional Commits 规范并与历史风格保持一致；不提交未完成或无关的修改。

以上约定同时记录在 [AGENTS.md](AGENTS.md)。

## 许可证

本项目基于 GNU General Public License v3.0 发布，许可证全文见 [LICENSE](LICENSE)。
