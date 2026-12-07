//! Resolves where the Kaggle CSV files live.

use std::path::PathBuf;

/// Directory used when neither `--data-dir` nor the environment variable is set.
pub const DEFAULT_DATA_DIR: &str = "data/kaggle";
/// Environment variable that overrides the default data directory.
pub const DATA_DIR_ENV: &str = "BRAZILIAN_SOCCER_DATA_DIR";

/// Picks the data directory from CLI arguments (`--data-dir <path>`), then the
/// environment, then the default. Unknown arguments are rejected.
pub fn resolve<I: IntoIterator<Item = String>>(
    args: I,
    env_value: Option<String>,
) -> Result<PathBuf, String> {
    let mut args = args.into_iter();
    let mut from_args = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--data-dir" => {
                let value = args.next().ok_or("--data-dir requires a path")?;
                from_args = Some(PathBuf::from(value));
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    Ok(from_args
        .or_else(|| env_value.filter(|v| !v.is_empty()).map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from(DEFAULT_DATA_DIR)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_no_configuration_then_default_directory_is_used() {
        assert_eq!(
            resolve(Vec::new(), None).unwrap(),
            PathBuf::from(DEFAULT_DATA_DIR)
        );
    }

    #[test]
    fn given_environment_then_it_overrides_default() {
        let dir = resolve(Vec::new(), Some("/tmp/soccer".into())).unwrap();
        assert_eq!(dir, PathBuf::from("/tmp/soccer"));
    }

    #[test]
    fn given_flag_then_it_overrides_environment() {
        let args = vec!["--data-dir".to_string(), "/flag".to_string()];
        assert_eq!(
            resolve(args, Some("/env".into())).unwrap(),
            PathBuf::from("/flag")
        );
    }

    #[test]
    fn given_unknown_argument_then_error_is_returned() {
        assert!(resolve(vec!["--bogus".to_string()], None).is_err());
    }
}
