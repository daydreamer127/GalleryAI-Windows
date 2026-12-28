package com.galleryai.composition.engine

/**
 * M6:题材预设(《构图与取舍》规则库 scene_presets)。
 *
 * 七个题材各有推荐画幅——题材判定结果直接改变候选生成器的画幅优先级
 * 与推荐排序的小幅加分,让"人像偏竖幅、风光偏横幅"成为引擎行为而非偶然。
 *
 * 判定为纯函数(输入 SceneStats),图像统计由 ComposeEngine 采样喂入,
 * 方便 JVM 单测。动物/花卉微距无可靠判据,仅保留预设定义暂不参与自动判定。
 */
enum class SceneType(val displayName: String) {
    GENERAL("通用"),
    LANDSCAPE("风光"),
    PORTRAIT("人像"),
    ARCHITECTURE("建筑"),
    ANIMAL("动物"),
    FLOWER_MACRO("花卉/微距"),
    STREET("街拍"),
    MINIMAL("极简"),
}

/** 图像统计特征(全部 0..1),由引擎在低分辨率采样图上计算。 */
data class SceneStats(
    val faceCount: Int,
    val maxFaceArea: Float,     // 最大人脸面积 / 全图面积
    val greenRatio: Float,      // 植被色占比(色相 60~170°,低饱和排除)
    val skyRatio: Float,        // 天空占比(上部 40% 的亮蓝/亮白区)
    val flatRatio: Float,       // 平坦像素占比(局部对比 < 6/255)
    val symmetry: Float,        // 左右镜像亮度相似度(0..1,1 = 完全对称)
)

object ScenePresets {

    /**
     * 题材判定决策树(按证据强度排序):
     * 1. 大脸(≥1.5% 画面)→ 人像——脸是最强的题材证据;
     * 2. 多张小脸 → 街拍/纪实;
     * 3. 植被或天空占比高 → 风光;
     * 4. 高镜像对称 → 建筑;
     * 5. 大面积平坦 → 极简;
     * 6. 其余 → 通用(维持既有画幅偏好)。
     */
    fun classify(s: SceneStats): SceneType = when {
        s.faceCount > 0 && s.maxFaceArea >= 0.015f -> SceneType.PORTRAIT
        s.faceCount >= 3 -> SceneType.STREET
        s.greenRatio > 0.22f || s.skyRatio > 0.28f -> SceneType.LANDSCAPE
        s.symmetry > 0.80f -> SceneType.ARCHITECTURE
        s.flatRatio > 0.60f -> SceneType.MINIMAL
        else -> SceneType.GENERAL
    }

}
internal object EngineLog { fun i(tag:String, message:String) { if(System.getProperty("gallery.debug")=="true") System.err.println("$tag $message") } }
