package com.galleryai.composition.engine.lut

import ai.onnxruntime.*
import com.galleryai.composition.ai.AiLutPick
import com.galleryai.composition.engine.*
import java.io.*
import java.nio.FloatBuffer
import kotlin.math.*

private fun structure(px:IntArray,w:Int,h:Int,base:ColorToneSample):StructureContext{
    val gray=IntArray(px.size){i->val c=px[i]; ((c shr 16 and 255)*77+(c shr 8 and 255)*150+(c and 255)*29)/256}
    val edges=FloatArray(px.size)
    fillSobel(gray,w,h,edges)
    val means=FloatArray(3);val contrast=FloatArray(3);val counts=IntArray(3)
    for(i in gray.indices){
        val k=i/w*3/h
        means[k]+=gray[i].toFloat();contrast[k]+=edges[i];counts[k]++
    }
    for(k in 0..2){means[k]/=counts[k].coerceAtLeast(1).toFloat();contrast[k]/=counts[k].coerceAtLeast(1).toFloat()}
    return StructureContext(base.colorHarmony,scoreBoundarySimplicity(edges,w,h),base.subjectIsolation,
        scoreDepthLayering(contrast[2],contrast[1],contrast[0],means[2],means[1],means[0]),base.tonalStructure)
}

private fun subject(px:IntArray,w:Int,h:Int,file:File):FloatArray?{
    if(!file.isFile)return null
    val env=OrtEnvironment.getEnvironment()
    val n=320*320
    val mean=floatArrayOf(.485f,.456f,.406f);val dev=floatArrayOf(.229f,.224f,.225f)
    val data=FloatArray(3*n){i->
        val c=i/n;val j=i%n
        val p=px[j/320*h/320*w+j%320*w/320]
        (((p shr (16-8*c)) and 255)/255f-mean[c])/dev[c]
    }
    OrtSession.SessionOptions().use{opts->
        opts.setIntraOpNumThreads(2)
        env.createSession(file.absolutePath,opts).use{session->
            OnnxTensor.createTensor(env,FloatBuffer.wrap(data),longArrayOf(1,3,320,320)).use{tensor->
                session.run(mapOf(session.inputNames.first() to tensor)).use{out->
                    val v=(out[0] as OnnxTensor).floatBuffer
                    require(v.remaining()==n)
                    return FloatArray(n){v[it]}
                }
            }
        }
    }
}

private class Nima(path:String):AutoCloseable{
    private val env=OrtEnvironment.getEnvironment()
    private val session=OrtSession.SessionOptions().use{it.setIntraOpNumThreads(2);env.createSession(path,it)}
    fun score(px:IntArray,w:Int,h:Int):Float{
        val rgb=FloatArray(224*224*3){i->
            val j=i/3
            val p=px[j/224*h/224*w+j%224*w/224]
            ((p shr (16-8*(i%3))) and 255)/127.5f-1
        }
        OnnxTensor.createTensor(env,FloatBuffer.wrap(rgb),longArrayOf(1,224,224,3)).use{im->
            session.run(mapOf(session.inputNames.first() to im)).use{out->
                val v=(out[0] as OnnxTensor).floatBuffer
                require(v.remaining()==10 && (0..9).all{v[it] in 0f..1f})
                require((0..9).sumOf{v[it].toDouble()} in 0.95..1.05)
                return (0..9).sumOf{(it+1)*v[it].toDouble()}.toFloat()
            }
        }
    }
    override fun close()=session.close()
}

private fun load(file:File):Lut3D{
    require(file.length() in 1..16777216L)
    return CubeParser.parse(file.readText()).lut
}
private fun profile(id:String,file:File,lut:Lut3D):LutProfile?{
    val p=(LutProfiler.probe(lut) as? LutProfiler.Result.Ready)?.probe?:return null
    val ref=LutCatalog.byId(file.nameWithoutExtension.lowercase())
    return LutProfile(id,file.nameWithoutExtension,ref?.scene?:SceneType.GENERAL,ref?.intent?:"",ref?.note?:"","","","","user",
        p.warmthShift,p.castGreen,p.saturationGain,p.contrastGain,p.liftShadow,p.rollHighlight,p.skinDe,
        (1-p.skinDe/20).coerceIn(0f,1f),p.monoIndex,p.monoSafe,p.hueAffinity,p.hueAffinityGain,
        p.aggressiveness,p.maxStrength,p.defaultStrength,1)
}
private fun DataInputStream.text():String{
    val b=ByteArray(readInt().also{require(it in 0..262144)})
    readFully(b);return b.decodeToString()
}
fun main(args:Array<String>){
    val src=DataInputStream(System.`in`.buffered())
    val w=src.readInt();val h=src.readInt()
    require(w in 1..512 && h in 1..512)
    val faces=src.readInt();val area=src.readFloat()
    val px=IntArray(w*h){-16777216 or (src.readUnsignedByte() shl 16) or (src.readUnsignedByte() shl 8) or src.readUnsignedByte()}
    val stats=ColorStatsCalculator.computeFromArgb(px,w,h)
    val scene=classifyDesktop(px,w,h,faces,area)
    val mask=runCatching{subject(px,w,h,File(args.getOrNull(1)?:"u2netp.onnx"))}.getOrNull()
    val base=sampleColorTone(px,w,h,mask,320)
    val structure=structure(px,w,h,base)
    val files=List(src.readInt()){File(src.text())}
    val impressions=mutableListOf<FeedbackMath.Impression>()
    val adopted=mutableListOf<FeedbackMath.AdoptedPair>()
    val amounts=mutableMapOf<String,MutableList<Float>>()
    repeat(src.readInt()){
        val id=src.readInt().toString();val type=src.text();val image=src.text();val value=src.readInt()
        impressions.add(FeedbackMath.Impression(id,type,image))
        if(value>=0){
            adopted.add(FeedbackMath.AdoptedPair(id,image))
            amounts.getOrPut(id){mutableListOf()}.add(value/100f)
        }
    }
    val fb=FeedbackMath.aggregate(impressions,adopted,minImpressions=200,alpha=5f,minBucket=8)
    val count=impressions.groupingBy{it.lutId}.eachCount()
    val cache=object:LinkedHashMap<String,Lut3D>(16,0.75f,true){
        override fun removeEldestEntry(eldest:MutableMap.MutableEntry<String,Lut3D>)=size>12
    }
    // Bound peak memory even when hundreds of large cubes are imported.
    val workers=java.util.concurrent.Executors.newFixedThreadPool(minOf(2,Runtime.getRuntime().availableProcessors()))
    val pool=try {
        files.indices.chunked(2).flatMap { batch ->
            batch.map { i ->
                workers.submit(java.util.concurrent.Callable {
                    try {
                        val lut=load(files[i])
                        profile(i.toString(),files[i],lut)?.let { it to lut }
                    } catch (_:Exception) { null }
                })
            }.mapNotNull { future ->
                future.get()?.let { (p,lut) -> cache[p.id]=lut; p }
            }
        }
    } finally { workers.shutdown() }
    val median=pool.map{count[it.id]?:0}.sorted().getOrNull(pool.size/2)?:0
    val model=args.firstOrNull()?.takeIf{it.isNotBlank()}?.let{runCatching{Nima(it)}.getOrNull()}
    model.use{
        val baseline=runCatching{model?.score(px,w,h)}.getOrNull()
        val picks=mutableListOf<AiLutPick>()
        val recommender=LutRecommender()
        val prior={p:LutProfile->amounts[p.id]?.let{it.average().toFloat() to it.size}}
        val lookup={p:LutProfile->runCatching{cache.getOrPut(p.id){load(files[p.id.toInt()])}}.getOrNull()}
        val deltas=mutableMapOf<Lut3D,Float>()
        val improvements=mutableMapOf<Lut3D,Float>()
        val scorer=object:LutRescorer{
            override fun deltaAfterApply(lut:Lut3D,strength:Float):Float=deltas.getOrPut(lut){
                val copy=px.clone()
                LutApply.applyArgbInPlace(copy,lut,strength)
                val after=sampleColorTone(copy,w,h,mask,320)
                if(ColorVeto.evaluate(base,after)!=null) return@getOrPut -1f
                val delta=if(baseline!=null)runCatching{model!!.score(copy,w,h)-baseline}.getOrDefault(0f) else 0f
                improvements[lut]=delta
                after.composite-base.composite
            }
        }
        fun rank(boost:((LutProfile)->Float)?)=recommender.recommend(stats,scene,pool,scorer,lookup,
            aiBoost=boost,sceneCtrOf={FeedbackMath.ctrToWeight(fb.enabled,fb.ctrOf(it,scene.name))},
            lowExposureIds=if(fb.enabled)pool.filter{(count[it.id]?:0)<median}.map{it.id}.toSet() else emptySet(),
            strengthPrior=prior,structure=structure)
        val local=rank(null)
        if(baseline!=null)for(rec in local){
            val lut=lookup(rec.profile)?:continue
            picks.add(AiLutPick(rec.profile.id,(improvements[lut]?:0f).coerceIn(0f,1f)))
        }
        val boosts=LutAiFusion.boostMap(picks,pool)
        val result=if(boosts.isEmpty())local else rank{boosts[it.id]?:0f}
        println(listOf(scene.name,scene.displayName,baseline!=null,pool.size).joinToString("\t"))
        for(r in result.take(3)){
            println(listOf(r.profile.id,(100*r.strength).roundToInt(),r.reason.replace(Regex("\\s+")," ")).joinToString("\t"))
        }
    }
}
