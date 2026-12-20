//! Development status, profile validation and opt-in Aether registration CLI.
#[cfg(not(target_os = "linux"))]
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::process::ExitCode;
use veyra_engine::profile::{Profile, MAX_PROFILE_BYTES};

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
        [] => {
            let controller = veyra_engine::Controller::default();
            println!("Veyra — development foundation; no network protection is implemented.");
            println!("State: {:?}. Traffic is not protected.", controller.state());
            ExitCode::SUCCESS
        }
        [flag, path] if flag == "--check-profile" => match check_profile(Path::new(path)) {
            Ok(()) => {
                println!("Profile syntax accepted. No engine was started; connectivity and protection are not verified.");
                ExitCode::SUCCESS
            }
            Err(()) => {
                eprintln!("Profile rejected or unreadable. No profile contents were logged.");
                ExitCode::FAILURE
            }
        },
        #[cfg(target_os = "linux")]
        [flag, path, binary] if flag == "--check-xray-profile" => {
            use std::sync::atomic::AtomicBool;
            use std::time::Duration;
            let profile = match read_profile(Path::new(path)) {
                Ok(profile) => profile,
                Err(()) => {
                    eprintln!("Profile rejected or unreadable; no input contents were logged.");
                    return ExitCode::FAILURE;
                }
            };
            match veyra_engine::xray_validate::validate_profile(
                Path::new(binary),
                profile,
                Duration::from_secs(30),
                &AtomicBool::new(false),
            ) {
                Ok(()) => {
                    println!("Xray accepted the generated configuration. No tunnel, connectivity or protection was verified.");
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("Xray validation failed: {error:?}. No input contents were logged and no tunnel was started.");
                    ExitCode::FAILURE
                }
            }
        }
        #[cfg(target_os = "linux")]
        [flag, binary, dir] if flag == "--register-aether" => {
            use std::sync::atomic::AtomicBool;
            use std::time::Duration;
            match veyra_engine::aether::register_identity(
                Path::new(binary),
                Path::new(dir),
                Duration::from_secs(120),
                &AtomicBool::new(false),
            ) {
                Ok(()) => {
                    println!("Aether registration finished. No tunnel was started; traffic is not protected.");
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("Aether registration failed: {error:?}. No tunnel was started. The requested directory may remain.");
                    ExitCode::FAILURE
                }
            }
        }
        _ => {
            #[cfg(target_os = "linux")]
            eprintln!("Usage: veyra [--check-profile PATH | --check-xray-profile PATH ABS_XRAY | --register-aether ABS_BINARY NEW_ABS_DIRECTORY]");
            #[cfg(not(target_os = "linux"))]
            eprintln!("Usage: veyra [--check-profile PATH]");
            ExitCode::FAILURE
        }
    }
}

fn check_profile(path: &Path) -> Result<(), ()> {
    read_profile(path).map(|_| ())
}

fn read_profile(path: &Path) -> Result<Profile, ()> {
    // Linux rejects a final symlink and opens nonblocking before checking type,
    // so a concurrently substituted FIFO cannot hang the CLI. Ancestor races and
    // hostile same-user modifications are still outside this check's scope.
    #[cfg(target_os = "linux")]
    let file = {
        use std::os::unix::fs::OpenOptionsExt;
        const O_NONBLOCK: i32 = 0x800;
        const O_NOFOLLOW: i32 = 0x20000;
        std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(O_NONBLOCK | O_NOFOLLOW)
            .open(path)
            .map_err(|_| ())?
    };
    #[cfg(not(target_os = "linux"))]
    let file = {
        let metadata = std::fs::symlink_metadata(path).map_err(|_| ())?;
        if !metadata.file_type().is_file() {
            return Err(());
        }
        File::open(path).map_err(|_| ())?
    };
    if !file.metadata().map_err(|_| ())?.is_file() {
        return Err(());
    }
    let mut bytes = Vec::new();
    file.take((MAX_PROFILE_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| ())?;
    Profile::parse(&bytes).map_err(|_| ())
}
