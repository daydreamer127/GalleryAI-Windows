# OPPO 大师模式

[引擎索引](../ENGINES.md) · [Windows 适配层](../../../optics/render.py) · [固定版上游源码](https://github.com/benbaobaoshigemi/AnyCam/blob/977548dbe01ffbbad94c540d56778c16dd466b87/anycam/engines/oppo.py)

## 调用入口

| 项目 | 实际值 |
|---|---|
| 引擎键 | `oppo_x9u_master` |
| 上游模块 | `local-deps/AnyCam/anycam/engines/oppo.py` |
| 命令分支 | `oppo`，--look |
| 目标校准 | OPPO Find X9 Ultra wide camera 23mm f1.5 Adobe Standard.dcp |
| HDR | 支持 UHDR，启用时要求宽色域输出 |

## 显影路径

由双 DCP 进入 X9 Ultra 色彩矩阵、ProProc gamma、BasicTone 与局部色调处理。不同大师风格共用 X9 Ultra 主摄校准入口。

o_lmt 等于 -1 时转为 auto。render.py 按 hdr 选择 sdr 或 uhdr。检查 _hdrt_coefficients_from_small、_apply_hdrt_region 与 render。该分支可直接返回基础图和增益。

## 调试与验收

固定 o_lux 后单独调节 LMT、色温和饱和度。用逆光人像和暗部灯牌检查局部明暗过渡、边缘光晕以及 SDR 兼容画面。

## 机身参数

| 配方键 | 上游参数 |
|---|---|
| `o_lmt` | `--lmt` |
| `o_lux` | `--lux` |
| `o_tone` | `--tone` |
| `o_sat` | `--saturation` |
| `o_warm` | `--warmth` |
| `o_tint` | `--tint` |

## 风格目录

控件组对应 native/controls.json 中的 groups 下标。保留 ID 可兼容已保存配方。

| ID | 面板名称 | 控件组 |
|---|---|---:|
| `x9u` | 大师 · X9U | 0 |
| `x8u` | 大师 · X8U | 0 |
| `x7u` | 大师 · X7U | 0 |
