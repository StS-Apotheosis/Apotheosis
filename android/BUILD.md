# Build the ARM64 mod

Run the commands below at the repository root in PowerShell on 64-bit Windows. All game files come from the builder's own installation. The output is a mod JAR for Amethyst. [Player guide in Chinese](USER_GUIDE.zh-CN.md)

## Prerequisites

- Git, a JDK with `javac --release 8` and a working MSVC build environment. The local build used JDK 25.
- Rust with the `aarch64-linux-android` target. The repository specifies its development toolchain in `rust-toolchain.toml`. The mobile build was also checked with Rust 1.100.1.
- Host CPython 3.14 to generate matching bytecode. The tested interpreter is 3.14.0.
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
py -3.14 -B android/verify.py android/dist/Apotheosis-Search-0.6.1-Android-arm64.jar
```

`android/build.py` stages the Java and Python changes in a temporary folder, cross-compiles the Rust engine with Cargo.lock and builds the JNI loader and DEX worker. It uses the current checkout's source tree, SelfStsBridge.jar, three NPZ model directories and full-search recipe. The upstream release manifest supplies the expected hashes for all six model files.

The first build downloads the following two archives from Python.org and PyPI and validates their SHA-256 hashes. Cargo also needs its locked crates. For an offline build, provision those crates, set `$env:CARGO_NET_OFFLINE='true'` and pass `--cache D:\Android\archives` with these two files in the chosen directory.

- `python-3.14.0-aarch64-linux-android.tar.gz`
- `numpy-2.6.0rc1-cp314-cp314-android_24_arm64_v8a.whl`

The compiler and package caches are under `android/build/` by default. Cargo respects `CARGO_TARGET_DIR` when set. A verified package is written to `android/dist/`. Both local directories are ignored by Git. File timestamps, toolchains, bytecode and build-path remapping can affect binary hashes. Record the SHA-256 of the exact file attached to each release.

## Regression checks

```powershell
$env:RUST_MIN_STACK = '12582912'
cargo test --locked -p sts-engine --test mobile_event_resume --test mobile_card_resume -- --test-threads=1 --nocapture
```

The Rust tests rejoin event dialogs and card choices and check that legal inputs and subsequent states agree. The JAR verifier checks the runtime hash, ARM64 libraries, model hashes, metadata, required modules and ZIP integrity. For a game smoke test, use a separate Ironclad slot in Amethyst, tap the takeover button, switch modes and return control. Check that accepting Apparitions reaches the map once, and that the Toolbox choice returns to combat.

The original 0.6.1 Android evidence was collected on the 1.5.1-based source. A build against a newer main uses the newer engine. Record the upstream revision when comparing results.
