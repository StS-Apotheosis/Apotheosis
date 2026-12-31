"""Check the Android JAR against this checkout's model manifest."""
import argparse
import hashlib
import json
from pathlib import Path
from zipfile import ZIP_STORED, ZipFile

ROOT = Path(__file__).resolve().parents[1]


def model_files():
    table = json.loads((ROOT / "python/sts_bridge/networks.json").read_bytes())
    models = dict.fromkeys(
        table["networks"][entry][key]
        for entry in table["default"].values()
        for key in ("model", "w", "v")
        if key in table["networks"][entry]
    )
    return [f"{model}/{name}" for model in models for name in ("agent.json", "agent.npz")]


def compact_array(array):
    """Round large matrices only. Keep indices, biases and small tables exact."""
    import numpy as np

    if array.dtype != np.float32 or array.ndim < 2 or array.size < 4096:
        return array
    if np.max(np.abs(array)) > np.finfo(np.float16).max:
        return array
    return array.astype(np.float16)


def verify_compact_model(runtime, name, expected):
    import numpy as np

    source = ROOT / name
    with source.open("rb") as stream:
        if hashlib.file_digest(stream, "sha256").hexdigest() != expected:
            raise ValueError(f"Unexpected original model: {name}")
    with np.load(source) as original, runtime.open(name) as stream, np.load(stream) as stored:
        if original.files != stored.files:
            raise ValueError(f"Unexpected array list: {name}")
        for key in original.files:
            target = compact_array(original[key])
            actual = stored[key]
            if target.dtype != actual.dtype or not np.array_equal(target, actual):
                raise ValueError(f"Unexpected compact weights: {name}/{key}")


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
        metadata = json.loads(jar.read("ModTheSpire.json"))
        compact = metadata["name"] == expected["name"] + " (FP16)"
        if compact:
            expected["name"] += " (FP16)"
        if metadata != expected:
            raise ValueError("Unexpected ModTheSpire metadata")
        if digest(jar, "apo-runtime.zip") != jar.read("apo-runtime.sha256").decode("ascii"):
            raise ValueError("Runtime checksum mismatch")
        with jar.open("apo-runtime.zip") as payload, ZipFile(payload) as runtime:
            check_archive(runtime)
            for name in ("worker.dex", "start.py", "stdlib.zip",
                         "site/sts_bridge/agent.py", "site/sts_bridge/translate.py",
                         "site/sts_bridge/networks.json", "site/numpy/__init__.pyc",
                         "site/mobile_search.py", "site/mobile_advisor.py", "site/search_cpu.py",
                         "site/sts_train/search.py"):
                runtime.getinfo(name)
            with runtime.open("stdlib.zip") as library, ZipFile(library) as stdlib:
                check_archive(stdlib)
                for name in ("encodings/__init__.pyc", "encodings/aliases.pyc", "encodings/utf_8.pyc"):
                    if stdlib.getinfo(name).compress_type != ZIP_STORED:
                        raise ValueError(f"Compress {name} only in the outer runtime archive")
            if runtime.read("site/sts_bridge/networks.json") != (ROOT / "python/sts_bridge/networks.json").read_bytes():
                raise ValueError("Network table mismatch")
            for name in ("lib/libapo.so", "lib/libpython3.14.so", "site/sts_env/_native.so"):
                with runtime.open(name) as binary:
                    header = binary.read(20)
                if header[:5] != b"\x7fELF\x02" or int.from_bytes(header[18:20], "little") != 183:
                    raise ValueError(f"Expected ARM64 ELF: {name}")
            files = model_files()
            for name in files:
                if compact and name.endswith(".npz"):
                    verify_compact_model(runtime, name, release["files"][name])
                elif digest(runtime, name) != release["files"][name]:
                    raise ValueError(f"Model checksum mismatch: {name}")
            print(f"Verified ARM64 runtime, worker, bridge and {len(files) // 2} models.")
    with path.open("rb") as stream:
        print("SHA-256", hashlib.file_digest(stream, "sha256").hexdigest())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("jar", type=Path)
    verify(parser.parse_args().jar)
