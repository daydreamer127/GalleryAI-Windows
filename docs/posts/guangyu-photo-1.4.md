# 同一张 RAW，换三种看法。我做了一款 Windows 显影软件

傍晚六点，天还带着一点蓝，街边小店已经亮起了暖黄的灯。你按下快门，刚好拍到一个人从橱窗边走过。

回到电脑前，你会先调白平衡，还是先把画面右边那辆抢眼的白车裁掉？

我经常在这两件事之间来回切换。把色温调暖一点，橱窗就成了画面的主角。裁掉白车，路人的位置又显得太靠边。选片、调色和构图，往往得放在一起看，才知道照片该怎么改。

这也是我做 **Guangyu photo** 的原因。它是一款独立的 Windows 桌面影像工具，以 AnyCam 为主要显影引擎，集成了 JTL、本地图库和 AI 构图。现在，v1.4.0 已经可以下载了。

## 先留一张原片，再试三种颜色

如果你也是第一次打开 Guangyu photo，建议先挑一张自己很熟悉的 RAW。比如刚才那张街拍，画面里有肤色、蓝天和接近过曝的灯箱，调色时很容易看出差别。

导入拍摄相机的源 DCP 后，先打开 ARRI ALEXA LogC3，选 **Standard**。记住灯箱里还能看清几个字，路人的脸有没有被橱窗映得太红。

接着切到 **3110 Film A**。先别急着动滑杆，看看冷暖交界的地方。你喜欢这个版本里街道的气氛吗？如果喜欢，但又觉得人物藏进了阴影里，可以存一份虚拟副本，留着稍后微调。

最后换到 **Leica L-Log**，试试 **Pure** 和 **Cine**。我会把注意力放回那件白衬衫上。它在蓝天和暖灯下会带一点环境色，保留多少，往往比把白色调到绝对中性更有意思。

这几个版本可以用 A/B 分屏慢慢比较。选好方向，再用 RGB 独立曲线和 HSL 八色调整收尾。

## 让 AI 帮我试着裁掉一点

回到画面右边的白车。裁掉它很容易，难的是路人前方还该留多少空间。

Guangyu photo 会在本机用 GAIC 和 NIMA 等模型辅助评估构图，给出几个候选框。你可以挑一个，再把边缘往回拖一点，看看人物走向的那段街道值不值得留下。

我喜欢把候选框当成第二双眼睛。有时候，最有用的建议恰好是让我发现，原图里那一小块空白不能删。

## v1.4.0 把更多空间留给了照片

这次我去掉了玻璃高光，换成深浅两套哑光界面。预览、撤销、对比移到了左侧，右侧留给显影参数。照片周围保持中性灰，方便观察白平衡和肤色。

这个版本还修复了 Leica L-Log 查找官方 CUBE 文件的问题。首次启动时，应用会从厂商站点后台下载 87 个 ARRI Look、两份 ARRI 显示 LUT，以及 Leica Pure、Cine、Classic。资源齐备后可以离线使用，照片和 AI 分析都留在电脑上。

## 从你最熟悉的一张照片开始

- [下载 Windows x64 便携全量版](https://github.com/daydreamer127/Guangyu-photo/releases/download/v1.4.0/GuangyuPhoto-1.4.0-Windows-x64.zip) · 约 510 MiB
- [查看项目源码](https://github.com/daydreamer127/Guangyu-photo) · [版本说明](https://github.com/daydreamer127/Guangyu-photo/releases/tag/v1.4.0) · [混合许可](https://github.com/daydreamer127/Guangyu-photo/blob/v1.4.0/MIXED-LICENSES.md)

把 ZIP 完整解压到新目录，运行 `GuangyuPhoto.exe`。首次启动请保持联网。程序已内嵌七份目标机身 DCP，使用非 JTL 胶片显影时，仍需导入拍摄相机的源 DCP。

感谢 AnyCam 和姜尧耕的 [Jiangtherapee-to-Leica](https://github.com/y-g-jiang/Jiangtherapee-to-Leica) 等项目。各组件保留各自许可，其中 JTL 仅限非商业使用。

如果你愿意试一试，欢迎在 [GitHub Issues](https://github.com/daydreamer127/Guangyu-photo/issues) 留下相机型号、用过的风格，以及你最想改进的一步。尤其想听听，面对同一张照片，你最后留下了哪个版本，又是哪个细节让你做了决定？
