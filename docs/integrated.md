# Windows x64 集成版构建

先阅读根目录 MIXED-LICENSES.md。使用新的构建目录，禁止直接打包含私人资产的开发目录。运行环境之间通过文件或管道通信。

1. 按 README 的核心版构建流程生成 out，使用已获授权的目标压缩包。构建会检查七份目标的摘要。将核心版可选安装器 Install-AnyCam.ps1 和 anycam-setup 留在核心版，集成包无需复制这两项。
2. 按 jtl/README.md 准备 LF 格式的 JTL 1f1541dd6b8abda0b05c9e96d9f05bc06cb866f7 源码及 1.3.4 模型，执行 `python jtl/install.py JTL源码 模型assets目录 out/jtl-core`。清单逐项校验，保留其非商业条款、署名和原生库许可。
3. 准备 AnyCam 977548dbe01ffbbad94c540d56778c16dd466b87 源码仓库、Python.org 的 CPython 3.12.10 Windows x64 embeddable ZIP，以及 [Unicorn 2.1.4 源码](https://codeload.github.com/unicorn-engine/unicorn/tar.gz/refs/tags/2.1.4)。
4. 使用 Python 3.12 在空目录 wheels 中准备运行时。执行 `python -m pip install --no-compile --target wheels --only-binary=:all: --platform win_amd64 --python-version 312 --abi cp312 --extra-index-url https://download.pytorch.org/whl/cpu torch==2.7.1+cpu -r optics/windows-cpu.txt`。打包主机也需能导入 torch 和 numpy 以运行适配脚本。
5. 执行 `python tools/integrate.py out AnyCam源码仓库 JTL源码仓库 python.zip wheels unicorn-2.1.4.tar.gz`。适配器只修改输出目录里的副本，保留原始归档及修改说明。2026-12-30 的集成适配器使用 optics/LICENSE 和 optics/NOTICE。
6. 仅打包 optics/vendor_assets.py 和 vendor.json 等程序文件。禁止将本机 ARRI、Leica LUT 缓存复制到发行目录。使用空用户缓存验证首次启动和离线重启。
7. 将 out 内容放在 ZIP 的 Guangyu 目录，执行 `python tools/verify_release.py 发行包.zip`。Windows 解压后运行 `GuangyuPhoto.exe --verify-ai`、`optics/runtime/python.exe -I -B optics/test_render.py` 和 `media/python.exe -I -B jtl-core/smoke.py jtl-core`。测试通过再发布。check_distribution.py 只适用于不含引擎的核心版。
