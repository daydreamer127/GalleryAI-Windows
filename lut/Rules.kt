// GalleryAI CompositionRules.kt and ComposeEngine.kt, cc55bc5, MIT.
// Android bitmap access replaced with ARGB buffers from the Windows preview.
package com.galleryai.composition.engine.lut
import com.galleryai.composition.engine.*
import kotlin.math.*

    internal fun sampleColorTone(
        px: IntArray,
        w: Int,
        h: Int,
        mask: FloatArray? = null,
        maskSize: Int = 0,
    ): ColorToneSample {
        if (w < 2 || h < 2 || px.size < w * h) {
            return ColorToneSample(0.5f, 0.5f, 0.5f, 0f, 0f, 0f, 0f)
        }
        val lumHist = IntArray(256)
        val hueHist = FloatArray(36)
        var samples = 0
        var clipHi = 0
        var skinCount = 0
        var skinHueSum = 0f
        var hueWeightSum = 0f
        var inSum = 0.0
        var inCnt = 0
        var outSum = 0.0
        var outCnt = 0
        val useMask = mask != null && maskSize > 0 && mask.size >= maskSize * maskSize
        val m = if (useMask) mask!! else FloatArray(0)

        for (y in 0 until h step 2) {
            val my = if (useMask) ((y + 0.5f) / h * maskSize).toInt().coerceIn(0, maskSize - 1) else 0
            val rowBase = my * maskSize
            val rowOff = y * w
            for (x in 0 until w step 2) {
                val p = px[rowOff + x]
                val r = (p shr 16 and 0xFF) / 255f
                val g = (p shr 8 and 0xFF) / 255f
                val b = (p and 0xFF) / 255f
                val lum = 0.2126f * r + 0.7152f * g + 0.0722f * b
                samples++
                lumHist[(lum * 255f).toInt().coerceIn(0, 255)]++
                if (lum > 0.98f) clipHi++

                val mx = maxOf(r, g, b)
                val mn = minOf(r, g, b)
                val chroma = mx - mn
                if (chroma > 0.02f) {
                    val hue = ColorStatsCalculator.hueOf(r, g, b, mx, chroma)
                    hueHist[(hue / 10f).toInt().coerceIn(0, 35)] += chroma
                    hueWeightSum += chroma
                    if (hue in 10f..50f && chroma in 0.10f..0.60f && lum in 0.20f..0.95f) {
                        skinCount++
                        skinHueSum += hue
                    }
                }
                if (useMask) {
                    val mxc = ((x + 0.5f) / w * maskSize).toInt().coerceIn(0, maskSize - 1)
                    if (m[rowBase + mxc] >= 0.5f) { inSum += lum; inCnt++ } else { outSum += lum; outCnt++ }
                }
            }
        }
        if (samples == 0) return ColorToneSample(0.5f, 0.5f, 0.5f, 0f, 0f, 0f, 0f)

        // 16 档影调直方图由 256 档合并,避免第二趟扫描
        val hist16 = IntArray(16)
        for (i in 0 until 256) hist16[i * 16 / 256] += lumHist[i]
        val tonal = scoreTonalStructure(hist16, samples)

        val harmony = if (hueWeightSum <= 0f) 0.6f else harmonyFromBins(hueHist)

        val isolation = if (!useMask || inCnt == 0 || outCnt == 0) 0.5f else {
            val iMean = (inSum / inCnt).toFloat()
            val oMean = (outSum / outCnt).toFloat()
            if (iMean <= 1e-4f) 0.5f else ((iMean - oMean) / iMean).coerceIn(0f, 1f)
        }

        return ColorToneSample(
            colorHarmony = harmony,
            tonalStructure = tonal,
            subjectIsolation = isolation,
            clipHighlight = clipHi.toFloat() / samples,
            p05Lum = percentileOf(lumHist, samples, 5.0),
            skinRatio = skinCount.toFloat() / samples,
            skinWarmth = if (skinCount > 0) ((skinHueSum / skinCount) - 30f) / 30f else 0f,
        )
    }
    internal fun harmonyFromBins(hist: FloatArray): Float {
        val maxBin = hist.maxOrNull() ?: 0f
        if (maxBin <= 0f) return 0.5f
        for (i in hist.indices) hist[i] /= maxBin
        val peaks = hist.mapIndexed { i, v -> i to v }
            .filter { it.second > 0.5f }
            .sortedByDescending { it.second }
        if (peaks.size < 2) return 0.6f
        val angleDiff = abs(peaks[0].first - peaks[1].first) * 10f
        val harmonyAngle = min(angleDiff, 360f - angleDiff)
        return when {
            harmonyAngle < 40f -> 0.85f
            harmonyAngle in 160f..200f -> 0.9f
            harmonyAngle in 100f..140f -> 0.8f
            else -> 0.5f
        }
    }
    private fun percentileOf(hist: IntArray, total: Int, p: Double): Float {
        if (total <= 0) return 0f
        val rank = kotlin.math.ceil(p / 100.0 * total).toInt().coerceIn(1, total)
        var acc = 0
        for (i in hist.indices) {
            acc += hist[i]
            if (acc >= rank) return ((i + 0.5f) / 255f).coerceAtMost(1f)
        }
        return 1f
    }
    internal fun scoreDepthLayering(
        nearContrast: Float, midContrast: Float, farContrast: Float,
        nearLuma: Float, midLuma: Float, farLuma: Float,
        minContrast: Float = 12f,
    ): Float {
        val maxC = maxOf(nearContrast, midContrast, farContrast)
        if (!(maxC >= minContrast)) return 0.5f
        // 对比度递减:近>中、中>远、近>远
        val cPairs = (if (nearContrast > midContrast) 1 else 0) +
            (if (midContrast > farContrast) 1 else 0) +
            (if (nearContrast > farContrast) 1 else 0)
        // 亮度递增:远>中、中>近、远>近
        val lPairs = (if (farLuma > midLuma) 1 else 0) +
            (if (midLuma > nearLuma) 1 else 0) +
            (if (farLuma > nearLuma) 1 else 0)
        val mono = 0.5f * (cPairs / 3f) + 0.5f * (lPairs / 3f)
        // 落差:近处对比度相对远端的富余,0.5 = "近处是远端两倍"
        val gap = ((nearContrast - farContrast) /
            (nearContrast + farContrast + 1e-3f) / 0.5f).coerceIn(0f, 1f)
        // 证据强度:刚过门槛只有一半可信度,两倍门槛以上才全信
        val evidence = ((maxC - minContrast) / minContrast).coerceIn(0f, 1f)
        val quality = ((0.6f * mono + 0.4f * gap) * (0.5f + 0.5f * evidence))
            .coerceIn(0f, 1f)
        return (0.5f + 0.5f * quality).coerceIn(0f, 1f)
    }
    internal fun scoreTonalStructure(hist: IntArray, total: Int): Float {
        if (total <= 0 || hist.size != 16) return 0.5f
        val cut = (total * 0.01f).toInt().coerceAtLeast(1)
        var acc = 0
        var p01 = 0
        for (i in 0 until 16) {
            acc += hist[i]
            if (acc >= cut) { p01 = i; break }
        }
        acc = 0
        var p99 = 15
        for (i in 15 downTo 0) {
            acc += hist[i]
            if (acc >= cut) { p99 = i; break }
        }
        val span = ((p99 - p01).toFloat() / 15f).coerceIn(0f, 1f)
        val spanScore = ((span - 0.25f) / 0.55f).coerceIn(0f, 1f)
        val peak = (hist.maxOrNull() ?: 0).toFloat() / total
        val flat = ((0.55f - peak) / 0.40f).coerceIn(0f, 1f)
        return (0.6f * spanScore + 0.4f * flat).coerceIn(0f, 1f)
    }
    internal fun scoreBoundarySimplicity(edges: FloatArray, w: Int, h: Int): Float {
        val band = maxOf(2, min(w, h) / 20)
        var boundaryEdge = 0f; var count = 0
        var interiorEdge = 0f; var iCount = 0

        for (y in 0 until h) {
            for (x in 0 until w) {
                val e = edges[y * w + x]
                val isBoundary = x < band || x >= w - band || y < band || y >= h - band
                if (isBoundary) { boundaryEdge += e; count++ }
                else { interiorEdge += e; iCount++ }
            }
        }

        val bMean = if (count > 0) boundaryEdge / count else 0f
        val iMean = if (iCount > 0) interiorEdge / iCount else 1f
        // **不在这里夹到 0**:r ≥ 1(边界比内部还密)时 1−r 为负,实测 7/24 张都
        // 落在负区,而它们的 r 从 1.013 一路到 1.904 —— 夹零会把这段差异整段丢掉。
        // 负区由调用方 [softFloor] 做软膝收敛。
        if (iMean <= 0f) return 0.5f
        return (1f - bMean / iMean).coerceIn(-1f, 1f)
    }
    internal fun fillSobel(gray: IntArray, w: Int, h: Int, out: FloatArray) {
        val n = w * h
        java.util.Arrays.fill(out, 0, n, 0f)
        for (y in 1 until h - 1) {
            for (x in 1 until w - 1) {
                val gx = -gray[(y - 1) * w + (x - 1)] + gray[(y - 1) * w + (x + 1)] +
                        -2 * gray[y * w + (x - 1)] + 2 * gray[y * w + (x + 1)] +
                        -gray[(y + 1) * w + (x - 1)] + gray[(y + 1) * w + (x + 1)]
                val gy = -gray[(y - 1) * w + (x - 1)] - 2 * gray[(y - 1) * w + x] - gray[(y - 1) * w + (x + 1)] +
                        gray[(y + 1) * w + (x - 1)] + 2 * gray[(y + 1) * w + x] + gray[(y + 1) * w + (x + 1)]
                out[y * w + x] = sqrt((gx * gx + gy * gy).toFloat())
            }
        }
    }
internal fun classifyDesktop(rgb:IntArray,w:Int,h:Int,faces:Int,area:Float):SceneType{
        val s=96
        val px=IntArray(s*s){rgb[(it/s*h/s)*w+it%s*w/s]}
        fun lum(p: Int) = (p shr 16 and 0xFF) * 0.299f + (p shr 8 and 0xFF) * 0.587f + (p and 0xFF) * 0.114f

        var green = 0
        var skyCnt = 0
        var skyTotal = 0
        var symDiff = 0.0
        for (y in 0 until s) {
            for (x in 0 until s) {
                val p = px[y * s + x]
                val r = p shr 16 and 0xFF
                val g = p shr 8 and 0xFF
                val b = p and 0xFF
                // 植被色:绿通道显著压过红/蓝(树叶草地,排除灰白与肤色)
                if (g > r + 15 && g > b + 15 && g > 60) green++
                // 天空:上部 40% 的亮蓝/亮白区
                if (y < s * 0.4f) {
                    skyTotal++
                    if ((r + g + b) / 3 > 170 && b >= r - 10) skyCnt++
                }
                // 左右镜像亮度差(对称轴判定用)
                val mirror = px[y * s + (s - 1 - x)]
                symDiff += abs(lum(p) - lum(mirror))
            }
        }
        var flat = 0
        var flatTotal = 0
        for (y in 1 until s - 1) {
            for (x in 1 until s - 1) {
                val l = lum(px[y * s + x])
                val surround = (lum(px[(y - 1) * s + x]) + lum(px[(y + 1) * s + x]) +
                    lum(px[y * s + x - 1]) + lum(px[y * s + x + 1])) / 4f
                flatTotal++
                if (abs(l - surround) < 6f) flat++
            }
        }

        return ScenePresets.classify(SceneStats(
            faceCount = faces,
            maxFaceArea = area,
            greenRatio = green.toFloat() / (s * s),
            skyRatio = if (skyTotal > 0) skyCnt.toFloat() / skyTotal else 0f,
            flatRatio = flat.toFloat() / flatTotal.coerceAtLeast(1),
            symmetry = (1.0 - symDiff / (s * s) / 60.0).toFloat().coerceIn(0f, 1f),
        ))
}
