# FotuFilm 物理胶片

[引擎索引](../ENGINES.md) · [Windows 适配层](../../../optics/render.py) · [固定版上游源码](https://github.com/benbaobaoshigemi/AnyCam/blob/977548dbe01ffbbad94c540d56778c16dd466b87/anycam/engines/film.py)

## 调用入口

| 项目 | 实际值 |
|---|---|
| 引擎键 | `fotufilm` |
| 上游模块 | `local-deps/AnyCam/anycam/engines/film.py` |
| 命令分支 | `film`，--film |
| 目标校准 | 单源 DCP，无独立目标 DCP |
| HDR | 当前桌面管线不提供 HDR 导出，启用时要求宽色域输出 |

## 显影路径

单源 DCP 转到 ProPhoto D50 场景空间。物理光晕、带高光余量的 65³ 映射、颗粒与输出变换共同决定胶片观感。

film.py 的 get_lattice 负责查找映射，film_model.py 处理胶片和印相模型，film_spatial.py 处理光晕和颗粒。特殊介质参数还要查 pipeline.film_options。

## 调试与验收

先固定 grain seed，再分开改变负片、正片、印相纸和曝光。对比高亮点周围的光晕，修改模型后核对 _lattice_key，避免命中旧缓存。

## 机身参数

| 配方键 | 上游参数 |
|---|---|
| `f_med` | `--medium` |
| `f_ps` | `--print-stock` |
| `f_grd` | `--grade` |
| `f_push` | `--push` |
| `f_exp` | `--expired` |
| `f_flt` | `--filter` |
| `f_shu` | `--shutter` |
| `f_dir` | `--dir` |
| `f_blc` | `--bleach` |
| `f_vk` | `--viewing-kelvin` |
| `f_cpf` | `--camera-preflash` |
| `f_ppf` | `--printer-preflash` |
| `f_shd` | `--shadow` |
| `f_hid` | `--highlight` |
| `f_frm` | `--frame` |
| `f_lb` | `--light-boost` |
| `f_gs` | `--grain-seed` |

## 风格目录

控件组对应 native/controls.json 中的 groups 下标。保留 ID 可兼容已保存配方。

| ID | 面板名称 | 控件组 |
|---|---|---:|
| `portra400` | Portra 400 | 0 |
| `ektar100` | Ektar 100 | 0 |
| `gold200` | Gold 200 | 0 |
| `ultramax400` | UltraMax 400 | 0 |
| `kodacolor100` | Kodacolor 100 | 0 |
| `pro400h` | PRO 400H | 1 |
| `pro160ns` | PRO 160NS | 1 |
| `superia200` | Superia 200 | 0 |
| `superia400` | Superia X-TRA 400 | 0 |
| `c200` | C200 | 0 |
| `reala100` | Reala 100 | 0 |
| `reala500d` | Reala 500D | 2 |
| `verita200d` | VERITA 200D | 2 |
| `lomocolor100` | Color Negative 100 | 0 |
| `phoenix200` | Harman Phoenix 200 | 3 |
| `cinestill400d` | CineStill 400D | 0 |
| `cinestill800t` | CineStill 800T | 0 |
| `vision500t` | Vision3 500T | 2 |
| `vision250d` | Vision3 250D | 2 |
| `eterna500` | Eterna 500 | 2 |
| `eternavivid500` | Eterna Vivid 500 | 2 |
| `f64d` | F-64D | 2 |
| `aerocolor2460` | Aerocolor IV 2460 | 4 |
| `provia100f` | Provia 100F | 5 |
| `velvia50` | Velvia 50 | 6 |
| `astia100f` | Astia 100F | 5 |
| `ektachromee100` | Ektachrome E100 | 6 |
| `kodachrome25` | Kodachrome 25 | 7 |
| `kodachrome64` | Kodachrome 64 | 7 |
| `kodachrome200` | Kodachrome 200 | 7 |
| `agfachrome50` | Agfachrome RSX II 50 | 8 |
| `agfachrome100` | Agfachrome RSX II 100 | 8 |
| `agfachrome200` | Agfachrome RSX II 200 | 8 |
| `lomochromemetropolis` | LomoChrome Metropolis | 9 |
| `lomochromepurple` | LomoChrome Purple | 9 |
| `lomochrometurquoise` | LomoChrome Turquoise | 9 |
| `acros100` | Acros 100 II | 10 |
| `trix400` | Tri-X 400 | 11 |
| `tmax100` | T-MAX 100 | 12 |
| `doublex5222` | Double-X 5222 | 13 |
| `hp5plus400` | HP5 Plus 400 | 9 |
| `fp4plus125` | FP4 Plus 125 | 14 |
| `delta3200` | Delta 3200 | 15 |
| `instaxmini` | 拍立得 | 16 |
