#[test]
fn help_prints() {
    assert_cmd::Command::cargo_bin("clm")
        .unwrap()
        .arg("--help")
        .assert()
        .success();
}

#[test]
fn switch_missing_profile_fails() {
    assert_cmd::Command::cargo_bin("clm")
        .unwrap()
        .args(["--switch", "nonexistent"])
        .assert()
        .failure();
}
