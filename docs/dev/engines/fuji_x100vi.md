# FUJI X100VI

[引擎索引](../ENGINES.md) · [Windows 适配层](../../../optics/render.py) · [固定版上游源码](https://github.com/benbaobaoshigemi/AnyCam/blob/977548dbe01ffbbad94c540d56778c16dd466b87/anycam/engines/fuji.py)

## 调用入口

| 项目 | 实际值 |
|---|---|
| 引擎键 | `fuji_x100vi` |
| 上游模块 | `local-deps/AnyCam/anycam/engines/fuji.py` |
| 命令分支 | `fuji`，--film |
| 目标校准 | Fujifilm X100VI Adobe Standard.dcp |
| HDR | 当前桌面管线不提供 HDR 导出，启用时要求宽色域输出 |

## 显影路径

源 DCP 的 ForwardMatrix 与 HueSatMap 先给出场景颜色。富士使用目标表反向映射，随后处理白平衡偏移、DR 曲线、胶片矩阵、色彩与 Color Chrome。

从 fuji_scene、build_fuji_inv_table 和 render_image_gpu 入手。颗粒单独看 fuji_grain.py。raf_dr_ev 从 RAF 嵌入的 JPEG 元数据提取 DR。切换机身时留意 calibration.inverse_table 的复用条件。

## 调试与验收

用同一处高光对照 DR100、200、400，分别改变 hl、sh、cce 和 fxb。重点检查天空蓝色与人脸。X100VI 与 FinePix X100 不可混用。

## 机身参数

| 配方键 | 上游参数 |
|---|---|
| `dr` | `--dr` |
| `hl` | `--highlight` |
| `sh` | `--shadow` |
| `c` | `--color` |
| `wbr` | `--wb-r` |
| `wbb` | `--wb-b` |
| `cce` | `--cce` |
| `fxb` | `--fxb` |

## 风格目录

控件组对应 native/controls.json 中的 groups 下标。保留 ID 可兼容已保存配方。

| ID | 面板名称 | 控件组 |
|---|---|---:|
| `provia` | PROVIA | 0 |
| `velvia` | VELVIA | 0 |
| `astia` | ASTIA | 0 |
| `classic_chrome` | CLASSIC CHROME | 0 |
| `reala_ace` | REALA ACE | 0 |
| `pro_neg_hi` | PRO Neg. Hi | 0 |
| `pro_neg_std` | PRO Neg. Std | 0 |
| `classic_neg` | CLASSIC NEG | 0 |
| `nostalgic_neg` | NOSTALGIC Neg | 0 |
| `eterna` | ETERNA | 0 |
| `bleach_bypass` | BLEACH BYPASS | 0 |
| `acros` | ACROS | 0 |
| `acros_ye` | ACROS+Ye | 0 |
| `acros_r` | ACROS+R | 0 |
| `acros_g` | ACROS+G | 0 |
| `monochrome` | MONOCHROME | 0 |
| `monochrome_ye` | MONO+Ye | 0 |
| `monochrome_r` | MONO+R | 0 |
| `monochrome_g` | MONO+G | 0 |
| `sepia` | SEPIA | 0 |
