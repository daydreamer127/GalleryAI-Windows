# Guangyu photo v1.4.2

Windows x64 便携全量版。请完整解压到新目录，再运行 `GuangyuPhoto.exe`。不要把旧版运行库覆盖到新目录。升级前请备份自备 DCP、LUT 与配方。旧版用户数据路径保持不变。

## 本次更新

- 按钮采用超椭圆轮廓、细颗粒磨砂和柔和阴影。显影区背景保持中性。
- 图库、显影和构图共用滑动选择器，支持快速反向切换。方向键切图加入短距离平移过渡。
- 滑块拖动时显示数值，基础参数支持直接输入。直方图可按通道读数，图库缩略图显示编辑状态。
- 缓存按钮轮廓和纹理，取消过期的预览计时器，减少重复绘制和后台请求。

## 资源与兼容性

全量包集成 AnyCam、JTL、AI 模型及七份目标 DCP。源相机 DCP 仍由用户导入。ARRI 和 Leica L-Log 资源首次启动时从厂商站点下载。L-Log 提供 Pure、Cine、Classic 三种风格。

资源保存在 `%LOCALAPPDATA%\GuangyuPhoto\Resources`。下载失败时查看该目录下的 `download.log`，恢复网络后重新启动应用。若要离线使用，可将已准备好的资源按原目录结构放到本机缓存目录。请遵守各厂商许可。

## 使用范围

桌面与 RAW 采用 GPL，AnyCam 使用含 No Claude 限制的 GPLNC。[Jiangtherapee-to-Leica](https://github.com/y-g-jiang/Jiangtherapee-to-Leica) 由姜尧耕开发，受非商业及附加署名条件约束。详情见 [混合许可](MIXED-LICENSES.md) 和 [版权声明](NOTICE.md)。
