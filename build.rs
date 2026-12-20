use std::{env, fs, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=app.rc");
    println!("cargo:rerun-if-changed=ramwatch.ico");
    println!("cargo:rerun-if-env-changed=RAMWATCH_VERSION");
    let version =
        env::var("RAMWATCH_VERSION").unwrap_or_else(|_| env!("CARGO_PKG_VERSION").to_owned());
    let parts: Vec<u16> = version
        .split('.')
        .map(|part| part.parse().expect("expected a Windows version component"))
        .collect();
    assert_eq!(parts.len(), 3, "expected major.minor.patch");
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let rc = dir.join("version.rc");
    let template = fs::read_to_string("app.rc").unwrap();
    fs::write(
        &rc,
        template
            .replace(
                "@NUMERIC_VERSION@",
                &format!("{},{},{},0", parts[0], parts[1], parts[2]),
            )
            .replace("@VERSION@", &version),
    )
    .unwrap();
    if env::var("CARGO_CFG_TARGET_ENV").unwrap() == "msvc" {
        let res = dir.join("app.res");
        assert!(
            Command::new("rc.exe")
                .args(["/nologo", "/fo"])
                .arg(&res)
                .arg(&rc)
                .status()
                .unwrap()
                .success()
        );
        println!("cargo:rustc-link-arg={}", res.display());
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("app.o");
    assert!(
        Command::new("windres")
            .arg(&rc)
            .args(["-O", "coff", "-o"])
            .arg(&out)
            .status()
            .unwrap()
            .success()
    );
    let mut b = fs::read(&out).unwrap();
    // The local windres emits one i386 resource section. Its RVA relocations
    // are 32 bits on both architectures, with different COFF type numbers.
    if b[..2] == [0x4c, 1] {
        assert_eq!(&b[20..25], b".rsrc");
        assert_eq!(&b[2..4], &[1, 0]);
        b[..2].copy_from_slice(&[0x64, 0x86]);
        let offset = u32::from_le_bytes(b[44..48].try_into().unwrap()) as usize;
        let count = u16::from_le_bytes(b[52..54].try_into().unwrap()) as usize;
        for i in 0..count {
            let pos = offset + i * 10 + 8;
            assert_eq!(b[pos], 7);
            b[pos] = 3;
        }
        fs::write(&out, b).unwrap();
    }
    println!("cargo:rustc-link-arg={}", out.display());
}
