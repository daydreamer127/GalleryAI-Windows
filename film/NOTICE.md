# GalleryAI Windows 0.9 显影模块

- 显影器源自 [GalleryAI cc55bc5](https://github.com/wuchuzuoyou/GalleryAi---Intelligent-Photo-Album/tree/cc55bc5)，版权归 GalleryAI contributors 及各上游贡献者。源代码及其修改按 GPL-3.0-or-later 分发，见 LICENSE 和 GalleryAI-NOTICE。完整源码和构建脚本位于本仓库。Android 位图、缓存、资源访问和 RAW 输入改用桌面接口。原生加速不可用的路径采用原版 Kotlin 实现，Leica L-Log 可从本地导入，双 DCP 目标可覆盖。桌面版新增常驻进程、浮点输出、可选保边降噪和原生 P3 输出，独立原生解码器见上层 README。测试使用原版 ARRI 样本。GalleryAI 其余组件见上层 licenses。
- [GalleryAI 6.0 vc302 官方发布包](https://github.com/wuchuzuoyou/GalleryAi---Intelligent-Photo-Album/releases/tag/6.0.0) 提供 assets/film 和 assets/dcp 的机身数据与校准文件。prepare_assets.py 校验 APK 并仅提取这两个目录。Adobe DCP、厂商 LUT 等第三方资源权利归原权利人所有。使用前须核实权利。源码包不附这些资源。
- [徕卡 SL3 官方下载](https://leica-camera.com/en-US/photography/cameras/sl/sl3-black/downloads) 提供 Pure、Cine 和 Legacy Classic。prepare_leica.py 下载、校验并调用原版 tools/llog/convert_luts.py 与 tools/arri/convert_luts.py 转换为 32 位浮点格式。其余风格需本地导入。
- [Jiangtherapee-to-Leica 1.3.4](https://github.com/y-g-jiang/Jiangtherapee-To-Leica/tree/1f1541dd6b8abda0b05c9e96d9f05bc06cb866f7) 由姜尧耕开发。它是用户另行获取的独立程序，仅限非商业使用且要求在同一界面署名并提供仓库链接，详见上游条款。此仓库不分发该程序。
- Kotlin 标准库许可见 licenses/Kotlin。构建脚本使用本机 JDK 的 jlink 创建运行时，再分发前请检查所用 JDK 的条款。
- 源码构建见上层 README。需要重新生成前端片种数据时，在 windows 目录执行 python film/catalog.py。进入 film 后执行 python test.py 可测试有资产的引擎。使用 JDK 21、Kotlin 2.2.21，在 film 下执行下列命令可复测原版 ARRI 参考数据。

~~~powershell
kotlinc -jvm-target 21 -cp film.jar -Xfriend-paths=film.jar tests/ArriEngineTest.kt -d arri-test.jar
java -cp "film.jar;arri-test.jar" com.galleryai.film.ArriEngineTestKt
~~~
