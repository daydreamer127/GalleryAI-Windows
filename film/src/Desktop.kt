package com.galleryai.film
import java.io.File
import java.io.InputStream

data class Bitmap(val pixels:FloatArray,val p3:Boolean=false)
internal data class FilmLookOption(val id:String,val label:String)
fun LongColor(argb:Long)=argb
fun debugLog(tag:String,message:String)=Unit
class Context(val target:com.galleryai.dcp.DcpProfile?,private val lLog:ByteArray?=null) {
 internal fun targetMapping(): LeicaM240Look.AdobeMapping {
    val profile = requireNotNull(target) { "请导入并选择目标机身 DCP" }
    val dims = profile.hueSatDims
    require(dims.size == 3 && dims[0] in 1..65536 && dims[1] in 2..65536 && dims[2] == 1) {
        "目标 DCP 需包含二维 HueSatMap"
    }
    val size = dims[0].toLong() * dims[1] * 3
    for (table in listOf(profile.hueSat1, profile.hueSat2)) {
        require(table != null && table.size.toLong() == size && table.all { it.isFinite() }) {
            "目标 DCP 的 HueSatMap 数据不完整"
        }
    }
    return LeicaDcpBridge.mappingOf(profile)
 }
 val assets get()=this
 val cacheDir=File(System.getProperty("java.io.tmpdir"),"GalleryAI-film-v1").apply{mkdirs()}
 fun open(path:String):InputStream {
  if(lLog!=null && path.startsWith("film/llog/")) return lLog.inputStream()
  val file=File("data",path)
  require(file.isFile){"缺少原版资源 $path，请检查显影资源包"}
  return file.inputStream()
 }
}

// Encoded RGB floats stay separate from the original 8-bit fringe detector.
internal fun FloatArray.store(pixel:Int,src:FloatArray,j:Int){
 val i=3*pixel
 this[i]=src[j];this[i+1]=src[j+1];this[i+2]=src[j+2]
}
