# Guangyu photo 1.5.0 · 版权、修改与再分发

本项目是独立维护的 AnyCam Windows 桌面项目。原有移植代码的来源与许可保留如下。Windows 桌面主程序和独立 RAW 解码器按 **GPL-3.0-or-later** 提供，详见 [LICENSE](LICENSE)。保留原始文件的版权与许可。各独立依赖、数据和工具仍受其自身条款约束。本项目不授予任何厂商品牌或商标权，亦不提供担保。

## 代码来源

- Rust ONNX 推理绑定 ort 和 ort-sys 2.0.0-rc.10，MIT，详见 licenses/ort-MIT.txt。ONNX Runtime 保留发行包内原始许可。

- 智能 LUT 模块取自 [GalleryAI cc55bc5](https://github.com/wuchuzuoyou/GalleryAi---Intelligent-Photo-Album/tree/cc55bc5/feature/composition)，Copyright (c) 2026 GalleryAI contributors，MIT，完整许可见 lut/LICENSE，随程序提供 film/LUT-LICENSE.txt。Windows 适配包括像素输入、模型推理、推荐反馈和 GPUI 界面。

- [GalleryAI](https://github.com/wuchuzuoyou/GalleryAi---Intelligent-Photo-Album/tree/cc55bc589a1fcf591c7a5167d058ede91eeb63c8)，Copyright (c) 2026 GalleryAI contributors。原项目 MIT 部分见 [MIT 全文](licenses/GalleryAI.txt)。移植内容包括 DCP、构图、标签、编辑与胶片显影。上游原始 [NOTICE](film/GalleryAI-NOTICE) 描述的是 Android 项目，其中的资产列表不代表本仓库包含相应资产。
- [AnyCam](https://github.com/benbaobaoshigemi/AnyCam) 旧版 a2f1ab7 派生算法按 GPL-3.0-or-later 分发。涉及的引擎、校准与工具见上游 NOTICE 第五节和 [显影模块声明](film/NOTICE.md)。请保留源码及修改说明。
- Windows 版使用 Rust 与 GPUI。旧版桌面外壳及工具的声明存于 docs/history/licenses。
- [GPUI](licenses/GPUI.txt) 等依赖声明见 [licenses](licenses/) 和锁文件。交叉构建的 prepare.py 调整 GPUI 调试着色器搜索路径。Windows 本地构建使用已锁定的上游版本。
- raw/ 中 LibRaw 使用 LGPL 2.1 选项，另含 zlib 与 IJG JPEG 源码。许可见 licenses/LibRaw-copyright.txt、LibRaw-LGPL.txt、zlib.txt 和 IJG.txt。保留重新编译及替换独立解码器的能力，步骤见 README。This software is based in part on the work of the Independent JPEG Group.
- public/facefinder 源自 [Pico](https://github.com/nenadmarkus/pico/tree/6ed0feb/bench/cascades)，MIT。分类使用 [ONNX Model Zoo MobileNetV2](https://github.com/onnx/models/tree/main/validated/vision/classification/mobilenet) 和 ImageNet 类别名，见 licenses/onnx-models.txt。ICC 文件由 raw/profile.py 使用 LittleCMS 生成。

## 数据与组件

当前源码不再附带旧版 AnyCam 的 X2D II HNCS。旧显影源码和重复风格资源已经移除。机身校准与 RAW 代码继续保留原始许可，见 film/NOTICE.md。开发版可独立安装 Jiangtherapee-to-Leica 1.3.4 显影模块，条款见 jtl-core/LICENSE.md 和 jtl-core/notices。

- [Jiangtherapee-to-Leica](https://github.com/y-g-jiang/Jiangtherapee-To-Leica) 由姜尧耕开发。源码仓库提供显影进程接口、本地装配脚本和校验清单，不含上游算法源码、模型或运行库。上游自有部分适用 PolyForm Noncommercial 1.0.0 及附加署名条件。使用者须另行取得并遵守[上游条款](https://github.com/y-g-jiang/Jiangtherapee-To-Leica/blob/main/LICENSE.md)。本项目的 GPL 不改变这些限制。
- 开源源码不含 Adobe DCP、GalleryAI APK、ARRI 或 Leica 厂商 LUT。目录中的名称用于兼容性识别。请只在授权范围内自行安装和使用数据。自用配置目录不得混入公开包。

## 分发提醒

分发修改版时请标记变更及日期，并保留许可和署名。分发 GPL 程序二进制时请按 GPL 第 6 条提供完整对应源码、构建和安装脚本，同时检查随附运行时、库及模型的独立义务。公开源码版本不附带 Windows 运行时。请勿将含个人配置和可选资源的旧版便携包直接重新发布。

## 0.14.0 本地媒体和算法

本次修改参考上述 GalleryAI 源码的 CompositionRules.kt、LutProfiler.kt 与 HdrXdr.kt。Windows 显示使用 WCS、D3D11 和 DXGI。分类与场景融合使用本机 MobileNet，不含 Google ML Kit。

media 目录为独立本地进程，含 Python 3.12.10 嵌入版、Pillow、pillow-heif（含 libheif、libde265、x265）、tesserocr 及其本机库、Apache-2.0 的 Tesseract 简中与英文数据。保留各自的许可证，参见 media/LICENSE.txt、media/*.dist-info/licenses/、media/tessdata/LICENSE。构建输入、下载地址与 SHA-256 见 ai/media-lock.json。相关上游源码可见 https://github.com/bigcat88/pillow_heif 、https://github.com/strukturag/libheif 、https://github.com/strukturag/libde265 、https://bitbucket.org/multicoreware/x265_git 、https://github.com/sirfz/tesserocr 、https://github.com/tesseract-ocr/tesseract 。公开再发行前应核实所附二进制的对应源码和许可义务及当地编解码专利要求。

历史版本的 raw/film_raw.h 的 FilmRaw 类取自 GalleryAI Android 提交 cc55bc5 的 app/src/main/cpp/hncsraw.cpp。raw/ 下的 dng_gain_map.h、raw_chroma_noise.h、raw_edge_chroma.h 和 raw_highlight.h 来自同一目录。上游 https://github.com/wuchuzuoyou/GalleryAi---Intelligent-Photo-Album 。Windows 解码适配和上述代码按 GPL-3.0-or-later 提供，第三方库保留各自许可。原项目声明见 film/GalleryAI-NOTICE。2026-12-30 已移除这五个头文件。现行实现见 raw/README.md，独立解码器对应源码随构建放在 film/raw-source.zip。

### 1.0.0 内置构图模型

- NIMA MobileNet v1，Somshubra Majumdar，MIT 项目 [neural-image-assessment v0.3](https://github.com/titu1994/neural-image-assessment/releases/tag/v0.3)。使用 ai/convert_nima.py 将 mobilenet_weights.h5 转换为 ONNX，保留十类概率输出。输入为 NHWC 224 × 224，RGB 归一化至 [-1, 1]。
- U²-Net Lite，Xuebin Qin 等，[U-2-Net](https://github.com/xuebinqin/U-2-Net)（Apache-2.0），使用 [rembg v0.0.0](https://github.com/danielgatis/rembg/releases/download/v0.0.0/u2netp.onnx) 发布的 u2netp.onnx。rembg 项目为 MIT 许可。
- 项目许可原文见源码 ai/licenses 或发行包 licenses/ai。两个模型仅随完整包分发，源码包含转换和测试脚本。各项目许可独立于 JTL 的非商业许可。

本地完整版通过独立 RGB16 过滤进程调用 [AnyCam 977548d](https://github.com/benbaobaoshigemi/AnyCam/tree/977548dbe01ffbbad94c540d56778c16dd466b87)。新版本适用其仓库 LICENSE 和 NOTICE 中的 GPLNC-1.0（2026-12-21 版）及第三方条款。安装脚本仅供本地使用，取得的完整上游目录保留这些文件。不得把该目录当作 GPL-3.0-or-later 源码发布。optics 目录适用 optics/LICENSE 与 optics/NOTICE。旧版 native/src/optics.rs 内嵌解释器代码适用原许可，现已移除。新编写的 Rust 管道客户端随桌面主程序提供。各引擎独立分发、按各自条款授权。不得将 GPL 代码改授 GPLNC。

## v1.2.0 变更与资源

2026-12-30，Windows 维护者移除旧 Vue 工程、迁移原生控件、接入 GAIC 期刊模型并新增可选的目标机身内嵌配置。历史版本条目仅记录原有来源。

- GAIC 作者 Hui Zeng 等，[研究项目源码与权重来源](https://github.com/HuiZeng/Grid-Anchor-based-Image-Cropping-Pytorch/tree/344e86fb54b4b083d83c405aa63d7fbeeed4fcdc)。Windows 版转换为 ONNX，改用本地 Rust 生成候选并融合主体保护与美学评分。随附 licenses/ai/GAIC-MIT.txt，源码详见 ai/GAIC.md。
- 六份 Adobe Standard 机身配置由发布者提供并确认已获公开再分发授权。仅作为显影目标数据内嵌于发行程序，清单见 tools/targets.json。Adobe、相机品牌及配置数据权利属于各自权利人，桌面程序的 GPL 声明不对这些数据另行授权。
- 本地安装工具 anycam-setup 中的适配脚本对应源码树 optics，保留独立 LICENSE 与 NOTICE。AnyCam 与 JTL 运行库不在本次公开核心 ZIP 内。Windows GNU 交叉构建使用 native/prepare.py 修改 GPUI 的 HLSL 路径。

## v1.3.0 更名与算法变更

2026-12-30，Windows 维护者将项目更名为 Guangyu photo，重写构图评分、场景分析、LUT 画像与推荐反馈。历史来源与许可保留。此版另加入用户提供的 Fujifilm X100VI Adobe Standard 目标配置，随程序内嵌，源码不含配置文件。

2026-12-30，集成版另附独立 AnyCam、JTL 运行环境，见 [混合许可说明](MIXED-LICENSES.md)。上文核心版说明仅适用于核心构建。

## v1.3.0 ARRI 显影修订

Windows 维护者修改了 ARRI 资源解析、检查和打包。v1.5.0 运行时从 ARRI 与 Leica 官方站点获取 LUT，权利归原权利人，桌面程序与适配器的开源许可不涵盖这些数据。参见 [ARRI Look Files](https://www.arri.com/en/learn/image-science/arri-look-files) 与 [ARRI LUT Generator](https://www.arri.com/en/learn-help/learn-help-camera-system/tools/lut-generator)。不得将免费获取理解为额外的再分发授权。
