# GalleryAI Windows 0.10.4 · GPUI 原生预览版

Windows x64 原生窗口。仅提供 JTL 集成预览包。无需 WebView2、Node.js 或本地 HTTP 服务。解压后运行 GalleryAI.exe。照片、DCP、显影资源均从本地读取。

1. 打开照片或递归选择文件夹。左侧图库与右侧风格列表按可见范围滚动加载。快速切换时优先生成最后选中的预览，最近三张预览保存在内存里。预览长边最多 1920 像素，导出仍使用原始分辨率。原始文件不被覆盖。
2. 默认使用 JTL。其他引擎请使用 DCP 按钮选择本地配置，或将文件放入程序旁的 dcp 文件夹并重启。点源和目标按钮循环选择。源配置只校正 RAW。富士需选择源 DCP，默认使用原版 X100VI 文件中的双光源校准，点击目标可切换自定义 DCP。徕卡 M 需要匹配的目标配置。哈苏可用包内目标。
3. 选择风格后点击「显影参数」调整参数，用「显影预览」查看结果，再点击「显影并保存 TIFF」。在源文件夹生成带编号的副本。点击查看原片比较。非 JTL 显影支持曝光调整。RAW 预览为近似显示，未进行显示器 ICC 转换。
4. 显影使用本机 LibRaw、JVM 和独立 JTL 进程。JTL 仅限非商业使用，许可见 JTL-1.3.4/LICENSE.md。L-Log 需自行提供对应 bin，OPPO 需目标 DCP。

## AI 检索与裁剪

打开文件夹，点击「AI 分类与索引」。本机 MobileNet V2 为每张照片选出三个候选标签，索引保存在 %LOCALAPPDATA%/GalleryAI/mobilenet-v2.json。再次索引时按文件路径、大小和修改时间复用结果。搜索框支持文件名、中英文标签和空格分隔的多个关键词，可同时筛选收藏。识别结果可能有误。

在右侧打开「裁剪」，选择原图、方形、3:2、4:3、16:9、4:5、2:3 或 9:16，调整缩放和水平、垂直位置。点击「完成裁剪」后继续显影，或对普通照片直接保存 TIFF 副本。切换照片会重置裁剪。显影 TIFF、JTL 和 Ultra HDR 使用同一裁剪范围。

图像下方展示当前预览的 RGB 和亮度直方图，横轴为 0 到 255，纵轴使用平方根缩放。调整参数后重新点击预览。JTL 使用其独立的三种模式。

哈苏、OPPO 和增强设为「范围」的徕卡 M9 支持「HDR 预览」和「导出 Ultra HDR」。预览将最高 5 倍线性亮度压缩到 SDR 屏幕。导出为全尺寸 JPEG，包含 SDR 底图与半分辨率 RGB 增益图。普通 JPEG 查看器显示 SDR 底图。预览可能因缩放呈现不同的颗粒和纹理。

开发者修改旧版参数定义后，从仓库根目录运行 node native/controls.mjs 更新 GPUI 参数目录。

原生图库支持单张收藏和收藏筛选。收藏存入 Windows 本地应用数据目录。旧版浏览器收藏数据尚未迁移。

以下旧版核心功能仍需移植到 GPUI。新版发行说明应列出当前差异，功能对齐前继续提供 [0.9.0 下载](https://github.com/daydreamer127/GalleryAI-Windows/releases/tag/v0.9.0)。

- 图库与检索：批量收藏、OCR、视频浏览。
- 编辑与输出：构图建议、带 ICC 的 TIFF 和 HDR 导出。
- 回归验证：原片与成片对比、RAW 与 DCP、富士原版校准、JTL 集成与全尺寸输出。

旧版 Vue 代码用于迁移对照。原生版本尚待 Windows 真机验证。

## 构建

Windows x64 使用 Rust MSVC、Visual Studio C++ 工具、JDK 21、Kotlin 编译器和 Python 3.11+ 执行 build.ps1。可选数据与独立 JTL 程序另行按许可安装。Linux 交叉编译使用 native/prepare.py 修补 GPUI 0.2.2 的着色器路径，Cargo 通过 patch.crates-io.gpui.path 指向修补目录，使用 x86_64-pc-windows-gnu 目标。保留 shaders 目录。第三方文件见 NOTICE.md 和 film/GalleryAI-NOTICE。

富士原版校准需要 Android GalleryAI 6.0 vc302 的 20 个 film/x100vi_*.bin，已在本地集成包内提供。自行构建可在有使用权限时运行 python film/prepare_assets.py 路径.apk 并复制其中的 x100vi_*.bin 到 out/film/data/film/。源码附带的 AnyCam v2 文件未嵌入校准表，需选择目标 DCP。缺少校准时会报错。
