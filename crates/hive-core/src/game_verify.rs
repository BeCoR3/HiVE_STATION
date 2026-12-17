use crate::security::sha256_file;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum GameFileIntegrity {
    Missing,
    DigestComputedNoReference { actual: String },
    Match { digest: String },
    Mismatch { expected: String, actual: String },
}

/// Computes SHA-256 of the user-selected `game_scarlett_master.exe`.
/// Never assumes `C:\`, never offers downloads, and never claims original/modified without a trusted hash.
pub fn inspect_game_executable(
    game_folder: &Path,
    trusted_sha256: Option<&str>,
) -> std::io::Result<GameFileIntegrity> {
    let executable = game_folder.join("game_scarlett_master.exe");
    if !executable.is_file() {
        return Ok(GameFileIntegrity::Missing);
    }
    let actual = sha256_file(&executable)?;
    let Some(expected) = trusted_sha256
        .map(str::trim)
        .filter(|value| is_sha256(value))
    else {
        return Ok(GameFileIntegrity::DigestComputedNoReference { actual });
    };
    if actual.eq_ignore_ascii_case(expected) {
        Ok(GameFileIntegrity::Match { digest: actual })
    } else {
        Ok(GameFileIntegrity::Mismatch {
            expected: expected.to_ascii_lowercase(),
            actual,
        })
    }
}

pub fn is_sha256(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}
