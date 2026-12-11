use anyhow::{Context, Result, ensure};
use std::{path::Path, process::Command};

fn directory_command(path: &Path) -> Command {
    #[cfg(target_os = "windows")]
    let mut command = Command::new("explorer.exe");
    #[cfg(target_os = "macos")]
    let mut command = Command::new("open");
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let mut command = Command::new("xdg-open");
    // Pass the path as one argument, never through a shell.
    command.arg(path);
    command
}
pub fn open_directory(path: &Path) -> Result<()> {
    ensure!(
        path.is_dir(),
        "Containing folder is unavailable: {}. Check that the share is mounted",
        path.display()
    );
    let output = directory_command(path)
        .output()
        .with_context(|| format!("Could not launch the file manager for {}", path.display()))?;
    ensure!(
        output.status.success(),
        "File manager could not open {}: {}",
        path.display(),
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folder_paths_are_passed_as_one_literal_argument() {
        let path = Path::new("/tmp/NAS TV; $(example)/Season 1");
        let command = directory_command(path);
        assert_eq!(
            command.get_args().collect::<Vec<_>>(),
            vec![path.as_os_str()]
        );
    }
}
