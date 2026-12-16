# wgpu 迁移 · Phase 0 基线与可行性记录

采集日期：2026-12-16。基线：wgpu 接入前的 0.2.0（`eefba31`）。
原始帧与原始日志保存在 `.work/wgpu-baseline/`（已被 git 忽略，不提交）；本文件是入库的基线记录。

## 1. 采集设备

| 项 | 值 |
| --- | --- |
| 运行环境 | MuMu 模拟器，Android 12（API 32），x86_64 |
| 设备 | vivo V2241A（vivo/PD2241/PD2241:12/V417IR/2934:user/release-keys） |
| 显示 | 物理 1080×1920，density 440 |
| GLES | Qualcomm Adreno (TM) 640，OpenGL ES 3.2 V132 |
| Rust / wgpu | rustc 1.100.1 / wgpu 31.0.1 |

参考帧和性能基线都在这一台模拟器上采集；更换设备、系统镜像、字体或语言环境后哈希会改变，不能跨环境比拼。

## 2. Task 1：GLES 3.0 参考帧与性能基线

### 2.1 采集方式与参数

采集代码是
`android/app/src/androidTest/java/com/hydrogen/launcher/render/RenderBaselineTest.kt`。
运行 `RenderBaselineTest.baselineFramesAreReproducible()` 会抓 480×270 的三档模糊各 14 张和
1280×720 的 3 张补充帧；`RenderBaselineTest.performanceBaselineIsRecorded()` 写性能基线。
两者使用同一个 EGL14 pbuffer 支架，不经过 SurfaceView，也不启动生产渲染循环。

- 支架：`withPBuffer(w, h)` 用 `EGL14.eglGetDisplay(EGL_DEFAULT_DISPLAY)`，
  `EGL_OPENGL_ES3_BIT_KHR | EGL_PBUFFER_BIT` 的 RGBA8888 配置，GLES 3 上下文，`eglCreatePbufferSurface(w, h)`。
  每个模糊等级是全新的 EGL context。
- 抓帧像素格式：`RGBA8` 8-bit/通道，行序已从 glReadPixels 的 bottom-up 翻转为 **top-down**，
  每行 `width*4` 字节、无 padding。480×270 每张 518,400 字节；1280×720 每张 3,686,400 字节。
- 480×270 固定参数：viewport 480×270，`density = 1f`，`sdk = 33`，`hint = false`；
  三个目录 `approximate` / `normal` / `advanced` 分别使用 `BlurMode.nativeId = 0 / 1 / 2`。
- 文字：复用生产 `TextRasterizer(targetContext.resources)` 的默认配置（该机 440 dpi、fontScale 1.0、
  默认中文环境），不额外改字体或字号。
- 壁纸：`baselineWallpaper(480, 270)` 是逐像素确定的 HSV 棋盘：
  `hue = (x*360/w + y*120/h) % 360`，饱和度 0.72，`value = 0.92`（当 `(x/24 + y/24) % 2 == 0`）否则 0.62，
  完全不透明。1280×720 用同一函数按 1280×720 生成。
- Dock：`[DockEntry.Library, DockEntry.Settings, AppEntry("时钟"), AppEntry("相册")]`；
  应用库 60 个 `应用 0`…`应用 59`（包名 `test.<label>`）；选择器 24 个同类应用；
  设置页 12 行 `BASELINE_SETTINGS`；选项页标题「基线选项面板」，12 行 `NativeOption("选项 N", 说明…)`（`settingsDepth=1`）。
  所有 fixture 的精确文本与顺序以 `RenderBaselineTest.kt` 为准。
- 每个模糊等级先在一个丢弃的 pbuffer 里完整跑一遍序列以消化 Greeting 状态，再开始记帧；
  采集前 `reset(0)`，虚拟时间 `now` 只按脚本步进，不依赖 wall-clock。

每个模糊等级的 14 个帧名与触发顺序（状态在帧之间延续）：

| # | 文件名 | 状态/动作 |
| --- | --- | --- |
| 01 | `01-home-default.rgba` | 首页默认态，`now += 2000` |
| 02 | `02-home-focus.rgba` | 按 RIGHT，`+1000` |
| 03 | `03-home-pressed.rgba` | CENTER down，`+120` |
| 04 | `04-settings-panel.rgba` | CENTER up，`+16`，`+1000` |
| 05 | `05-settings-to-options-transition.rgba` | 上传 Options 快照，`page(Options)`，`+32` |
| 06 | `06-options-panel.rgba` | `+1000` |
| 07 | `07-options-scroll.rgba` | DOWN，`+160` |
| 08 | `08-picker.rgba` | `page(Picker)`，`+1000` |
| 09 | `09-picker-scroll.rgba` | DOWN，`+160` |
| 10 | `10-rtl-home.rgba` | `changedText(true)`，`page(Home)` + reset，`+1000` |
| 11 | `11-rtl-library.rgba` | `page(Library)`，`+1000` |
| 12 | `12-rtl-options.rgba` | Options 快照，`page(Options)`，`+1000` |
| 13 | `13-library-open-transition.rgba` | `changedText(false)`，`page(Home)` reset，`page(Library)`，`+220` |
| 14 | `14-library-scroll.rgba` | `+1000`，DOWN，`+80` |

### 2.2 480×270 参考帧 SHA-256 清单

路径相对 `.work/wgpu-baseline/`；文件均为 518,400 字节 RGBA8 top-down。以下 42 行即 `manifest.txt` 原文
（`sha256sum -c` 可用）：

```
74bd01ee45b15e4f2e9fef9b4307bc80a1ae263824ce809534fbe9f139b434b3  frames/480x270/advanced/01-home-default.rgba
c2933556f181a19a5715c6c859507eb63e8178b35d1c066a1b4cf5dfa5b9b25c  frames/480x270/advanced/02-home-focus.rgba
47d4f7faaea3bbaf4fa1cda8b0a4b5263b3d183a5d8eb69030a6c84b07d19752  frames/480x270/advanced/03-home-pressed.rgba
67e7fb2bdd75b3f27b3266eaa016ef8e1ff1855631c4bc2967a0416f7e00e6e3  frames/480x270/advanced/04-settings-panel.rgba
6255163840548ecbd8b73e1e4f75bcd81d0ae1d5ba8631fb5e550368d3db8e8c  frames/480x270/advanced/05-settings-to-options-transition.rgba
6ac5cec4569d39ae6abbc54e71b1d013fe14c6c83e0ae00f8ff7e0135e27750d  frames/480x270/advanced/06-options-panel.rgba
43959bb65f9ce519a157d217ba437cc44b71266a32dcf3c42c99f0143360f63a  frames/480x270/advanced/07-options-scroll.rgba
48bc0dac327e03a73d49212e27ed4e8aa432725cb47bfe49f40f84e32a55945f  frames/480x270/advanced/08-picker.rgba
a296fa3cb4a8f4152333882847b91f5ceb1ec023cdd467f0ab92ab828e68f2b6  frames/480x270/advanced/09-picker-scroll.rgba
f94468fb1110df9d8948278e3e175349f509becd01ce2ba2a23db52c06a7f9de  frames/480x270/advanced/10-rtl-home.rgba
99bde3e575177242e14148a0f520972adb5c2e4c5126379d85088e459972f4aa  frames/480x270/advanced/11-rtl-library.rgba
b121be98cf7df4203bd0749221235f74a0b70bdda786c60db8780d6e140f152c  frames/480x270/advanced/12-rtl-options.rgba
ed5bdb0991ac71aad80b0575cde62f564bee6f76edda9e1c93437be089ada143  frames/480x270/advanced/13-library-open-transition.rgba
ed987ed8b109c278a2bc8824d8504f4a64e3938c02950ead111d64a7c33c1583  frames/480x270/advanced/14-library-scroll.rgba
22091d63ffb02a216540c0aa1ceda3e85cb0b2fec50f31ce2b1ba28a2cc7b897  frames/480x270/approximate/01-home-default.rgba
763a5e20ccf4504f69f26e7e0622abd9732384ccc17ff83f295ad0d5bedcf085  frames/480x270/approximate/02-home-focus.rgba
8e1849179a1d1529aa552fd9619770b7107d0bdb22ebce0a2e2f88c40787cd6a  frames/480x270/approximate/03-home-pressed.rgba
4a7792b912138aa6f1565d310ee12048bfdc8f89a9b809051cdf7de59bc2e645  frames/480x270/approximate/04-settings-panel.rgba
55586b8ced5b498f1df72037114df77ec36874969e3e255e1f0b87580c4871ed  frames/480x270/approximate/05-settings-to-options-transition.rgba
8313c5450aeca51f78a32cdfd70acce68f0a323681c73059104f993d7303125a  frames/480x270/approximate/06-options-panel.rgba
4841c038fb773cfc0ae69419f12adc447551249a814de80f862da87e1a89fdad  frames/480x270/approximate/07-options-scroll.rgba
48bc0dac327e03a73d49212e27ed4e8aa432725cb47bfe49f40f84e32a55945f  frames/480x270/approximate/08-picker.rgba
a296fa3cb4a8f4152333882847b91f5ceb1ec023cdd467f0ab92ab828e68f2b6  frames/480x270/approximate/09-picker-scroll.rgba
3d9c317b4782644233e0b6b851b000eb1b6a2bb6d2e8961b30ef9b7479d3ffc5  frames/480x270/approximate/10-rtl-home.rgba
e120277d01771f44da0fd9a55c41a92c9aa0e27ff8c4e2a0c51ac8540081aaf5  frames/480x270/approximate/11-rtl-library.rgba
d30f5417bc46b5d67a09f476e7a39c3d59f311bbe0fb8e3444e998a516fd7574  frames/480x270/approximate/12-rtl-options.rgba
25bd5f59a1fa5d03183d02485b70a2e9c1425817753ddba2bef10468ba89940f  frames/480x270/approximate/13-library-open-transition.rgba
f30491e2d81c8de8711219863b5cb4105c05d5a0a57086a0a8db12d61e24a5a1  frames/480x270/approximate/14-library-scroll.rgba
0e3f751567e7a9c47c8e3b6ad44e2f5293e429a130949aea14ce9949ca20ba44  frames/480x270/normal/01-home-default.rgba
237960d94f71e0e17c9b64b3a6e67455f733a512dba359670316239795894e4d  frames/480x270/normal/02-home-focus.rgba
4c942f1074ed07d0f156a3f9688281a79a50703a084af8fd8a4b989823bc0805  frames/480x270/normal/03-home-pressed.rgba
968e8f8fa2bdea91eea3b0a42606cf68d2fa6cb0d0fe85d8a9019345f28799bc  frames/480x270/normal/04-settings-panel.rgba
8fca4e61fed69080279911834ea3779819e772f4e3ad016c461da21f3679805f  frames/480x270/normal/05-settings-to-options-transition.rgba
d188be82139ed627e15f05769edb44dfdbf5c4bf8d2ec3a211809c9d3bc5b83a  frames/480x270/normal/06-options-panel.rgba
f496994caf5e6cbbac4a79de4f8317ad6c4028dc86db1e72e162e76fef7710b2  frames/480x270/normal/07-options-scroll.rgba
48bc0dac327e03a73d49212e27ed4e8aa432725cb47bfe49f40f84e32a55945f  frames/480x270/normal/08-picker.rgba
a296fa3cb4a8f4152333882847b91f5ceb1ec023cdd467f0ab92ab828e68f2b6  frames/480x270/normal/09-picker-scroll.rgba
55119c725d38b43e27d453a62bf8eee5b9bb7221fa709435872a6480c0cced5c  frames/480x270/normal/10-rtl-home.rgba
5e99217f62cd55b29704432609f158abbae877bd99b97b9835e1d8c2271caed7  frames/480x270/normal/11-rtl-library.rgba
1a8e1515951b8e8ae705a07c97be72158c9fd250e058bdb0d532942d55a0bcab  frames/480x270/normal/12-rtl-options.rgba
67ff039c8392f5a4c0e19edffca1187a3d2414a41d71e2e2fc0984c243d70ad3  frames/480x270/normal/13-library-open-transition.rgba
9f568c5e45994d2aaf5594b48933752f10968747249f18865b5e9a0f67bd12f1  frames/480x270/normal/14-library-scroll.rgba
```

### 2.3 1280×720 补充参考帧

三张 1280×720 帧（同壁纸、同 dock/应用库/设置快照，`sdk=33`，`density=1f`）保存在
`frames/1280x720/`：`home.rgba`（首页默认）、`settings-panel.rgba`（设置面板）、`library.rgba`（应用库首页）。
每张 3,686,400 字节。`hires-manifest.txt` 原文：

```
699d84ef84eeaf49f2474b99fae78d8bc56621b690929bcd8d2c98d06084fb26  frames/1280x720/home.rgba
e85c278a1618529d13587da2d8514e777703ad8e4a67117cf3660adfdf446e60  frames/1280x720/library.rgba
2f4e2c72aeb25494dbad3f7052bd5e097d5426219b528b9b5fc355930e860d1a  frames/1280x720/settings-panel.rgba
```

### 2.4 可复现性与玻璃档位覆盖

复现命令（x86_64）：

```
cd android
.\gradlew.bat connectedDebugAndroidTest -Pandroid.testInstrumentationRunnerArguments.class=com.hydrogen.launcher.render.RenderBaselineTest -PabiFilters=x86_64
adb pull /sdcard/Android/media/com.hydrogen.launcher/wgpu-baseline .work/wgpu-baseline
```

- 同一次测试内连抓两遍：`manifest.txt` == `manifest-run2.txt`（42/42 逐项相同），两文件 SHA-256 都是
  `26a7e3e813dba4e9f36b5e511395d6c882e318908cc0b7a3fa2d3ddddca49972`。
- 两个独立 `am instrument` 进程各跑一遍：`manifest-process1.txt` == `manifest-process2.txt`，同为上述 SHA-256。
- 抓回主机后重新逐文件算 SHA-256，42 个文件全部与清单一致；全部 19,790,400 B 的 480×270
  原始帧再加 11,059,200 B 的 1280×720 帧均留在 `.work/wgpu-baseline/`（另有一份 `frames-run2/` 副本）。
- 测试断言：任何一张哈希不同会列出 diff 数量、bbox 与最大差值并失败。

**玻璃档位覆盖**（`glass-tier-coverage.txt`）：用 480×270 白黑条纹壁纸，4 个 Library dock 瓦片，
`sdk=24/32/33` 各跑 `surfaceCreated` → `ambient(75)` → `page(Home)` → `reset` → `clock` → 稳定两帧，
取 `(177,198)` 起 200×5 裁剪的 SHA-256 比较三档：

| sdk | approximate==normal | normal==advanced | approximateHash / normalHash / advancedHash |
| --- | --- | --- | --- |
| 24 | true | true | `14bdcdefe9863b95137771f35494a369338d5d3c073fbd55332faca57aa04fff`（三档同） |
| 32 | false | true | approximate `14bdcdef…a04fff`；normal = advanced `22ab87f2d69177e3f83b94b472e7ca28d0d1e41251499ed3da869335b8375b3f` |
| 33 | false | false | approximate `14bdcdef…a04fff`；normal `22ab87f2…375b3f`；advanced `71190c611caf471cc67814932328effd943fdf797fbd9978c436424d7fa3368e` |

即：sdk<31 三档退化为同一近似模糊，sdk<33 时 advanced 退化为 normal，sdk 33 三档各不相同。后续换 wgpu 的玻璃测试
必须在这三个 sdk 下保持同样的档位语义。

### 2.5 性能基线

`RenderBaselineTest.performanceBaselineIsRecorded()` 写入 `performance.txt`。方法（**均指离屏 EGL pbuffer 支架**）：

- `init`：连续新建 8 个全新 EGL pbuffer context，对每个 `System.nanoTime()` 包围的
  `NativeBridge.surfaceCreated(wallpaper, 33)` 计时（ms）；第 1 个是 warmup，取余下 7 个的中位数，每轮一个值。
- `scroll`：应用库 240 个应用，`page(Library)` 后预热，连续 57 帧（40 次 DOWN、17 次 UP，每帧 `now+=16`）。
  每帧 `Debug.threadCpuTimeNanos()` 差为渲染线程 CPU；`System.nanoTime()` 差为墙钟；P95 为排序后第
  `ceil(n*0.95)` 个墙钟值；`over16.67Pct` 是墙钟 >16.67 ms 的百分比。
- `panel`：90 帧 = 3 次（`page(Panel)` 15 帧 + `page(Home)` 15 帧），`now+=16`。
- 每轮重新做全部三个场景；表里 `summary.*` 是三轮各指标的中位数（性能测试整体跑 3 轮后取其
  `summary`）。`frames` 为 `scroll:57,panel:90`。

| 指标（毫秒，除 % / 帧数） | round0 | round1 | round2 | summary（中位数） |
| --- | ---: | ---: | ---: | ---: |
| init.medianMs | 15.589 | 15.619 | 15.855 | 15.619 |
| scroll.meanCpuMs | 2.364 | 2.231 | 2.317 | 2.317 |
| scroll.p95Ms | 10.370 | 11.665 | 10.998 | 10.998 |
| scroll.over16.67Pct | 1.75 | 1.75 | 3.51 | 1.75 |
| panel.meanCpuMs | 1.919 | 1.877 | 1.918 | 1.918 |
| panel.p95Ms | 6.503 | 6.277 | 6.118 | 6.277 |
| panel.over16.67Pct | 0.00 | 0.00 | 0.00 | 0.00 |
| scroll.frames / panel.frames | 57 / 90 | 57 / 90 | 57 / 90 | 57 / 90 |

完整 `performance.txt` 的原始逐轮数字（含每轮 8 个 init 原始样本）：

```
device=MuMu Android 12 API 32 x86_64
rounds=3
round0.init.samplesMs=24.423,18.756,18.533,14.448,14.680,15.589,16.722,14.556
round0.init.warmupMs=24.423
round0.init.medianMs=15.589
round0.scroll.frames=57
round0.scroll.meanCpuMs=2.364
round0.scroll.p95Ms=10.370
round0.scroll.over16.67Pct=1.75
round0.panel.frames=90
round0.panel.meanCpuMs=1.919
round0.panel.p95Ms=6.503
round0.panel.over16.67Pct=0.00
round1.init.samplesMs=19.369,15.619,15.418,15.238,14.066,21.031,17.463,18.448
round1.init.warmupMs=19.369
round1.init.medianMs=15.619
round1.scroll.frames=57
round1.scroll.meanCpuMs=2.231
round1.scroll.p95Ms=11.665
round1.scroll.over16.67Pct=1.75
round1.panel.frames=90
round1.panel.meanCpuMs=1.877
round1.panel.p95Ms=6.277
round1.panel.over16.67Pct=0.00
round2.init.samplesMs=17.087,15.806,14.810,15.103,16.434,16.648,17.618,15.855
round2.init.warmupMs=17.087
round2.init.medianMs=15.855
round2.scroll.frames=57
round2.scroll.meanCpuMs=2.317
round2.scroll.p95Ms=10.998
round2.scroll.over16.67Pct=3.51
round2.panel.frames=90
round2.panel.meanCpuMs=1.918
round2.panel.p95Ms=6.118
round2.panel.over16.67Pct=0.00
summary.init.medianMs=15.619
summary.scroll.meanCpuMs=2.317
summary.scroll.p95Ms=10.998
summary.scroll.over16.67Pct=1.75
summary.panel.meanCpuMs=1.918
summary.panel.p95Ms=6.277
summary.panel.over16.67Pct=0.00
summary.frames=scroll:57,panel:90
```

**口径说明**：这些数字是离屏 EGL pbuffer 支架上、对 NativeBridge 调用的计时，不含 GLSurfaceView 回调、
合成器/交换链的等待，数值不能与旧 `docs/performance.md` 的实机 SurfaceView 数字直接比较；它的用途是
给 Task 17 的 wgpu 同支架复测做 like-for-like 基线。前期单轮试跑方差明显（初始化 warmup、系统调度都会
影响），所以 Task 1 最终版在同一进程做 3 轮并取 `summary` 中位数；单轮原始值也一并留档
（`.work/wgpu-baseline/performance-run3.txt` 等）。

### 2.6 接入前构建大小基线

在 wgpu 接入前（0.2.0，eefba31）实测：`app-debug.apk`（4 ABI）10,766,429 B，SHA-256
`0AD3D5543DF118B971F2175D253E9317C0F45C07A3E497EB928D3826A7A35223`；`app-release.apk`
（arm64-v8a、armeabi-v7a）3,271,198 B（3.12 MiB），SHA-256
`330B210692B3B0C09C2595E93C0E42EBD27BD4F578FC68C16029C937DE99E32E`。

## 3. Task 2：wgpu 31.0.1 依赖与四 ABI 构建

- `android/native/Cargo.toml` 新增 `wgpu = { version = "=31.0.1", default-features = false,
  features = ["std", "vulkan", "gles", "wgsl"] }` 与 `bytemuck = { version = "1", features = ["derive"] }`；
  `android/native/Cargo.lock` 随构建更新并锁定。
- `cargo metadata` 中名为 `wgpu` 的包只有 1 个、版本 31.0.1；`cargo tree -i wgpu` 只有一条路径
  （`wgpu v31.0.1` → `hydrogen v0.1.0`），没有第二个 wgpu 版本。
- 未引入窗口库：`cargo tree` 中没有 `winit`、`tao`、`wry`、`android-activity` 等；wgpu 自己的
  `raw-window-handle 0.6.2` 是句柄类型，不是窗口库。
- host `cargo test`：10 个 unit + 1 个 integration 全过（0 failed），主机测试不受 Android 依赖影响。
  host `cargo check --all-targets` / `cargo clippy --all-targets` 会报唯一的 `unused dependency wgpu`
  警告（`gpu` 模块只在 `target_os = "android"` 下编译，host 看不到引用）；这是 warning 不是错误。
- `gradlew assembleDebug -PabiFilters=all`：arm64-v8a、armeabi-v7a、x86、x86_64 均编译链接成功。
  `gradlew assembleRelease -PabiFilters=arm64-v8a,armeabi-v7a`：两个 ARM ABI 编译链接成功。

### APK 大小差（接入前 → 接入后，同一工作树最终态）

| APK | 接入前（eefba31） | 接入后 | 差 | 差% |
| --- | ---: | ---: | ---: | ---: |
| `app-debug.apk`（4 ABI） | 10,766,429 B | 32,261,653 B | +21,495,224 B | +199.65% |
| `app-release.apk`（2 ARM ABI） | 3,271,198 B | 9,930,222 B | +6,659,024 B | +203.57% |

接入后 SHA-256：debug `89BD18FB20F89D0862D84B79AC56AE818D88624445AC7D690EFB6EEAFDED0AC0`，
release `9CC0064F155ECDFE8B9E3DB10FDB8C548D68B5F1C7292927419D080A26A9E845`。release 的
`libhydrogen.so`：arm64-v8a 5,410,592 B、armeabi-v7a 3,716,636 B（APK 内压缩后）。debug 的四个 ABI
分别 7,089,264 / 4,858,668 / 8,682,324 / 7,973,880 B。体积增量基本来自 wgpu 的 wgpu-core/naga 等
及 Rust 静态链接；Release 启用既有 LTO/strip。注：接入后数值是包含 Task 3 探针（小量 Rust+测试）的
最终 Phase 0 工作树。

## 4. Task 3：ANativeWindow 上的 wgpu Surface 探针

### 4.1 实现

新增 `android/native/src/android/render/gpu/mod.rs`（JNI 边界 + `HydrogenRender` 日志）和
`.../gpu/surface.rs`（探针逻辑），并在 `render.rs` 加 `mod gpu;`；`SurfaceProbeTest.kt` 是唯一调用方，
**没有接入生产渲染**（`NativeBridge` 未改）。

- Java `Surface` → `JNIEnv::get_native_interface()` + `ANativeWindow_fromSurface` → `ANativeWindow*`，
  由带 `Drop` 的 `NativeWindow` 持有并保证 `ANativeWindow_release`。`SurfaceTargetUnsafe::RawHandle`
  使用 `RawWindowHandle::AndroidNdk(AndroidNdkWindowHandle::new(ptr))`。
- wgpu 31.0.1 还需要 `raw_display_handle: Some(RawDisplayHandle::Android(AndroidDisplayHandle::new()))`；
  传 `None` 且 `InstanceDescriptor::display` 也为空时会得到 `CreateSurfaceError::MissingDisplayHandle`。
  探针按 31.0.1 实际 API 传 per-call Android display handle。
- 依次用独立 `wgpu::Instance` 试 `Backends::VULKAN`、`Backends::GL`：`request_adapter`
  （`compatible_surface: Some`）→ `request_device`（`Features::empty()`、`Limits::downlevel_defaults()`）
  → `surface.get_default_config` 后设 `format = Rgba8Unorm`（首个非 sRGB 候选）、`PresentMode::Fifo`、
  `TextureUsages::RENDER_ATTACHMENT` → `configure` → 一条清屏 RenderPass（`Color { r:0,g:0,b:1,a:1 }`）
  → `queue.submit` → `queue.present` → `device.poll(wait_indefinitely())`。每个后端失败都记录 `reason`。
- `get_current_texture()` 的 `CurrentSurfaceTexture` 各分支显式处理：`Suboptimal` 当成功；`Outdated`
  现场 `surface.configure` 重试一次；`Lost` 返回可重建错误（等待 `SurfaceHolder.surfaceDestroyed` →
  `surfaceCreated` 的整条重建路径）；`Timeout`/`Occluded`/`Validation` 也各自带原因返回，不崩。
- 生命周期：`SurfaceProbeTest` 用 `ActivityScenario.launch(MainActivity)` 作 Activity 壳，把 content
  设成 `ProbeSurfaceView`（`SurfaceHolder.Callback`）。`SurfaceProbeTracker.armed` 在 `nativeProbeAll`
  之后才为 true；所以 **surfaceCreated 之前没有任何 `nativeLifecycleAttach` 调用**（起始状态
  `attaches=0 detaches=0 failures=0 active=false`）。`surfaceDestroyed` 里先 `nativeLifecycleDetach`
  （drop wgpu Surface/Device → `ANativeWindow_release`），再一次 `activity.recreate()` 后的新
  `surfaceCreated` 重新走 `create_session`+clear。共 20 次重建（总计 21 次 attach / 21 次 detach）。

### 4.2 本机结果（MuMu Android 12 API 32 x86_64）

完整结果原文 `.work/wgpu-baseline/surface-probe-result.txt`（运行时写
`/sdcard/Android/media/com.hydrogen.launcher/wgpu-baseline/`）：

```
device=MuMu Android 12 API 32 x86_64
surfaceSize=1920x1080
beforeSurfaceCreated=attaches=0 detaches=0 failures=0 active=false
probe:
backend=VULKAN status=FAIL reason=request_adapter: No suitable graphics adapter found; noop not requested, vulkan found no adapters, metal not requested, dx12 not requested, gl not requested, webgpu not requested
backend=GL status=OK adapter="Adreno (TM) 640" vendor=0x5143 device=0x0 device_type=IntegratedGpu driver="" driver_info="OpenGL ES 3.2 V132" backend=Gl format=Rgba8Unorm
SurfaceProbe selected backend=GL
screenshotCenterPixel=0xff0000ff
lifecycleCycles=20
lifecycleAfter=attaches=21 detaches=21 failures=0 active=false
```

关键点：

- **MuMu 上 Vulkan 不可用**：`Backends::VULKAN` 的 `request_adapter` 返回
  `No suitable graphics adapter found; … vulkan found no adapters …`。**已确认最终后端策略：wgpu 单栈，
  以 wgpu 的 `Backends::GL` 为唯一验收后端，Vulkan 路径不列入本机验收。** wgpu 31.0.1 的 **GLES 后端可用**：adapter `Adreno (TM) 640`，vendor 0x5143，
  device 0x0，IntegratedGpu，driver 字段空串（wgpu GL 后端不回填），driver_info `OpenGL ES 3.2 V132`，
  backend=Gl；surface capabilities `formats=[Rgba8Unorm, Bgra8Unorm, Rgba16Float]`、
  `present_modes=[Fifo]`、`alpha_modes=[Opaque]`、`usages=RENDER_ATTACHMENT`。选中 backend=GL。
- 截图 `.work/wgpu-baseline/surface-probe-screen.png`（1920×1080，8603 B，SHA-256
  `515A1E0C5032802081E5E9AAB1A84DA1AE3061AAA7CF2F23ECCC91E1961C7DFC`）：全部 2,073,600 个像素
  都是 `(R=0,G=0,B=255,A=255)`（纯蓝 `#0000FF`），与清屏色一致。
- 生命周期 20 次 Activity recreate：`attaches=21 detaches=21 failures=0 active=false`，计数器与
  `lifecycle attach #1..#21 OK` / `detach #1..#21 OK` 对数一致，无崩溃、无验证/错误日志（`HydrogenRender`
  logcat 159 行，`.work/surface-probe-logcat.txt`）。`surfaceCreated` 之前确实没有创建过任何 Surface。
  20 次重建中没有出现 `Outdated`/`Lost`；其分支已在上节实现并会重配/要求重建。
- 复现命令：`cd android; .\gradlew.bat connectedDebugAndroidTest
  -Pandroid.testInstrumentationRunnerArguments.class=com.hydrogen.launcher.render.SurfaceProbeTest`
  → `Starting 1 tests ... 0 failed` / `BUILD SUCCESSFUL`。

### 4.3 最终后端策略（已确认：MuMu-only 修订 A）

2026-12-16 用户确认：后续只在 MuMu Android 12 API 32 x86_64 测试。该机 wgpu Vulkan 无适配器、wgpu
GLES 后端可用，因此采用 **修订 A：wgpu 单栈，以 wgpu 的 `Backends::GL` 为唯一验收后端，Vulkan
路径不列入本机验收**；不保留旧 GLES 渲染器。

- 已知限制：`Limits::downlevel_defaults()` 的 `max_texture_dimension_2d = 2048` 会拒绝 3000×2120 的
  Surface。`SurfaceProbeTest` 在 view 超过 2048 时改用 1280×720 探针（对 MuMu 1920×1080 不生效）；
  Phase 1 的 `GpuContext` 必须按 `adapter.limits()` 申请 device limits，不能把 `downlevel_defaults`
  当全屏上限。

## 5. Phase 0 结论

Task 1 的 42 帧可复现基线、3 张 1280×720 补充帧、三档玻璃覆盖和性能基线已落盘；Task 2 的
wgpu 31.0.1 依赖、四 ABI Debug 与双 ARM Release 构建通过并量得体积差；Task 3 的 Surface 探针在
MuMu Android 12 API 32 x86_64 上通过（Vulkan 无适配器，wgpu GLES 后端成功）。全部待决事项已确认，
Phase 0 完成。确认细节见 [plan.md](../tasks/plan.md) 的「已确认决策（2026-12-16）」。
