# GalleryAI Windows v1.0.0

**Windows x64 本地智能相册与 RAW 显影工具** · [Android GalleryAI](https://github.com/wuchuzuoyou/GalleryAi---Intelligent-Photo-Album) 的非官方 Windows 移植版

用一套原生 GPUI 界面整理照片、挑选构图、预览胶片风格，再用 RGB 曲线与八色 HSL 精调颜色。照片和显影配置从本地读取，完整包内置离线 AI 模型，无需安装 WebView2 或 Node.js。

**[下载 v1.0.0 Windows x64 完整版（447 MiB）](https://github.com/daydreamer127/GalleryAI-Windows/releases/download/v1.0.0/GalleryAI-Windows-1.0.0-GPUI-JTL-X2D.zip)** · [最新发行版](https://github.com/daydreamer127/GalleryAI-Windows/releases/latest) · [SHA-256 校验](https://github.com/daydreamer127/GalleryAI-Windows/releases/download/v1.0.0/SHA256SUMS.txt)

> **源码导航**　当前 `main` 分支保留 0.9 旧版实现。查看或编译原生版请前往 [gpui-native 分支](https://github.com/daydreamer127/GalleryAI-Windows/tree/gpui-native) 或 [v1.0.0 源码](https://github.com/daydreamer127/GalleryAI-Windows/tree/v1.0.0)。直接运行请下载上方完整包，GitHub 的 Source code 压缩包不含完整运行资源。

## 第一次使用

1. 将完整 ZIP 解压到新目录，保留 `film`、`shaders` 等子目录，运行 `GalleryAI.exe`。升级时请保留自备 DCP 和 LUT，避免混用旧版 `raw.exe`。
2. 打开单张照片或选择文件夹递归浏览。可先在图库批量评分，再打开「裁剪」查看主体检测与构图建议。
3. 初次显影可直接使用默认的 JTL。选择风格，打开「显影参数」，点击「显影预览」，对照原片与直方图调整。
4. 点击「显影并保存 TIFF」，程序会在原图所在文件夹创建带编号的副本，保留原片。

## 主要功能

| 工作环节 | 支持的操作 |
| --- | --- |
| 图库与选片 | 按拍摄信息、分类和 OCR 文字检索，批量进行美学评分 |
| AI 构图 | 用 U²-Net Lite 检测主体，用 NIMA 评估候选构图，手动调整裁剪比例和位置 |
| RAW 显影 | 基于 LibRaw 解码，非 JTL 胶片 RAW 统一使用安卓 AHD 路径，适用的 Bayer DNG 默认启用校正 |
| 精细调色 | RGB 独立曲线、八色 HSL、主体与背景蒙版、胶片后调色、RGB 与亮度直方图 |
| 色彩与输出 | Display P3、按窗口所在显示器选择 ICC、TIFF 副本、部分风格的 Ultra HDR JPEG |

**隐私**　分类、OCR、构图和普通搜索均在本地运行。云端评图可选，只有在配置服务并确认发送后，程序才会将当前预览 JPEG 发送到指定服务。要切回随包提供的模型，请在「智能索引」中选择「恢复内置模型」。

## 胶片显影需要哪些配置？

除 JTL 外，胶片显影需要导入源 DCP。源 DCP 对应拍摄照片的相机，目标 DCP 对应希望模拟的机型。可点击「DCP」选择文件，或将文件放在程序旁的 `dcp` 文件夹中并重启。源配置仅对 RAW 做校正。

| 风格 | 完整版资源与额外要求 |
| --- | --- |
| JTL | 已集成，无需 DCP，仅限非商业使用 |
| 富士 | 默认使用随包的 X100VI 双光源校准，可切换自定义目标 DCP |
| 哈苏 | 随包提供 X2D II 目标 DCP，仍需拍摄机型的源 DCP |
| ARRI | 集成包提供显示与 Look 资源 |
| 徕卡 M、OPPO | 需另备匹配的目标 DCP |
| L-Log | 需另备对应的 Cube 或 bin 文件 |

## 升级与兼容性

- v1.0.0 忽略旧编辑记录中的 RAW 档位。重新显影可能改变亮度、色彩和边缘细节，需复现旧效果时请保留原程序与导出副本。特殊传感器的插值取决于 LibRaw 支持情况。
- 哈苏、OPPO 和增强设为「范围」的徕卡 M9 支持 Ultra HDR。预览将高亮压缩到 SDR 范围，普通 JPEG 查看器显示 SDR 底图。原生胶片 HDR 导出暂不叠加后调色。
- 本版经过交叉编译和离线测试，Windows 实机的显卡、HDR、多显示器 ICC 及不同相机 RAW 兼容性仍待验证。[反馈问题](https://github.com/daydreamer127/GalleryAI-Windows/issues)时请附 Windows 版本、显卡、相机型号和复现步骤。

## 开发与许可

[原生版使用与构建指南](https://github.com/daydreamer127/GalleryAI-Windows/blob/v1.0.0/README.md#构建) · [下载 v1.0.0 源码包](https://github.com/daydreamer127/GalleryAI-Windows/releases/download/v1.0.0/GalleryAI-Windows-1.0.0-Source.zip) · [许可证](https://github.com/daydreamer127/GalleryAI-Windows/blob/v1.0.0/LICENSE) · [第三方声明](https://github.com/daydreamer127/GalleryAI-Windows/blob/v1.0.0/NOTICE.md)

项目源码采用 GPL-3.0-or-later。独立 JTL 程序、模型和厂商资源按各自许可使用。自行构建时请按指南准备相应资源，分发前请核对第三方条款。

Required Notice: Copyright (c) 2026 姜尧耕 / [Jiangtherapee-to-Leica](https://github.com/y-g-jiang/Jiangtherapee-To-Leica)

<details>
<summary>旧版 0.9 文档（仅适用于 main 分支的 WebView2 版本）</summary>

## GalleryAI Windows 0.9.0

**非官方 Windows 移植版 · GPL-3.0-or-later**　[许可全文](LICENSE) · [第三方声明](NOTICE.md) · [源码构建](#构建与测试)

本地管理照片，浏览 RAW，按拍摄信息或 OCR 文字检索，比较不同显影结果并导出带 ICC 的 16 位 TIFF。0.9 新增可选资源检查，普通照片按行分段读取，减少大图显影时的临时内存。

基于 [GalleryAI cc55bc5](https://github.com/wuchuzuoyou/GalleryAi---Intelligent-Photo-Album/tree/cc55bc5)。Windows 10 22H2 或 Windows 11 x64，建议使用支持 DirectX 11 的显卡并更新驱动。窗口、导航快捷栏和窗口尺寸管理使用 Rust GPUI 0.2.2。Wry 在窗口中嵌入 Microsoft Edge WebView2，显示 Vue 3 和 CoreUI 仪表盘。界面使用 MD3 Expressive 风格圆角、动态色调和可调的 Liquid Glass 玻璃效果。

### 启动

[按下文构建](#构建与测试)后打开 out/GalleryAI.exe。保留同级 film 目录和运行时。若系统缺少 WebView2，请安装 [微软 Evergreen x64 运行时](https://developer.microsoft.com/microsoft-edge/webview2/)。

程序使用本机 127.0.0.1 的 48263 端口提供内嵌资源和本地显影接口，端口占用时请先关闭其他实例。无需把照片复制到程序目录。应用默认在本地处理图片。只有配置云端视觉服务、点击发送并确认后，才会把当前编辑预览发送到指定地址。接口需要支持 OpenAI 风格的图像消息和浏览器跨域请求，密钥只在当前会话使用。

### 可选资源

**未导入 DCP 时仅可使用 JTL 显影。** 请在设置或胶片显影面板导入至少一份有效 DCP。内置配置不计入导入数量。删除最后一份后，其他引擎的显影和带显影的导出会再次锁定。普通编辑与导出不受影响。

默认构建自动安装 bundled 下的 GPL 胶片与机身数据。集成便携包同时附带 JTL 1.3.4，解压后直接运行 GalleryAI.exe。富士和徕卡 M 必须导入对应机身的目标 DCP，在「相机与降噪」中选择。源 DCP 对应实际拍摄设备。目标配置需提供二维 HueSatMap 和前向矩阵。哈苏及 OPPO 需要匹配的目标 DCP，ARRI 与 L-Log 需要自备 LUT。图库、普通编辑、RAW 解码、直方图和 TIFF 导出无需这些资源。显影菜单列出兼容的引擎，展开后会检查本地文件，缺少资源时可以查看相对路径。

1. 需要显影数据时，请先确认使用权限。将获准使用的数据按上游结构放到程序旁的 `film/data/film/` 和 `film/data/dcp/` 中。已有授权的 GalleryAI 6.0 vc302 APK 可用 `python film/prepare_assets.py 路径.apk --camera-only` 在程序目录用 Python 3.11+ 校验并导入 ARRI、哈苏和 OPPO 目标文件至 film/data，保留同名文件，完成后重启应用。Leica 转换脚本为独立可选工具，见 [显影说明](film/NOTICE.md)。
2. 本地构建完成后，可执行 `Copy-Item film/data/* out/film/data/ -Recurse -Force` 将自有数据复制到自用目录。点击「重新检查」。若已替换缓存中的资源，请重启应用。
3. 自行编译时 JTL 须从作者处单独获取并遵守非商业条款。将 1.3.4 的 JTL-1.3.4 目录放在 GalleryAI.exe 旁。不要把用户安装的资源或外部程序提交到此仓库。

### 操作

- 打开文件夹会重新扫描子目录并替换当前图库。可以用导入文件追加照片、RAW 或视频。也可拖入文件。兼容导入适用于系统不支持目录授权的情况，需要在下次启动时重新选择同一目录。应用在 WebView2 的本地数据库保存收藏、编辑参数和索引。路径、大小或时间变化会影响记录匹配。
- 在智能索引中运行分类或中英文 OCR。随后可在搜索框输入识别文字、标签、相机型号、年月、今天、昨天或去年夏天。未获取拍摄日期时使用修改时间。索引范围为照片，不包含视频音轨或视频内容。
- 编辑器支持滚轮缩放、拖动、网格、原图对比、上下项切换和 Esc 返回。推荐裁剪使用正脸或主体位置、三分法、视觉平衡、边界、细节与曝光估算，分数为本版独立规则分。可调构图偏移、倍率、曝光、对比度、饱和度和影调。切换照片自动记录编辑参数。
- 在设置或编辑器中导入标准 0–1 范围的 2–65 阶 .cube 文件，最大 16 MB。开启肤色保护时按颜色范围降低 LUT 强度。

### 原版 DCP

在设置的 DCP 相机配置中批量选择 .dcp，或在编辑器中直接导入。原项目文件位于 app/src/main/assets/dcp/。支持 II 和 MM 字节序、Adobe RC 和标准 TIFF 文件头。读取机型、双光源、ColorMatrix、ForwardMatrix、HueSatMap、LookTable、ToneCurve、编码标志与曝光偏移。编辑器可以切换配置、调节日光权重和应用强度。可选的 9 份小米和 OPPO DCP 可在 RAW 胶片显影的「相机与降噪」中选用。请按镜头和型号匹配。选择外部源 DCP 前请先在当前版本导入。哈苏 X2D II 和 OPPO 大师可从本地加载原版目标 DCP，也可手动替换。普通编辑器中导入的 DCP 外观调整与显影源校准是两条独立路径。

### 胶片显影

打开照片，展开「胶片显影」，选择引擎、风格与参数，点击「应用显影」。导出按上次成功应用的参数计算。普通编辑器的 .cube 和外观 DCP 不会再次叠加。关闭显影可返回普通编辑。旧版模拟生动或经典参数不自动转换。

- FotuFilm 的 44 种光谱胶片沿用原版显影、相纸、颗粒、光晕和缓存算法。富士 X100VI 20 种、哈苏 X2D II 6 种、OPPO 大师 3 种、徕卡 M 系列 5 种使用原版机身数据。
- ARRI 的 88 种选择含标准显示和 87 个 Look。使用单 DCP 校正、AWG3、LogC3 EI800、原版 Look Library 与 SDR 显示 LUT。原发布包的 5121 都市和 9111 梦境文件完全相同，本版原样保留。
- Leica L-Log 使用原版 BT.2020 编码与 Rec.709 显示路径。16 个槽位中 Pure 和 Cine 取自徕卡 SL3 官网，Classic 使用 SL2-S Legacy 版本。剩余 13 项需要从 Leica FOTOS 或自己的资源库导入相应文件。支持如 llog_teal_65.cube、llog_teal_33.cube、teal.cube 或 GalleryAI 的 teal.bin。导入数据保存在本机，同名导入文件优先。无对应文件时不会模拟出图。
- 以上引擎采用 Kotlin/JVM CPU 实现。Windows 默认使用独立原生 LibRaw 进程解码线性 RAW，未指定源 DCP 时使用线性 sRGB。普通照片通过 sRGB 反变换进入显影。预览默认长边 2048 像素，导出按原尺寸重算后裁剪。单张上限 8000 万像素，实际受可用内存限制。X2D、OPPO 大师和 M9 范围增强可选 Ultra HDR。RAW 解码、曝光估计和色域转换与安卓设备可能有差别。

### Jiangtherapee-to-Leica

[Jiangtherapee-to-Leica](https://github.com/y-g-jiang/Jiangtherapee-To-Leica) 由姜尧耕开发。随集成包提供的 1.3.4 程序仅限非商业使用，详见 [许可说明](NOTICE.md)。程序在本地以官方命令行参数调用生动、真 M9 或 M10-R，自动曝光并处理全图。上游 1.3.4 没有 JCam 的经典模式。

JTL 使用源文件的临时副本和独立的解码流程，不使用 GalleryAI 的 DCP 滑杆。单次输入不超过 550 MB，超时 15 分钟。渲染完成后删除临时目录。普通「导出副本」会应用 GalleryAI 的裁剪与调整。「导出 JTL 全图 TIFF」使用官方引擎生成的 16 位整图，优先复用最近一次结果，保留 JTL 输出，跳过后续裁剪和调整。需要进一步调节 JTL 专属参数时，可运行 JTL-1.3.4 目录下的官方 EXE。

### 导出与兼容范围

- 保存原件下载不改动的源文件。导出副本按裁剪分辨率生成 JPEG，质量参数 0.98，文件名包含 -GalleryAI。保存位置由 WebView2 下载设置决定。默认不复制 EXIF。设置中可开启 JPEG 拍摄信息继承，可能包含位置。部分厂商标签无法完整保留。
- 支持对兼容 Ultra HDR JPEG 解码并重新计算增益图，需额外内存，带 EXIF 旋转方向的 HDR 需切换为 SDR 导出。原图显示取决于系统 HDR、屏幕和 WebView2 支持。无法保证色彩、P3、HDR 峰值与手机一致。
- 视频和 HEIF 的可用性取决于系统编解码器。RAW 优先使用原生解码，兼容路径使用 LibRaw WASM，部分机型和压缩方式不支持。动画图片编辑使用首帧。普通照片预览受浏览器画布限制，超大图导出受画布和可用内存限制。
- 本地内置 Pico、MobileNetV2 和简体中文、英文 OCR。智能索引页可装入自备 NIMA（NHWC 224×224，10 个概率）与 U²-Net（NCHW 320×320，首输出单通道掩码）ONNX 文件。未附带这两种模型权重和普通编辑器的 LUT 拼图。普通编辑器内的快捷影调为本版自制，胶片显影单独使用原版引擎。未完整移植 ML Kit、原版多轴构图与分割保护、分块查看、后台媒体监听和 Android 专属设置。
- 在 Linux 中验证 Vue 生产构建、浏览器交互和 Windows PE 结构，尚未在 Windows 桌面上运行。外部模型和真实云服务未做端到端验证。

### 分屏对比与直方图

- 在照片编辑器右侧展开「分屏对比与直方图」，点击「A/B 分屏」。A 显示未调整照片，RAW 使用当前白平衡下的解码预览。B 显示当前编辑结果。拖动画面上的竖线，也可以用侧栏滑杆调整位置。
- 比较两种显影时，先应用第一种，点击「当前存为 A」，再应用第二种。A 是当前预览的临时快照，长边最多 4096 像素，细节受显影预览分辨率限制。两侧共用当前裁剪和缩放。更新 A 可替换快照，恢复原图可释放快照。切换照片、重新载入原片或关闭编辑器后快照失效。
- RGB 直方图统计 B 的整个裁剪区域，包括分隔线左侧被覆盖的部分。采用最长边 1024 像素的 sRGB 预览样本，纵轴使用对数刻度。标记开启后，红色表示至少一个通道为 255，蓝色表示三通道均为 0。缩小采样可能漏掉小面积极值，此结果不能判断 RAW 传感器或 P3、HDR 成片是否溢出。
- 导出只使用 B 的编辑参数。对比图、分隔线、直方图和标记不会写入成片。运行本地服务后，可执行 python film/tests/proof.py 样片.jpg 样片.cr2 检查分屏、裁剪、缩放和 TIFF 一致性。

### 保边降噪与广色域

- 在胶片显影的「相机与降噪」中勾选「保边色度降噪」，再点击「应用显影」。默认沿用原版处理。新算法关闭原版末段色度降噪，按明暗和色度差异加权，使用 CPU 多线程先横向、再纵向滤波。独立的 JTL 引擎不使用此滤波。
- 强度 0 关闭，1 适合细节较多的照片，2 可作为起点，3 平滑更强。高强度可能使细小彩色纹理或胶片颗粒变淡。建议在 1:1 下比较。关闭保边选项后，请确认原版降噪强度仍符合需要。
- 在「高精度输出」选择 Display P3 后导出 TIFF。哈苏 X2D、OPPO 大师及启用广色域的彩色 Leica Typ 240 等返回 P3 数据的显影器直接传递 P3 浮点值，后续调整在该色域执行。其他模式仍由 sRGB 转换。预览、普通副本和 Ultra HDR 沿用原有流程。
- 复测降噪可在 film 目录执行以下命令。测试使用固定随机种子的等亮度色块，检查噪声、边缘、亮度、窄图和重复运行结果。

```powershell
kotlinc -jvm-target 21 -cp film.jar -Xfriend-paths=film.jar tests/EdgeTest.kt -d edge-test.jar
java -cp "film.jar;edge-test.jar" com.galleryai.film.EdgeTestKt
```

### 高精度工作流

- 在编辑器展开「高精度输出」，可切换 1024、2048、4096 或原尺寸。1:1 用于检查细节。RAW 在白平衡模式相同时复用最近一次全图解码，在线性空间按像素覆盖面积缩小。
- 原生解码输出线性 RGB16，显影和调整使用浮点数据。部分原版算法仍使用低精度辅助检测图。显示画布和普通副本走常规显示精度。普通照片的浏览器解码通常为 8 位，升位无法恢复输入丢失的细节。
- 选择 sRGB 或 Display P3，导出带 ICC 的无压缩 RGB TIFF，每通道 16 位。此路径支持裁剪和调整，输出为 SDR。转换到 P3 不能恢复显影前已发生的色域裁切。
- WebGL 2 以 512 × 512 分块执行预览和 TIFF 输出的色调矩阵、传递函数及色彩转换。不可用时回退 CPU。外部 DCP 等复杂处理仍使用 CPU。分块限于后处理，解码和显影仍需整图内存。大图出现内存不足时请降低预览尺寸。
- 第一次调用时启动常驻 Kotlin 显影器，串行处理任务。LibRaw 和 JTL 独立启动，JTL 切换照片或模式时需重新计算。
- 本地服务运行时可用 python film/tests/precision.py 样片.cr2 核对 ICC、位深、裁剪和 CPU 与 WebGL 的误差。需安装 NumPy、Pillow、Playwright 和 Chromium。

### 构建与测试

首次构建需要联网获取 npm 和 Cargo 依赖，并需要 Python 3.12 以上。可选资源转换和图像测试另需 NumPy。独立解码器还需将 LLVM-MinGW 的 bin 目录加入 PATH，提供 x86_64-w64-mingw32-gcc 和 x86_64-w64-mingw32-g++。Windows 原生发布构建需要设置 JAVA_HOME 的 JDK 21、可从 PATH 调用的 Kotlin 2.2.21、Node 22.12 以上版本、Rust MSVC 1.93.1 或兼容工具链、Visual Studio C++ 构建工具与 Windows SDK。请在 x64 开发者 PowerShell 中执行 ./build.ps1。如有需要将 GPUI_FXC_PATH 指向 Windows SDK 的 fxc.exe。脚本要求 out 尚不存在，已有构建请先移至其他目录。产物在 out 目录。MSVC 发布构建会在编译期处理着色器，与本次 Linux 交叉构建使用的调试路径不同。

Linux 交叉构建使用 Rust 1.93.1 的 x86_64-pc-windows-gnu 目标及 LLVM-MinGW 20250417 UCRT。工具链需要能解析 gcc 和 gcc_eh 静态库名，本次分别使用 LLVM compiler-rt builtins 和 libunwind 静态库。执行 npm ci 和 npm run build 后，在 native 目录执行 cargo fetch，再以已下载的 gpui-0.2.2 源码目录为参数运行 python prepare.py。脚本将着色器路径改为程序旁的 shaders 子目录。执行以下命令。交叉构建会让 Cargo.lock 改为本地 GPUI 路径，原生发布构建请使用包中原始锁文件。

```sh
cargo build --target x86_64-pc-windows-gnu --config 'patch.crates-io.gpui.path="gpui-local"'
```

复制 target/x86_64-pc-windows-gnu/debug/gallery-ai.exe、webview2-com-sys 0.38.2 的 x64/WebView2Loader.dll，并把 gpui-local/src/platform/windows 下的三个 hlsl 放入 shaders 子目录。

在项目根目录执行 `node tests-release.mjs` 可离线验证资源检查、像素换算、直方图与打包策略。执行 node dcp-test.mjs 配置文件目录 可验证解析与像素运算。生产构建后可使用 Python、Pillow、Playwright、Chromium 和 DejaVuSans 字体运行 python smoke.py。可按顺序提供人像 JPEG、RAW、Ultra HDR JPEG、视频路径。若存在原仓库的 dcp 目录，会一并验证批量导入与导出。

### 来源

- GalleryAI 的 DcpProfile、DcpRenderer、CompositionRules、Lut3D 和 label_zh.json。许可证见 licenses。
- [Pico](https://github.com/nenadmarkus/pico/tree/6ed0feb/bench/cascades) 的 2013 facefinder 级联。
- [ONNX Model Zoo MobileNetV2](https://github.com/onnx/models/tree/main/validated/vision/classification/mobilenet)、[ImageNet 标签](https://github.com/pytorch/hub/blob/master/imagenet_classes.txt)、ONNX Runtime Web、Tesseract.js 和对应语言包。
- [LibRaw WASM](https://github.com/ybouane/LibRaw-Wasm) 与 [LibRaw](https://github.com/LibRaw/LibRaw)，[Open UltraHDR](https://github.com/adamsilverstein/lib-open-ultrahdr) 和 libultrahdr。运行文件和依赖版本见锁文件及 licenses。


#### 独立解码器

This software is based in part on the work of the Independent JPEG Group.

raw 目录包含 LibRaw 源码（LGPL 2.1）、zlib 和 IJG JPEG 9f 源码。许可与声明见 licenses。可用 python raw/build.py win native/target/raw-build 解包、编译并链接。修改解包后的库时请先清空对应 win 对象目录，再执行同一命令并用生成的 raw.exe 替换 film/raw.exe。


</details>
