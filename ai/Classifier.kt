import ai.onnxruntime.*
import java.io.*
import java.nio.FloatBuffer

// One local session per indexing batch. Only RGB samples cross the pipe.
fun main(args: Array<String>) {
    val input = DataInputStream(BufferedInputStream(System.`in`))
    val env = OrtEnvironment.getEnvironment()
    val size = 224 * 224
    val pixels = ByteArray(size * 3)
    val mean = floatArrayOf(.485f, .456f, .406f)
    val deviation = floatArrayOf(.229f, .224f, .225f)
    val tensor = FloatArray(pixels.size)
    OrtSession.SessionOptions().use { options ->
        options.setIntraOpNumThreads(2)
        env.createSession(args.single(), options).use { session ->
            while (input.readNBytes(pixels, 0, pixels.size) == pixels.size) {
                for (c in 0..2) for (i in 0 until size) {
                    val value = (pixels[i * 3 + c].toInt() and 255) / 255f
                    tensor[c * size + i] = (value - mean[c]) / deviation[c]
                }
                OnnxTensor.createTensor(env, FloatBuffer.wrap(tensor), longArrayOf(1,3,224,224)).use { image ->
                    session.run(mapOf(session.inputNames.first() to image)).use { output ->
                        val scores = (output[0] as OnnxTensor).floatBuffer
                        require(scores.remaining() == 1000)
                        println((0 until 1000).sortedByDescending { scores[it] }.take(3).joinToString(" "))
                        System.out.flush()
                    }
                }
            }
        }
    }
}
