# GalleryAI Windows v1.2.0

Windows x64 便携版。解压到新目录，保留子目录结构，双击 `GalleryAI.exe`。升级前备份旧配方、自备 DCP、LUT 和个人资料，勿把旧运行库覆盖到新目录。沿用 GalleryAI 的用户数据位置和配方标识。

## 主要变化

- 原生 GPUI 工程移除 Vue、Vite 和旧浏览器测试。216 个风格的参数目录独立生成，应用图标与 Windows 版本信息更新。
- 智能构图加入 [Hui Zeng 团队 GAIC 期刊版](https://github.com/HuiZeng/Grid-Anchor-based-Image-Cropping-Pytorch) MobileNetV2 权重。按 12×12 网格生成候选，映射到编辑器可保存的比例，过滤主体和人脸切割，结合 GAIC、NIMA 与本地规则排序。模型不可用时恢复规则候选。
- 内嵌六份 Adobe Standard 目标 DCP，涵盖哈苏 100-20-Coated6、OPPO Find X9 Ultra 主摄、Nikon Z 8、Leica M9、M10-R、M (Typ 240)。手选目标优先。富士 FinePix X100 与 X100VI 机型不符，未代用。
- 桌面版保留图库、编辑、OCR、RAW 解码和智能 LUT。分类、NIMA、U²-Net 与 GAIC 使用 ONNX Runtime，智能 LUT 画像由 Rust 计算，无需 JVM。支持本地 AnyCam 和 JTL 适配，旧版安卓显影运行库不再使用。

## 显影组件与使用范围

**公开 ZIP 是桌面核心版。** 包内含 AI 模型、媒体运行库、独立 RAW 解码器、目标 DCP 和 AnyCam 本地安装工具。未预装 AnyCam 或 JTL 运行库。需要开箱即用的旧版 JTL 环境时，请保留原安装目录。v1.1.0 与 v1.2.0 的显影引擎不同，旧配方重新显影可能有色差。

安装 AnyCam 时先阅读 `anycam-setup/LICENSE` 和 `NOTICE`。在已安装 Git、Python 3.12 及 Windows Python Launcher 的计算机上，用 PowerShell 在解压目录运行以下命令。首次安装需联网并预留数 GB 空间，完成后本地处理。

~~~powershell
.\Install-AnyCam.ps1 -Cpu
~~~

适配的 NVIDIA CUDA 环境可去掉 `-Cpu`。非 JTL 胶片显影仍需源相机 DCP。目标配置只校准模拟机身。ARRI、L-Log 等专用资源和 X100VI 目标需自行准备。JTL 用户可按 [本地集成说明](https://github.com/daydreamer127/GalleryAI-Windows/blob/v1.2.0/jtl/README.md) 安装匹配版本，JTL 光谱模式不使用这些目标 DCP。

## 验证范围

Windows GNU 交叉构建。已做原生控件目录、GAIC ONNX 推理、DCP 转换和归档检查。未完成 Windows 实机启动、自动安装、M10-R、显卡、HDR 及多屏 ICC 验证。GAIC 评分已在 Rust 与 Python ONNX Runtime 之间对照，尚未与原 CUDA 扩展做全数据集等效评测。
