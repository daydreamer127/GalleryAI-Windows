# Guangyu photo v1.5.0

Windows x64 便携全量版。请完整解压到新目录，再运行 `GuangyuPhoto.exe`。不要把旧版运行库覆盖到新目录。升级前请备份自备 DCP、LUT 与配方。旧版用户数据路径保持不变。

## 显影与编辑

- L-Log 仅保留 Pure、Cine、Classic，首次启动自动下载，仍支持手动关联。旧配方若引用移除的风格，打开时默认选中 Pure，请在导出前检查效果。用户的本地文件保持不变。
- 新增 MD3E 磨砂质感、分层阴影和可收起的调色控件，修复窗口缩放时侧栏宽度跳变。
- 切换风格时复用同一 RAW 的线性预览，完整导出仍使用原始分辨率。修复超宽照片预览的坐标溢出。
- 修复替换同名 LUT 后缓存未刷新、无目标机身的模式被旧目标 DCP 拦截，以及 FotuFilm 缓存损坏或不可写导致的显影失败。
- 保留 ARRI Standard、87 个 LogC3 Look 和 Classic、P3 Natural、P3 HDR 三种显示模式。
- 继续集成 AnyCam 1.4.0 CPU、JTL 1.3.4、RAW 解码器、MobileNet、NIMA、U²-Net 和 GAIC。七份目标 DCP 仍内嵌在主程序中。非 JTL 显影需导入拍摄机身的源 DCP。

## 首次使用与离线使用

首次启动会在后台直接从 ARRI 官方分发站点和徕卡官网下载缺失的 92 份色彩资源，不弹窗，不上传照片。发行包不含这些 LUT。下载完成前可使用其他功能。再次启动会校验文件，完整时无需联网。

资源保存在 `%LOCALAPPDATA%\GuangyuPhoto\Resources`。下载失败时查看该目录下的 `download.log`，恢复网络后重新启动应用。若要离线使用，可将已准备好的资源按原目录结构放到本机缓存目录。请遵守各厂商许可。

## 使用范围

桌面与 RAW 采用 GPL，AnyCam 使用含 No Claude 限制的 GPLNC。[Jiangtherapee-to-Leica](https://github.com/y-g-jiang/Jiangtherapee-to-Leica) 由姜尧耕开发，受非商业及附加署名条件约束。详情见 [混合许可](MIXED-LICENSES.md) 和 [版权声明](NOTICE.md)。
