# ARRI 显示变换与 Display P3 导出

v1.4.0 在首次启动后下载所需 89 个 CUBE 文件。以下安装说明仅供本地离线恢复，不能在发布目录中执行。Classic 保留为默认值，旧配方不需要改动。选择 ARRI ALEXA LogC3，在「显示变换」切换模式。源 DCP 要与拍摄机身匹配，Standard 可以不选创意 Look。

| 模式 | 显示变换 | 怎样导出 |
|---|---|---|
| Classic | 原有 Rec.709 Gamma 2.4 K1S1 和旧版高光处理 | 跟随原有输出色域设置 |
| P3 Natural | 官方 2000 nit PQ 母版映射为 SDR | 普通 JPEG 或 16 位 TIFF，自动嵌入 Display P3 ICC |
| P3 HDR | 与 Natural 共用底图，保留额外亮度 | 点击「HDR 预览」或「导出 Ultra HDR」。普通导出仍为 SDR |

HDR 文件是带增益图的 Ultra HDR JPEG。普通查看器显示 SDR 底图。查看高光需要支持增益图的查看器或应用的 Windows HDR 预览，以及开启 HDR 的显示器。不会把原始 PQ 数值标成普通 Display P3 照片。P3 模式禁用复用原片增益图，防止混用不同的影调。

## 资源目录与开发构建

主程序旁的 film/data/film/arri/LookLibrary 放置 87 个 LogC3 Log-to-Log CUBE。LUTs 放置 Classic 33³ 与 P3-D65 PQ 65³ 文件。每项先检查应用目录和用户缓存，再检查 ANYCAM_ARRI_DIR，同目录优先官方 CUBE，再兼容旧版二进制。四位编号允许空格、连字符或下划线分隔，同一编号重复时会提示清理。更换资源后请重启程序。

从 [ARRI Look Files](https://www.arri.com/en/learn/image-science/arri-look-files) 选择 LogC3 **log-to-log**，避免使用已转换到 Rec.709 的创意 LUT。准备官方 ZIP 与 LogC3 LUT Package v1.2.1 后执行以下命令。

~~~powershell
python tools/stage_arri.py out D:\ARRI\Looks.zip D:\ARRI\Display.zip
.\out\optics\runtime\python.exe -I -B -X utf8 out/optics/test_arri_library.py out/film/data D:\Profiles\source.dcp
~~~

源码只提供文件名、SHA-256 和脚本。更新资源版本时需重新审核清单，保留权利人信息。

## 单独安装官方显示 LUT

从 [ARRI LUT Generator](https://www.arri.com/en/learn-help/learn-help-camera-system/tools/lut-generator) 获取 LogC3 LUT Package v1.2.1。遵守官方使用条款。源码包不含厂商 LUT。可在仓库根目录选择以下一条命令。

~~~powershell
# 直接从 ARRI 下载并在本地校验
python film/prepare_arri_p3.py --official
# 已下载 ZIP，也可传入原始 cube
python film/prepare_arri_p3.py "D:\ARRI\LogC3.zip"
~~~

脚本校验原始文件 SHA-256，写入 film/data/film/arri/LUTs。重新运行完整本地构建并更新 optics。仅替换 EXE 会缺少显影模块。CoreOnly 不复制本地资源。已安装的新版 optics 也可设置 ANYCAM_ARRI_DIR 指向包含 LUTs 和 LookLibrary 的解压目录。所需文件为 `ARRI_LogC3-to-St2084_2K_P3-D65_DW203_v2_65.cube`。独立创意 Look 仍由已有的 look_*.bin 或 LookLibrary 提供。缺失时请检查资源或选择 Classic。

## 处理和验证

LogC3 创意 Look 后直接应用官方 P3-D65 PQ LUT，跳过 Rec.709 及旧高光去色。按 ST 2084 解码到线性 P3，采用 203 nit 漫反射白和 2000 nit 标称峰值。以 128 行为单位计算亮度，在相对白 0.55 以上连续压缩高光，接近色域边界时沿等亮度中性轴压缩色度。P3 Natural 是本项目设计的映射，未经 ARRI 认证。SDR 和 HDR 共用该映射。普通照片在进入显影前按 ICC 转至 P3，未标记图像默认按 sRGB 解释。拍摄 JPEG、HEIF 已损失的颜色无法恢复。

HDR 使用半分辨率 RGB 增益图，范围为 1 至 10 倍，XMP 和 ISO 元数据均记录 log2(10)。半分辨率、增益下限、JPEG 量化及后续修图都可能影响重建结果。其他机身保留 5 倍范围。

在配置了新版 optics 的环境下，运行下列检查。测试需提供本地资源、六个参考 Look 中的五个创意文件和小米 14 Ultra 主摄源 DCP。

~~~powershell
python optics/test_arri_p3.py out/film/data D:\Profiles\xiaomi14u_wide.dcp
python optics/test_arri.py D:\ReferenceData
~~~

Linux CPU 测试覆盖标准、3110、2110、1110、4220、8170，使用合成输入和真实 DCP。HDR 与 Natural 的 SDR 像素在 JPEG 压缩前一致。彩色测试保留了超出 sRGB 的颜色。Classic 对照 1284 个安卓参考色样，最大通道绝对差 0.00001183。尚需实拍人像、霓虹、夕阳和色卡验证，并在 Windows CUDA、HDR、显示器 ICC 环境验收。
