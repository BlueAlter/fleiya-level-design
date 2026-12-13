//! Loads a project and saves it back in place, converting it to the current
//! file layout. Used once to migrate the golden sample project.
//!
//! `cargo run -p mv_io --example rewrite_project -- examples/sample_project/project.mvproj`

use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let Some(argument) = std::env::args().nth(1) else {
        return Err("usage: rewrite_project <project file>".into());
    };
    let path = PathBuf::from(argument);

    let project = mv_io::load_project(&path)?;
    mv_io::save_project(&project, &path)?;
    use std::io::Write as _;
    let _ = writeln!(std::io::stdout(), "Rewrote {}", path.display());
    Ok(())
}
