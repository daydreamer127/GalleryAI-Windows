# GalleryAI Windows 独立 RAW 解码器

2026-12-30 更新。解码器和新增代码按 GPL-3.0-or-later 提供。参见根目录 LICENSE。源包包含本版本编译所需的 LibRaw 源码（选择 LGPL 2.1）、IJG JPEG、zlib 及其声明。上游保留各自版权和许可，详见 licenses/ 和依赖源码。使用了 IJG 开发的软件。旧版安卓 GalleryAI cc55bc5 的自定义 FilmRaw、增益图、高光、色度降噪和色边头文件已从当前实现移除，历史版本仍适用原许可。

使用 Python 3.12 和支持 C++17 的 GCC 或 LLVM MinGW。在源包根目录使用新的空工作目录编译。允许修改、重新链接并替换应用下的 film/raw.exe。

~~~sh
python raw/build.py win build-raw
python raw/test_sensor.py build-raw/win/raw.exe
~~~

Linux 将 win 换成 linux，执行文件为 build-raw/linux/raw。测试依赖 NumPy 和 tifffile。编译不需要 AnyCam、JVM、DCP 或联网。运行时通过标准输入读取一张照片。camera 和 auto 供预览使用。anycam 和 anycam-adaptive 输出 RAW2，已移除旧的 android 命令别名。RAW2 为小端，依次为四字节标识、宽高两个 uint32、白平衡 RGB、曝光补偿、线性余量、EV100、黑电平、白电平共八个 float32，随后为 RGB16。恢复线性值时乘余量并除以 65535。

Bayer 路径使用 LibRaw 黑电平校正、中性 AHD 与色差中值滤波，随后在机身白平衡下恢复高光并还原相机 RGB。高 ISO 在关闭后续自适应降噪时增加一次色差滤波。单平面 DNG 在插值前应用 OpcodeList2 GainMap，采用像素中心坐标和双线性插值。仅处理增益图，未扩展到全部 DNG 操作码或多平面图。无效或不支持的增益图返回 8。非 Bayer 路径沿用 LibRaw。画质与旧版可能不同。

本源包只对应独立解码器，不能作为整个应用的对应源码。二进制发行时需保留许可、源码及替换和重新编译说明。
