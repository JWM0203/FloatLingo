"""Local inference for Argos 1.9 Chinese / English CTranslate2 packages."""
import json
import re
import sys
from pathlib import Path
import ctranslate2
import sentencepiece as sp

home = Path(sys.executable).resolve().parents[2]
models = {}

def translate(text, direction):
    if direction not in ("en_zh", "zh_en"):
        raise ValueError("Unsupported language")
    if direction not in models:
        folder = home / direction
        tokenizer = sp.SentencePieceProcessor(model_file=str(folder / "sentencepiece.model"))
        engine = ctranslate2.Translator(str(folder / "model"), device="cpu",
                                        compute_type="int8", inter_threads=1, intra_threads=4)
        models[direction] = engine, tokenizer
    engine, tokenizer = models[direction]
    output = []
    for row in text.splitlines():
        if not row.strip():
            output.append("")
            continue
        sentences = re.split(r"(?<=[。！？])|(?<=[.!?])\s+", row)
        pieces = []
        for s in sentences:
            if not s.strip():
                continue
            ids = tokenizer.encode(s.strip(), out_type=str)
            pieces.extend(ids[i:i+260] for i in range(0, len(ids), 260))
        results = engine.translate_batch(pieces, beam_size=3, max_decoding_length=512)
        decoded = ["".join(r.hypotheses[0]).replace("▁", " ").strip() for r in results]
        output.append(("" if direction == "en_zh" else " ").join(decoded))
    return "\n".join(output)

for raw in sys.stdin.buffer:
    try:
        data = json.loads(raw)
        result = translate(data["text"], data["direction"])
    except Exception:
        result = ""
    print(json.dumps(result, ensure_ascii=True), flush=True)
