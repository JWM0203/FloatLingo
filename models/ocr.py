"""Optional offline worker. Only length-prefixed screenshots arrive over stdin."""
import os
import sys
import struct
import json
import contextlib
from pathlib import Path

def main():
    out = sys.stdout
    os.environ["PADDLE_PDX_DISABLE_MODEL_SOURCE_CHECK"] = "True"
    bins = sorted((Path(sys.prefix) / "Lib/site-packages/nvidia").glob("*/bin"))
    os.environ["PATH"] = os.pathsep.join([*map(str, bins), os.environ.get("PATH", "")])
    dll_handles = [os.add_dll_directory(str(entry)) for entry in bins]
    with contextlib.redirect_stdout(sys.stderr):
        import cv2
        import numpy as np
        import paddle
        from paddleocr import PaddleOCR
        if not paddle.device.is_compiled_with_cuda() or not paddle.device.cuda.device_count():
            raise RuntimeError("GPU unavailable")
        paddle.set_device("gpu:0")
        opts = {}
        for task, suffix in (("text_detection", "det"), ("text_recognition", "rec")):
            name = "PP-OCRv5_mobile_" + suffix
            folder = Path.home() / ".paddlex" / "official_models" / name
            if not (folder / "inference.pdiparams").is_file():
                raise RuntimeError("Missing offline model")
            opts[task + "_model_dir"] = str(folder)
            opts[task + "_model_name"] = name
        model = PaddleOCR(device="gpu:0", use_doc_orientation_classify=False, use_doc_unwarping=False,
                          use_textline_orientation=False, enable_mkldnn=False, **opts)
        stream = sys.stdin.buffer
        while True:
            length = stream.read(4)
            if not length:
                return
            count = struct.unpack("<I", length)[0]
            if not 0 < count <= 80_000_000:
                return
            data = stream.read(count)
            if len(data) != count:
                return
            img = cv2.imdecode(np.frombuffer(data, dtype=np.uint8), cv2.IMREAD_COLOR)
            lines = [line for r in model.predict(img) for line in r["rec_texts"] if line.strip()]
            print("FL1 " + json.dumps("\n".join(lines), ensure_ascii=True), file=out, flush=True)
if __name__ == "__main__":
    main()
