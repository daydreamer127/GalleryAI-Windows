# GalleryAI Windows 1.1.0 · 版权、修改与再分发

本项目是独立的非官方 Windows 移植版。Windows 移植代码与整合后的项目按 **GPL-3.0-or-later** 提供，详见 [LICENSE](LICENSE)。保留原始文件的版权与许可。各独立依赖、数据和工具仍受其自身条款约束。本项目不授予任何厂商品牌或商标权，亦不提供担保。

## 代码来源

- 智能 LUT 模块取自 [GalleryAI cc55bc5](https://github.com/wuchuzuoyou/GalleryAi---Intelligent-Photo-Album/tree/cc55bc5/feature/composition)，Copyright (c) 2026 GalleryAI contributors，MIT，完整许可见 lut/LICENSE，随程序提供 film/LUT-LICENSE.txt。Windows 适配包括像素输入、模型推理、推荐反馈和 GPUI 界面。

- [GalleryAI](https://github.com/wuchuzuoyou/GalleryAi---Intelligent-Photo-Album/tree/cc55bc589a1fcf591c7a5167d058ede91eeb63c8)，Copyright (c) 2026 GalleryAI contributors。原项目 MIT 部分见 [MIT 全文](licenses/GalleryAI.txt)。移植内容包括 DCP、构图、标签、编辑与胶片显影。上游原始 [NOTICE](film/GalleryAI-NOTICE) 描述的是 Android 项目，其中的资产列表不代表本仓库包含相应资产。
- [AnyCam](https://github.com/benbaobaoshigemi/AnyCam) 派生算法按 GPL-3.0-or-later 分发。涉及的引擎、校准与工具见上游 NOTICE 第五节和 [显影模块声明](film/NOTICE.md)。请保留源码及修改说明。
- 2026 年 Windows 版修改包括以 Rust、GPUI、Wry 与 Vue 3 重建桌面外壳和编辑器，替换 Android 图像、文件与缓存接口，引入独立 RAW 适配、JVM 工作进程、WebGL 后处理、浮点成片、保边降噪、TIFF 输出、分屏预览和本地资源检查。
- [GPUI](licenses/GPUI.txt) 与 [Wry](licenses/Wry.txt) 等依赖声明见 [licenses](licenses/) 和锁文件。交叉构建的 prepare.py 调整 GPUI 调试着色器搜索路径。Windows 本地构建使用已锁定的上游版本。
- raw/ 中 LibRaw 使用 LGPL 2.1 选项，另含 zlib 与 IJG JPEG 源码。许可见 licenses/LibRaw-copyright.txt、LibRaw-LGPL.txt、zlib.txt 和 IJG.txt。保留重新编译及替换独立解码器的能力，步骤见 README。This software is based in part on the work of the Independent JPEG Group.
- public/facefinder 源自 [Pico](https://github.com/nenadmarkus/pico/tree/6ed0feb/bench/cascades)，MIT。分类使用 [ONNX Model Zoo MobileNetV2](https://github.com/onnx/models/tree/main/validated/vision/classification/mobilenet) 和 ImageNet 类别名，见 licenses/onnx-models.txt。ICC 文件由 raw/profile.py 使用 LittleCMS 生成。

## 数据与组件

bundled/film 包含 [AnyCam GPL 版本 a2f1ab7](https://github.com/benbaobaoshigemi/AnyCam/tree/a2f1ab7694b52b73743782a55517fb8a6560319f/assets) 的原始文件，按 GPL-3.0-or-later 分发。film/install_profiles.py 原样安装数据。富士和徕卡 M 的校准来自用户选择的目标 DCP。集成便携包另附独立的 Jiangtherapee-to-Leica 1.3.4，条款见 JTL-1.3.4/LICENSE.md。

- [Jiangtherapee-to-Leica](https://github.com/y-g-jiang/Jiangtherapee-To-Leica) 由姜尧耕开发。主分支只提供独立进程调用接口和署名，不含其应用、模型或运行库。上游自有部分适用 PolyForm Noncommercial 1.0.0 及附加署名条件。使用者须另行取得并遵守[上游条款](https://github.com/y-g-jiang/Jiangtherapee-To-Leica/blob/main/LICENSE.md)。本项目的 GPL 不改变这些限制。
- 不含 Adobe DCP、GalleryAI APK、ARRI 或 Leica 厂商 LUT。目录中的名称用于兼容性识别。请只在授权范围内自行安装和使用数据。自用配置目录不得混入公开包。

## 分发提醒

分发修改版时请标记变更及日期，并保留许可和署名。分发 GPL 程序二进制时请按 GPL 第 6 条提供完整对应源码、构建和安装脚本，同时检查随附运行时、库及模型的独立义务。公开源码版本不附带 Windows 运行时。请勿将含个人配置和可选资源的旧版便携包直接重新发布。

## 0.14.0 本地媒体和算法

本次修改参考上述 GalleryAI 源码的 CompositionRules.kt、LutProfiler.kt 与 HdrXdr.kt。Windows 显示使用 WCS、D3D11 和 DXGI。分类与场景融合使用本机 MobileNet，不含 Google ML Kit。

media 目录为独立本地进程，含 Python 3.12.10 嵌入版、Pillow、pillow-heif（含 libheif、libde265、x265）、tesserocr 及其本机库、Apache-2.0 的 Tesseract 简中与英文数据。保留各自的许可证，参见 media/LICENSE.txt、media/*.dist-info/licenses/、media/tessdata/LICENSE。构建输入、下载地址与 SHA-256 见 ai/media-lock.json。相关上游源码可见 https://github.com/bigcat88/pillow_heif 、https://github.com/strukturag/libheif 、https://github.com/strukturag/libde265 、https://bitbucket.org/multicoreware/x265_git 、https://github.com/sirfz/tesserocr 、https://github.com/tesseract-ocr/tesseract 。公开再发行前应核实所附二进制的对应源码和许可义务及当地编解码专利要求。

raw/film_raw.h 的 FilmRaw 类取自 GalleryAI Android 提交 cc55bc5 的 app/src/main/cpp/hncsraw.cpp。raw/ 下的 dng_gain_map.h、raw_chroma_noise.h、raw_edge_chroma.h 和 raw_highlight.h 来自同一目录。上游 https://github.com/wuchuzuoyou/GalleryAi---Intelligent-Photo-Album 。Windows 解码适配和上述代码按 GPL-3.0-or-later 提供，第三方库保留各自许可。原项目声明见 film/GalleryAI-NOTICE。

### 1.0.0 内置构图模型

- NIMA MobileNet v1，Somshubra Majumdar，MIT 项目 [neural-image-assessment v0.3](https://github.com/titu1994/neural-image-assessment/releases/tag/v0.3)。使用 ai/convert_nima.py 将 mobilenet_weights.h5 转换为 ONNX，保留十类概率输出。输入为 NHWC 224 × 224，RGB 归一化至 [-1, 1]。
- U²-Net Lite，Xuebin Qin 等，[U-2-Net](https://github.com/xuebinqin/U-2-Net)（Apache-2.0），使用 [rembg v0.0.0](https://github.com/danielgatis/rembg/releases/download/v0.0.0/u2netp.onnx) 发布的 u2netp.onnx。rembg 项目为 MIT 许可。
- 项目许可原文见源码 ai/licenses 或发行包 licenses/ai。两个模型仅随完整包分发，源码包含转换和测试脚本。各项目许可独立于 JTL 的非商业许可。
