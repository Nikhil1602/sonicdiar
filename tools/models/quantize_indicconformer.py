"""Make the compact copy of IndicConformer's encoder: the same network with 8-bit weights.

The published encoder holds 2.4 GB of 32-bit weights: 2.1 GB in the matrix products of its
24 layers and 0.3 GB in their 1x1 convolutions. This writes `encoder.int8.onnx` beside it,
in which those weights are 8-bit integers (ONNX Runtime's dynamic quantization: the weights
are rounded once, here, and the values that flow through the network are rounded as it
runs). The other convolutions are small and keep their 32-bit weights. Nothing else of the
model changes: the CTC decoder, the vocabulary and the language masks serve both copies.

The engine loads the copy with `transcription.indic_compact` (SDK) or `--indic-compact`
(sdctl). What it saves and what it costs in accuracy is in docs/compact-model.md.

Needs the published model (`sdctl models fetch --group indic`), about 5 GB of free memory
for a minute or two, and:

    pip install onnx onnxruntime

Usage: python tools/models/quantize_indicconformer.py [--assets DIR] [--weights uint8|int8]
       (default: models/indicconformer/assets, uint8)

--weights uint8 (the default): every 8-bit weight is unsigned. ONNX Runtime's integer
    products of unsigned weights give the same result on every processor.
--weights int8: the weights of the matrix products are signed, which ONNX Runtime
    multiplies faster. On an x86-64 processor without the VNNI instructions (AVX-VNNI or
    AVX512-VNNI; many processors from before 2021 lack them) its product of signed weights
    can clip a sum. Its documentation calls that generally not a big issue; it was not
    measured for this model
    (https://onnxruntime.ai/docs/performance/model-optimizations/quantization.html).
    The convolutions stay unsigned: ONNX Runtime is slow with signed ones.
"""
import argparse
import hashlib
import os
import sys
import time


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--assets", default="models/indicconformer/assets")
    ap.add_argument("--weights", choices=["uint8", "int8"], default="uint8")
    ap.add_argument("--out", help="default: <assets>/encoder.int8.onnx")
    args = ap.parse_args()

    source = os.path.join(args.assets, "encoder.onnx")
    if not os.path.isfile(source):
        sys.exit(f"{source} not found; fetch the model first (sdctl models fetch --group indic)")
    try:
        import onnx
        import onnxruntime
        from onnxruntime.quantization import QuantType, quantize_dynamic
    except ImportError as e:
        sys.exit(f"{e}; run: pip install onnx onnxruntime")

    # The graph alone (the weights are in files beside it): which nodes hold the weights.
    graph = onnx.load(source, load_external_data=False).graph
    products = [n.name for n in graph.node if n.op_type == "MatMul"]
    pointwise = [n.name for n in graph.node
                 if n.op_type == "Conv" and any("pointwise_conv" in i for i in n.input)]
    if len(pointwise) != 48 or not all(products + pointwise):
        sys.exit(f"{source} is not the encoder this script knows: {len(pointwise)} pointwise "
                 f"convolutions (48 expected), or nodes without a name")
    del graph

    out = args.out or os.path.join(args.assets, "encoder.int8.onnx")
    started = time.time()

    def quantize(src, dst, ops, nodes, weight_type):
        # One file with the weights inside it: it is under protobuf's 2 GB limit.
        quantize_dynamic(src, dst, op_types_to_quantize=ops, nodes_to_quantize=nodes,
                         weight_type=weight_type, use_external_data_format=False)

    if args.weights == "uint8":
        quantize(source, out, ["MatMul", "Conv"], products + pointwise, QuantType.QUInt8)
    else:
        step = out + ".tmp"
        quantize(source, step, ["MatMul"], products, QuantType.QInt8)
        quantize(step, out, ["Conv"], pointwise, QuantType.QUInt8)
        os.remove(step)
    print(f"{out}: {os.path.getsize(out) / 1e6:.0f} MB, {args.weights} weights, "
          f"{time.time() - started:.0f} s")
    print(f"sha256 {sha256(out)}")
    print(f"made with onnx {onnx.__version__}, onnxruntime {onnxruntime.__version__}")


if __name__ == "__main__":
    main()
