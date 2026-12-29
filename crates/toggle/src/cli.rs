/// What the user asked for on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Toggle,
    Native,
    Custom,
}

pub const NATIVE_FLAG: &str = "--native";
pub const CUSTOM_FLAG: &str = "--custom";

pub fn parse(args: impl Iterator<Item = String>) -> Result<Command, String> {
    let args: Vec<String> = args.collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        [] => Ok(Command::Toggle),
        [NATIVE_FLAG] => Ok(Command::Native),
        [CUSTOM_FLAG] => Ok(Command::Custom),
        _ => Err(format!(
            "Unknown arguments: {}\n\nUse {NATIVE_FLAG}, {CUSTOM_FLAG}, or nothing to toggle.",
            args.join(" ")
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_all(args: &[&str]) -> Result<Command, String> {
        parse(args.iter().map(|a| a.to_string()))
    }

    #[test]
    fn parses_known_commands() {
        assert_eq!(parse_all(&[]), Ok(Command::Toggle));
        assert_eq!(parse_all(&["--native"]), Ok(Command::Native));
        assert_eq!(parse_all(&["--custom"]), Ok(Command::Custom));
    }

    #[test]
    fn rejects_anything_else() {
        assert!(parse_all(&["--natve"]).unwrap_err().contains("--natve"));
        assert!(parse_all(&["--native", "--custom"]).is_err());
    }
}
