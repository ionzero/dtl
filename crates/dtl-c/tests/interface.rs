//! Builds `tests/interface.c` with the system's C compiler, and runs it.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Builds the library, which cargo does not put in its usual place when it only
/// runs tests. That place is somewhere above this test.
fn library() -> PathBuf {
    let mut cargo = Command::new(env!("CARGO"));
    cargo.args(["build", "--quiet", "--package", "dtl-c"]);
    if !cfg!(debug_assertions) {
        cargo.arg("--release");
    }
    assert!(cargo.status().unwrap().success());
    let test = std::env::current_exe().unwrap();
    let mut places = test.ancestors().map(|above| above.join("libdtl.a"));
    places.find(|path| path.exists()).expect("cargo has just built the library")
}

fn build(standard: &str, compiler: &str, language: &str) {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let program = library().with_file_name(format!("interface-{language}"));
    let status = Command::new(compiler)
        .args([standard, "-Wall", "-Wextra", "-Werror", "-g", "-x", language, "-I"])
        .arg(here.join("include"))
        .arg(here.join("tests").join(if language == "c" { "interface.c" } else { "header.cpp" }))
        .args(["-x", "none"])
        .arg(library())
        .args(["-lpthread", "-ldl", "-lm", "-o"])
        .arg(&program)
        .status()
        .unwrap_or_else(|error| panic!("{compiler}: {error}"));
    assert!(status.success());
    let output = Command::new(program).output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stdout));
}

#[test]
#[cfg(unix)]
fn a_c_program_can_use_everything() {
    build("-std=c99", "cc", "c");
}

#[test]
#[cfg(unix)]
fn the_header_works_in_cpp() {
    build("-std=c++11", "c++", "c++");
}

#[test]
fn the_header_has_the_version_of_the_package() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let header = std::fs::read_to_string(here.join("include/dtl.h")).unwrap();
    for (name, value) in [
        ("DTL_VERSION", concat!("\"", env!("CARGO_PKG_VERSION"), "\"")),
        ("DTL_VERSION_MAJOR", env!("CARGO_PKG_VERSION_MAJOR")),
        ("DTL_VERSION_MINOR", env!("CARGO_PKG_VERSION_MINOR")),
        ("DTL_VERSION_PATCH", env!("CARGO_PKG_VERSION_PATCH")),
    ] {
        assert!(header.contains(&format!("#define {name} {value}\n")), "{name} in dtl.h");
    }
}

/// Every function in the header exists, and every function is in the header.
#[test]
fn the_header_is_complete() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let header = std::fs::read_to_string(here.join("include/dtl.h")).unwrap();
    let mut made = Vec::new();
    for file in std::fs::read_dir(here.join("src")).unwrap() {
        let source = std::fs::read_to_string(file.unwrap().path()).unwrap();
        let names = source.split("extern \"C\" fn dtl_").skip(1);
        made.extend(names.map(|rest| format!("dtl_{}(", rest.split('(').next().unwrap())));
    }
    for name in &made {
        assert!(header.contains(name.as_str()), "{name} is not in dtl.h");
    }
    let declared = header.lines().filter(|line| {
        !line.starts_with([' ', '/', '#', 't', '}'])
            && line.contains(" dtl_") | line.contains("*dtl_")
    });
    assert_eq!(declared.filter(|line| line.contains('(')).count(), made.len());
}
