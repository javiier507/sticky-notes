//! Minimal stderr logging.

pub fn info(message: &str) {
    eprintln!("INFO: {message}");
}

pub fn warning(message: &str) {
    eprintln!("WARNING: {message}");
}

pub fn error(message: &str) {
    eprintln!("ERROR: {message}");
}
