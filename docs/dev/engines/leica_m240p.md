# Leica M (Typ 240)

[引擎索引](../ENGINES.md) · [Windows 适配层](../../../optics/render.py) · [固定版上游源码](https://github.com/benbaobaoshigemi/AnyCam/blob/977548dbe01ffbbad94c540d56778c16dd466b87/anycam/engines/m240p.py)

## 调用入口

| 项目 | 实际值 |
|---|---|
| 引擎键 | `leica_m240p` |
| 上游模块 | `local-deps/AnyCam/anycam/engines/m240p.py` |
| 命令分支 | `m240p`，--mode |
| 目标校准 | LEICA M (Typ 240) Adobe Standard.dcp |
| HDR | 当前桌面管线不提供 HDR 导出，启用时要求宽色域输出 |

## 显影路径

以 M Typ 240 目标完成桥接和白平衡，选择标准、鲜艳、自然或单色处理。单色为控制项。

从 solve_wb、look_indices、m240_kernel_t 追踪，白平衡采样另见 m240_awb.py。机身风格通过 --mode 进入，不使用 --look。

## 调试与验收

分别核对三个风格和 mono 开关。用彩色色卡观察切换后是否残留上一风格的选项，并检查极端饱和度的色域边缘。

## 机身参数

| 配方键 | 上游参数 |
|---|---|
| `contrast` | `--contrast` |
| `saturation` | `--saturation` |
| `mono` | `--mono` |
| `enh` | `--enhance` |
| `wb` | `--wb` |

## 风格目录

控件组对应 native/controls.json 中的 groups 下标。保留 ID 可兼容已保存配方。

| ID | 面板名称 | 控件组 |
|---|---|---:|
| `standard` | 标准 | 0 |
| `vivid` | 鲜艳 | 0 |
| `natural` | 自然 | 0 |
