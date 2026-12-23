"""Install the optional local Chinese/English translator. Windows x64."""
import argparse
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import venv
import zipfile

PACKAGES = {
    "en_zh": "433e7c4f034d87fbe2353161e05f18646d7999452f801a4e1f0378522b9850ab",
    "zh_en": "62e7af5a3a48b530e47b7b3e5c78c2de79073ecd815750d2bf3ab35b4a67da2d",
}
CONTENTS = ("README.md", "metadata.json", "sentencepiece.model",
            "model/shared_vocabulary.json", "model/config.json", "model/model.bin")

def install_models(folder, assets):
    for direction, checksum in PACKAGES.items():
        name = "translate-" + direction + "-1_9"
        filename = name + ".argosmodel"
        with tempfile.TemporaryDirectory(dir=folder) as tmp:
            if assets:
                archive = assets / filename
                if not archive.exists():
                    archive = assets / (direction + ".argosmodel")
            else:
                archive = Path(tmp) / filename
                subprocess.run(["curl.exe", "--fail", "--location", "--retry", "3",
                                "--proto", "=https", "--proto-redir", "=https",
                                "https://argos-net.com/v1/" + filename, "-o", archive], check=True)
            if hashlib.sha256(archive.read_bytes()).hexdigest() != checksum:
                raise ValueError("Unexpected Argos package hash for " + direction)
            with zipfile.ZipFile(archive) as z:
                for part in CONTENTS:
                    target = folder / direction / part
                    target.parent.mkdir(exist_ok=True, parents=True)
                    with z.open(name + "/" + part) as src, (Path(tmp) / "part").open("wb") as dst:
                        shutil.copyfileobj(src, dst)
                    os.replace(Path(tmp) / "part", target)
        print("Verified and installed", name, flush=True)

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--assets", type=Path, help="Folder of previously downloaded .argosmodel files")
    parser.add_argument("--models-only", action="store_true", help="Skip Python environment setup")
    args = parser.parse_args()
    folder = Path(os.environ.get("FLOATLINGO_HOME", Path(os.environ["APPDATA"]) / "FloatLingo")) / "offline"
    folder.mkdir(exist_ok=True, parents=True)
    if not args.models_only:
        runtime = folder / "runtime"
        venv.create(runtime, with_pip=True)
        python = runtime / "Scripts/python.exe"
        subprocess.run([python, "-I", "-m", "pip", "install", "--only-binary=:all:",
                        "ctranslate2>=4.5,<5", "sentencepiece>=0.2,<0.3", "numpy", "setuptools", "pyyaml"], check=True)
        subprocess.run([python, "-I", "-c", "import ctranslate2, sentencepiece"], check=True)
    install_models(folder, args.assets)
    print("Choose the offline engine in FloatLingo settings. The models are separate downloads, see each README for credits.")

if __name__ == "__main__":
    main()
