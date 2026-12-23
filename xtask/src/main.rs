//! Every check and build, one command each: `cargo xtask` lists them.

use std::env;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::Instant;

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

const APP: &str = "app";
const FIRMWARE: &str = "firmware/rust";
const SIM: &str = "firmware/rust/host/sim";

/// Name, extra cargo features. The names are those `build-release.sh` takes.
const BOARDS: [(&str, &str); 4] = [
    ("1", ",board1"),
    ("2", ",board2"),
    ("3", ""),
    ("1-ili9341", ",board1,ili9341"),
];

struct Task {
    name: &'static str,
    about: &'static str,
    run: fn(&Path, &[String]) -> Result,
}

const TASKS: [Task; 8] = [
    Task {
        name: "pre-commit",
        about: "Format, then run every check. Do this before committing",
        run: pre_commit,
    },
    Task {
        name: "check",
        about: "fmt --check, generated files, clippy, tests. What CI runs",
        run: check,
    },
    Task {
        name: "fmt",
        about: "Format all code (--check only reports)",
        run: fmt,
    },
    Task {
        name: "clippy",
        about: "Lint every build of every crate; any warning fails",
        run: clippy,
    },
    Task {
        name: "test",
        about: "Host tests: app, firmware logic, xtask",
        run: test,
    },
    Task {
        name: "build-firmware",
        about: "Signed images into build/firmware [boards, default all]",
        run: build_firmware,
    },
    Task {
        name: "build-app",
        about: "Release APK into app/build",
        run: build_app,
    },
    Task {
        name: "deploy",
        about: "Build and flash over USB [board, default 3] [port, default /dev/ttyUSB0]",
        run: deploy,
    },
];

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(task) = args
        .first()
        .and_then(|name| TASKS.iter().find(|task| task.name == name))
    else {
        println!("cargo xtask <command>\n");
        for task in &TASKS {
            println!("  {:<15} {}", task.name, task.about);
        }
        return match args.first() {
            Some(name) => {
                eprintln!("\nUnknown command: {name}");
                ExitCode::FAILURE
            }
            None => ExitCode::SUCCESS,
        };
    };
    let started = Instant::now();
    match (task.run)(root(), &args[1..]) {
        Ok(()) => {
            println!("✓ {} in {}s", task.name, started.elapsed().as_secs());
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("✗ {}: {error}", task.name);
            ExitCode::FAILURE
        }
    }
}

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask is one folder below the root")
}

fn pre_commit(root: &Path, _: &[String]) -> Result {
    fmt(root, &[])?;
    check(root, &[])
}

/// Quickest first.
fn check(root: &Path, _: &[String]) -> Result {
    fmt(root, &["--check".to_owned()])?;
    run(Command::new("python3")
        .args(["design/generate.py", "--check"])
        .current_dir(root))?;
    test(root, &[])?;
    clippy(root, &[])
}

fn fmt(root: &Path, args: &[String]) -> Result {
    for dir in [".", APP, FIRMWARE, SIM] {
        run(cargo(root, dir).arg("fmt").args(args))?;
    }
    Ok(())
}

fn test(root: &Path, _: &[String]) -> Result {
    for dir in [".", APP, SIM] {
        run(cargo(root, dir).args(["test", "--locked", "--quiet"]))?;
    }
    Ok(())
}

/// Code behind a feature or a target is only linted when that build is, so this covers every one.
fn clippy(root: &Path, _: &[String]) -> Result {
    const DENY: [&str; 3] = ["--", "-D", "warnings"];
    for dir in [".", APP, SIM] {
        run(cargo(root, dir)
            .args(["clippy", "--locked", "--no-deps", "--all-targets"])
            .args(DENY))?;
    }
    run(android(&mut cargo(root, APP))?
        .args([
            "clippy",
            "--locked",
            "--no-deps",
            "--lib",
            "--target",
            "aarch64-linux-android",
        ])
        .args(DENY))?;
    // The first two are the bring-up diagnostics in the firmware README.
    let mut builds = vec![
        ("cybercat-esp32", String::new()),
        ("cybercat-esp32", "radio-probe".to_owned()),
    ];
    for (_, board) in BOARDS {
        builds.push(("cybercat-esp32", format!("room-e32r24p{board}")));
        builds.push(("cybercat-recovery", format!("recovery{board}")));
    }
    for (program, features) in builds {
        run(esp(&mut cargo_esp(root))?
            .args(["clippy", "--release", "--locked", "--no-deps", "--bin"])
            .args([program, "--features", &features])
            .args(DENY))?;
    }
    Ok(())
}

fn build_firmware(root: &Path, boards: &[String]) -> Result {
    release_images(root, "build/firmware", &boards.join(" "))
}

fn build_app(root: &Path, _: &[String]) -> Result {
    run(Command::new(root.join("app/android/package.sh")).arg("release"))
}

fn deploy(root: &Path, args: &[String]) -> Result {
    let board = args.first().map_or("3", String::as_str);
    let port = args.get(1).map_or("/dev/ttyUSB0", String::as_str);
    if !Path::new(port).exists() {
        return Err(format!("no board on {port}").into());
    }
    release_images(root, "build/firmware", board)?;
    // Only the game slot: saves, Wi-Fi, and recovery stay as they are.
    run(Command::new("espflash")
        .args(["write-bin", "--skip-update-check", "--chip", "esp32"])
        .args(["-p", port, "-B", "460800", "0x20000"])
        .arg(root.join(format!("build/firmware/cybercat-board{board}.bin"))))
}

/// An empty list of boards means all of them.
fn release_images(root: &Path, out: &str, boards: &str) -> Result {
    for board in boards.split_whitespace() {
        if !BOARDS.iter().any(|(name, _)| *name == board) {
            return Err(format!("unknown board {board}").into());
        }
    }
    let mut build = Command::new(root.join("firmware/rust/build-release.sh"));
    build.arg(root.join(out)).current_dir(root);
    if !boards.is_empty() {
        build.env("CYBERCAT_BOARDS", boards);
    }
    if env::var_os("CYBERCAT_OTA_SIGNING_KEY").is_none() {
        build.env(
            "CYBERCAT_OTA_SIGNING_KEY",
            root.join(".private/signing/ota.pem"),
        );
    }
    if env::var_os("CYBERCAT_BUILD_CODE").is_none() {
        // Same numbers as CI's releases.
        let count = Command::new("git")
            .args(["rev-list", "--count", "HEAD"])
            .current_dir(root)
            .output()?;
        let count: u32 = String::from_utf8(count.stdout)?.trim().parse()?;
        build.env("CYBERCAT_BUILD_CODE", (1000 + count).to_string());
    }
    run(esp(&mut build)?)
}

fn cargo(root: &Path, dir: &str) -> Command {
    let mut cargo = Command::new("cargo");
    cargo.current_dir(root.join(dir));
    cargo
}

fn cargo_esp(root: &Path) -> Command {
    let mut cargo = cargo(root, FIRMWARE);
    cargo.arg("+esp");
    cargo
}

/// The esp linker, from wherever espup put it.
fn esp(command: &mut Command) -> Result<&mut Command> {
    let rustup = env::var_os("RUSTUP_HOME").map_or_else(
        || Path::new(&env::var_os("HOME").unwrap_or_default()).join(".rustup"),
        PathBuf::from,
    );
    let gcc = newest(&rustup.join("toolchains/esp/xtensa-esp-elf"))
        .map_err(|_| "no esp toolchain; run `espup install --targets esp32`")?
        .join("xtensa-esp-elf/bin");
    prepend_path(command, gcc)
}

/// Compilers for the C code some Android dependencies build.
fn android(command: &mut Command) -> Result<&mut Command> {
    let ndk = match env::var_os("ANDROID_NDK_HOME") {
        Some(ndk) => PathBuf::from(ndk),
        None => {
            let sdk = env::var_os("ANDROID_HOME").map_or_else(
                || Path::new(&env::var_os("HOME").unwrap_or_default()).join("Android/Sdk"),
                PathBuf::from,
            );
            newest(&sdk.join("ndk"))
                .map_err(|_| "no Android NDK; set ANDROID_HOME or ANDROID_NDK_HOME")?
        }
    };
    let bin = ndk.join("toolchains/llvm/prebuilt/linux-x86_64/bin");
    Ok(command
        .env(
            "CC_aarch64_linux_android",
            bin.join("aarch64-linux-android26-clang"),
        )
        .env("AR_aarch64_linux_android", bin.join("llvm-ar")))
}

fn newest(dir: &Path) -> Result<PathBuf> {
    let mut entries = fs::read_dir(dir)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<std::io::Result<Vec<_>>>()?;
    entries.sort();
    entries.pop().ok_or_else(|| "empty folder".into())
}

fn prepend_path(command: &mut Command, dir: PathBuf) -> Result<&mut Command> {
    let path = env::var_os("PATH").unwrap_or_default();
    let path = env::join_paths(std::iter::once(dir).chain(env::split_paths(&path)))?;
    Ok(command.env("PATH", path))
}

fn run(command: &mut Command) -> Result {
    let line = std::iter::once(command.get_program())
        .chain(command.get_args())
        .map(|word| word.to_string_lossy())
        .collect::<Vec<_>>()
        .join(" ");
    let place = command
        .get_current_dir()
        .and_then(|dir| dir.strip_prefix(root()).ok())
        .filter(|dir| !dir.as_os_str().is_empty())
        .map(|dir| format!("{}: ", dir.display()))
        .unwrap_or_default();
    println!("▶ {place}{line}");
    if command.status()?.success() {
        Ok(())
    } else {
        Err(format!("`{line}` failed").into())
    }
}
