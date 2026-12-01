mod app;
mod args;
mod base64;
mod certificate;
mod colors;
mod context;
mod delivery;
mod der;
mod endpoints;
mod http;
mod json;
mod jwt;
mod keys;
mod oidc;
mod random;
mod saml;
mod saved_users;
mod settings;
mod skill;
mod ssl;
mod store;
mod time;
mod ui_assets;
mod update;
mod users;
mod xml;

use context::Context;
use std::net::TcpListener;
use users::User;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const HELP_TEXT: &str = include_str!("help.txt");

fn fail(message: &str) -> ! {
    eprintln!("{}", colors::red(message));
    std::process::exit(1);
}

fn seed_users(options: &args::Options) -> Result<Vec<User>, String> {
    let mut seeded: Vec<User> = users::default_users();
    for path in &options.users_files {
        seeded.extend(users::read_seed_file(path)?);
    }
    for email in &options.users {
        seeded.push(User::from_email(email).map_err(|err| format!("--user {email}: {err}"))?);
    }
    let mut unique: Vec<User> = Vec::new();
    for user in seeded {
        match unique.iter_mut().find(|known| known.email == user.email) {
            Some(known) => *known = user,
            None => unique.push(user),
        }
    }
    Ok(unique)
}

fn serve(args: &[String]) {
    let options = args::parse(args).unwrap_or_else(|message| fail(&message));
    let seed_users = seed_users(&options).unwrap_or_else(|message| fail(&message));
    println!("{}", colors::bold(&format!("mock-sso v{VERSION}")));
    let listener = TcpListener::bind(("127.0.0.1", options.port)).unwrap_or_else(|err| {
        fail(&format!(
            "Failed to listen on port {}: {err}\nStart it on another port with -p <port>",
            options.port
        ))
    });
    let (keys, generated) = keys::Keys::load_or_generate().unwrap_or_else(|message| fail(&message));
    if generated {
        println!(
            "Made a new signing key in {}",
            settings::data_dir().unwrap_or_default().display()
        );
    }
    let scheme = if options.ssl { "https" } else { "http" };
    let local_url = format!("{scheme}://localhost:{}", options.port);
    let base_url = options.tunnel.clone().unwrap_or_else(|| local_url.clone());
    let ssl = options.ssl.then(|| {
        let ssl = ssl::load_or_generate(&ssl::hosts(options.tunnel.as_deref()))
            .unwrap_or_else(|message| fail(&message));
        if ssl.made_ca {
            println!(
                "Made a new SSL certificate authority: {}",
                ssl.ca_path.display()
            );
        }
        ssl
    });
    context::init(Context {
        base_url: base_url.clone(),
        port: options.port,
        tunnel: options.tunnel.is_some(),
        ssl_ca: ssl.as_ref().map(|ssl| ssl.ca_pem.clone()),
        keys,
        seed_users,
        saved_users: options
            .users_files
            .is_empty()
            .then(|| saved_users::SavedUsers::for_port(options.port))
            .flatten(),
    });

    println!();
    println!(
        "Open {} to see how to connect your app",
        colors::bold(&local_url)
    );
    println!();
    println!("  OIDC issuer     {base_url}");
    println!("  SAML metadata   {base_url}/saml/metadata");
    let seeded = context::get().seed_users.len();
    if seeded > 0 {
        println!("  Seeded users    {seeded}");
    }
    match &context::get().saved_users {
        Some(saved) => println!("  Users file      {}", saved.path().display()),
        None => println!("  Users file      none: the users live in the browser (--users)"),
    }
    if let Some(ssl) = &ssl {
        let ca_url = format!("{base_url}/ssl/ca.pem");
        println!("  SSL CA          {}", ssl.ca_path.display());
        println!("                  {ca_url}");
        println!();
        println!("SSL is on: trust the CA once on every machine that calls mock-sso");
        println!("(the browser and the server of your app), for example:");
        if options.tunnel.is_some() {
            println!("  curl -k -o mock-sso-ca.pem {ca_url}");
            println!("  NODE_EXTRA_CA_CERTS=$PWD/mock-sso-ca.pem node app.js");
        } else {
            println!(
                "  NODE_EXTRA_CA_CERTS={} node app.js",
                ssl.ca_path.display()
            );
        }
        println!(
            "More (Linux, macOS, Java, Python): {} or the setup page, SSL tab",
            colors::bold("mock-sso --help")
        );
    }
    println!();
    if options.tunnel.is_some() {
        println!(
            "{}",
            colors::yellow(&format!(
                "Tunnel: every URL uses {base_url}. Anyone who reaches it can sign in as any user."
            ))
        );
    } else {
        println!("Use -p <port> to change the port, --tunnel <url> behind a public tunnel");
    }

    update::check_in_background();
    http::serve(listener, app::handle, ssl.map(|ssl| ssl.config));
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("update") => {
            if let Err(message) = update::execute() {
                fail(&message);
            }
        }
        Some("skill" | "skills") => {
            if let Err(message) = skill::execute(&args[1..]) {
                fail(&message);
            }
        }
        Some("-v" | "-V" | "--version" | "version") => println!("mock-sso {VERSION}"),
        Some("-h" | "--help" | "help") => print!("{HELP_TEXT}"),
        _ => serve(&args),
    }
}
