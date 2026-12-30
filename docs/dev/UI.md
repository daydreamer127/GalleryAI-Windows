# GPUI 界面开发

[返回总架构](ARCHITECTURE.md) · [显影参数](ENGINES.md)

界面是 Rust + GPUI 0.2.2。窗口入口、启动参数和主状态 Gallery 在 [main.rs](../../native/src/main.rs)。先看 main 创建的窗口和 Gallery::new，再找 impl Render for Gallery。浏览器和前端开发服务器不参与绘制。

## 改动落点

| 任务 | 首选文件 | 操作建议 |
|---|---|---|
| 调整顶部工具栏 | main.rs、chrome.rs | 搜索按钮文字定位事件和控件 ID。新增控件使用独立 ID，同时验证紧凑布局 |
| 改主题、强调色和选中态 | theme.rs、chrome.rs | 以 DARK 和亮色主题中的 panel、text、accent、on_accent 组成配对，不把 UI 色值写入照片 |
| 检索和图库 | search_input.rs、library.rs、timeline.rs、selection.rs | 验证中文输入法、过滤后当前照片下标、多选与空目录 |
| 画布、直方图与裁剪 | viewer.rs、inspect.rs、crop.rs | 使用原图坐标提交裁剪，避免重复应用预览缩放。切换横竖图后重验边界 |
| 参数面板 | studio.rs、controls.rs、native/controls.mjs | 先确定参数属于普通编辑、AnyCam 还是 JTL。生成文件 controls.json 被编译进 EXE |
| 撤销与持久化 | history.rs、studio.rs | 拖动中只更新预览，完成时检查历史粒度、复位值和旧配方读取 |

## 为什么拖动时画面没有改变

[Studio::invalidate 与 Gallery::schedule_preview](../../native/src/studio.rs) 通过 version 判断异步结果是否过期。普通拖动约 32 ms、普通单次调整约 85 ms、显影调整约 420 ms 后才调度。这些数是等待时间，不是每帧耗时。

1. 检查 paused、busy、cropping、图库网格和视频状态。非 JTL 显影缺少源 DCP 会提前返回。
2. 检查 pending、running、queued 与 ticket。发生切片时不能让旧任务覆盖新图。调试日志记录版本和耗时即可，避免输出私人照片路径。
3. 参数显示正常但渲染无变化时，检查 Settings::validate 是否移除了当前风格不支持的键，然后检查 Python 实际收到的 settings。

## 示例：新增一个显影选项

以富士 hl 为参照，在 native/controls.mjs 定义范围、默认值与显示文字，在 optics/parameters.json 对应机身添加映射，并确认上游解析器接受该参数。执行以下命令后重新编译。JTL 使用独立参数解析，见 [JTL](JTL.md)。

```powershell
node native/controls.mjs
node tests-release.mjs
git diff -- native/controls.json
```

无 Git 元数据的开发 ZIP 可跳过最后一条。验收时覆盖 100% 和 150% 缩放、窄窗口、明暗主题、连续拖动中切图、恢复默认值、双屏 ICC 切换。修改 JTL 面板时必须保留显著的项目名和可点击仓库链接。
