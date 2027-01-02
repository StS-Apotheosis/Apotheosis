"""Build the offline ARM64 mod from the current checkout. Run with CPython 3.14."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import py_compile
import shutil
import subprocess
import sys
import tarfile
import tempfile
import urllib.request
from zipfile import ZIP_DEFLATED, ZIP_STORED, ZipFile

from verify import model_files, verify

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
SRC = HERE / "src"
BUILD = HERE / "build"
TARGET = "aarch64-linux-android"
PYTHON = "python-3.14.0-aarch64-linux-android.tar.gz"
NUMPY = "numpy-2.6.0rc1-cp314-cp314-android_24_arm64_v8a.whl"
CHECKSUMS = {
    PYTHON: "f09bd8ae86f408580881ae224e848805c267bb65b3111dc77b41bda79456da6c",
    NUMPY: "99dbf744bb76b49722dd50f2b8b7137e5f683a37a4653c3e6771ae4a8e93a104",
    "CommunicationMod.jar": "12b99249eccfd5245ddb0b6b7575e1a1dfba0ce0ed6fad5bd5bbd4a303897ef5",
}


def check_file(path, filename):
    with path.open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    if digest != CHECKSUMS[filename]:
        raise ValueError(f"Unexpected SHA-256 for {filename}: {digest}")


def archive(cache, filename, temp):
    path = cache / filename
    if not path.is_file():
        if filename == PYTHON:
            url = f"https://www.python.org/ftp/python/3.14.0/{filename}"
        else:
            with urllib.request.urlopen("https://pypi.org/pypi/numpy/2.6.0rc1/json", timeout=60) as index:
                files = json.load(index)["urls"]
            url = next(row["url"] for row in files if row["filename"] == filename)
        print("Downloading", filename, flush=True)
        part = temp / filename
        with urllib.request.urlopen(url, timeout=120) as src, part.open("wb") as dst:
            shutil.copyfileobj(src, dst)
        check_file(part, filename)
        cache.mkdir(parents=True, exist_ok=True)
        shutil.move(part, path)
    check_file(path, filename)
    return path


def sdk_file(sdk, *names):
    for name in names:
        path = sdk / name
        if path.is_file():
            return path
    raise FileNotFoundError(f"Expected {names[0]} under {sdk}")


def native(prefix, clang, lib):
    """Cross-compile the engine used by the selected release."""
    target = TARGET.replace("-", "_")
    cargo = Path(os.environ.get("CARGO_TARGET_DIR", BUILD / "cargo")).resolve()
    env = dict(os.environ)
    # Cargo splits plain RUSTFLAGS on whitespace. Preserve spaces in Windows paths.
    flags = [
        f"-Clink-arg=--target={TARGET}26",
        "-Clink-arg=-Wl,-z,max-page-size=16384",
        f"--remap-path-prefix={Path.home()}=/build/home",
        f"--remap-path-prefix={ROOT}=/build/Apotheosis",
    ]
    if "CARGO_HOME" in env:
        flags.append(f"--remap-path-prefix={Path(env['CARGO_HOME']).resolve()}=/build/cargo")
    env.update({
        "PATH": str(clang.parent) + os.pathsep + env["PATH"],
        "CARGO_TARGET_DIR": str(cargo),
        "CARGO_PROFILE_RELEASE_LTO": "false",
        "CARGO_PROFILE_RELEASE_CODEGEN_UNITS": "16",
        "CARGO_PROFILE_RELEASE_OPT_LEVEL": "1",
        "CARGO_PROFILE_RELEASE_STRIP": "debuginfo",
        f"CARGO_TARGET_{target.upper()}_LINKER": str(clang),
        "CARGO_ENCODED_RUSTFLAGS": "\x1f".join(flags),
        f"CC_{target}": str(clang),
        f"CFLAGS_{target}": f"--target={TARGET}26",
        f"AR_{target}": str(clang.with_name("llvm-ar.exe")),
        "PYO3_CROSS": "1",
        "PYO3_CROSS_LIB_DIR": str(prefix / "lib"),
        "PYO3_CROSS_PYTHON_VERSION": "3.14",
        "PYO3_PYTHON": sys.executable,
        "PYO3_BUILD_EXTENSION_MODULE": "1",
    })
    env.setdefault("CARGO_BUILD_JOBS", "1")
    subprocess.run(["cargo", "build", "--locked", "--release", "--target", TARGET,
                    "-p", "sts-py", "--features", "rng-fix"], env=env, cwd=ROOT, check=True)
    lib.mkdir()
    for name in ("libcrypto_python.so", "libssl_python.so", "libsqlite3_python.so", "libpython3.14.so"):
        shutil.copyfile(prefix / "lib" / name, lib / name)
    subprocess.run([clang, f"--target={TARGET}26", "-shared", "-fPIC", "-O2",
                    "-I", prefix / "include/python3.14", SRC / "local.c", "-L", lib,
                    "-lpython3.14", "-llog", "-ldl", "-Wl,-rpath,$ORIGIN",
                    "-Wl,-z,max-page-size=16384", "-o", lib / "libapo.so"], check=True)
    return cargo / TARGET / "release/lib_native.so"


def overlay(temp):
    """Patch copies of the desktop bridge, leaving the desktop launch paths intact."""
    tree = temp / "tree"
    java = Path("java/bridge-mod/src/selfsts/bridge")
    (tree / java).mkdir(parents=True)
    for name in ("Advisor.java", "DeckPanel.java", "HudOverlay.java"):
        shutil.copyfile(ROOT / java / name, tree / java / name)
    python = tree / "python"
    shutil.copytree(ROOT / "python/sts_bridge", python / "sts_bridge",
                    ignore=shutil.ignore_patterns("__pycache__", "*.pyc"))
    train = python / "sts_train"
    train.mkdir()
    for name in ("__init__", "character", "combat_charges", "combat_exit", "rewards", "search"):
        shutil.copyfile(ROOT / "python/sts_train" / (name + ".py"), train / (name + ".py"))
    (train / "models.py").write_text("from search_cpu import NEG, masked_logits\n", encoding="utf8")
    # Normalize the patch targets even with a Windows autocrlf checkout.
    for source in [*(tree / java).glob("*.java"), *python.rglob("*.py")]:
        source.write_bytes(source.read_bytes().replace(b"\r\n", b"\n"))
    subprocess.run(["git", "apply", "--directory=" + tree.relative_to(ROOT).as_posix(),
                    "android/bridge.patch"], cwd=ROOT, check=True)
    for name in ("mobile_search.py", "mobile_advisor.py", "search_cpu.py"):
        shutil.copyfile(SRC / name, python / name)
    for source in python.rglob("*.py"):
        compile(source.read_bytes(), source.name, "exec")
    return tree / java, python


def java_classes(temp, java, classpath, sdk):
    classes = temp / "classes"
    classes.mkdir()
    sources = sorted(SRC.glob("*.java")) + sorted(java.glob("*.java"))
    subprocess.run(["javac", "--release", "8", "-Xlint:-options", "-encoding", "UTF-8",
                    "-proc:none", "-classpath", os.pathsep.join(map(str, classpath)),
                    "-d", classes, *sources], check=True)
    d8 = sdk_file(sdk, "build-tools/35.0.0/lib/d8.jar", "build-tools/android-15/lib/d8.jar")
    platform = sdk_file(sdk, "platforms/android-30/android.jar", "platforms/android-11/android.jar")
    subprocess.run(["java", "-Xmx128m", "-cp", d8, "com.android.tools.r8.D8",
                    "--min-api", "26", "--lib", platform, "--output", temp,
                    classes / "communicationmod/LocalAI.class",
                    classes / "communicationmod/MobileLink.class"], check=True)
    return classes


def bytecode(source):
    dest = source.with_suffix(".pyc")
    py_compile.compile(str(source), str(dest), dfile=source.name, doraise=True,
                       invalidation_mode=py_compile.PycInvalidationMode.UNCHECKED_HASH)
    return dest


def compact_model(source, dest):
    import numpy as np
    from verify import compact_array

    with np.load(source) as original:
        weights = {key: compact_array(original[key]) for key in original.files}
    np.savez_compressed(dest, **weights)


def runtime(temp, cache, clang, python, compact):
    with tarfile.open(archive(cache, PYTHON, temp)) as package:
        package.extractall(temp / "cpython", filter="data")
    prefix = temp / "cpython/prefix"
    site = temp / "site"
    with ZipFile(archive(cache, NUMPY, temp)) as package:
        package.extractall(site)
    engine = site / "sts_env"
    shutil.copytree(ROOT / "engine/python/sts_env", engine, ignore=shutil.ignore_patterns(
        "*.so", "*.pyd", "*.pyc", "__pycache__"))
    shutil.copyfile(native(prefix, clang, temp / "lib"), engine / "_native.so")
    std = prefix / "lib/python3.14"
    stdlib = temp / "stdlib.zip"
    # CPython loads encodings from this archive before it runs start.py.
    with ZipFile(stdlib, "w", ZIP_STORED) as library:
        for path in sorted(std.rglob("*.py")):
            rel = path.relative_to(std)
            if set(rel.parts) & {"test", "tests", "idlelib", "tkinter", "venv", "ensurepip", "site-packages"}:
                continue
            library.write(bytecode(path), rel.with_suffix(".pyc").as_posix())
    payload = temp / "apo-runtime.zip"
    with ZipFile(payload, "w", ZIP_DEFLATED, compresslevel=9) as out:
        out.write(temp / "classes.dex", "worker.dex")
        out.write(SRC / "start.py", "start.py")
        out.write(std / "LICENSE.txt", "LICENSE-python.txt")
        out.write(stdlib, "stdlib.zip")
        for directory, name in [(temp / "lib", "lib"), (std / "lib-dynload", "dyn"), (python, "site")]:
            for path in sorted(directory.rglob("*")):
                if path.is_file() and (name != "site" or path.suffix in (".py", ".json")):
                    out.write(path, name + "/" + path.relative_to(directory).as_posix())
        for path in sorted(site.rglob("*")):
            if not path.is_file() or "tests" in path.relative_to(site).parts:
                continue
            if path.suffix in {".h", ".a", ".pyi", ".pxd", ".c", ".cpp", ".pyc"}:
                continue
            if path.suffix == ".py":
                path = bytecode(path)
            out.write(path, "site/" + path.relative_to(site).as_posix())
        for name in model_files():
            source = ROOT / name
            if compact and source.suffix == ".npz":
                compact_model(source, temp / "compact.npz")
                source = temp / "compact.npz"
            out.write(source, name, compress_type=ZIP_STORED if source.suffix == ".npz" else ZIP_DEFLATED)
    return payload


def package(temp, classes, payload, bridge, comm, compact):
    metadata = json.loads((SRC / "ModTheSpire.json").read_bytes())
    suffix = "-FP16" if compact else ""
    output = temp / f"Apotheosis-0.7.2-Android-arm64{suffix}.jar"
    if compact:
        metadata["name"] += " (FP16)"
    with ZipFile(output, "w", ZIP_DEFLATED) as out:
        with ZipFile(comm) as source:
            for name in source.namelist():
                if name == "ModTheSpire.json" or name.startswith(
                        ("communicationmod/CommunicationMod", "META-INF/maven/")):
                    continue
                out.writestr(name, source.read(name))
        with ZipFile(bridge) as source:
            for name in source.namelist():
                if name.startswith("selfsts/") and not name.endswith("/") and not (classes / name).exists():
                    out.writestr(name, source.read(name))
        for path in sorted(classes.rglob("*.class")):
            out.write(path, path.relative_to(classes).as_posix())
        out.writestr("ModTheSpire.json", json.dumps(metadata))
        out.write(ROOT / "LICENSE", "LICENSE-Apotheosis.txt")
        out.write(ROOT / "NOTICE.md", "NOTICE-Apotheosis.md")
        out.write(HERE / "LICENSE-CommunicationMod.txt", "LICENSE-CommunicationMod.txt")
        with payload.open("rb") as stream:
            out.writestr("apo-runtime.sha256", hashlib.file_digest(stream, "sha256").hexdigest())
        out.write(payload, "apo-runtime.zip", compress_type=ZIP_STORED)
    verify(output)
    dest = HERE / "dist" / output.name
    dest.parent.mkdir(exist_ok=True)
    output.replace(dest)
    print("Built", dest)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--steamapps", type=Path, required=True)
    parser.add_argument("--sdk", type=Path, required=True)
    parser.add_argument("--cache", type=Path, default=BUILD / "downloads")
    parser.add_argument("--compact", action="store_true", help="Store large matrices as FP16 (requires host NumPy)")
    args = parser.parse_args()
    if sys.version_info[:2] != (3, 14) or sys.implementation.name != "cpython":
        parser.error("Use CPython 3.14 to generate the embedded bytecode.")
    sdk = args.sdk.resolve()
    llvm = "toolchains/llvm/prebuilt/windows-x86_64/bin/clang.exe"
    clang = sdk_file(sdk, "ndk/28.2.13676358/" + llvm, "ndk/android-ndk-r28c/" + llvm)
    steam = args.steamapps.resolve()
    mods = steam / "workshop/content/646570"
    comm = mods / "2131373661/CommunicationMod.jar"
    bridge = ROOT / "mod/SelfStsBridge.jar"
    classpath = [bridge, comm, mods / "1605060445/ModTheSpire.jar",
                 mods / "1605833019/BaseMod.jar", steam / "common/SlayTheSpire/desktop-1.0.jar"]
    for path in classpath:
        if not path.is_file():
            raise FileNotFoundError(path)
    check_file(comm, comm.name)
    BUILD.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=BUILD) as directory:
        temp = Path(directory)
        java, python = overlay(temp)
        classes = java_classes(temp, java, classpath, sdk)
        payload = runtime(temp, args.cache.resolve(), clang, python, args.compact)
        package(temp, classes, payload, bridge, comm, args.compact)


if __name__ == "__main__":
    main()
