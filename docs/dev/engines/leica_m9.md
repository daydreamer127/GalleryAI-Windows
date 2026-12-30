# Leica M9

[引擎索引](../ENGINES.md) · [Windows 适配层](../../../optics/render.py) · [固定版上游源码](https://github.com/benbaobaoshigemi/AnyCam/blob/977548dbe01ffbbad94c540d56778c16dd466b87/anycam/engines/m9.py)

## 调用入口

| 项目 | 实际值 |
|---|---|
| 引擎键 | `leica_m9` |
| 上游模块 | `local-deps/AnyCam/anycam/engines/m9.py` |
| 命令分支 | `m9`，无独立风格参数 |
| 目标校准 | M9 Digital Camera Adobe Standard.dcp |
| HDR | 仅 enh=range，启用时要求宽色域输出 |

## 显影路径

双 DCP 映射到 M9 相机空间，按机身算法求白平衡，再应用 5×5 色彩核或黑白矩阵。

排查 _sample_patches、solve_wb、m9_kernel_t，白平衡逻辑见 m9_awb.py。增强选项还涉及 _leica_enhance.py。JTL 光谱模式是独立路径。

## 调试与验收

保持输入与曝光一致，对比相机和自动白平衡，再比较 mono。enh 设为 range 时检查 HDR 可用性，关闭增强后确认不再走 HDR。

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
