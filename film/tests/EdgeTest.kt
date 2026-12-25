package com.galleryai.film

import kotlin.math.*
import kotlin.random.Random

fun main() {
    val w = 257
    val h = 131
    for (p3 in listOf(false,true)) {
        val kr = if (p3) .228975f else .2126f
        val kb = if (p3) .079287f else .0722f
        val kg = 1f-kr-kb
        val random = Random(42)
        val original = FloatArray(w*h*3)
        fun target(i:Int) = if(i%w < 128) .25f else .75f
        for (i in 0 until w*h) {
            val r = target(i) + (random.nextFloat()-.5f)*.05f
            val b = 1f-target(i) + (random.nextFloat()-.5f)*.05f
            original[i*3] = r
            original[i*3+1] = (.5f-kr*r-kb*b)/kg
            original[i*3+2] = b
        }
        fun rms(a:FloatArray) = sqrt((0 until w*h).map { (a[3*it]-target(it)).toDouble().pow(2) }.average())
        for (level in 0..3) {
            val out = original.copyOf()
            EdgeChroma.apply(Bitmap(out,p3),w,h,level)
            if (level==0) { check(original.contentEquals(out)); continue }
            val drift = (0 until w*h).maxOf { abs(kr*out[it*3]+kg*out[it*3+1]+kb*out[it*3+2]-.5f) }
            val step = (0 until h).map { out[3*(it*w+128)]-out[3*(it*w+127)] }.average()
            val reduction = 1-rms(out)/rms(original)
            println("P3=$p3 level=$level RMS reduction=$reduction edge=$step luma error=$drift")
            check(reduction>.4 && abs(step-.5)<.01 && drift<1e-6)
            val dup = original.copyOf()
            EdgeChroma.apply(Bitmap(dup,p3),w,h,level)
            check(dup.contentEquals(out))
        }
        for (n in listOf(1,7,21)) {
            val flat = FloatArray(n*3){.2f}
            EdgeChroma.apply(Bitmap(flat,p3),1,n,3)
            check(flat.all { it==.2f })
        }
    }
}
