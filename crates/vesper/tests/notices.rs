//! `vesper notices`: the binary itself (the hub's and every screen's) prints what it carries.

use std::process::Command;

#[test]
fn vesper_notices_prints_the_notice_the_licence_and_the_third_party_notices() {
    let out = Command::new(env!("CARGO_BIN_EXE_vesper"))
        .arg("notices")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for f in ["NOTICE", "LICENSE", "THIRD-PARTY-NOTICES.txt"] {
        let want = std::fs::read_to_string(root.join(f)).unwrap();
        assert!(text.contains(&want), "{f} is not in `vesper notices`");
    }
    assert!(text.starts_with("Vesper\nCopyright (C) 2026 Ibrahim Roshdy\n"));
}
