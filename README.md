# GalleryAI Windows 0.10.2 · GPUI 原生预览版

Windows x64 原生窗口。仅提供 JTL 集成预览包。无需 WebView2、Node.js 或本地 HTTP 服务。解压后运行 GalleryAI.exe。照片、DCP、显影资源均从本地读取。

1. 打开照片或递归选择文件夹。左侧图库与右侧风格列表按可见范围滚动加载。快速切换时优先生成最后选中的预览，最近三张预览保存在内存里。预览长边最多 1920 像素，导出仍使用原始分辨率。原始文件不被覆盖。
2. 默认使用 JTL。其他引擎请使用 DCP 按钮选择本地配置，或将文件放入程序旁的 dcp 文件夹并重启。点源和目标按钮循环选择。源配置只校正 RAW。富士需选择源 DCP，默认使用原版 X100VI 文件中的双光源校准，点击目标可切换自定义 DCP。徕卡 M 需要匹配的目标配置。哈苏可用包内目标。
3. 选择风格后点击显影并保存 TIFF。在源文件夹生成带编号的副本。点击查看原片比较。非 JTL 显影支持曝光调整。RAW 预览为近似显示，未进行显示器 ICC 转换。
4. 显影使用本机 LibRaw、JVM 和独立 JTL 进程。JTL 仅限非商业使用，许可见 JTL-1.3.4/LICENSE.md。L-Log 需自行提供对应 bin，OPPO 需目标 DCP。

本分支仍在移植。未包含旧界面的 AI 检索、OCR、视频、收藏管理、裁剪、直方图、完整参数面板和 HDR 导出。现有 Vue 文件仅供迁移对照，不参与构建。未在 Windows 真机验证。

## 构建

Windows x64 使用 Rust MSVC、Visual Studio C++ 工具、JDK 21、Kotlin 编译器和 Python 3.11+ 执行 build.ps1。可选数据与独立 JTL 程序另行按许可安装。Linux 交叉编译使用 native/prepare.py 修补 GPUI 0.2.2 的着色器路径，Cargo 通过 patch.crates-io.gpui.path 指向修补目录，使用 x86_64-pc-windows-gnu 目标。保留 shaders 目录。第三方文件见 NOTICE.md 和 film/GalleryAI-NOTICE。

富士原版校准需要 Android GalleryAI 6.0 vc302 的 20 个 film/x100vi_*.bin，已在本地集成包内提供。自行构建可在有使用权限时运行 python film/prepare_assets.py 路径.apk 并复制其中的 x100vi_*.bin 到 out/film/data/film/。源码附带的 AnyCam v2 文件未嵌入校准表，需选择目标 DCP。缺少校准时会报错。
