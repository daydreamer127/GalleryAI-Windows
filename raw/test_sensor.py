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
for mode in ["camera","auto","anycam","anycam-adaptive"]:
 b=subprocess.check_output([sys.argv[1],mode],input=buf.getvalue())
 if mode not in ("anycam","anycam-adaptive"):
  assert b[:4]==b'RAW1' and len(b)==24+128*128*6
 else:
  magic,w,h,r,g,blue,bias,room,ev,black,white=struct.unpack('<4sII8f',b[:44])
  assert (magic,w,h,r,g,blue)==(b'RAW2',128,128,2.,1.,1.5)
  assert abs(bias-1.99)<1e-5 and room==3 and black==64 and white==16383
  assert len(b)==44+w*h*6 and any(b[44:])
  if mode=="anycam": baseline=b
  else: assert b==baseline
 print(mode,'OK')
for mode in ['sensor','correct']:
 assert subprocess.run([sys.argv[1],mode],input=buf.getvalue()).returncode==1

# Inspect normalized RGB, not only RAW2 metadata. Compare the same ramp with
# unit, flat and spatially varying gains. Keep the ROI below saturation.
def decode(values):
    payload = buf.getvalue().replace(grid, grid[:-16]+struct.pack(">4f", *values))
    result = subprocess.check_output([sys.argv[1], "anycam"], input=payload)
    headroom = struct.unpack_from("<f", result, 28)[0]
    return np.frombuffer(result, "<u2", offset=44).reshape(128,128,3)*headroom/65535

plain = decode([1]*4)
flat = decode([1.5]*4)
linear = decode([1,2,1,2])
roi = np.s_[12:48,12:116,:]
x = np.arange(128)[None,:,None]
expected = plain * (1+(x+.5)/128)
np.testing.assert_allclose(flat[roi],1.5*plain[roi],atol=.0003)
np.testing.assert_allclose(linear[roi],expected[roi],atol=.002)
np.testing.assert_allclose(plain[40,50],(40*128+50-64)/(16383-64),atol=.001)
for invalid in (float("nan"),float("inf"),-1.,0.,33.):
    damaged = buf.getvalue().replace(grid,grid[:-4]+struct.pack(">f",invalid))
    p = subprocess.run([sys.argv[1],"anycam"],input=damaged,capture_output=True)
    assert p.returncode==8 and not p.stdout, (invalid,p.returncode)
print("DNG black/white, camera RGB, spatial gain and corrupt opcode checks OK")
# EXIF sub-IFD (PhotographicSensitivity = ISO 3200).
data = bytearray(buf.getvalue())
# Reuse the model label tag slot, preserving all existing strip offsets.
slot = data.index(struct.pack("<HHI",272,2,5))
data[slot:slot+12] = struct.pack("<HHII",34665,4,1,len(data))
data += struct.pack("<HHHIHI",1,34855,3,1,3200,0)+bytes(2)
ramp = np.arange(128*128,dtype="<u2").tobytes()
noise = np.random.default_rng(42).integers(3600,4200,128*128,dtype="<u2")
data = data.replace(ramp,noise.tobytes())
iso_results=[]
for mode in ["anycam","anycam-adaptive"]:
 b=subprocess.check_output([sys.argv[1],mode],input=data)
 a=np.frombuffer(b,'<u2',offset=44).reshape(128,128,3).astype(float)[16:-16,16:-16,:]
 iso_results.append((a.mean(),(a[:,:,0]-a[:,:,1]).std()))
filtered, downstream = iso_results
assert abs(filtered[0] / downstream[0] - 1) < .01
assert filtered[1] < downstream[1]*.95
print("ISO 3200 color noise",filtered,downstream)
