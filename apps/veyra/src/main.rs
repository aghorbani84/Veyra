//! Deliberately non-networking status and experimental profile validation CLI.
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
            println!("Veyra — development foundation; no networking is implemented.");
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
        _ => {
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
