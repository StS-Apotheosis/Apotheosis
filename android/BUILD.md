# Build the ARM64 mod

Run the commands below from the Android branch based on Apotheosis `v2.0.0` (`04f3eed`), in PowerShell on 64-bit Windows. The output is a mod JAR for Amethyst. [Player guide in Chinese](USER_GUIDE.zh-CN.md)

## Prerequisites

- Git, a JDK with `javac --release 8` and a working MSVC build environment. The local build used JDK 25.
- Rust with the `aarch64-linux-android` target. The repository specifies its development toolchain in `rust-toolchain.toml`. The mobile build was also checked with Rust 1.100.1.
- Host CPython 3.14 to generate matching bytecode. The tested interpreter is 3.14.0.
- The optional FP16 build and its verifier also use host NumPy (tested with 2.4.2).
- Android SDK Platform 30, Build Tools 35.0.0 and NDK r28c (28.2.13676358) installed under one SDK root.
- A Steam library containing Slay the Spire 1 and these Workshop dependencies under `steamapps/workshop/content/646570/`.

| Workshop ID | File |
| --- | --- |
| 1605060445 | ModTheSpire.jar |
| 1605833019 | BaseMod.jar |
| 2131373661 | CommunicationMod.jar (1.2.1) |

The game classpath uses `steamapps/common/SlayTheSpire/desktop-1.0.jar`. The builder reads these files, compiles the bridge and packages the CommunicationMod components with their license. The game, ModTheSpire and BaseMod stay in the Steam library.

## Build and verify

Replace the example directory values with the paths on your machine. If rustup manages Rust, install the target from the repository root so that it applies to the selected toolchain.

```powershell
rustup target add aarch64-linux-android
$steamApps = 'D:\SteamLibrary\steamapps'
$sdkRoot = 'D:\Android\Sdk'
py -3.14 -B android/build.py --steamapps $steamApps --sdk $sdkRoot
py -3.14 -B android/verify.py android/dist/Apotheosis-0.7.2-Android-arm64.jar
```

`android/build.py` stages the Java and Python changes in a temporary folder, cross-compiles the Rust engine with `Cargo.lock` and builds the JNI loader and DEX worker. It packages the default models listed in `python/sts_bridge/networks.json` and checks their files against `RELEASE.json`. This tag supplies the five NumPy exports for the Ironclad and Silent in `models/`.

To build the compact variant, run the following in the same environment with NumPy installed.

```powershell
py -3.14 -B android/build.py --steamapps $steamApps --sdk $sdkRoot --compact
py -3.14 -B android/verify.py android/dist/Apotheosis-0.7.2-Android-arm64-FP16.jar
```

The compact build rounds FP32 arrays with at least two dimensions and 4,096 elements to FP16 when their values fit the FP16 range. It preserves biases, small tables and integer indices. The verifier checks the original exports against the release manifest and compares each packaged array with the expected conversion. At load time the worker promotes FP16 arrays to FP32 for inference. Rounding can change close decisions.

The first build downloads the following two archives from Python.org and PyPI and validates their SHA-256 hashes. Cargo also needs its locked crates. For an offline build, provision those crates, set `$env:CARGO_NET_OFFLINE='true'` and pass `--cache D:\Android\archives` with these two files in the chosen directory.

- `python-3.14.0-aarch64-linux-android.tar.gz`
- `numpy-2.6.0rc1-cp314-cp314-android_24_arm64_v8a.whl`

The compiler and package caches are under `android/build/` by default. Cargo respects `CARGO_TARGET_DIR` when set. A verified package is written to `android/dist/`. Both local directories are ignored by Git. File timestamps, toolchains, bytecode and build-path remapping can affect binary hashes. Record the SHA-256 of the exact file attached to each release.

## Smoke test

The JAR verifier checks the runtime hash, ARM64 libraries, model table and hashes, metadata, and ZIP integrity. Enable one JAR at a time in Amethyst. Try a Silent save and an Ironclad save in separate test slots.

1. On a fresh launch, check that the toolbar is hidden and the worker starts only when a supported run loads. Confirm that the first recommendation appears in manual mode.
2. In combat, show the room log, collapse the toolbar and check that the log and hints stay visible. Expand the toolbar and start autoplay.
3. After the first card, use Settings → Save and Quit. Wait at the menu, then press Continue. Check that the original opening hand returns and autoplay resumes on the same connection. Repeat in manual mode and check the selected search mode.
4. Start a fresh run with a different seed and check that the worker adopts it in manual mode. Check both a fight and a map transition.
