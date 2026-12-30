# Nikon Z8

[引擎索引](../ENGINES.md) · [Windows 适配层](../../../optics/render.py) · [固定版上游源码](https://github.com/benbaobaoshigemi/AnyCam/blob/977548dbe01ffbbad94c540d56778c16dd466b87/anycam/engines/nikonz8.py)

## 调用入口

| 项目 | 实际值 |
|---|---|
| 引擎键 | `nikonz8` |
| 上游模块 | `local-deps/AnyCam/anycam/engines/nikonz8.py` |
| 命令分支 | `nikonz8`，--pc |
| 目标校准 | NIKON Z 8 Adobe Standard.dcp |
| HDR | 当前桌面管线不提供 HDR 导出，启用时要求宽色域输出 |

## 显影路径

双 DCP 生成 Z8 虚拟相机数据，通过 Picture Control 和可选 NP3 文件调整色调及颜色。

检查 _spec_for_pc、_build_z8_tables、_build_flexible_tables 与 nikonz8_np3.py 的 parse_np3。np3 开启时从原图同目录读取同名 .NP3。参数目录还要与 optics/z8.json 一致。

## 调试与验收

对比 standard 与 neutral，分别测试有效、损坏和缺失的 NP3。选择外部目标时保留准确 Adobe Standard 文件名，避免误用 Camera 风格。

## 机身参数

本模式由 render.py 直接处理风格和分支选项，没有独立的 parameters.json 键映射。

## 风格目录

控件组对应 native/controls.json 中的 groups 下标。保留 ID 可兼容已保存配方。

| ID | 面板名称 | 控件组 |
|---|---|---:|
| `standard` | 标准 | 0 |
| `neutral` | 自然 | 0 |
| `vivid` | 鲜艳 | 0 |
| `monochrome` | 单色 | 0 |
| `portrait` | 人像 | 0 |
| `landscape` | 风景 | 0 |
| `flat` | 平面 | 0 |
| `rich_tone_portrait` | 丰富色调人像 | 0 |
| `deep_tone_monochrome` | 深色调单色 | 0 |
| `flat_monochrome` | 平面单色 | 0 |
| `flexible` | 弹性色彩 | 0 |
| `dream` | 梦幻 | 0 |
| `morning` | 清晨 | 0 |
| `pop` | 流行 | 0 |
| `sunday` | 星期日 | 0 |
| `somber` | 忧郁 | 0 |
| `dramatic` | 戏剧 | 0 |
| `silence` | 静谧 | 0 |
| `bleach` | 漂白 | 0 |
| `melancholic` | 怀旧 | 0 |
| `pure` | 纯净 | 0 |
| `denim` | 牛仔 | 0 |
| `toy` | 玩具相机 | 0 |
| `sepia` | 棕褐 | 0 |
| `blue` | 蓝色 | 0 |
| `red` | 红色 | 0 |
| `pink` | 粉色 | 0 |
| `charcoal` | 木炭 | 0 |
| `graphite` | 石墨 | 0 |
| `binary` | 二值 | 0 |
| `carbon` | 碳黑 | 0 |
