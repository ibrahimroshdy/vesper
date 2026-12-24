//! `vesper hash-password`: the argon2id PHC string for `VESPER_PASSWORD_HASH`. And the typing of
//! `vesper password` (cli.rs), which gives the hub beside it a new one.
//!
//! The password is read twice from stdin. On a terminal the typing is hidden (echo off through
//! termios) and each line is asked for on stderr; from a pipe the two lines are read as they come.
//! A mismatch or anything under 12 characters is refused. Only the hash goes to stdout, so
//! `vesper hash-password > hash.txt` (or into `sops`) holds nothing else.

use anyhow::{bail, Result};
use std::io::{BufRead, IsTerminal, Write};

use vesper_server::hub_routes::password::MIN_CHARS;

/// Read the password twice from `input`. `prompt` gets the questions (only when `tty`; a pipe
/// gets none).
pub fn read_twice(input: &mut dyn BufRead, prompt: &mut dyn Write, tty: bool) -> Result<String> {
    let mut ask = |q: &str| -> Result<String> {
        if tty {
            write!(prompt, "{q}")?;
            prompt.flush()?;
        }
        let mut line = String::new();
        let n = input.read_line(&mut line)?;
        if tty {
            // Echo is off, so the Enter the owner typed did not show.
            writeln!(prompt)?;
        }
        if n == 0 {
            bail!("no password given (stdin ended)");
        }
        let line = line.strip_suffix('\n').unwrap_or(&line);
        Ok(line.strip_suffix('\r').unwrap_or(line).to_owned())
    };
    let first = ask("Password: ")?;
    let second = ask("Again: ")?;
    if first != second {
        bail!("the two passwords differ; nothing was hashed");
    }
    let n = first.chars().count();
    if n < MIN_CHARS {
        bail!("the password has {n} characters; use at least {MIN_CHARS}");
    }
    Ok(first)
}

/// Turns the terminal's echo off until dropped.
#[cfg(unix)]
struct NoEcho {
    saved: Option<libc::termios>,
}

#[cfg(unix)]
impl NoEcho {
    fn new() -> Self {
        // SAFETY: tcgetattr and tcsetattr only read and write the termios struct we own, for
        // stdin; on failure (not a terminal) nothing is changed and nothing is restored.
        unsafe {
            let mut t: libc::termios = std::mem::zeroed();
            if libc::tcgetattr(libc::STDIN_FILENO, &mut t) != 0 {
                return Self { saved: None };
            }
            let saved = t;
            t.c_lflag &= !libc::ECHO;
            if libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &t) != 0 {
                return Self { saved: None };
            }
            Self { saved: Some(saved) }
        }
    }
}

#[cfg(unix)]
impl Drop for NoEcho {
    fn drop(&mut self) {
        if let Some(t) = self.saved {
            // SAFETY: restores the attributes read in `new`.
            unsafe {
                libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &t);
            }
        }
    }
}

/// The password, typed twice.
pub fn ask() -> Result<String> {
    let stdin = std::io::stdin();
    let tty = stdin.is_terminal();
    #[cfg(unix)]
    let _quiet = tty.then(NoEcho::new);
    read_twice(&mut stdin.lock(), &mut std::io::stderr(), tty)
}

/// The subcommand: read, check, hash, print.
pub fn run() -> Result<()> {
    let password = ask()?;
    let hash = vesper_server::auth::hash_password(&password).map_err(anyhow::Error::msg)?;
    println!("{hash}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(input: &str) -> Result<String> {
        let mut prompt = Vec::new();
        let out = read_twice(&mut input.as_bytes(), &mut prompt, false);
        assert!(prompt.is_empty(), "a pipe gets no questions");
        out
    }

    #[test]
    fn two_matching_lines_are_the_password() {
        assert_eq!(
            read("correct horse battery\ncorrect horse battery\n").unwrap(),
            "correct horse battery"
        );
        // Windows line endings, and no newline after the last line.
        assert_eq!(
            read("twelve chars\r\ntwelve chars").unwrap(),
            "twelve chars"
        );
    }

    #[test]
    fn a_mismatch_a_short_one_or_a_missing_line_is_refused() {
        let e = read("correct horse battery\ncorrect horse batterx\n").unwrap_err();
        assert!(e.to_string().contains("differ"), "{e}");
        let e = read("eleven char\neleven char\n").unwrap_err();
        assert!(e.to_string().contains("at least 12"), "{e}");
        // Characters, not bytes: eleven letters with accents is still too short.
        let e = read("ééééééééééé\nééééééééééé\n").unwrap_err();
        assert!(e.to_string().contains("11 characters"), "{e}");
        let e = read("correct horse battery\n").unwrap_err();
        assert!(e.to_string().contains("stdin ended"), "{e}");
        assert!(read("").is_err());
    }

    #[test]
    fn a_terminal_is_asked_on_the_prompt_stream() {
        let mut prompt = Vec::new();
        let p = read_twice(
            &mut "correct horse battery\ncorrect horse battery\n".as_bytes(),
            &mut prompt,
            true,
        )
        .unwrap();
        assert_eq!(p, "correct horse battery");
        assert_eq!(String::from_utf8(prompt).unwrap(), "Password: \nAgain: \n");
    }

    #[test]
    fn the_hash_is_argon2id_and_signs_in() {
        let h = vesper_server::auth::hash_password("correct horse battery").unwrap();
        assert!(h.starts_with("$argon2id$v=19$"), "{h}");
        assert!(vesper_server::auth::check_hash(&h).is_ok());
        assert!(vesper_server::auth::verify_password(
            &h,
            "correct horse battery"
        ));
        assert!(!vesper_server::auth::verify_password(
            &h,
            "correct horse batterx"
        ));
        // A fresh salt each time.
        assert_ne!(
            h,
            vesper_server::auth::hash_password("correct horse battery").unwrap()
        );
    }
}
