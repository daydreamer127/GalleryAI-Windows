# 相机 DCP 配置文件

源相机文件保存在个人电脑上，通过设置中的 DCP 相机配置导入。公开源码不附带 DCP，仓库根目录的 dcp/ 与 native/targets/ 均被忽略。

下载后，在 Guangyu photo 的「设置 → DCP 相机配置」中选择需要导入的文件。对于显影引擎按固定文件名查找的配置，按界面提示放入程序旁的 `film/data/dcp/` 或相应的目标配置目录。

## v1.3.0 目标配置

使用 `python tools/prepare_targets.py 路径/dcp.zip` 校验七个目标（含 Fujifilm X100VI Adobe Standard）。仅接受 targets.json 固定的名称与 SHA-256，读取 ZIP 成员后以内部引擎 ID 写入忽略跟踪的 native/targets。正式构建通过 `-TargetZip` 启用。编译时不扫描个人源相机目录。运行时优先手选目标，未手选时按引擎使用内嵌数据，以原始文件名临时提供给独立显影进程，任务结束后清理。

FinePix X100 不能代替 X100VI。尼康 Z 8 的 Camera 风格不能代替 Adobe Standard。光谱 JTL 使用其自身校准，不消耗目标 DCP。
