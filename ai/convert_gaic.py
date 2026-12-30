"""Export HuiZeng GAIC journal MobileNetV2 (multi-scale) to standard ONNX.
Upstream 344e86fb54b4b083d83c405aa63d7fbeeed4fcdc. See licenses/GAIC-MIT.txt.
Usage: python ai/convert_gaic.py destination.onnx [original-journal.zip]
"""
import hashlib
import sys
import urllib.request
from io import BytesIO
from pathlib import Path
from zipfile import ZipFile
import numpy as np
import onnx
from onnx import TensorProto as T, helper as H, numpy_helper
from gaic_weights import load

URL = 'https://drive.usercontent.google.com/download?id=1KWYQdL6R5hmOC9toTymbMORZDThpiEW4&export=download&confirm=t'
ZIP_HASH = 'b327c170b9738680b164783a0757fac7bd1f3f7eba76fcd71da09b7e605feef0'


class Graph:
    def __init__(self):
        self.nodes = []
        self.constants = []

    def __call__(self, op, *args, **attrs):
        inputs = []
        for value in args:
            if isinstance(value, str):
                inputs.append(value)
            else:
                name = 'c'+str(len(self.constants))
                data = np.asarray(value)
                dtype = np.int64 if data.dtype.kind in 'iu' else np.float32
                self.constants.append(numpy_helper.from_array(data.astype(dtype), name))
                inputs.append(name)
        out = 'v'+str(len(self.nodes))
        self.nodes.append(H.make_node(op, inputs, [out], **attrs))
        return out


def align(g, feature, boxes):
    # Reproduce upstream CUDA endpoints, including last-cell extrapolation.
    # ONNX RoiAlign alone has a different sampling convention.
    shape = g('Shape', feature)
    h, w = [g('Gather', shape, i) for i in (2, 3)]
    flat = g('Reshape', g('Transpose', feature, perm=[0,2,3,1]), [-1,8])
    axis = np.arange(10, dtype='f')
    def coords(i, size, steps):
        start, end = [g('Div', g('Gather', boxes, j, axis=1), 16.) for j in (i, i+2)]
        start, end = [g('Reshape', x, [-1,1,1]) for x in (start,end)]
        size_f = g('Cast',size,to=T.FLOAT)
        inside = g('Add', start, g('Mul', steps, g('Div',g('Add',g('Sub',end,start),1.),9.)))
        outside = g('Mul', steps, g('Div',g('Sub',size_f,1.001),9.))
        visible = g('Or',g('Less',outside,start),g('Greater',outside,end))
        return inside, outside, visible, g('Less',inside,size_f)
    x, ox, vx, okx = coords(0,w,axis[None,None,:])
    y, oy, vy, oky = coords(1,h,axis[None,:,None])
    def interpolate(x,y,mask):
        def cell(v,size):
            low = g('Clip',g('Cast',v,to=T.INT64),0,g('Sub',size,2))
            return low, g('Unsqueeze',g('Sub',v,g('Cast',low,to=T.FLOAT)),[3])
        col, dx = cell(x,w)
        row, dy = cell(y,h)
        idx = g('Add',col,g('Mul',row,w))
        def line(i):
            a = g('Gather',flat,i)
            b = g('Gather',flat,g('Add',i,1))
            return g('Add',a,g('Mul',g('Sub',b,a),dx))
        a,b = line(idx),line(g('Add',idx,w))
        values = g('Add',a,g('Mul',g('Sub',b,a),dy))
        return g('Where',g('Unsqueeze',mask,[3]),values,0.)
    roi = interpolate(x,y,g('And',okx,oky))
    rod = interpolate(ox,oy,g('Or',vx,vy))
    both = g('Transpose',g('Concat',roi,rod,axis=3),perm=[0,3,1,2])
    return g('AveragePool',both,kernel_shape=[2,2],strides=[1,1])


def export(weights):
    g = Graph()
    x = 'image'
    stages = []
    for i in range(18):
        level = 3 if i<7 else 4 if i<14 else 5
        prefix = f'Feat_ext.feature{level}.0.{i}.' + ('conv.' if i else '')
        skip = x
        last = 0 if i==0 else 3 if i==1 else 6
        for j in range(0,last+1,3):
            kernel = weights[prefix+str(j)+'.weight']
            depthwise = kernel.shape[1]==1
            pad = kernel.shape[2]//2
            stride = 2 if pad and i in (0,2,4,7,14) else 1
            x = g('Conv',x,kernel,group=kernel.shape[0] if depthwise else 1,
                  pads=[pad]*4,strides=[stride]*2)
            bn = prefix+str(j+1)+'.'
            x = g('BatchNormalization',x,*(weights[bn+k] for k in ('weight','bias','running_mean','running_var')))
            if not i or j<last:
                x = g('Clip',x,0.,6.)
        if i not in (0,1,2,4,7,11,14,17):
            x = g('Add',x,skip)
        if i in (6,13,17):
            stages.append(x)
    def resize(x, scale):
        return g('Resize',x,'',[1.,1.,scale,scale],mode='linear',coordinate_transformation_mode='align_corners')
    x = g('Concat',resize(stages[0],.5),stages[1],g('Mul',resize(stages[2],2.),.5),axis=1)
    def conv(x,key):
        return g('Conv',x,weights[key+'.weight'],weights[key+'.bias'])
    x = align(g,conv(x,'DimRed'),'boxes')
    for key in ('FC_layers.0.0','FC_layers.1.0'):
        x = g('Relu',conv(x,key))
    x = g('Reshape',conv(x,'FC_layers.2'),[-1])
    def tensor(name,shape):
        return H.make_tensor_value_info(name,T.FLOAT,shape)
    graph = H.make_graph(g.nodes,'GAIC-MobileNetV2',
        [tensor('image',[1,3,'height','width']),tensor('boxes',['count',4])],
        [tensor(x,['count'])],g.constants)
    model = H.make_model(graph,opset_imports=[H.make_opsetid('',17)],ir_version=9)
    onnx.checker.check_model(model,full_check=True)
    return model


if __name__ == '__main__':
    blob = Path(sys.argv[2]).read_bytes() if len(sys.argv)>2 else urllib.request.urlopen(URL,timeout=120).read()
    if hashlib.sha256(blob).hexdigest()!=ZIP_HASH:
        raise ValueError('GAIC journal archive checksum mismatch')
    with ZipFile(BytesIO(blob)) as archive:
        weights = load(archive.read(next(n for n in archive.namelist() if n.startswith('mobilenet_'))))
    onnx.save(export(weights),sys.argv[1])
