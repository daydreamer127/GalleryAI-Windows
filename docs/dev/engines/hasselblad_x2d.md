# Hasselblad X2D 100C

[引擎索引](../ENGINES.md) · [Windows 适配层](../../../optics/render.py) · [固定版上游源码](https://github.com/benbaobaoshigemi/AnyCam/blob/977548dbe01ffbbad94c540d56778c16dd466b87/anycam/engines/x2d.py)

## 调用入口

| 项目 | 实际值 |
|---|---|
| 引擎键 | `hasselblad_x2d` |
| 上游模块 | `local-deps/AnyCam/anycam/engines/x2d.py` |
| 命令分支 | `x2d`，--look |
| 目标校准 | Hasselblad 100-20-Coated6 Adobe Standard.dcp |
| HDR | 支持，启用时要求宽色域输出 |

## 显影路径

双 DCP 桥接到 X2D 100C 虚拟传感器，经 Hasselblad RGB、HNCS 映射与风格调整得到成片。此实现不等同于独立的 X2D II 仿真。

从 render 追到 _colormap_t、_adjust_t 和 _apply_hs_t。校准数据决定输入，HNCS 决定后续呈现；遇到偏色时先固定白平衡。

## 调试与验收

同一中性灰和肤色样片用标准及高饱和风格比较。单独改变 wbt、wbn，检查灰轴是否连续。HDR 下对比基础图和高光增益。

## 机身参数

| 配方键 | 上游参数 |
|---|---|
| `wbt` | `--wb-temp` |
| `wbn` | `--wb-tint` |
| `wb` | `--wb` |

## 风格目录

控件组对应 native/controls.json 中的 groups 下标。保留 ID 可兼容已保存配方。

| ID | 面板名称 | 控件组 |
|---|---|---:|
| `standard` | 标准 · Standard | 0 |
| `saturated` | 鲜艳 · Saturated | 0 |
| `extra_contrast` | 高对比 · Extra Contrast | 0 |
| `lighten` | 柔和 · Lighten | 0 |
| `old_standard` | 经典标准 · Old Standard | 0 |
| `reproduction` | 真实还原 · Reproduction | 0 |
