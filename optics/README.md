# Windows 本地 AnyCam 显影

上游固定为 [AnyCam 1.4.0 / 977548d](https://github.com/benbaobaoshigemi/AnyCam/tree/977548dbe01ffbbad94c540d56778c16dd466b87)。请先阅读其 LICENSE 和 NOTICE。此目录提供本地适配和安装脚本，未随附上游引擎源码、相机目标 DCP 或模型权重。

### 安装

在 Windows x64 安装 Git、Python 3.12 和兼容的 NVIDIA 驱动。给包含本次改动的开发版程序安装本地引擎，在源码根目录执行

~~~powershell
./optics/install.ps1 -App 'D:\GalleryAI'
~~~

无 CUDA 的机器可加 -Cpu。也可在运行 build.ps1 前将环境变量 GALLERY_ANYCAM 设为 cuda 或 cpu。安装时下载 PyTorch 2.7.1 和依赖，需预留数 GB 空间。应用通过独立 CPython 3.12 进程运行显影算子，使用随包的隔离运行库。保持 optics/upstream 中的 LICENSE 和 NOTICE。运行时只读取本地文件。安装完成后可执行以下检查

~~~powershell
D:\GalleryAI\optics\runtime\python.exe -I -B ./optics/test_render.py
~~~

### 使用

选择 RAW 或普通照片、源相机 DCP 和显影参数。LibRaw AHD 在 CPU 上解码，预览按原设置缩放。主程序通过标准管道传入正向线性相机 RGB16，恢复高光余量，先降噪，再模拟景深，最后执行成像与 sRGB 或 Display P3 输出。裁剪与后期沿用 GalleryAI。

- 自动模式优先使用 CUDA。未检测到 CUDA 或自动模式显存耗尽时改用 CPU。显式 CUDA 模式直接报告错误。校准或资源缺失时不会回退到旧引擎。
- 普通照片先转换为线性 sRGB，保留源 DCP 导入要求。哈苏统一使用上游 X2D 100C HNCS，目标机型标签须为 Hasselblad 100-20-Coated6。M9 范围增强与哈苏分别生成 SDR、HLG，再计算半分辨率 RGB 增益图。OPPO 直接使用上游 Ultra HDR 输出。
- 旧配方中的色度降噪和保边参数映射到新的分块滤波器。OPPO 平滑内核支持方框和高斯。FotuFilm 包含第四感光层的胶片仅在光晕光学计算时取 RGB 三层，显影仍保留第四层。
- Z8 需要 NIKON Z 8 Adobe Standard.dcp。可放在 film/data/dcp 目录，也可从已安装的 Adobe DNG Converter 或 Camera Raw 的标准配置目录读取，也可放在源 DCP 旁或配置 ANYCAM_ADOBE_DIR。用同名配方时请将照片和配方命名为 DSC_001.NEF、DSC_001.NP3，并打开同名 NP3 开关。配方优先于预设。缺少目标时不会代用其他机型。
- 用户手选目标优先，其次读取随本地构建安装的校准和旧数据，缺失时由 AnyCam 查找 Adobe Standard。ARRI 与 L-Log 优先使用本地 bin，支持 ANYCAM_ARRI_DIR 和 ANYCAM_LLOG_DIR。自选 L-Log 文件优先级最高。
- 景深优先读取照片旁同名 .depth.npy 文件，例如 DSC_001.depth.npy。内容为方向与正立照片一致的二维米制距离，数值必须有限且为正。也可在runtime/packages另行安装 Apple Depth Pro 2 的 depth_pro_2 模块并设置 ANYCAM_DEPTH_DIR，子目录 DepthPro2-S、DepthPro2-B、DepthPro2-L 或 DepthPro2-H 需各有 config.json 和 model.safetensors。缺少深度输入时不会用主体蒙版伪造距离。对焦距离 0 自动。处方镜头使用自己的焦距并受最大光圈限制。


### 本地校准与验证

将获得使用授权的校准放入 film/data/calibration，或将原名目标 DCP 放入 film/data/dcp。运行 build.ps1 生成本地安装目录。升级时重新安装 optics，确保读取器和数据格式匹配。

用下列命令检查 6 种机身的 34 种风格。测试使用合成线性像素和真实 DCP，适合检查参数传递和显影路径。画质验收还需真实 RAW 样张和校准显示器。

~~~powershell
D:\GalleryAI\optics\runtime\python.exe -I -B D:\GalleryAI\optics\test_render.py D:\GalleryAI\film\data D:\Profiles\source.dcp src\film.json
~~~

从仓库根目录运行以下验收测试。第二条命令使用原版 ARRI 参考样本，需要对应的小米 14 Ultra 广角配置与 Look。

~~~powershell
out/optics/runtime/python.exe -I -B optics/test_migration.py out/film/data D:\Profiles\source.dcp
out/optics/runtime/python.exe -I -B optics/test_arri.py D:\Profiles\android-data
~~~

可用 `optics/test_profiles.py` 加安卓原版 data 路径逐项比较本地校准与压缩记录。为 `test_migration.py` 命令追加 `--catalog` 可遍历全部 ARRI 和 FotuFilm 风格，并列出未准备的 L-Log 文件。首次运行会生成胶片缓存。

徕卡 M 和富士的旧记录可升级为 GACAL002。OPPO、哈苏及 Z8 的本地目标记录包含完整原始 DCP，仍须遵守原数据许可。源 DCP 保持独立。请勿将本地校准提交到公共仓库。

构建时检查版本、机型和 CRC32，读取时校验封装。徕卡和富士继续兼容 GACAL001。更换哈苏 HNCS 后旧配方的颜色可能改变。
