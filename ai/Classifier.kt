import ai.onnxruntime.*
import java.io.*
import java.nio.FloatBuffer

// One local session per indexing batch. Only RGB samples cross the pipe.
fun main(args: Array<String>) {
    val input = DataInputStream(BufferedInputStream(System.`in`))
    val env = OrtEnvironment.getEnvironment()
    val mode = args.getOrNull(1) ?: "labels"
    val side = if (mode=="subject") 320 else 224
    val size = side * side
    val pixels = ByteArray(size * 3)
    val mean = floatArrayOf(.485f, .456f, .406f)
    val deviation = floatArrayOf(.229f, .224f, .225f)
    val tensor = FloatArray(pixels.size)
    OrtSession.SessionOptions().use { options ->
        options.setIntraOpNumThreads(2)
        env.createSession(args.first(), options).use { session ->
            if (mode=="pose" || mode=="gaic") { spatial(input,env,session,mode,mean,deviation);return }
            while (input.readNBytes(pixels, 0, pixels.size) == pixels.size) {
                for (c in 0..2) for (i in 0 until size) {
                    val value = (pixels[i * 3 + c].toInt() and 255) / 255f
                    if (mode=="nima") tensor[i*3+c] = value*2f-1f
                    else tensor[c * size + i] = (value - mean[c]) / deviation[c]
                }
                OnnxTensor.createTensor(env, FloatBuffer.wrap(tensor), if(mode=="nima") longArrayOf(1,224,224,3) else longArrayOf(1,3,side.toLong(),side.toLong())).use { image ->
                    session.run(mapOf(session.inputNames.first() to image)).use { output ->
                        val scores = (output[0] as OnnxTensor).floatBuffer
                        when (mode) {
                            "nima" -> {
                                require(scores.remaining()==10)
                                val values=(0..9).map { scores[it].toDouble() }
                                require(values.all{it in 0.0..1.0} && values.sum() in 0.95..1.05)
                                println(values.mapIndexed{i,v->(i+1)*v}.sum())
                            }
                            "subject" -> {
                                require(scores.remaining()==size)
                                var sx=0.0; var sy=0.0; var count=0
                                for (i in 0 until size) {
                                    require(scores[i].isFinite())
                                    if(scores[i]>0.5f){sx+=i%side;sy+=i/side;count++}
                                }
                                if(count>size*0.005 && count<size*0.95)
                                    {
                                        // Return coverage cells so framing can penalize cut subjects.
                                        val mask=ByteArray(80*80)
                                        for(i in 0 until size) if(scores[i]>0.5f) {
                                            val k=i/side/4*80+i%side/4
                                            mask[k]=(mask[k]+1).toByte()
                                        }
                                        println("${sx/count/side} ${sy/count/side} ${java.util.Base64.getEncoder().encodeToString(mask)}")
                                    }
                                else println("none")
                            }
                            else -> {
                        require(scores.remaining() == 1000)
                        println((0 until 1000).sortedByDescending { scores[it] }.take(5).joinToString(" "))
                            }
                        }
                        System.out.flush()
                    }
                }
            }
        }
    }
}

// Android GAIC image/boxes and YOLO pose channels-first models.
private fun spatial(input:DataInputStream,env:OrtEnvironment,session:OrtSession,mode:String,mean:FloatArray,std:FloatArray){
    val w=input.readInt()
    val h=input.readInt()
    require(w in 1..512 && h in 1..512)
    val size=w*h
    val pixels=ByteArray(size*3)
    input.readFully(pixels)
    val data=FloatArray(size*3){ i ->
        val c=i/size
        val x=(pixels[i%size*3+c].toInt() and 255)/255f
        if(mode=="pose") x else (x-mean[c])/std[c]
    }
    OnnxTensor.createTensor(env,FloatBuffer.wrap(data),longArrayOf(1,3,h.toLong(),w.toLong())).use { image ->
        if(mode=="gaic"){
            val n=input.readInt()
            require(n in 1..512)
            val boxes=FloatArray(n*4){input.readFloat()}
            OnnxTensor.createTensor(env,FloatBuffer.wrap(boxes),longArrayOf(n.toLong(),4)).use { regions ->
                session.run(mapOf("image" to image,"boxes" to regions)).use { out ->
                    val scores=(out[0] as OnnxTensor).floatBuffer
                    require(scores.remaining()==n)
                    repeat(n){require(scores[it].isFinite());println(scores[it])}
                }
            }
        } else {
            session.run(mapOf(session.inputNames.first() to image)).use { out ->
                val t=out[0] as OnnxTensor
                val s=t.info.shape
                require(s.size==3 && s[0]==1L && s[1]==56L && s[2] in 1L..50000L)
                val n=s[2].toInt()
                val a=t.floatBuffer
                val picked=mutableListOf<Int>()
                for(i in (0 until n).filter{a[4*n+it] in 0.35f..1f}.sortedByDescending{a[4*n+it]}){
                    if(picked.any{j-> kotlin.math.abs(a[i]-a[j])<a[2*n+i]*0.4f && kotlin.math.abs(a[n+i]-a[n+j])<a[3*n+i]*0.4f})continue
                    picked.add(i)
                    for(k in 0..16){
                        val b=(5+3*k)*n+i
                        if(a[b+2*n]>=0.55f)println("$k ${a[b]} ${a[b+n]}")
                    }
                    if(picked.size>=8)break
                }
                println("done")
            }
        }
    }
}
