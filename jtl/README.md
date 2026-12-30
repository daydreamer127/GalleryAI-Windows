# GalleryAI 内置 JTL 显影

Required Notice: Copyright (c) 2026 姜尧耕 / [Jiangtherapee-to-Leica](https://github.com/y-g-jiang/Jiangtherapee-To-Leica)

上游自有代码按 PolyForm Noncommercial 1.0.0 和额外署名条件使用，仅限非商业用途。运行目录的 LICENSE.md 和 notices 保留原许可，界面署名与上游链接必须保留。第三方模型、相机数据、M10-R 测光组件与各原生库有各自的权利和义务。对外分发前须核实相关许可并提供适用的对应源码。上游固定为 [1.3.4 源码](https://github.com/y-g-jiang/Jiangtherapee-To-Leica/tree/1f1541dd6b8abda0b05c9e96d9f05bc06cb866f7)。

以 LF 行尾检出上游，按其 SOURCE_BUILD.md 准备 assets，也可以复用已有 1.3.4 的 _internal/assets。设置下列路径后在 GalleryAI 源码根目录执行构建。安装脚本需要 Python 3.11 以上和 pip。

~~~powershell
$env:JTL_SOURCE = 'D:\JTL-source'
$env:JTL_ASSETS = 'D:\GalleryAI\JTL-1.3.4\_internal\assets'
./build.ps1
~~~

构建只读取清单列出的文件，未打包 JTL 主程序、Qt、PySide 或更新服务。工作进程使用 media 内的 CPython 3.12 和 Pillow，独立 packages 提供其余依赖。M10-R 保留上游测光程序和 unicorn.dll。应用运行时无需联网。

## 本地显影会话

请同步更新应用和 jtl-core/worker.py。应用按需启动一个本地工作进程，串行处理预览和导出。连续调整同一照片时复用模型、解码结果和测光结果。切换模式、文件标识或修改时间变化后重新解码。光谱模式改变强度、降彩噪或高光压缩时重新测光。取消当前显影会终止进程，下次请求自动重建。空闲两分钟后定期回收。

预览长边可选 512、1024 和 1600，默认 1600。导出始终使用原图分辨率，再应用裁剪和编辑。颗粒范围为 0 到 140%，生动默认 100%，光谱默认 0%。支持旧预设中的 default。16 位 PNG/TIFF 的 ICC 转换使用 Little CMS。

工作进程通过管道返回 sRGB RGB16 像素，由原生编辑器处理裁剪、后期和输出 ICC。每帧以 RGB2 和两个小端 u32 宽高开头，后接小端 RGB16。ERR2 帧携带 UTF-8 错误长度和一个零字段。显影结果不再经由临时 TIFF 传递。部分输入格式转换、RAW 缓存和上游分块计算仍可能用到临时磁盘空间。

打包后运行 `media/python.exe jtl/smoke.py jtl-core`，逐通道对照独立 TIFF 接口与会话接口，覆盖重复预览、全图导出、手动曝光和同路径换图。M10-R 需在 Windows 验证。
