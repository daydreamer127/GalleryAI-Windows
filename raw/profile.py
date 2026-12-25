"""Generate a D65 Display P3 ICC with the sRGB transfer function using LittleCMS."""
import ctypes as c
from pathlib import Path
lib=c.CDLL('liblcms2.so.2')
P=c.c_void_p
def api(name,restype,*args):
 f=getattr(lib,'cms'+name);f.restype=restype;f.argtypes=args;return f
D=c.c_double
w=(D*3)(.3127,.329,1.)
prim=(D*9)(.68,.32,1,.265,.69,1,.15,.06,1)
curve=api('BuildParametricToneCurve',P,P,c.c_int,P)(None,4,(D*5)(2.4,1/1.055,.055/1.055,1/12.92,.04045))
pr=api('CreateRGBProfile',P,P,P,P)(w,prim,(P*3)(curve,curve,curve))
name=api('MLUalloc',P,P,c.c_uint)(None,1)
assert api('MLUsetASCII',c.c_int,P,P,P,P)(name,b'en',b'US',b'Display P3')
assert api('WriteTag',c.c_int,P,c.c_uint,P)(pr,0x64657363,name)
assert api('SaveProfileToFile',c.c_int,P,P)(pr,b'public/p3.icc')
srgb=api('Create_sRGBProfile',P)()
assert api('SaveProfileToFile',c.c_int,P,P)(srgb,b'public/srgb.icc')
