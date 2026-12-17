//! Command line options of the server.

pub const DEFAULT_PORT: u16 = 9090;

#[derive(Debug, PartialEq)]
pub struct Options {
    pub port: u16,
    pub tunnel: Option<String>,
    /// The file of the users, else `~/.mock-sso/users/<port>.json`.
    pub users_file: Option<String>,
    /// The users cannot be added, edited or removed.
    pub lock: bool,
    /// Only requests with the secret of `~/.mock-sso/auth-secret` are
    /// answered.
    pub auth: bool,
    /// Sign-ins answer right away with the answer set by the agent commands,
    /// with no login page. Not kept with the options of the last start.
    pub agent: bool,
}

/// `--name=value`, or `--name value` / `-n value`.
fn take_value(
    args: &[String],
    index: &mut usize,
    long: &str,
    short: Option<&str>,
) -> Option<Result<String, String>> {
    let arg = &args[*index];
    if let Some(value) = arg.strip_prefix(&format!("{long}=")) {
        return Some(Ok(value.to_string()));
    }
    if arg != long && Some(arg.as_str()) != short {
        return None;
    }
    *index += 1;
    Some(
        args.get(*index)
            .filter(|value| !value.starts_with('-'))
            .cloned()
            .ok_or_else(|| format!("{arg} needs a value")),
    )
}

/// The public address of the tunnel. An address without a scheme, such as
/// `95.216.245.98:30185` of a TCP tunnel, is reached over `http://`; a tunnel
/// that serves HTTPS is passed with `https://`.
pub fn normalize_tunnel_url(url: &str) -> Result<String, String> {
    let url = url.trim().trim_end_matches('/');
    let url = match url.contains("://") {
        true => url.to_string(),
        false => format!("http://{url}"),
    };
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .ok_or_else(|| {
            format!("--tunnel needs a URL that starts with https:// or http://, not '{url}'")
        })?;
    if rest.is_empty() || rest.contains(['?', '#']) {
        return Err(format!(
            "--tunnel needs the address of the tunnel, such as https://abc.example.com, not '{url}'"
        ));
    }
    Ok(url)
}

pub fn parse(args: &[String]) -> Result<Options, String> {
    let mut options = Options {
        port: DEFAULT_PORT,
        tunnel: None,
        users_file: None,
        lock: false,
        auth: false,
        agent: false,
    };
    let mut tunnel = None;
    let mut index = 0;
    while index < args.len() {
        if let Some(value) = take_value(args, &mut index, "--port", Some("-p")) {
            let value = value?;
            options.port = value
                .parse::<u16>()
                .ok()
                .filter(|port| *port > 0)
                .ok_or_else(|| format!("Invalid port '{value}'"))?;
        } else if let Some(value) = take_value(args, &mut index, "--tunnel", Some("-t")) {
            tunnel = Some(value?);
        } else if let Some(value) = take_value(args, &mut index, "--users", None) {
            if options.users_file.is_some() {
                return Err("--users can be given once".to_string());
            }
            options.users_file = Some(value?);
        } else if args[index] == "--lock" {
            options.lock = true;
        } else if args[index] == "--auth" {
            options.auth = true;
        } else if args[index] == "--agent" {
            options.agent = true;
        } else {
            return Err(format!(
                "Unknown option '{}'. Run 'mock-sso --help'",
                args[index]
            ));
        }
        index += 1;
    }
    options.tunnel = tunnel
        .filter(|url| !url.trim().is_empty())
        .map(|url| normalize_tunnel_url(&url))
        .transpose()?;
    Ok(options)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn parses_options() {
        let options = parse(&args(&[])).unwrap();
        assert_eq!(options.port, DEFAULT_PORT);
        let options = parse(&args(&[
            "-p",
            "3000",
            "--tunnel=https://abc.example.com/",
            "--users",
            "u.json",
            "--lock",
            "--auth",
        ]))
        .unwrap();
        assert_eq!(options.port, 3000);
        assert_eq!(options.tunnel.as_deref(), Some("https://abc.example.com"));
        assert_eq!(options.users_file.as_deref(), Some("u.json"));
        assert!(options.lock);
        assert!(options.auth);
        assert!(!parse(&args(&[])).unwrap().lock);
        assert!(!parse(&args(&[])).unwrap().auth);
        assert!(parse(&args(&["--users", "a.json", "--users", "b.json"])).is_err());
        assert!(!options.agent);
        assert!(parse(&args(&["--agent"])).unwrap().agent);
        assert!(parse(&args(&["--port", "x"])).is_err());
        assert!(parse(&args(&["-p"])).is_err());
        assert_eq!(
            parse(&args(&["--tunnel", "95.216.245.98:30185"]))
                .unwrap()
                .tunnel
                .as_deref(),
            Some("http://95.216.245.98:30185")
        );
        assert_eq!(parse(&args(&["--tunnel", ""])).unwrap().tunnel, None);
        assert_eq!(parse(&args(&["--tunnel="])).unwrap().tunnel, None);
        assert!(parse(&args(&["--ssl"])).is_err());
        assert!(parse(&args(&["--tunnel", "ftp://abc.example.com"])).is_err());
        assert!(parse(&args(&["--tunnel", "abc.example.com?x=1"])).is_err());
        assert!(parse(&args(&["--nope"])).is_err());
        assert!(parse(&args(&["-u", "ada@x.io"])).is_err());
    }
}
