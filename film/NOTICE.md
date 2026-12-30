# GalleryAI Windows 显影资源

开发版由本地独立进程 AnyCam 1.4.0 负责非 JTL 胶片显影。旧 Kotlin 显影器、工作进程和数据副本已移除。智能 LUT 的画像和排序使用 Rust。AI 推理通过随附的 Python 环境调用 ONNX Runtime。保留原 LUT 许可和来源声明。

- 当前使用新版 AnyCam 的 X2D 100C HNCS。旧版 [AnyCam a2f1ab7](https://github.com/benbaobaoshigemi/AnyCam/tree/a2f1ab7694b52b73743782a55517fb8a6560319f/assets) 的历史数据按 GPL-3.0-or-later 分发，署名和许可保留。新版加载器不再读取旧 HNCS。
- 保留原 Android GalleryAI cc55bc5 派生的历史 RAW 前端、校准数据与转换工具署名。支持读取本地已有校准。构建和运行均无需 APK。校准转换不改变原许可，尤其是包含完整 Adobe DCP 的记录。
- [Leica 官方](https://leica-camera.com/en-US/photography/cameras/leica-sl3) L-Log 和 ARRI 资源由用户在许可范围内准备。Adobe DCP 和厂商 LUT 的权利归各自权利人所有。
- [Jiangtherapee-to-Leica 1.3.4](https://github.com/y-g-jiang/Jiangtherapee-To-Leica/tree/1f1541dd6b8abda0b05c9e96d9f05bc06cb866f7) 由姜尧耕开发，按上游许可仅限非商业使用，需在同一界面署名并提供仓库链接。
- 新引擎适配与上游代码受 GPLNC-1.0 及独立第三方条款约束。未解决混合许可的兼容性之前，仅限本地构建。详见根目录 NOTICE.md 与 optics/LICENSE。
