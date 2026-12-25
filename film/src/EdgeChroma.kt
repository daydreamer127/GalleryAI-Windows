// SPDX-License-Identifier: GPL-3.0-or-later
package com.galleryai.film

import java.util.stream.IntStream
import java.util.concurrent.ForkJoinPool
import kotlin.math.exp

/** Separable joint bilateral filter on encoded chroma. Each task owns complete
 * lines so even the vertical pass needs only line-sized scratch storage. */
internal object EdgeChroma {
    private val pool = ForkJoinPool((Runtime.getRuntime().availableProcessors()-1).coerceIn(1,16))

    fun apply(image: Bitmap, width: Int, height: Int, level: Int) {
        if (level == 0) return
        require(level in 1..3 && image.pixels.size == width * height * 3)
        val pixels = image.pixels
        val kr = if (image.p3) .228975f else .2126f
        val kb = if (image.p3) .079287f else .0722f
        val kg = 1f - kr - kb
        val radius = 2 * level
        val sigma = .65f + .55f * level
        val spatial = FloatArray(radius+1) { exp(-.5f * it * it / (sigma*sigma)) }
        val range = .036f + .019f * level
        val inv = 1f / (range * range)
        fun pass(lines: Int, length: Int, lineStride: Int, step: Int) {
            val tasks = minOf(lines, pool.parallelism * 3)
            pool.submit {
                IntStream.range(0, tasks).parallel().forEach { task ->
                    val luma = FloatArray(length)
                    val cr = FloatArray(length)
                    val cb = FloatArray(length)
                    for (line in task*lines/tasks until (task+1)*lines/tasks) {
                        val start = line*lineStride
                        for (i in 0 until length) {
                            val p = start + i*step
                            val y = kr*pixels[p] + kg*pixels[p+1] + kb*pixels[p+2]
                            luma[i] = y
                            cr[i] = pixels[p]-y
                            cb[i] = pixels[p+2]-y
                        }
                        for (i in 0 until length) {
                            var r = 0f
                            var b = 0f
                            var sum = 0f
                            for (j in maxOf(0,i-radius)..minOf(length-1,i+radius)) {
                                val dy = luma[j]-luma[i]
                                val dr = cr[j]-cr[i]
                                val db = cb[j]-cb[i]
                                // Include chroma distance to protect equal-luma color edges.
                                val d = 1f + (2f*dy*dy + dr*dr + db*db)*inv
                                val weight = spatial[kotlin.math.abs(i-j)] / (d*d)
                                r += weight*dr
                                b += weight*db
                                sum += weight
                            }
                            r /= sum
                            b /= sum
                            val p = start + i*step
                            pixels[p] += r
                            pixels[p+1] -= (kr*r+kb*b)/kg
                            pixels[p+2] += b
                        }
                    }
                }
            }.get()
        }
        pass(height,width,3*width,3)
        pass(width,height,3,3*width)
    }
}
