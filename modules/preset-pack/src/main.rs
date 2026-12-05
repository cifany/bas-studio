use std::io::{self, BufRead, Write};

use bas_module_preset_pack::handle_line;

fn main() -> io::Result<()> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        writeln!(out, "{}", handle_line(&line))?;
        out.flush()?;
    }
    Ok(())
}
