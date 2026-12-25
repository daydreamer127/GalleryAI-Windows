# GalleryAI Windows 0.9.0

非官方 Windows x64 移植版，采用 Vue 3、GPUI 和 WebView2。此版本公开源码、构建脚本、依赖锁文件和测试。支持本地相册、RAW 解码、胶片显影接口、A/B 对比、保边降噪和带 ICC 的 16 位 TIFF 输出。

- 普通照片按行分段读取，减少整图临时缓冲。sRGB 线性化保留逐通道换算精度。
- 显影面板检查可选资源，显示缺失文件和安装位置。默认构建不会自动下载或打包机身数据库、Adobe DCP、厂商 LUT 或 JTL。
- Windows 移植代码按 GPL-3.0-or-later 发布。原项目 MIT 声明、AnyCam 派生模块以及第三方依赖条款详见 LICENSE、NOTICE.md 和 film/GalleryAI-NOTICE。
- JTL 是用户另行安装的独立程序，受非商业及附加署名条件限制。请勿将旧版便携包作为开源版再次分发。

已在 Linux 测试前端生产构建、JPEG 和 CR2 编辑、TIFF 精度及可选资源提示，并交叉编译 Windows x64。真实 Windows 桌面、硬件 GPU 和 MSVC 发布构建仍待验证。构建与测试步骤见 README.md。
