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
