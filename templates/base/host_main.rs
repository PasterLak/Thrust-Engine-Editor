#![cfg_attr(feature = "shipping", windows_subsystem = "windows")]

fn main() -> std::process::ExitCode {
    #[cfg(feature = "shipping")]
    return thrust_stage::play(@SLUG@::PROJECT);
    #[cfg(not(feature = "shipping"))]
    thrust_stage::serve()
}
