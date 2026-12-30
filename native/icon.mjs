// Layered aperture, ICO with 32-bit DIBs. Draw each size at 4x coverage.
import {writeFileSync} from 'node:fs';
const sizes=[16,24,32,48,64,128,256];
const header=Buffer.alloc(6+16*sizes.length);
header.writeUInt16LE(1,2);
header.writeUInt16LE(sizes.length,4);
let offset=header.length;
function pixel(x,y){
  const edge=Math.hypot(Math.max(0,Math.abs(x)-.52),Math.max(0,Math.abs(y)-.52));
  if(edge>.43)return null;
  const r=Math.hypot(x,y);
  if(r>.76)return [30+12*y,29+9*y,57+15*y];
  const sector=(Math.atan2(y,x)+Math.PI+Math.PI/6)*3/Math.PI;
  const palette=[[255,155,101],[253,107,144],[213,112,232],[146,124,255],[105,165,255],[255,202,118]];
  const a=(sector%1)*Math.PI/3;
  if(r*Math.cos(a-.52)<.30)return [245,242,255];
  const t=(sector+(.76-r)*1.32)%6;
  return palette[Math.floor(t)].map(v=>v*(.86+.14*(t%1)));
}
const frames=sizes.map((n,i)=>{
  const image=Buffer.alloc(40+4*n*n+4*Math.ceil(n/32)*n);
  image.writeUInt32LE(40);image.writeUInt32LE(n,4);image.writeUInt32LE(2*n,8);
  image.writeUInt16LE(1,12);image.writeUInt16LE(32,14);
  for(let y=0;y<n;y++)for(let x=0;x<n;x++){
    const sum=[0,0,0];let count=0;
    for(let v=0;v<4;v++)for(let u=0;u<4;u++){
      const rgb=pixel((x+(u+.5)/4)*2/n-1,(y+(v+.5)/4)*2/n-1);
      if(rgb){count++;for(let k=0;k<3;k++)sum[k]+=rgb[k];}
    }
    const j=40+4*((n-1-y)*n+x);
    if(count)for(let k=0;k<3;k++)image[j+k]=Math.round(sum[2-k]/count);
    image[j+3]=Math.round(255*count/16);
  }
  const j=6+16*i;
  header[j]=header[j+1]=n%256;header.writeUInt16LE(1,j+4);header.writeUInt16LE(32,j+6);
  header.writeUInt32LE(image.length,j+8);header.writeUInt32LE(offset,j+12);
  offset+=image.length;
  return image;
});
writeFileSync(new URL('gallery.ico',import.meta.url),Buffer.concat([header,...frames]));
