"""Check the Android JAR against this checkout's model manifest."""
import argparse
import hashlib
import json
from pathlib import Path
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]
MODELS = ("pi3c10", "w_p3c10", "v_c10")


def digest(archive, path):
    with archive.open(path) as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def check_archive(archive):
    names = archive.namelist()
    if len(names) != len(set(names)) or archive.testzip() is not None:
        raise ValueError("Duplicate or corrupt ZIP entries")
    for name in names:
        if name.startswith(("/", "com/megacrit/")) or ".." in name.split("/") or name.endswith(
                (".jar", ".apk", ".p12", ".jks", ".autosave")):
            raise ValueError(f"Unexpected file in package: {name}")


def verify(path):
    release = json.loads((ROOT / "RELEASE.json").read_bytes())
    with ZipFile(path) as jar:
        check_archive(jar)
        for name in ("communicationmod/CommunicationMod.class", "selfsts/bridge/MobileAdvisor.class",
                     "LICENSE-Apotheosis.txt", "NOTICE-Apotheosis.md", "LICENSE-CommunicationMod.txt"):
            jar.getinfo(name)
        expected = json.loads((ROOT / "android/src/ModTheSpire.json").read_bytes())
        if json.loads(jar.read("ModTheSpire.json")) != expected:
            raise ValueError("Unexpected ModTheSpire metadata")
        if digest(jar, "apo-runtime.zip") != jar.read("apo-runtime.sha256").decode("ascii"):
            raise ValueError("Runtime checksum mismatch")
        with jar.open("apo-runtime.zip") as payload, ZipFile(payload) as runtime:
            check_archive(runtime)
            for name in ("worker.dex", "start.py", "stdlib/encodings/__init__.pyc",
                         "site/sts_bridge/agent.py", "site/sts_bridge/translate.py",
                         "site/sts_train/search.py", "site/recipe_full.json", "site/mobile_search.py",
                         "site/mobile_advisor.py", "site/search_cpu.py", "site/numpy/__init__.pyc"):
                runtime.getinfo(name)
            for name in ("lib/libapo.so", "lib/libpython3.14.so", "site/sts_env/_native.so"):
                with runtime.open(name) as binary:
                    header = binary.read(20)
                if header[:5] != b"\x7fELF\x02" or int.from_bytes(header[18:20], "little") != 183:
                    raise ValueError(f"Expected ARM64 ELF: {name}")
            for model in MODELS:
                for filename in ("agent.json", "agent.npz"):
                    name = model + "/" + filename
                    if digest(runtime, name) != release["files"]["models/" + name]:
                        raise ValueError(f"Model checksum mismatch: {name}")
            print("Verified ARM64 runtime, worker, bridge and three models.")
    with path.open("rb") as stream:
        print("SHA-256", hashlib.file_digest(stream, "sha256").hexdigest())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("jar", type=Path)
    verify(parser.parse_args().jar)
