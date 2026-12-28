// SPDX-License-Identifier: GPL-3.0-or-later
package com.galleryai.film

import com.galleryai.dcp.*
import java.io.*
import java.nio.*
import kotlin.math.*

private val d50Matrix=floatArrayOf(.436075f,.385065f,.14308f,.222505f,.716879f,.060616f,.013932f,.097105f,.714173f)
private val cm=floatArrayOf(3.24045f,-1.53714f,-.49853f,-.96927f,1.87601f,.04156f,.05564f,-.20403f,1.05723f)
private val flat=floatArrayOf(0f,1f,1f,0f,1f,1f)
fun desktopProfile()=DcpProfile("linear","Linear sRGB","sRGB",DcpLens.UNKNOWN,intArrayOf(1,2,1),flat,flat,0,intArrayOf(),null,0,null,0f,17,21,cm,cm,d50Matrix,d50Matrix)

private fun catalog(){
 val data=FilmAssets.loadFotuFilm(Context(null))
 for(e in FilmEngines.ALL)for(l in e.looks)println(listOf(e.id,e.brand+" "+e.model,l.asset,l.label,l.group.label).joinToString("\t"))
 for(f in data.filters)println("filter\t"+f.id+"\t"+f.name)
 for(p in data.printOrder)println("print\t"+p)
}
private fun develop(input:DataInputStream,output:DataOutputStream,framed:Boolean){
 val header=input.readNBytes(input.readInt().also{require(it in 1..8192)}).decodeToString().split('\n')
 val (id,style,params)=header
 val info=header[3].split(',').map{it.toFloat().also{n->require(n.isFinite())}}
 val w=info[0].toInt();val h=info[1].toInt()
 require(w in 1..50000 && h in 1..50000 && w.toLong()*h<=110000000)
 fun profile():DcpProfile?{
    val len=input.readInt()
    require(len in 0..32000000)
    if(len==0)return null
    return DcpParser.parse(input.readNBytes(len),"local")
 }
 val sourceFile=header.getOrNull(4).orEmpty()
 val src=profile()?:if(sourceFile.isEmpty()) desktopProfile() else {
    require(sourceFile.matches(Regex("[a-z0-9_]+[.]dcp")))
    DcpParser.parseAsset(Context(null),"dcp/$sourceFile",sourceFile)
 }
 val target=profile()
 val library=if(id=="leica_llog" && info.getOrNull(11)==1f){
    val n=input.readInt()
    require(n in 68..3300000)
    input.readNBytes(n)
 }else null
 val ctx=Context(target,library)
 val cam=ShortArray(w*h*3)
 val chunk=ByteArray(1 shl 17)
 var pos=0
 while(pos<cam.size){
    val n=minOf(chunk.size/2,cam.size-pos)
    input.readFully(chunk,0,2*n)
    ByteBuffer.wrap(chunk).order(ByteOrder.LITTLE_ENDIAN).asShortBuffer().get(cam,pos,n)
    pos+=n
 }
 val engine=requireNotNull(FilmEngines.find(id))
 val look=engine.looks.first{it.asset==style}
 val config=FilmEngineParams.decode(params,style,fast=info[7]>0,engineId=id)
 val session=FilmSession("",src)
 val edge=info.getOrNull(13)==1f
 val level=info[8].toInt().coerceIn(0,3)
 session.chromaDenoiseRadius=if(edge) 0 else level
 session.oppoKernel=info[9].toInt().coerceIn(0,1)
 session.prepareDesktop(w,h,cam,floatArrayOf(info[2],info[3],info[4],info[3]),info[5],info[6],info.getOrNull(15)?.toInt() ?: 1500)
 val wantHdr=info.getOrNull(10)==1f
 var map:ByteArray?=null
 val sink:((ByteArray,Int,Int)->Unit)?=if(wantHdr){
    require(w>=2 && h>=2 && FilmEngines.supportsUltraHdr(engine,config));
    { bytes:ByteArray,mw:Int,mh:Int ->
     require(mw==w/2 && mh==h/2 && bytes.size==mw*mh*3)
     map=bytes
    }
 }else null
 val image=try{session.renderSelected(ctx,engine,look,config,gainSink=sink)}finally{session.close()}
 if(edge) EdgeChroma.apply(image,w,h,level)
 val fp=info.getOrNull(12)==1f
 // Float clients requesting native gamut receive a trailing gamut byte.
 val native=fp && info.getOrNull(14)==1f
 val delta=if(wantHdr)checkNotNull(map) else null
 if(framed) output.writeInt(w*h*(if(fp)12 else 4)+(delta?.size?:0)+(if(native) 1 else 0))
 val pixels=image.pixels
 val buf=ByteBuffer.allocate(131072).order(ByteOrder.LITTLE_ENDIAN)
 fun flush(){output.write(buf.array(),0,buf.position());buf.clear()}
 fun write(v:Float){
    if(fp)buf.putFloat(v) else buf.put((v.coerceIn(0f,1f)*255).roundToInt().toByte())
 }
 for(i in pixels.indices step 3){
    if(buf.remaining()<12)flush()
    if(image.p3 && !native){
        val x=FilmMath.srgbDecode(pixels[i]);val y=FilmMath.srgbDecode(pixels[i+1]);val z=FilmMath.srgbDecode(pixels[i+2])
        write(FilmMath.srgbEncode(1.22494f*x-.22494f*y))
        write(FilmMath.srgbEncode(-.04206f*x+1.04206f*y))
        write(FilmMath.srgbEncode(-.01964f*x-.07865f*y+1.09829f*z))
    }else{write(pixels[i]);write(pixels[i+1]);write(pixels[i+2])}
    if(!fp)buf.put(255.toByte())
 }
 flush()
 if(native)output.writeBoolean(image.p3)
 if(delta!=null)output.write(delta)
 output.flush()
}

private class Request(private val source:InputStream,var remaining:Int):InputStream(){
 override fun read():Int{
    if(remaining<=0)return -1
    val v=source.read()
    if(v<0)throw EOFException()
    remaining--
    return v
 }
 override fun read(b:ByteArray,off:Int,len:Int):Int{
    if(remaining<=0)return -1
    val n=source.read(b,off,minOf(remaining,len))
    if(n<0)throw EOFException()
    remaining-=n
    return n
 }
}
fun main(args:Array<String>){
 val input=DataInputStream(BufferedInputStream(System.`in`,131072))
 val output=DataOutputStream(BufferedOutputStream(System.out,131072))
 when(args.firstOrNull()){
    "catalog"->catalog()
    "worker"->while(true){
        val size=try{input.readInt()}catch(_:EOFException){return}
        require(size in 32..740000000)
        val request=Request(input,size)
        try{develop(DataInputStream(request),output,true)}
        catch(e:Exception){
            request.skipNBytes(request.remaining.toLong())
            val msg=(e.message?:e.javaClass.simpleName).take(256).ifBlank{"显影失败"}.encodeToByteArray()
            output.writeInt(-msg.size);output.write(msg);output.flush()
        }
        request.skipNBytes(request.remaining.toLong())
        if(System.out.checkError())return
    }
    else->develop(input,output,false)
 }
}
