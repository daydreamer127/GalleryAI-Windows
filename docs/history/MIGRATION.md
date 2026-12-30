# 当前开发版

详见 [P0、P1 变更与安卓差距](P0-P1.md)。以下为历史状态。

## 上一轮 P0 / P1 快照

- 已移除旧版五个 RAW 头文件。中性 AHD 后进行色差中值滤波，在白平衡下恢复高光，再输出相机空间。ISO 3200 佳能样本使用 FBDD 出现明显红色偏差，当前关闭 FBDD。增益图适用单平面 Bayer DNG。旧 android 命令仅作兼容。
- raw/test_camera.py 使用 rawpy 项目的 test/iss030e122639.NEF 和 test/RAW_CANON_5DMARK2_PREPROD.CR2 对照中间调。未附带样片。通道中位比最偏离 1 的值为 0.99961554。需要更多相机、实拍 DNG、曝光包围和色卡验证。
- 显影使用 RGB1 管道。1200 万像素的输出量化测试中，额外峰值从 281212 KiB 降为 75048 KiB，浮点分块量化结果哈希一致。该测量只覆盖量化，不代表显影全流程。34 个机身风格的测试日志与优化前相同。
- 分类、NIMA、U²-Net、GAIC 和姿态使用 media 的 ONNX Runtime。前两张实拍预览中，佳能未检出主体，尼康返回掩膜，结果均与 Kotlin 一致。姿态与 GAIC 仅做合成模型测试。
- 智能 LUT 在 Rust 中直接采样编辑器格网，分析灰阶、色相、肤色与裁切，结合场景、采纳记录、主体和 NIMA 评分。无需 JVM。模型对照可运行 python ai/test_labels.py nima.onnx u2netp.onnx 和 python ai/test_spatial.py。
- 许可核查暂缓，未发布。X2D II 校准仍在本机 film/data，源码包未附带。Windows GNU 主程序和测试目标通过 cargo check，尚未在 Windows 实机验证完整安装包、GPU、HDR 或 ICC。

## 早期开发记录（以下为历史状态）

## P0 开发记录

基线保存在 refs/backups/pre-p0。启用 AnyCam 自适应降噪时跳过旧 DNG 色度降噪，继续做增益、色边与高光恢复。关闭时保留旧行为。AHD 由 LibRaw 提供。原始 Bayer 回调仍含 GPL 代码，尚未完成重写。上游 X2D 100C 标准目标文件名选择上游 HNCS，默认 II 校准继续使用旧表，改名的自定义文件仍需确认机型。

GPLv3 第 10 节禁止对下游增加限制。optics/LICENSE 的 No-Claude 排除条款有额外限制。当前进程内组合存在许可冲突风险，不能仅更换根 LICENSE。公开组合发行前需解决授权或替换冲突实现，保留全部原始通知，并单独核查厂商数据分发权。

## P1、P2 与安卓差距

对照本地 GalleryAI cc55bc5 和 AnyCam 977548d。图库 MobileNet、构图 NIMA 与 U²-Net 通过本地 CPython 调用 ONNX Runtime CPU。需要重新安装 optics 并同步 film/labels.py。姿态和 GAIC 已接入同一 ONNX 工作进程。智能 LUT 已移入主程序。校准写入 GACAL002，保留 GACAL001 和旧机身二进制读取。

- 安卓 CompositionRules.kt 使用 facingDir。当前仅用单脸眼鼻位置估算方向，缺失关键点时不调整候选排序。后续按多人、侧脸、逆光样片验证，验证边界亮斑和遮挡评分。
- 安卓 hncsraw.cpp 的前处理仍需逐步替换。先用带噪声模型、增益图和高光溢出的实拍 DNG 建立对照，比较暗部色噪、细节与高光，再决定是否移除回调。
- 安卓 HdrXdr.kt 依赖系统窗口。Windows 需在真实 SDR、HDR 双屏验证窗口迁移、ICC 切换及增益图回读。
- 下一步用真实 GAIC 与姿态模型验证空间推理，逐一迁移 LUT 解析、画像、重排与融合后才能移除 JRE。旧脚本须先核对打包和测试引用。
- Linux 下合成 DNG、校准兼容性、HNCS 文件校验、智能 LUT 桌面测试、分类和掩码对照、Rust 反馈和留白单测通过。Windows GNU cargo check 和 cargo check --tests 通过，仍有 inventory 宏 cfg 警告。尚无 Windows 整机运行和色卡验证。

## 第二轮优化

- 以 27ff029 为基线。ai/test_spatial.py 用 ONNX 1.17 构造合成图，对照 Kotlin 输出。姿态覆盖候选重叠、阈值、排序和人数限制，GAIC 覆盖坐标字节序和归一化。尚无原始权重，不能据此推断真实照片的检测准确率。
- 对照安卓 CompositionRules.kt，72 像素网格的外围 8 像素含最外圈，共 2048 个采样点。亮斑只降低边界简洁度，最高降低该项 50%。需要实拍图盲测。
- lut/tests/Benchmark.kt 使用 65³ 合成色表，OpenJDK 21、256 MiB 堆、五次解析取后三次中位数。旧版约 145 ms，新版首次测量 69 ms，线程累计分配约 239 MB 降到 114 MB。此指标不等于峰值内存或完整推荐耗时。
- 升级时同步替换 film/labels.py 和主程序。Windows GNU cargo check 及测试目标通过，仍有 inventory 宏 qnx 警告。
