# GalleryAI Windows v1.1.0

[本版更新与安装说明](RELEASE-1.1.0.md) · Windows x64 完整安装包，含 JTL、显影引擎和本地 AI 模型。

**Windows x64 本地智能相册与 RAW 显影工具** · [Android GalleryAI](https://github.com/wuchuzuoyou/GalleryAi---Intelligent-Photo-Album) 的非官方 Windows 移植版

用一套原生 GPUI 界面整理照片、挑选构图、预览胶片风格，再用 RGB 曲线与八色 HSL 精调颜色。照片和显影配置从本地读取，完整包内置离线 AI 模型，无需安装 WebView2 或 Node.js。

**[下载 v1.1.0 Windows x64 完整版](https://github.com/daydreamer127/GalleryAI-Windows/releases/download/v1.1.0/GalleryAI-Windows-1.1.0-GPUI-JTL-X2D.zip)** · [最新发行版](https://github.com/daydreamer127/GalleryAI-Windows/releases/latest) · [SHA-256 校验](https://github.com/daydreamer127/GalleryAI-Windows/releases/download/v1.1.0/SHA256SUMS.txt)

> **源码导航**　`main` 已采用 GPUI 原生版源码。需要复现正式版时，请使用 [v1.1.0 标签](https://github.com/daydreamer127/GalleryAI-Windows/tree/v1.1.0)。直接运行请下载上方完整包，源码压缩包不含完整运行资源。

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
| 智能 LUT | 导入 .cube 后按场景、肤色及色调结构推荐，支持自适应强度及本地偏好记录 |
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

- v1.1.0 忽略旧编辑记录中的 RAW 档位。重新显影可能改变亮度、色彩和边缘细节，需复现旧效果时请保留原程序与导出副本。特殊传感器的插值取决于 LibRaw 支持情况。
- 哈苏、OPPO 和增强设为「范围」的徕卡 M9 支持 Ultra HDR。主面板使用 SDR 色调映射，支持 HDR 的屏幕可通过「更多工具 → Windows HDR」打开独立 scRGB 预览。支持胶片后调色及原生增益图保留。
- 本版经过交叉编译和离线测试，Windows 实机的显卡、HDR、多显示器 ICC 及不同相机 RAW 兼容性仍待验证。[反馈问题](https://github.com/daydreamer127/GalleryAI-Windows/issues)时请附 Windows 版本、显卡、相机型号和复现步骤。

## 构建

在 Windows x64 准备 Rust MSVC 工具链、Visual Studio C++ 桌面工具、JDK 21、Kotlin、Python 和 MinGW-w64。设置 JAVA_HOME，准备第三方资源后从仓库根目录执行 `./build.ps1`。构建输出位于 out。JTL 和厂商素材需按各自许可准备。运行环境需保留 film/lut.jar、film/film.jar、film/classifier.jar 和 film/ort.jar。

## 开发与许可

[原生版使用与构建指南](https://github.com/daydreamer127/GalleryAI-Windows/blob/v1.1.0/README.md#构建) · [下载 v1.1.0 源码包](https://github.com/daydreamer127/GalleryAI-Windows/releases/download/v1.1.0/GalleryAI-Windows-1.1.0-Source.zip) · [许可证](https://github.com/daydreamer127/GalleryAI-Windows/blob/v1.1.0/LICENSE) · [第三方声明](https://github.com/daydreamer127/GalleryAI-Windows/blob/v1.1.0/NOTICE.md)

项目源码采用 GPL-3.0-or-later。独立 JTL 程序、模型和厂商资源按各自许可使用。自行构建时请按指南准备相应资源，分发前请核对第三方条款。

Required Notice: Copyright (c) 2026 姜尧耕 / [Jiangtherapee-to-Leica](https://github.com/y-g-jiang/Jiangtherapee-To-Leica)

[旧版 WebView2 文档（仅供历史参考）](https://github.com/daydreamer127/GalleryAI-Windows/blob/ebf3031b18f6e560c5c0e103d4af093d94b83b00/README.md#galleryai-windows-090)
