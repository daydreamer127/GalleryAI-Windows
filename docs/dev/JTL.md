# Jiangtherapee-to-Leica 1.3.4

[总架构](ARCHITECTURE.md) · [JTL 组装说明](../../jtl/README.md) · [上游项目](https://github.com/y-g-jiang/Jiangtherapee-To-Leica/tree/1f1541dd6b8abda0b05c9e96d9f05bc06cb866f7)

Required Notice: Copyright (c) 2026 姜尧耕 / Jiangtherapee-to-Leica <https://github.com/y-g-jiang/Jiangtherapee-To-Leica>

Windows 适配层在 jtl 和 native/src/jtl.rs。开发包的 local-deps/JTL 保存上游源码，运行副本位于 out/jtl-core。上游自有部分受 PolyForm Noncommercial 和附加署名条款约束。保留界面署名和链接，另读上游 LICENSE.md、notices 及 M10-R 测光声明。

## 一次显影请求

1. [film::render](../../native/src/film.rs) 在源 DCP 校验前分流 jtl，普通相机 RAW 保留原扩展名。通用 .raw 文件另转临时 TIFF。JTL 不走 AnyCam 目标校准。
2. [jtl.rs](../../native/src/jtl.rs) 的 check_bundle 核对对应文件。Worker::start 启动 media/python.exe 执行 worker.py --serve。进程和临时目录受客户端管理。
3. [worker.py](../../jtl/worker.py) 把 core、packages 放在模块搜索路径前面，parameters 解析强度、颗粒等。serve 处理请求，render_rgb 返回像素。标准输出专用于二进制通道，新增诊断写到标准错误。
4. exchange 与 read_frame 读取 RGB2、宽高和小端 RGB16。返回后执行裁剪、after_film 和成片编码。修改光谱重建时先对比返回帧，排除后编辑与显示器 ICC 的影响。

| 模式 | 上游入口与资源 | 回归重点 |
|---|---|---|
| vivid 生动 | engine.py、pipeline.py、assets/vivid、bayer.onnx | 人像/风景模型、强度和高光肩部；不能只复制 ONNX，paired.bin 是外置权重 |
| m9 光谱 | m9.py、m9_spectral.py、m9_awb.py、assets/m9 | 白平衡、肤色、饱和红、暗部色噪，核对 jtl-spectral-raw-win.dll |
| m10r 光谱 | m10r.py、assets/m10r | M10R-meter.exe 和 unicorn.dll 必须同目录。区别于 [AnyCam M10-R](engines/leica_m10r.md) 的 Python 测光链 |

## 参数与故障定位

曝光 ev 范围为 −3 到 +3，传递前乘 100。shoulder、strength、chroma 接受 0–100，contrast 为 −95–200，brightness、saturation、vibrance 为 −100–100。grain 为 0–140，default 对生动取 100、光谱取 0。grain_iso 非零时必须命中锚点。更改范围需同步控件、参数校验和默认配方。

开发包已经把模型放到 local-deps/JTL/assets。安装脚本按 upstream.sha256、wheels.sha256 校验，改上游算法前先跑通基线。实验时可以把单个改过的 Python 文件复制到 out/jtl-core/core，重启后测试。正式更新固定版本时逐个审查文件差异和摘要，不要关闭校验。

```powershell
.\out\media\python.exe -I -B -X utf8 .\out\jtl-core\worker.py --check
.\out\media\python.exe -I -B -X utf8 .\jtl\smoke.py .\out\jtl-core
```

smoke.py 在 Windows 上用带 ICC 的 16 位 TIFF 验证三种模式，检查预览、导出、参数变化和缓存失效。它不能替代实拍 RAW 回归。先查子进程的标准错误，再排查 DirectML、CPU 回退或测光文件缺失。
