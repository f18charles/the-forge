//! Context files keep their exact bytes across read/write on every OS.

use forge_context::{load_manifest, read_context_file, write_context_file};
use std::fs;
use tempfile::TempDir;

#[test]
fn context_files_preserve_crlf_and_lf_exactly() {
    let dir = TempDir::new().unwrap();
    let forge = dir.path().join(".forge");
    fs::create_dir_all(forge.join("context")).unwrap();
    fs::write(
        forge.join("context.toml"),
        "mode = \"hard\"\n\n[[files]]\nname = \"AGENTS.md\"\npath = \"context/AGENTS.md\"\nenabled = true\n",
    )
    .unwrap();
    let crlf = "# Rules\r\nline two\r\n";
    fs::write(forge.join("context/AGENTS.md"), crlf).unwrap();

    let manifest = load_manifest(dir.path()).unwrap();
    let read = read_context_file(dir.path(), &manifest, "AGENTS.md").unwrap();
    assert_eq!(read, crlf);

    let lf = "# Rules\nline two\n";
    write_context_file(dir.path(), &manifest, "AGENTS.md", lf).unwrap();
    let bytes = fs::read(forge.join("context/AGENTS.md")).unwrap();
    assert_eq!(bytes, lf.as_bytes());
}
