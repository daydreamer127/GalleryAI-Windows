"""Verify pose compatibility and GAIC RGB division by 256."""
import struct
import subprocess
import os
import sys
import tempfile
from pathlib import Path

probe = ([os.environ["GA_MODEL_PROBE"]] if "GA_MODEL_PROBE" in os.environ
         else [sys.executable, Path(__file__).with_name("labels.py")])
import numpy as np
from onnx import helper as h, numpy_helper, save, TensorProto


def tensor(name, shape):
    return h.make_tensor_value_info(name, TensorProto.FLOAT, shape)


def compare(mode, inputs, nodes, shape, extra=b""):
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp)/"fixture.onnx"
        graph = h.make_graph(nodes, mode, [tensor("image",[1,3,2,3]), *inputs],
                             [tensor("result",shape)])
        save(h.make_model(graph,ir_version=9,opset_imports=[h.make_opsetid("",12)]),path)
        packet = struct.pack(">II",3,2)+bytes(range(18))+extra
        def run(cmd):
            return subprocess.check_output(cmd+[path,mode],input=packet,timeout=30).decode().split()
        new = run(probe)
        old = {'pose': '0 4.0 0.0 0 0.0 0.0 0 5.0 0.0 0 6.0 0.0 0 7.0 0.0 0 8.0 0.0 0 9.0 0.0 0 10.0 0.0 done', 'gaic': '4.16101003 20.16101003'}[mode].split()
        if mode=="pose":
            assert new.pop()==old.pop()=="done"
            assert len(new)==24
        np.testing.assert_allclose(np.array(new,float),np.array(old,float),rtol=1e-6)
        print(mode,"matches reference",len(old),"values")


pose = np.zeros((1,56,12),np.float32)
pose[0,0] = [0,1,*range(10,110,10)]
pose[0,2:4] = 10
pose[0,4] = [.9,.8,.35,.34,1,.7,.7,.65,.6,.55,.5,.45]
pose[0,5] = np.arange(12)
pose[0,7] = .55
pose[0,10] = .54
compare("pose",[],[h.make_node("Constant",[],["result"],value=numpy_helper.from_array(pose))],pose.shape)
compare("gaic",[tensor("boxes",[2,4])],[
    h.make_node("ReduceMean",["image"],["color"],keepdims=0),
    h.make_node("ReduceSum",["boxes"],["areas"],axes=[1],keepdims=0),
    h.make_node("Add",["areas","color"],["result"])],[2],struct.pack(">I8f",2,*range(8)))
