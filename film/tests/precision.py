"""Exercise a real RAW via the desktop HTTP service. Run with a supported CR2 path."""
from pathlib import Path
import shutil,sys,numpy as np,io
from PIL import Image,ImageCms
from playwright.sync_api import sync_playwright,expect
with sync_playwright() as pw:
 b=pw.chromium.launch(executable_path=shutil.which("chromium"),args=['--enable-unsafe-swiftshader'])
 t=b.new_page()
 t.set_default_timeout(90000)
 errors=[]
 t.on('pageerror',lambda e:errors.append(str(e)))
 t.on('console',lambda e:print(e.text[:200]) if e.type in ['error','warning'] else None)
 t.goto('http://127.0.0.1:48263')
 t.set_input_files('#files',Path(sys.argv[1]))
 t.click('.tile')
 t.click('.master summary')
 expect(t.locator('#backend')).to_contain_text('LibRaw 原生')
 print(t.inner_text('#backend'))
 def save():
  with t.expect_download(timeout=90000) as f:t.click('#master')
  path=f.value.path()
  im=Image.open(path)
  color=ImageCms.getProfileName(ImageCms.ImageCmsProfile(io.BytesIO(im.info['icc_profile']))).strip()
  assert im.tag_v2[258]==(16,16,16)
  data=np.fromfile(path,dtype='<u2',offset=im.tag_v2[273][0]).reshape(im.height,im.width,3)
  print(im.size,color,len(np.unique(data)),t.inner_text('#backend'))
  assert len(np.unique(data))>1024
  return data.astype('int32'),color
 raw,c=save()
 assert c.startswith('sRGB')
 t.click('.film > summary')
 t.select_option('#film-engine','arri_logc3')
 t.click('#develop')
 expect(t.get_by_text('关闭显影',exact=True)).to_be_visible(timeout=90000)
 t.select_option('#quality','4096')
 expect(t.locator('#master')).to_be_enabled(timeout=90000)
 t.select_option('#space','p3')
 gpu,c=save()
 assert c=='Display P3' and np.mean(abs(raw-gpu))>100
 def samples():
  return np.array(t.locator('canvas:visible').first.evaluate("""c=>{
   let ctx=c.getContext('2d'), out=[]
   for(let y=5;y<c.height;y+=63) for(let x=3;x<c.width;x+=61)
    out.push(...ctx.getImageData(x,y,1,1).data)
   return out
  }"""))
 preview=samples()
 t.uncheck('#gpu')
 expect(t.locator('#master')).to_be_enabled(timeout=90000)
 cpu,c=save()
 print('preview delta',abs(preview-samples()).max())
 assert abs(preview-samples()).max()<=1
 print('CPU/GPU delta',np.percentile(abs(cpu-gpu),[50,99,100]))
 assert abs(cpu-gpu).max()<=12
 t.select_option('#film-engine','hasselblad_x2d')
 t.get_by_text('相机与降噪',exact=True).click()
 t.check('#edge-chroma')
 assert t.input_value('#chroma-level')=='2'
 t.click('#develop')
 expect(t.locator('#develop')).to_be_enabled(timeout=90000)
 assert not t.locator('.film [role=alert]').count()
 captured=[]
 def capture(route):
  response=route.fetch(timeout=90000)
  captured.append(response.body())
  route.fulfill(response=response)
 t.route('**/develop',capture)
 native,c=save()
 t.unroute('**/develop',capture)
 data=captured[-1]
 assert c=='Display P3' and len(data)==native.size*4+1 and data[-1]==1
 src=np.frombuffer(data[:-1],dtype='<f4').reshape(native.shape)
 delta=abs(native-np.rint(np.clip(src,0,1)*65535))
 print('native P3 max delta',delta.max())
 assert delta.max()<=1
 t.locator('.ratios').get_by_text('方形',exact=True).click()
 crop,c=save()
 assert crop.shape[0]==crop.shape[1]
 print('errors',errors)
 assert not errors
 b.close()
