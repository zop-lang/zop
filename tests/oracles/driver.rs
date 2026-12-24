// Copyright (c) 2026 Windsor Nguyen.
// SPDX-License-Identifier: Apache-2.0

// Appended to the pinned integration suite in a disposable build tree.
// Reuse its real source programs and expected diagnostics against today's CLI.
#[test]
fn native_driver_contract() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("native-{}", process::id()));
    fs::create_dir(&dir).unwrap();
    let tools = Path::new(env!("ZOP_NATIVE")).parent().unwrap();
    for name in ["zop", "zopc", "zop-as", "zopi", "runtime.o"] {
        fs::copy(tools.join(name), dir.join(name)).unwrap();
    }
    std::os::unix::fs::symlink(tools.join("lib"), dir.join("lib")).unwrap();
    let zop = dir.join("zop");
    check_execution(&zop, &dir);
    check_division(&zop, &dir);
    check_types(&zop, &dir);
    check_rejections(&zop, &dir);
    check_shadow(&zop, &dir);
    check_arm64_frames(&zop, &dir);
    check_runtime(&zop, &dir);
    check_native_driver(&zop, &dir);
    check_disagreement(&zop, &dir);
    fs::remove_dir_all(dir).unwrap();
}
