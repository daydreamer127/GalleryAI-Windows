# GalleryAI Windows v1.1.0 · HDR 与宽色域

本次为 Windows x64 完整集成版。包含此前本地 P1、v1.4.0 和 v1.5.0 的功能，公开发行版本号统一为 v1.1.0。

## 安装

下载 GalleryAI-Windows-1.1.0-GPUI-JTL-X2D.zip，核对 SHA256SUMS.txt 后解压到新目录，运行 GalleryAI/GalleryAI.exe。无需安装旧版或另行下载显影引擎。请保留原目录、自备 DCP 与 LUT，升级前备份 %LOCALAPPDATA%\GalleryAI。请勿混用旧版补丁和运行库。

## HDR 与色彩

- 支持的 Ultra HDR JPEG 读取 ISO 21496-1 或 Adobe 增益图。显影后的 SDR 预览按原图方向、增益图尺寸和各通道曲线重建，使用统一的高光缩放比例减少色偏。
- 对支持的照片打开「更多工具 → Windows HDR」。在系统已启用 HDR 的显示器上使用独立 FP16 scRGB 窗口，按任意键或单击退出。按显示器参考白、峰值亮度及增益图容量调节增益。参考白或峰值不可用时分别回退到 203 尼特或参考白的 5 倍。
- Display P3 色调映射预览优先使用显示器 ICC，scRGB 路径保留宽色域转换所需的负分量。主界面仍以 SDR 显示。原生 HDR 预览最长边 4096 像素，不改变导出尺寸。
- 增益与传递函数使用预计算表，大图按连续像素块并行处理，最多八线程。修复奇数尺寸底图转换时的边界问题。

## 随包功能

- GPUI 深浅主题、可调工作区、虚拟副本、撤销重做、胶片后调色、RGB 曲线与八色 HSL。
- 安卓 AHD、DNG 自动校正、DCP 管理、JTL、哈苏目标 DCP 和富士机身风格。非 JTL 胶片仍需选择源 DCP。
- 内置 NIMA 和 U²-Net Lite。普通编辑导入 .cube 后可使用智能 LUT 推荐、强度学习及理由说明。GAIC 与姿态模型可选，未随包提供。
- Windows 真机显卡、多屏 ICC、HDR 亮度与真实亿像素 RAW 仍待实机验收。

源码采用 GPL-3.0-or-later，第三方组件与素材遵循各自许可，详见 NOTICE.md。JTL 仅限非商业使用。

Required Notice: Copyright (c) 2026 姜尧耕 / Jiangtherapee-to-Leica <https://github.com/y-g-jiang/Jiangtherapee-To-Leica>
