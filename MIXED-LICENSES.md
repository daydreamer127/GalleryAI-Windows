# Guangyu photo 1.4.2 混合许可说明

本发行包分发多个可分开运行的程序。各授权只适用于相应组件。保留全部版权标识、修改记录、第三方条款和对应源码。请在使用、修改和再分发前阅读原文。

| 组件 | 条款与文件 |
|---|---|
| GPUI 桌面程序、独立 RAW 解码器 | GPL-3.0-or-later，见根目录 LICENSE。依赖适用各自条款。解码器重建材料见 film/raw-source.zip |
| AnyCam 1.4.0、optics 适配器、tools/integrate.py | PerryLink GPLNC-1.0，2026-12-21 修订版。遵守 No Claude 限制，不得将这些内容交给 Claude 或其他被排除方处理。详见 optics/LICENSE 和 optics/NOTICE。原版源码见 optics/original.zip，修改版见 optics/upstream 与 optics/CHANGES.txt |
| Jiangtherapee-to-Leica 1.3.4 作者自有部分 | PolyForm Noncommercial 1.0.0 与附加署名条件，仅限非商业用途。须保留同一界面的项目名和仓库链接。见 jtl-core/LICENSE.md 和 jtl-core/notices |
| JTL 第三方组件 | 原许可分别适用，含 GPL、LGPL 等。见 jtl-core/native-source.zip、notices 与相应源码。M10-R 测光程序包含独立固件组件，发布者确认获再分发授权，不据此授予其他权利 |
| ARRI Look Library、显示 LUT 和 Leica L-Log | v1.4.2 首次启动后从厂商站点下载，适用各厂商条款，详见 NOTICE.md。 |
| 配置与模型 | Adobe Standard 目标 DCP 仅嵌入发行程序，未纳入源码授权。模型和其他数据见 NOTICE.md、licenses 和各组件声明 |

Required Notice: Copyright (c) 2026 姜尧耕 / [Jiangtherapee-to-Leica](https://github.com/y-g-jiang/Jiangtherapee-To-Leica)

桌面端通过独立子进程调用显影服务。移除 optics 或 jtl-core 后仍可使用桌面图库和普通编辑。不要将整包作为单一 GPL 或 GPLNC 项目重新授权。完整对应桌面源码和构建工具见 [v1.4.2 发布页](https://github.com/daydreamer127/Guangyu-photo/releases/tag/v1.4.2)。
