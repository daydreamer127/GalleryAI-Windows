# Guangyu photo v1.3.0

Windows x64 便携版。解压到新目录，保留子目录结构，双击 `GuangyuPhoto.exe`。升级前备份旧配方、自备 DCP、LUT 和个人资料，勿把旧运行库覆盖到新目录。沿用 GalleryAI 的用户数据位置和配方标识。

## 主要变化

- GalleryAI Windows 更名为 Guangyu photo。沿用原有收藏、配方和智能 LUT 偏好记录。
- 构图保留 GAIC 和 NIMA，重新计算画面重心、线条汇聚、边缘干扰与色彩集中度。缺少模型时使用本地评分。
- 智能 LUT 通过灰阶、六个色相和三组肤色检测偏色与色差，结合照片实际裁切到黑白端的像素数量及使用记录排序。
- 内嵌七份 Adobe Standard 目标 DCP，涵盖哈苏 100-20-Coated6、OPPO Find X9 Ultra 主摄、Nikon Z 8、Leica M9、M10-R、M (Typ 240) 和 Fujifilm X100VI。手选目标优先。
- 桌面版保留图库、编辑、OCR、RAW 解码和智能 LUT。分类、NIMA、U²-Net 与 GAIC 使用 ONNX Runtime，智能 LUT 画像由 Rust 计算，无需 JVM。支持本地 AnyCam 和 JTL 适配，旧版安卓显影运行库不再使用。

## 显影组件与使用范围

Windows x64 集成版自带 AnyCam 1.4.0 CPU、JTL 1.3.4 生动、M9 和 M10-R，包含独立 Python 环境与模型。解压至较短的新目录，如 D:\Guangyu。建议安装 Microsoft Visual C++ 2015–2022 x64 运行库。AnyCam 请选择自动或 CPU。非 JTL 胶片显影仍需源相机 DCP。ARRI、L-Log 专用 LUT 需自行准备。

[混合许可说明](MIXED-LICENSES.md)　桌面和 RAW 采用 GPL。AnyCam 使用 GPLNC，含 No Claude 限制。[Jiangtherapee-to-Leica](https://github.com/y-g-jiang/Jiangtherapee-To-Leica) 由姜尧耕开发，自有部分仅限非商业使用，保留界面署名与链接。第三方组件另有条款。旧版配方显色可能变化。

实机 HDR、多屏 ICC 及各机型显色仍需校验。
