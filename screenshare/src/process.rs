//! Resolve bundled vendor media tools and keep background workers windowless.
pub fn command(name: &str) -> std::process::Command {
    let filename = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    let adjacent = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.join(&filename)))
        .filter(|p| p.is_file());
    let command = std::process::Command::new(adjacent.unwrap_or_else(|| name.into()));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut command = command;
        command.creation_flags(0x08000000);
        return command;
    }
    #[cfg(not(windows))]
    command
}
