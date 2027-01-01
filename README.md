# Guangyu photo v1.5.1

Guangyu photo 是一款由社区维护的 Windows 照片管理与 RAW 显影应用。你可以在本地图库中选片、用 AI 辅助构图，再用 AnyCam 或 JTL 显影，通过 RGB 曲线和八色 HSL 微调颜色，最后导出照片副本。

[纯色版（默认）](https://github.com/daydreamer127/Guangyu-photo/releases/download/v1.5.1/GuangyuPhoto-1.5.1-Flat-Windows-x64.zip) · [拟物版](https://github.com/daydreamer127/Guangyu-photo/releases/download/v1.5.1/GuangyuPhoto-1.5.1-Metal-Windows-x64.zip) · [安装说明](RELEASE-1.5.1.md) · [混合许可](MIXED-LICENSES.md)

两个 Windows x64 全量包都支持黑橙深色和银白橙浅色。纯色版突出文字与照片，拟物版使用金属表面、立体滑块和内凹输入框。

![Guangyu photo v1.5.0 主界面](docs/images/main-window.png)

*v1.5.0 Windows 深色模式下的显影工作区。中央显示示例原图，右侧可查看 RGB 直方图并选择 JTL 风格。*

## 快速开始

1. 将完整包解压到新目录，运行 `GuangyuPhoto.exe`，打开照片文件夹。点击裁剪，查看候选框和构图评分。
2. 拖动裁剪框或选择比例，结合曲线、八色 HSL 与智能 LUT 精调。
3. 显影前阅读 [版本说明](RELEASE-1.5.1.md)。源相机 DCP 由用户导入。机身模拟优先使用手选目标，其次使用匹配的内嵌配置。
4. 保存副本，不覆盖原图。

## 首次启动与离线使用

完整版集成 AnyCam 1.4.0 CPU、[JTL 1.3.4](https://github.com/y-g-jiang/Jiangtherapee-To-Leica)（姜尧耕，仅限非商业使用）、七份目标 DCP、RAW 解码器和本地 AI 模型。升级时沿用原有数据目录，保留收藏与配方。

首次启动时，应用会在后台从厂商官网下载 87 个 ARRI LogC3 Look、两份 ARRI 显示 LUT 和 Leica Pure、Cine、Classic 三款 L-Log LUT。下载期间可以继续选片和编辑。L-Log 需要源相机 DCP，采用 BT.2020 → L-Log → Rec.709 Gamma 2.4，优先使用手动关联的文件。

资源保存在 `%LOCALAPPDATA%\GuangyuPhoto\Resources`。文件齐全后可离线使用。若下载失败，请查看同目录的 `download.log`，恢复网络后重新启动应用即可重试。

## 主要功能

| 工作环节 | 支持的操作 |
| --- | --- |
| 图库与选片 | 按拍摄信息、分类和 OCR 文字检索，批量进行美学评分 |
| AI 构图 | 用 U²-Net Lite 检测主体，用 GAIC 网格候选和 NIMA 评估构图，手动调整裁剪比例和位置 |
| RAW 显影 | LibRaw AHD 与可选 AnyCam，适用的单平面 Bayer DNG 默认启用增益图校正 |
| 精细调色 | RGB 独立曲线、八色 HSL、主体与背景蒙版、胶片后调色、RGB 与亮度直方图 |
| 智能 LUT | 导入 .cube 后按场景、肤色及色调结构推荐，支持自适应强度及本地偏好记录 |
| 色彩与输出 | Display P3、按窗口所在显示器选择 ICC、TIFF 副本、部分风格的 Ultra HDR JPEG |

**隐私**　分类、OCR、构图和普通搜索均在本地运行。云端评图可选，只有在配置服务并确认发送后，程序才会将当前预览 JPEG 发送到指定服务。要切回随包提供的模型，请在「智能索引」中选择「恢复内置模型」。


## 开发与构建

默认构建纯色版。拟物版在 PowerShell 构建命令追加 `-MetalUI`，或使用 Cargo 的 `--features metal-ui`。
[总架构与本地开发](docs/dev/ARCHITECTURE.md) · [显影引擎索引](docs/dev/ENGINES.md) · [JTL](docs/dev/JTL.md) · [GPUI 界面](docs/dev/UI.md)

- `native/src` 为桌面程序，`native/data` 保存风格定义与分类标签。Node 24 下运行 `node native/controls.mjs`、`node tests-release.mjs`。
- Windows x64 上使用 Visual Studio 开发者 PowerShell、Windows SDK、Rust MSVC、MinGW-w64、Python 3.12。安装 Python 构建依赖 `numpy h5py onnx`。运行 `./build.ps1 -CoreOnly`，可加 `-TargetZip D:\Profiles\dcp.zip` 内嵌 [匹配清单](tools/targets.json) 中的配置。缺少匹配文件时显式失败。不指定压缩包可构建无内嵌目标的版本。
- [原始 GAIC 模型与验证](ai/GAIC.md) · [独立 RAW 解码器](raw/README.md) · [DCP](docs/camera-profiles.md) · [ARRI P3](ARRI-P3.md)
- 集成版构建见 [打包说明](docs/integrated.md)。自用构建使用 `./build.ps1`，详见 [AnyCam](optics/README.md) 和 [JTL](jtl/README.md)。本地构建目录含独立第三方组件，禁止直接当作公开核心包发布。
- [版权与依赖](NOTICE.md) · [桌面主程序 GPL-3.0-or-later](LICENSE) · [历史迁移记录](docs/history/MIGRATION.md)。各独立组件适用自身许可。AnyCam 的 GPLNC 名称指 No Claude 限制，JTL 的 PolyForm Noncommercial 另有非商业和署名要求。
