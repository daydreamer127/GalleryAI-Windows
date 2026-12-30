# Guangyu photo v1.3.0

Windows x64 便携版。解压到新目录，保留子目录结构，双击 `GuangyuPhoto.exe`。升级前备份旧配方、自备 DCP、LUT 和个人资料，勿把旧运行库覆盖到新目录。沿用 GalleryAI 的用户数据位置和配方标识。

## 主要变化

- GalleryAI Windows 更名为 Guangyu photo。沿用原有收藏、配方和智能 LUT 偏好记录。
- 构图保留 GAIC 和 NIMA，重新计算画面重心、线条汇聚、边缘干扰与色彩集中度。缺少模型时使用本地评分。
- 智能 LUT 通过灰阶、六个色相和三组肤色检测偏色与色差，结合照片实际裁切到黑白端的像素数量及使用记录排序。
- 内嵌七份 Adobe Standard 目标 DCP，涵盖哈苏 100-20-Coated6、OPPO Find X9 Ultra 主摄、Nikon Z 8、Leica M9、M10-R、M (Typ 240) 和 Fujifilm X100VI。手选目标优先。
- 桌面版保留图库、编辑、OCR、RAW 解码和智能 LUT。分类、NIMA、U²-Net 与 GAIC 使用 ONNX Runtime，智能 LUT 画像由 Rust 计算，无需 JVM。支持本地 AnyCam 和 JTL 适配，旧版安卓显影运行库不再使用。

## 显影组件与使用范围

**公开 ZIP 是桌面核心版。** 包内含 AI 模型、媒体运行库、独立 RAW 解码器、目标 DCP 和 AnyCam 本地安装工具。未预装 AnyCam 或 JTL 运行库。需要开箱即用的旧版 JTL 环境时，请保留原安装目录。v1.1.0 与 v1.2.0 的显影引擎不同，旧配方重新显影可能有色差。

安装 AnyCam 时先阅读 `anycam-setup/LICENSE` 和 `NOTICE`。在已安装 Git、Python 3.12 及 Windows Python Launcher 的计算机上，用 PowerShell 在解压目录运行以下命令。首次安装需联网并预留数 GB 空间，完成后本地处理。

~~~powershell
.\Install-AnyCam.ps1 -Cpu
~~~

适配的 NVIDIA CUDA 环境可去掉 `-Cpu`。非 JTL 胶片显影仍需源相机 DCP。目标配置只校准模拟机身。ARRI、L-Log 等专用资源需自行准备。JTL 用户可按 [本地集成说明](https://github.com/daydreamer127/GalleryAI-Windows/blob/v1.2.0/jtl/README.md) 安装匹配版本，JTL 光谱模式不使用这些目标 DCP。

## 验证范围

交叉编译目标为 Windows x64 GNU。Windows 实机启动、显卡、HDR、多屏 ICC 和 X100VI 实拍显色仍待验证。
