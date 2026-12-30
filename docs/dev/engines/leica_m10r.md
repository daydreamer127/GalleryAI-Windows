# Leica M10-R

[引擎索引](../ENGINES.md) · [Windows 适配层](../../../optics/render.py) · [固定版上游源码](https://github.com/benbaobaoshigemi/AnyCam/blob/977548dbe01ffbbad94c540d56778c16dd466b87/anycam/engines/m10r.py)

## 调用入口

| 项目 | 实际值 |
|---|---|
| 引擎键 | `leica_m10r` |
| 上游模块 | `local-deps/AnyCam/anycam/engines/m10r.py` |
| 命令分支 | `m10r`，无独立风格参数 |
| 目标校准 | LEICA M10-R Adobe Standard.dcp |
| HDR | 当前桌面管线不提供 HDR 导出，启用时要求宽色域输出 |

## 显影路径

双 DCP 映射到 M10-R，结合测光、白平衡和动态 CC0，进入 3×3 彩色或单色处理。

从 metered_bv、compute_cc0、solve_wb、m10r_kernel_t 入手。采样窗口看 m10r_awb.py。这里不调用 JTL 的 M10R-meter.exe。

## 调试与验收

用日光、白炽灯和混合光检查中性灰。固定 wb 比较曝光偏移。若只有 JTL 模式失败，应查 JTL 的测光依赖。

## 机身参数

| 配方键 | 上游参数 |
|---|---|
| `contrast` | `--contrast` |
| `saturation` | `--saturation` |
| `mono` | `--mono` |
| `wb` | `--wb` |

## 风格目录

控件组对应 native/controls.json 中的 groups 下标。保留 ID 可兼容已保存配方。

| ID | 面板名称 | 控件组 |
|---|---|---:|
| `standard` | 标准 | 0 |
