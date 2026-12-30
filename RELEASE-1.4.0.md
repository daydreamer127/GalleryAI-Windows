# Guangyu photo v1.4.0

Windows x64 便携全量版。请完整解压到新目录，再运行 `GuangyuPhoto.exe`。不要把旧版运行库覆盖到新目录。升级前请备份自备 DCP、LUT 与配方。旧版用户数据路径保持不变。

## 显影与编辑

- 新增深浅双色哑光界面，调整右栏间距。预览、撤销和对比等操作移到左栏。收起左栏后可在底部继续使用。
- 修复 Leica L-Log 的官方 CUBE 自动查找，兼容旧 BIN 和手动关联。Pure、Cine、Classic 使用源相机 DCP，经 BT.2020 和 L-Log 转换后应用 Rec.709 LUT。其他徕卡风格需自行关联文件。L-Log 不提供独立 HDR 输出。
- 保留 ARRI Standard、87 个 LogC3 Look 和 Classic、P3 Natural、P3 HDR 三种显示模式。
- 继续集成 AnyCam 1.4.0 CPU、JTL 1.3.4、RAW 解码器、MobileNet、NIMA、U²-Net 和 GAIC。七份目标 DCP 仍内嵌在主程序中。非 JTL 显影需导入拍摄机身的源 DCP。

## 首次使用与离线使用

首次启动会在后台直接从 ARRI 官方分发站点和徕卡官网下载缺失的 92 份色彩资源，不弹窗，不上传照片。发行包不含这些 LUT。下载完成前可使用其他功能。再次启动会校验文件，完整时无需联网。

资源保存在 `%LOCALAPPDATA%\GuangyuPhoto\Resources`。下载失败时查看该目录下的 `download.log`，恢复网络后重新启动应用。若要离线使用，可将已准备好的资源按原目录结构放到本机缓存目录。请遵守各厂商许可。

## 使用范围

桌面与 RAW 采用 GPL，AnyCam 使用含 No Claude 限制的 GPLNC。[Jiangtherapee-to-Leica](https://github.com/y-g-jiang/Jiangtherapee-to-Leica) 由姜尧耕开发，受非商业及附加署名条件约束。详情见 [混合许可](MIXED-LICENSES.md) 和 [版权声明](NOTICE.md)。
