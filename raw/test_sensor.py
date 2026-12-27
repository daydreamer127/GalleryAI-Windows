"""Run with python raw/test_sensor.py PATH_TO_DECODER. Requires numpy and tifffile."""
import sys
import numpy as np,tifffile,subprocess,struct
from io import BytesIO
# OpcodeList2: one constant 1.5x gain map over all sensor samples.
grid=struct.pack('>10I4dI4f',0,0,128,128,0,1,1,1,2,2,1.,1.,0.,0.,1,1.5,1.5,1.5,1.5)
opcodes=struct.pack('>5I',1,9,0x01030000,0,len(grid))+grid
buf=BytesIO()
tifffile.imwrite(buf,np.arange(128*128,dtype=np.uint16).reshape(128,128),photometric=32803,metadata=None,extratags=[
(51009,7,len(opcodes),opcodes),(271,'s',0,'GalleryAI',False),(272,'s',0,'test',False),(50706,'B',4,(1,4,0,0),False),(50707,'B',4,(1,1,0,0),False),(50708,'s',0,'GalleryAI Test',False),
(33421,'H',2,(2,2),False),(33422,'B',4,(0,1,1,2),False),(50714,'H',1,64,False),(50717,'I',1,16383,False),(50730,'2i',1,(199,100),False),(50721,'2i',9,tuple(x for i in range(9) for x in (int(i%4==0),1)),False),(50728,'2I',3,(1,2,1,1,2,3),False),(50778,'H',1,21,False)])
for mode in ["camera","auto","android"]:
 b=subprocess.check_output([sys.argv[1],mode],input=buf.getvalue())
 if mode!="android":
  assert b[:4]==b'RAW1' and len(b)==24+128*128*6
 else:
  magic,w,h,r,g,blue,bias,room,ev,black,white=struct.unpack('<4sII8f',b[:44])
  assert (magic,w,h,r,g,blue)==(b'RAW2',128,128,2.,1.,1.5)
  assert abs(bias-1.99)<1e-5 and room==3 and black==64 and white==16383
  assert len(b)==44+w*h*6 and any(b[44:])
 print(mode,'OK')
for mode in ['sensor','correct']:
 assert subprocess.run([sys.argv[1],mode],input=buf.getvalue()).returncode==1
