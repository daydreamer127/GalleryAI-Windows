# GAIC 原始研究模型

依据 Hui Zeng 等人的 [Grid Anchor based Image Cropping: A New Benchmark and An Efficient Model](https://arxiv.org/abs/1909.08989) 和[作者 PyTorch 工程](https://github.com/HuiZeng/Grid-Anchor-based-Image-Cropping-Pytorch/tree/344e86fb54b4b083d83c405aa63d7fbeeed4fcdc)。保留 [MIT 声明](licenses/GAIC-MIT.txt)。

使用上游 README 的 [journal version 预训练模型](https://drive.google.com/file/d/1KWYQdL6R5hmOC9toTymbMORZDThpiEW4/view)。锁定归档与 MobileNetV2 检查点 SHA-256。转换器只接受这份权重，限制反序列化类型，无需安装 CUDA、PyTorch 或原生扩展。没有用第三方复刻模型或合成评分替代其权重。

~~~sh
python -m pip install numpy==2.2.6 onnx==1.17.0 onnxruntime==1.22.1
python ai/convert_gaic.py gaic_mobilenetv2.onnx
python ai/test_gaic.py gaic_mobilenetv2.onnx
~~~

可在转换命令末尾追加本地期刊模型 ZIP。输出图使用 ONNX opset 17。输入为 NCHW RGB 除以 256 后按通道归一化，另有 N×4 像素坐标框。保留多尺度特征、8 通道降维、ROI 框内采样、ROD 框外采样、10×10 到 9×9 平均池化与原权重评分头。

Windows 适配将 12×12 锚点投影到编辑器原有宽高比及缩放档位，保留已有候选，并在推理前检查关节、脸部和主体安全。缩放输入以 32 为单位，长边不超过 512。GAIC 以相对原图的分差调整现有评分，之后使用 NIMA 复排。候选生成、缩放实现与排序策略相对论文演示有调整。尚未在原始 CUDA 扩展上复现论文精度。
