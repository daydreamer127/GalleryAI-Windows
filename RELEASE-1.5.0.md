# Guangyu photo v1.5.0

Windows x64 便携全量版。请完整解压到新目录，再运行 `GuangyuPhoto.exe`。不要把旧版运行库覆盖到新目录。升级前请备份自备 DCP、LUT 与配方。旧版用户数据路径保持不变。

## 用当前照片比较胶片风格

- 在胶片显影中选择机身，右侧双列卡片先显示当前风格，再加载可见风格。点击卡片应用，点击失败项重试。
- AnyCam 复用缩小后的线性底片。JTL 使用自身测光和预览流程，支持生动、M9、M10-R，无需源 DCP。
- 卡片展示默认风格，保留裁剪和显示器色彩转换。手动后期调整、HDR 效果及最终细节请在主预览和导出中确认。
- 缺失单个 Look 时保留底片并继续加载。切图时丢弃过期结果，保护主预览缓存。

## 金属磨砂界面

按钮使用预计算微表面反射、连续倒角高光和圆滑轮廓，悬停增强反光、按下减弱。背景、照片与直方图不叠加材质。

## 资源与兼容性

全量包集成 AnyCam、JTL、AI 模型及七份目标 DCP。源相机 DCP 仍由用户导入。ARRI 和 Leica L-Log 资源首次启动时从厂商站点下载。L-Log 提供 Pure、Cine、Classic 三种风格。

资源保存在 `%LOCALAPPDATA%\GuangyuPhoto\Resources`。下载失败时查看该目录下的 `download.log`，恢复网络后重新启动应用。若要离线使用，可将已准备好的资源按原目录结构放到本机缓存目录。请遵守各厂商许可。

## 使用范围

桌面与 RAW 采用 GPL，AnyCam 使用含 No Claude 限制的 GPLNC。[Jiangtherapee-to-Leica](https://github.com/y-g-jiang/Jiangtherapee-to-Leica) 由姜尧耕开发，受非商业及附加署名条件约束。详情见 [混合许可](MIXED-LICENSES.md) 和 [版权声明](NOTICE.md)。
