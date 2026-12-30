# Leica L-Log

[引擎索引](../ENGINES.md) · [Windows 适配层](../../../optics/render.py) · [固定版上游源码](https://github.com/benbaobaoshigemi/AnyCam/blob/977548dbe01ffbbad94c540d56778c16dd466b87/anycam/engines/llog.py)

## 调用入口

| 项目 | 实际值 |
|---|---|
| 引擎键 | `leica_llog` |
| 上游模块 | `local-deps/AnyCam/anycam/engines/llog.py` |
| 命令分支 | `llog`，--look |
| 目标校准 | 单源 DCP，无独立目标 DCP |
| HDR | 当前桌面管线不提供 HDR 导出，启用时要求宽色域输出 |

## 显影路径

源 DCP → ProPhoto D50 → Bradford D50 到 D65 → BT.2020 → Leica L-Log → 3D LUT → Rec.709 显示变换。输出容器选 P3 也不能恢复已被显示变换裁掉的颜色。

检查 _xyz_to_bt2020、llog_t、find_lut 和 render。Windows 优先取用户自选 custom，否则尝试 film/data/film/llog 下的风格 ID.bin。资源准备见 film/prepare_leica.py。

## 调试与验收

对照 18% 灰、渐变和人脸。固定曝光，只切换一个 LUT。若输出发灰，先检查 L-Log 是否重复编码，或误将显示 LUT 当成场景输入。

## 机身参数

本模式由 render.py 直接处理风格和分支选项，没有独立的 parameters.json 键映射。

## 风格目录

控件组对应 native/controls.json 中的 groups 下标。保留 ID 可兼容已保存配方。

| ID | 面板名称 | 控件组 |
|---|---|---:|
| `pure` | PURE | 0 |
| `cine` | CINE | 0 |
| `classic` | CLASSIC | 0 |
| `contemporary` | CONTEMPORARY | 0 |
| `eternal` | ETERNAL | 0 |
| `brass` | BRASS | 0 |
| `teal` | TEAL | 0 |
| `bleach` | BLEACH | 0 |
| `blue` | BLUE | 0 |
| `formulaone` | FORMULA ONE | 0 |
| `stevemccurry` | STEVE MCCURRY | 0 |
| `gregwilliams` | GREG WILLIAMS | 0 |
| `chrome` | CHROME | 0 |
| `silver` | SILVER | 0 |
| `selenium` | SELENIUM | 0 |
| `sepia` | SEPIA | 0 |
