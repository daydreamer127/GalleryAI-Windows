package com.galleryai.composition.engine.lut

import com.galleryai.composition.engine.SceneType

/**
 * 一个内置 LUT 的元数据。
 *
 * 除 id/名称/来源外，所有"它长什么样"的字段都来自 tools/lut/scan_luts.py 的
 * **探针实测**（把 LUT 套到一组灰阶与彩色探针上量出来的），不是人工估算。
 * 这些字段同时被两处消费：
 *  - 推荐打分（硬过滤 + 规则打分）；
 *  - 强度上限（改动越猛的 LUT，允许的上限越低）。
 *
 * 强度上限为什么必要：这批 LUT 是**基于松下机内"标准"格调**制作的风格模拟，
 * 套到手机直出的照片上普遍比在相机里更"浓"，满强度直接给用户容易翻车。
 */
data class LutProfile(
    val id: String,
    val displayName: String,
    /** 主题材。仅用于打分加权，不匹配的候选走降权而非剔除（题材判定本身有误判率）。 */
    val scene: SceneType,
    /** 给用户看的一句话定位。 */
    val intent: String,
    /** 给 AI 通道用的描述（AI 只做白名单内的选择与解释）。 */
    val note: String,
    /** assets/luts 下的拼图文件名。 */
    val asset: String,
    /** 拼图内容的指纹：换库时用它确认 assets 与 Kotlin 目录是同一批产物。 */
    val assetSha1: String,
    /** 母 .cube 的内容指纹：拼图必须与它同批产出，否则会静默不一致。 */
    val sourceSha1: String,
    /** 母 .cube 在 LUT 库中的相对路径（溯源用，不进 APK 逻辑）。 */
    val source: String,

    // ---- 实测画像（非线性 sRGB 域、探针口径）----
    /** 彩色探针上的暖偏变化，正 = 更暖。 */
    val warmthShift: Float,
    /** 绿/品红偏移，正 = 偏绿。 */
    val castGreen: Float,
    /** 相对饱和度增益，正 = 增艳。 */
    val saturationGain: Float,
    /** 对比增益（0.15~0.85 区间斜率的变化率）。 */
    val contrastGain: Float,
    /** 暗部抬升量。 */
    val liftShadow: Float,
    /** 高光滚降，正 = 抬亮高光，负 = 压高光。 */
    val rollHighlight: Float,
    /** 肤色探针上的平均 ΔE00：越小越安全。 */
    val skinDe: Float,
    /** 肤色安全度 0..1，由 skinDe 折算。 */
    val skinSafe: Float,
    /** 输出饱和度 / 输入饱和度，0 = 完全单色。 */
    val monoIndex: Float,
    /** 能否作用于黑白源。 */
    val monoSafe: Boolean,
    /**
     * P1-2 色相亲和:该 LUT "动作最大"的纯色探针色相(度, 0..360)——
     * 照片主导色相落在它附近时该 LUT 最能发挥。探针实测(scan_luts.py /
     * LutProfiler 同口径),非人工标注。
     */
    val hueAffinity: Float = 0f,
    /** 色相动作量归一 0..1:低的 LUT 色相轴中性(hueMatch 向 0.5 收敛)。 */
    val hueAffinityGain: Float = 0f,
    /** 攻击性:各维度偏移相对"温和基准"的最大倍数。用于推强度上限。 */
    val aggressiveness: Float,
    /** 允许的最大强度。 */
    val maxStrength: Float,
    /** 默认强度（推荐卡上给的初始值）。 */
    val defaultStrength: Float,
    val version: Int,
    /** 用户导入的 LUT:私有目录拼图路径;内置为 null(走 assets/)。 */
    val sourcePath: String? = null,
    /**
     * **用户显式**推荐权重倍率(影调库滑杆 0.5x~3.0x,默认 1.0)——只表"我的设置"。
     * 算法侧的采纳率反馈/最近采纳降权走 [feedbackMultiplier],两者在打分时相乘,
     * 语义不混(P3-1 之前一个字段装两种来源,管理页显示与生效值对不上)。
     */
    val weightMultiplier: Float = 1f,
    /**
     * **算法隐式**权重乘子(会话内由 LutLibraryManager.recommendPool 计算,不持久化):
     * 采纳率反馈 (0.6+0.4×rate) × 最近采纳降权 0.9,实际范围 0.54~1.0。
     * 默认 1.0 = 无反馈数据或未参与折叠。
     */
    val feedbackMultiplier: Float = 1f,
) {
    val isMono: Boolean get() = monoIndex < 0.2f
}
