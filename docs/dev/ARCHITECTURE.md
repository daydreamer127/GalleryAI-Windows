# Guangyu photo 开发地图

基线为 Windows v1.3.0，发行提交 `f113ef3`。开发包增加文档和本地源码入口。先读[显影路由](ENGINES.md)、[JTL](JTL.md)与[界面](UI.md)。本文中的路径以含 build.ps1 的目录为根。

## 从一张照片追踪调用

```mermaid
flowchart TD
  A[照片目录] --> B[GPUI Gallery]
  B --> C[图库索引 / OCR / 分类]
  B --> D[Studio 预览调度]
  D --> E[普通编辑器]
  D --> F[film::render]
  F --> G[LibRaw AHD 或普通图像解码]
  G --> H[RGB1 进程接口]
  H --> I[AnyCam CPU 或 CUDA]
  F --> J[JTL 独立解码与显影进程]
  I --> K[胶片后编辑]
  J --> K
  K --> L[预览 / 导出]
  E --> L
  L --> M[显示器 ICC]
  L --> N[JPEG / TIFF / 支持的 HDR 模式]
```

| 要改的行为 | 代码入口 | 首先核对 |
|---|---|---|
| 启动、窗口、命令 | native/src/main.rs 中的 main、Gallery、Render | --verify-ai 在打开窗口前执行 |
| 导入、收藏、索引 | library.rs、catalog.rs、metadata.rs、timeline.rs | 收藏沿用 GalleryAI 目录，分类索引在 favorites.json 同级。改名时保留旧数据路径 |
| 分类与 AI | intelligence.rs、inference.rs、ai/media.py | ORT 必须在第一次分配 Tensor 前加载随包 DLL。OCR 和媒体编解码另用 media 目录 |
| 自动裁剪 | composition.rs、anchors.rs、gaze.rs、crop.rs | GAIC 比较候选、NIMA 调整排序，先检查人脸、姿态和主体保护。GAIC 输入除以 256 |
| 智能 LUT | lut.rs、lut_profile.rs、lut_feedback.rs、color.rs | 从 .cube 取样测色差，再用实际图像和偏好排序。注意反馈历史与预览保护强度 |
| 普通调色 | editor.rs、grading.rs、local.rs、color.rs | 预览与导出共用调色逻辑，核对 RGB 曲线、HSL、蒙版与 ICC |
| 任务与取消 | studio.rs、job.rs、optics.rs、jtl.rs | 区分丢弃过期结果和终止进程，快速切片时两者都要检查 |
| 输出 | film.rs、hdr.rs、native/display.cpp | 显示器 ICC 只服务预览。导出按目标空间写入配置，另行验证增益图 |

## Windows 第一次开发

建议解压到短路径，例如 D:\GuangyuDev。使用 VS 2022 x64 开发者 PowerShell，安装 C++ 工具、Windows SDK、Rust MSVC、MinGW-w64、Git、Node 24、Python 3.12 x64 与 py 启动器。首次构建需要联网获取 crate、Python 依赖、AI 权重等。没有 DCP 也可以先编译。

```powershell
rustup target add x86_64-pc-windows-msvc
py -3.12 -m venv .venv
.\.venv\Scripts\Activate.ps1
python -m pip install numpy h5py onnx
node native/controls.mjs
node tests-release.mjs
cargo check --locked --manifest-path native/Cargo.toml --target x86_64-pc-windows-msvc
```

选择一条构建路径。build.ps1 要求没有 out 目录，重复构建前请先重命名旧目录。

* 只开发界面和图库，执行 `.\build.ps1 -CoreOnly`。运行 `.\out\GuangyuPhoto.exe`，保留整个 out 目录。
* 本地开发包包含 local-deps 时，执行 `.\Build-Local.ps1` 使用两套本地源码和 CPU 后端。具备相应 NVIDIA 驱动和 CUDA 支持可选 `.\Build-Local.ps1 -Backend cuda`。单独从 GitHub 下载的主仓库没有该目录，按 [AnyCam](../../optics/README.md) 和 [JTL](../../jtl/README.md) 获取依赖。
* 需要复现发行版的目标校准时，给本地脚本传 `-TargetZip D:\Profiles\dcp.zip`。清单在 tools/targets.json，需七份名称和摘要均匹配。仅导入源 DCP 不能替代缺少的目标配置。详见[机身校准](../../docs/camera-profiles.md)。

## 不重装运行库的迭代

只改 Rust 时，关闭程序，先编译成功再复制 EXE。下面命令默认不嵌入 DCP；若已运行 prepare_targets 且需保留内嵌配置，编译前设置 `$env:GALLERY_TARGETS='1'`。不要把开发版本覆盖到正式安装目录。

```powershell
cargo build --locked --release --manifest-path native/Cargo.toml --target x86_64-pc-windows-msvc
if ($LASTEXITCODE) { throw 'Rust build failed' }
Copy-Item native/target/x86_64-pc-windows-msvc/release/gallery-ai.exe out/GuangyuPhoto.exe -Force
.\out\GuangyuPhoto.exe
```

修改 Python 后先退出应用以结束缓存进程。在 out 内测试副本，确认后把修改保存在源码树。AnyCam 构建会通过 calibration.py、pipeline.py 在副本上打补丁，不要把打过补丁的整棵目录再次当作上游输入。

## 交付前检查

1. 运行 Node 测试和 `cargo test --locked --manifest-path native/Cargo.toml --target x86_64-pc-windows-msvc`。测试需要本机对应编译工具和可选运行库。
2. 按[集成构建说明](../integrated.md)执行 AI、AnyCam、JTL 的 Windows 测试。用实拍 RAW 检查暗部、人像和高光，并比较同配方的预览和导出。
3. 按 [混合许可说明](../../MIXED-LICENSES.md) 逐项核对。local-deps 为开发材料，不要上传到主仓库。源码包不含私人 DCP 和厂商 LUT。
