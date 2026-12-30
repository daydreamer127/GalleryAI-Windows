"""ONNX worker for labels, NIMA, segmentation, GAIC and pose. Classifier.kt pipe format."""
import base64
import sys
import numpy as np
import onnxruntime as ort


def spatial(session, stream, mode, mean, std):
    import struct
    w, h = struct.unpack(">II", stream.read(8))
    if not (1 <= w <= 512 and 1 <= h <= 512):
        raise ValueError("Invalid spatial image size")
    rgb = np.frombuffer(stream.read(w*h*3), np.uint8).reshape(h,w,3)
    unit = rgb.astype(np.float32) / (256 if mode == "gaic" else 255)
    first = session.get_outputs()[0].name
    if mode == "gaic":
        n, = struct.unpack(">I", stream.read(4))
        if not 1 <= n <= 512:
            raise ValueError("Invalid box count")
        boxes = np.frombuffer(stream.read(n*16), ">f4").astype(np.float32).reshape(n,4)
        if not np.isfinite(boxes).all():
            raise ValueError("Invalid GAIC coordinates")
        image = np.ascontiguousarray(((unit-mean)/std).transpose(2,0,1)[None])
        scores = session.run([first], {"image": image, "boxes": boxes})[0].reshape(n)
        if not np.isfinite(scores).all():
            raise ValueError("Invalid GAIC scores")
        for value in scores:
            print(float(value))
        return
    image = np.ascontiguousarray(unit.transpose(2,0,1)[None])
    out = session.run([first], {session.get_inputs()[0].name: image})[0]
    if out.shape[:2] != (1,56) or out.ndim != 3 or not 1 <= out.shape[2] <= 50000:
        raise ValueError("Invalid pose output")
    a = out[0]
    valid = np.flatnonzero((a[4] >= .35) & (a[4] <= 1))
    valid = valid[np.argsort(-a[4,valid],kind="stable")]
    # Discard overlapping candidates in vectorized passes, at most eight people.
    for _ in range(8):
        if not valid.size:
            break
        i, valid = valid[0], valid[1:]
        for k,(x,y,confidence) in enumerate(a[5:,i].reshape(17,3)):
            if confidence >= np.float32(.55) and np.isfinite([x,y]).all():
                print(k,float(x),float(y))
        overlap = np.abs(a[:2,valid]-a[:2,i,None]) < a[2:4,valid]*np.float32(.4)
        valid = valid[~overlap.all(axis=0)]
    print("done")


def classify(model, stream, mode="labels"):
    options = ort.SessionOptions()
    options.intra_op_num_threads = 2
    session = ort.InferenceSession(model, options, providers=["CPUExecutionProvider"])
    key = session.get_inputs()[0].name
    mean = np.array([.485, .456, .406], dtype=np.float32)
    std = np.array([.229, .224, .225], dtype=np.float32)
    if mode in ("gaic", "pose"):
        return spatial(session, stream, mode, mean, std)
    side = 320 if mode == "subject" else 224
    first = session.get_outputs()[0].name
    while data := stream.read(side * side * 3):
        rgb = np.frombuffer(data, np.uint8).reshape(side, side, 3)
        unit = rgb.astype(np.float32) / 255
        if mode == "nima":
            scores = session.run([first], {key: (unit * 2 - 1)[None]})[0].reshape(10).astype(float)
            if not ((scores >= 0).all() and (scores <= 1).all() and .95 <= scores.sum() <= 1.05):
                raise ValueError("Invalid NIMA distribution")
            print(float(scores @ np.arange(1, 11)), flush=True)
            continue
        image = (unit - mean) / std
        tensor = np.ascontiguousarray(image.transpose(2, 0, 1)[None])
        result = session.run([first], {key: tensor})[0]
        if mode == "subject":
            if not np.isfinite(result).all():
                raise ValueError("Invalid subject mask")
            mask = result.reshape(side, side) > .5
            if .005 < mask.mean() < .95:
                y, x = np.nonzero(mask)
                cells = mask.reshape(80, 4, 80, 4).sum((1, 3), dtype=np.uint8)
                print(x.mean()/side, y.mean()/side, base64.b64encode(cells).decode(), flush=True)
            else:
                print("none", flush=True)
            continue
        scores = result.reshape(1000)
        if not np.isfinite(scores).all():
            raise ValueError("Invalid MobileNet output")
        print(*np.argsort(-scores, kind="stable")[:5], flush=True)


if __name__ == "__main__":
    if sys.argv[2:] == ["--verify"]:
        import io
        classify(sys.argv[1], io.BytesIO(bytes(224*224*3)))
    else:
        classify(sys.argv[1], sys.stdin.buffer, *sys.argv[2:])
