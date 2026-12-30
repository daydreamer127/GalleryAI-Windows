# 普通修图与显影后编辑

[总架构](ARCHITECTURE.md) · [界面](UI.md) · [显影索引](ENGINES.md)

## 调用边界

普通编辑以 [editor.rs](../../native/src/editor.rs) 的 Edit 为入口。decode_input 负责输入，grade 处理像素。显影路径先由 film::render 得到结果，再进入 after_film。检查同一功能在两条路径是否都执行了一次。裁剪在不同路径上时机不同，尤其注意 JTL 返回后再裁剪。

| 问题 | 先定位 | 验证方法 |
|---|---|---|
| RGB 独立曲线、八色 HSL、蒙版 | grading.rs、local.rs、editor.rs | 使用灰阶、纯色条和跨分块的圆形蒙版，比较未编辑、小预览、全分辨率三份结果 |
| LUT 偏色 | color.rs 的 Grid::cube 与 grade、lut_profile.rs | 恒等立方体不应产生可见偏差，比较肤色保护开关及黑白 LUT |
| 导出与预览不一致 | editor.rs 的 output_pixels、jpeg_profile、tiff；film.rs 的 monitor | 分析文件内 ICC 和像素，再排查显示器配置。避免将显示器 ICC 烘焙到导出图 |
| HDR 发灰或高光截断 | controls.rs 的 hdr、hdr.rs、optics/render.py | 先检查基础 SDR 画面，再检查增益图维度、裁剪对齐、显示环境 |

## 修改建议

将新参数的默认值设计成恒等变换。同步历史记录和复位逻辑，避免只修改面板。在 native 目录通过 cargo test 的名称过滤器运行 grade_preview_film_and_export、parallel_tiles_preserve_coordinates 和 float_grading_retains_sub_u16_differences，确认胶片后处理、坐标和浮点精度未退化。
