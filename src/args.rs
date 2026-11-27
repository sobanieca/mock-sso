//! Command line options of the server.

pub const DEFAULT_PORT: u16 = 9090;

#[derive(Debug, PartialEq)]
pub struct Options {
    pub port: u16,
    pub tunnel: Option<String>,
    pub ssl: bool,
    pub users_files: Vec<String>,
    pub users: Vec<String>,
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
/// `95.216.245.98:30185`, is reached over `http://`, or `https://` with
/// `--ssl`.
pub fn normalize_tunnel_url(url: &str, ssl: bool) -> Result<String, String> {
    let url = url.trim().trim_end_matches('/');
    let url = match url.contains("://") {
        true => url.to_string(),
        false if ssl => format!("https://{url}"),
        false => format!("http://{url}"),
    };
    if ssl && url.starts_with("http://") {
        return Err(format!(
            "--ssl serves HTTPS, so the tunnel address is https://, not '{url}'"
        ));
    }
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
        ssl: false,
        users_files: Vec::new(),
        users: Vec::new(),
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
        } else if args[index] == "--ssl" {
            options.ssl = true;
        } else if let Some(value) = take_value(args, &mut index, "--users", None) {
            options.users_files.push(value?);
        } else if let Some(value) = take_value(args, &mut index, "--user", Some("-u")) {
            options.users.push(value?);
        } else {
            return Err(format!(
                "Unknown option '{}'. Run 'mock-sso --help'",
                args[index]
            ));
        }
        index += 1;
    }
    options.tunnel = tunnel
        .map(|url| normalize_tunnel_url(&url, options.ssl))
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
            "-u",
            "ada@x.io",
        ]))
        .unwrap();
        assert_eq!(options.port, 3000);
        assert_eq!(options.tunnel.as_deref(), Some("https://abc.example.com"));
        assert_eq!(options.users_files, ["u.json"]);
        assert_eq!(options.users, ["ada@x.io"]);
        assert!(parse(&args(&["--port", "x"])).is_err());
        assert!(parse(&args(&["-p"])).is_err());
        assert_eq!(
            parse(&args(&["--tunnel", "95.216.245.98:30185"]))
                .unwrap()
                .tunnel
                .as_deref(),
            Some("http://95.216.245.98:30185")
        );
        let options = parse(&args(&["--tunnel", "95.216.245.98:30185", "--ssl"])).unwrap();
        assert!(options.ssl);
        assert_eq!(
            options.tunnel.as_deref(),
            Some("https://95.216.245.98:30185")
        );
        assert!(parse(&args(&["--ssl", "--tunnel", "http://1.2.3.4:80"])).is_err());
        assert!(parse(&args(&["--tunnel", "ftp://abc.example.com"])).is_err());
        assert!(parse(&args(&["--tunnel", "abc.example.com?x=1"])).is_err());
        assert!(parse(&args(&["--nope"])).is_err());
    }
}
