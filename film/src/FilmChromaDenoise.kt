// GalleryAI cc55bc5 • Windows JVM port, GPL-3.0-or-later. See GalleryAI-NOTICE.
package com.galleryai.film

import java.util.concurrent.CancellationException

/**
 * 末段色度降噪：对 (R-Y) 与 (B-Y) 做**二项式（高斯近似）**低通，亮度 Y 不动，再逆变换回 RGB。
 *
 * ## 为什么放在最后
 * 实测（小米 14 Ultra + 现有 DCP 链路）：成片的白管、石材表面有 1px 彩色麻点；同一张图
 * 只用 AHD 去马赛克的参考渲染，色度高频只有它的 1/5。说明噪点不是 raw 的色度细节被放大，
 * 而是**亮度微变化经 HueSatMap 映射后变成了色度**——所以解码侧平滑色度无效（实测只差 2%），
 * 只能在渲染完成、像素定稿后处理。
 *
 * ## 为什么默认不是方框
 * 2026-12-05 起把方框平均换成二项式核：`[1,2,1]/4` 级联 N 遍 ≡ 二项核 `C(2N,k)/4^N`，
 * 频域没有方框的旁瓣，滚降更平滑。同一张样本上实测**每一档都同时做到噪声更低、彩边保留更好**：
 *
 * | 档位 | 方框（旧） | 二项式（新） | 绿叶边缘色度（旧 → 新） |
 * |---|---|---|---|
 * | 1 | 0.49 | 0.37 | 24.10 → 24.00 |
 * | 2 | 0.26 | 0.22 | 23.62 → 23.70 |
 * | 3 | 0.17 | 0.16 | 23.19 → 23.49 |
 *
 * （色度高频越小越干净；边缘色度越接近原样 24.64 越说明真实彩边没被抹掉。）
 * 三档的核半径 = 2/4/6，13 tap 的可分离实现比方框 7×7（49 tap）还便宜。
 *
 * ## 核形可选（vc273 起）
 * 与大师模式引导滤波核同样由用户自选：`kernel = KERNEL_BOX` 时权重全 1（方框平均），
 * `KERNEL_GAUSSIAN`（默认）走二项式级联。两种核共用同一半径与环形缓冲结构，仅权重不同。
 *
 * ## 档位
 * 0=关，1=σ≈1.0，2=σ≈1.4（默认），3=σ≈1.7。亮度通道完全不动，锐度不受影响；
 * 平坦区色度实测 0 变化。
 */
internal object FilmChromaDenoise {

    /** 方框平均（矩形窗）：窗口内等权平均，压噪更狠但过渡偏硬。 */
    const val KERNEL_BOX = 0

    /** 二项式级联（[1,2,1]/4 级联 N 遍，近似高斯）：噪声与彩边的平衡更好，默认。 */
    const val KERNEL_GAUSSIAN = 1

    const val RADIUS_WEAK = 1
    const val RADIUS_STRONG = 2

    /** 档位：0=关，1/2/3 对应 σ≈1.0/1.4/1.7。 */
    const val MAX_LEVEL = 3

    /**
     * 默认档位 = 0（关闭）。
     *
     * 2026-12-05 vc275 已在去马赛克阶段完成中性域归一化、中值滤波与边缘引导色差滤波，
     * 从源头消除了边缘伪色；末段色度降噪继续保留供高 ISO 等场景手动开启，默认改回 0 避免无谓涂抹。
     */
    const val DEFAULT_LEVEL = 0

    const val PREF_KEY = "chroma_denoise"

    /** 核形偏好：0=矩形窗，1=高斯（二项式级联）。 */
    const val PREF_KERNEL = "chroma_kernel"

    /** 档位 → 级联遍数 N（核半径 = N，tap 数 = 2N+1）。矩形窗与高斯同半径，强度可比。 */
    private val PASSES = intArrayOf(0, 2, 4, 6)

    /** N 遍 `[1,2,1]/4` 级联的等效归一化权重：`C(2N,k) / 4^N`。 */
    private fun binomialWeights(n: Int): FloatArray {
        val len = 2 * n + 1
        val out = FloatArray(len)
        var c = 1.0
        for (k in 0..2 * n) {
            out[k] = c.toFloat()
            c = c * (2 * n - k) / (k + 1)
        }
        val norm = Math.pow(4.0, n.toDouble()).toFloat()
        for (i in 0 until len) out[i] /= norm
        return out
    }

    /** 矩形窗权重：窗口内等权（配合现有的 sw 归一化即是方框平均）。 */
    private fun boxWeights(n: Int): FloatArray = FloatArray(2 * n + 1) { 1f }

    /**
     * @param pixels ARGB 像素数组，就地修改
     * @param level 0 = 不处理；1/2/3 = 档位
     * @param kernel [KERNEL_BOX] 方框平均 / [KERNEL_GAUSSIAN] 二项式级联（默认）
     */
    fun apply(
        pixels: FloatArray,
        width: Int,
        height: Int,
        level: Int,
        cancelled: () -> Boolean,
        kernel: Int = KERNEL_GAUSSIAN,
    ) {
        val n = if (level in 1..MAX_LEVEL) PASSES[level] else 0
        if (n == 0 || width < 3 || height < 3) return
        val w = width
        val taps = 2 * n + 1
        val wt = if (kernel == KERNEL_BOX) boxWeights(n) else binomialWeights(n)
        // 每行缓存"水平加权后的 (R-Y)/(B-Y)"，环形缓冲 2N+1 行
        val hCr = Array(taps) { FloatArray(w) }
        val hCb = Array(taps) { FloatArray(w) }
        val yRow = FloatArray(w)
        var loadedTo = -1

        fun loadRow(y: Int) {
            val slot = y % taps
            val base = y * w
            for (x in 0 until w) {
                val p = 3*(base+x)
                val r = pixels[p]
                val g = pixels[p+1]
                val b = pixels[p+2]
                yRow[x] = 0.30f * r + 0.59f * g + 0.11f * b
            }
            val dstCr = hCr[slot]
            val dstCb = hCb[slot]
            for (x in 0 until w) {
                var s1 = 0f
                var s2 = 0f
                var sw = 0f
                for (i in 0 until taps) {
                    var xx = x + i - n
                    if (xx < 0) xx = 0 else if (xx >= w) xx = w - 1
                    val p = 3*(base+xx)
                    val wgt = wt[i]
                    s1 += wgt * ((pixels[p]).toFloat() - yRow[xx])
                    s2 += wgt * ((pixels[p+2]).toFloat() - yRow[xx])
                    sw += wgt
                }
                val inv = 1f / sw
                dstCr[x] = s1 * inv
                dstCb[x] = s2 * inv
            }
        }

        fun ensure(y: Int) {
            val target = if (y < height) y else height - 1
            while (loadedTo < target) {
                loadedTo++
                loadRow(loadedTo)
            }
        }

        ensure(n)
        val accCr = FloatArray(w)
        val accCb = FloatArray(w)
        for (y in 0 until height) {
            if ((y and 0x3F) == 0 && cancelled()) throw CancellationException("胶片渲染已取消")
            ensure(y + n)
            java.util.Arrays.fill(accCr, 0f)
            java.util.Arrays.fill(accCb, 0f)
            var sw = 0f
            for (i in 0 until taps) {
                var yy = y + i - n
                if (yy < 0) yy = 0 else if (yy >= height) yy = height - 1
                val cr = hCr[yy % taps]
                val cb = hCb[yy % taps]
                val wgt = wt[i]
                for (x in 0 until w) {
                    accCr[x] += wgt * cr[x]
                    accCb[x] += wgt * cb[x]
                }
                sw += wgt
            }
            val inv = 1f / sw
            val base = y * w
            for (x in 0 until w) {
                val p = 3*(base+x)
                val r0 = pixels[p]
                val g0 = pixels[p+1]
                val b0 = pixels[p+2]
                val yv = 0.30f * r0 + 0.59f * g0 + 0.11f * b0
                var rv = yv + accCr[x] * inv
                var bv = yv + accCb[x] * inv
                var gv = (yv - 0.30f * rv - 0.11f * bv) / 0.59f
                pixels[p]=rv.coerceIn(0f,1f)
                pixels[p+1]=gv.coerceIn(0f,1f)
                pixels[p+2]=bv.coerceIn(0f,1f)
            }
        }
    }
}
