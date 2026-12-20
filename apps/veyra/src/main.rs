//! Development status, profile validation and opt-in Aether registration CLI.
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
            eprintln!("Usage: veyra [--check-profile PATH | --register-aether ABS_BINARY NEW_ABS_DIRECTORY]");
            #[cfg(not(target_os = "linux"))]
            eprintln!("Usage: veyra [--check-profile PATH]");
            ExitCode::FAILURE
        }
    }
}

fn check_profile(path: &Path) -> Result<(), ()> {
    // A regular file is required. This is a read-only convenience command,
    // not a race-resistant secret import or a secure storage mechanism.
    let metadata = std::fs::symlink_metadata(path).map_err(|_| ())?;
    if !metadata.file_type().is_file() {
        return Err(());
    }
    let file = File::open(path).map_err(|_| ())?;
    if !file.metadata().map_err(|_| ())?.is_file() {
        return Err(());
    }
    let mut bytes = Vec::new();
    file.take((MAX_PROFILE_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| ())?;
    Profile::parse(&bytes).map_err(|_| ())?;
    Ok(())
}
