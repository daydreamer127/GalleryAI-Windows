# RAW 解码与前处理

[总架构](ARCHITECTURE.md) · [解码器构建](../../raw/README.md) · [显影接口](../../optics/PROTOCOL.md)

[film.rs](../../native/src/film.rs) 的 decode_file 驱动独立 film/raw.exe。入口 [decoder.cpp](../../raw/decoder.cpp) 使用随源码附带的 LibRaw、JPEG、zlib。先区分图库预览、相机 RGB 和 JTL。JTL 识别的 RAW 通常交给自身解码器，改这里不一定影响 JTL。

## 处理顺序与边界

1. 检查 RAW 类型、传感器布局和黑白电平。Bayer 路径采用 AHD 与色差中值处理，不要把单平面 Bayer 假设扩展到 X-Trans。
2. 可用的 DNG 增益图由 [opcode2.hpp](../../raw/opcode2.hpp) 处理。检查地图尺寸、通道、边界、异常输入和已校正标记。镜头增益校正与相机色彩 DCP 分开排查。
3. 在机身白平衡下恢复高光，再回到相机 RGB。避免在后端重复应用白平衡。记录 wb、head、bias、ev100，比较不同 ISO 下的中灰和高光。
4. 非 JTL 显影把像素与上述元数据传给独立 AnyCam 进程。自适应降噪和景深使用 optics/render.py 的 process 入口。先关闭这两项评估解码误差。

## 最小验证

```powershell
python -m pip install numpy tifffile
python raw/build.py win build-raw
python raw/test_sensor.py build-raw/win/raw.exe
```

用同一张含暗角的 DNG 对照校正开关，检查四角与中心的比值；再用过曝红花、高 ISO 灰墙和细密织物分别观察单通道剪切、色斑与伪色。改动解码器后确认 out/film/raw.exe 已更新。
