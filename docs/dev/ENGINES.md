# 显影引擎索引

[总架构](ARCHITECTURE.md) · [RAW 前处理](RAW.md) · [普通编辑](EDITOR.md) · [JTL](JTL.md)

## 共享调用链

1. native/data/film.json 声明风格 ID。native/controls.mjs 生成控件目录，native/src/controls.rs 对当前模式和风格校验。控件显示顺序、风格索引和保存的 ID 要一并核对。
2. [film.rs](../../native/src/film.rs) 的 render 将 JTL 单独分流。其余显影请求需源 DCP。targets::resolve 先尊重手选目标，再尝试内嵌目标。临时目录要存活至过滤进程返回。未命中时继续检查本地校准和上游查找逻辑。
3. [optics.rs](../../native/src/optics.rs) 启动独立 Python 进程，走 [RGB1 协议](../../optics/PROTOCOL.md)。请求含 JSON 和线性 RGB16，响应为同尺寸 RGB16，HDR 时另附半宽半高 RGB8 增益图。诊断输出不得写入标准输出。
4. [render.py](../../optics/render.py) 的 process 生成 RawFrame，结合 optics/parameters.json 和自定义选项构造参数，调用 cli.RUNNERS。calibration.request 只在本帧有效，finally 必须恢复。pipeline.finish 和 quantize 负责后处理与量化。
5. 自动后端可在显存耗尽时回退 CPU。v1.4.0 集成版随附 CPU PyTorch。GPU 路径需另构建 CUDA 环境。HDR 要求宽色域且宽高至少为 2。不得把 UI 的 HDR 开关当作所有机身都支持 HDR 的依据。

## 机身与风格

下表按开发基线生成，共 216 个风格条目。开发包的 local-deps/AnyCam 是原始源码，out/optics/upstream 是构建后打过补丁的副本。固定上游版本为 [977548d](https://github.com/benbaobaoshigemi/AnyCam/tree/977548dbe01ffbbad94c540d56778c16dd466b87)。

| 模块 | 引擎 ID | 风格数 | 路由 |
|---|---|---:|---|
| [FUJI X100VI](engines/fuji_x100vi.md) | fuji_x100vi | 20 | fuji |
| [Hasselblad X2D 100C](engines/hasselblad_x2d.md) | hasselblad_x2d | 6 | x2d |
| [FotuFilm 物理胶片](engines/fotufilm.md) | fotufilm | 44 | film |
| [ARRI ALEXA LogC3](engines/arri_logc3.md) | arri_logc3 | 88 | arri |
| [Leica L-Log](engines/leica_llog.md) | leica_llog | 16 | llog |
| [OPPO 大师模式](engines/oppo_x9u_master.md) | oppo_x9u_master | 3 | oppo |
| [Leica M (Typ 240)](engines/leica_m240p.md) | leica_m240p | 3 | m240p |
| [Leica M10-R](engines/leica_m10r.md) | leica_m10r | 1 | m10r |
| [Leica M9](engines/leica_m9.md) | leica_m9 | 1 | m9 |
| [JTL](JTL.md) | jtl | 3 | 独立工作进程 |
| [Nikon Z8](engines/nikonz8.md) | nikonz8 | 31 | nikonz8 |
