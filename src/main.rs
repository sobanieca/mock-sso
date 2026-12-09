mod agent;
mod agent_commands;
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
mod last_command;
mod oidc;
mod random;
mod saml;
mod saved_users;
mod settings;
mod skill;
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

/// The user of agent mode until an agent sets another: the first user seeded
/// with `--users` or `--user`, else the first default user.
fn agent_default_user(options: &args::Options, seed_users: &[User]) -> Result<User, String> {
    let first_seeded = match options.users_files.first() {
        Some(path) => users::read_seed_file(path)?.into_iter().next(),
        None => None,
    }
    .map(|user| user.email)
    .or_else(|| options.users.first().cloned());
    let default = first_seeded
        .and_then(|email| seed_users.iter().find(|user| user.email == email))
        .or_else(|| seed_users.first())
        .cloned();
    default.ok_or_else(|| "There is no user to sign in".to_string())
}

fn print_agent_mode(port: u16) {
    let summary = agent::status()
        .and_then(|status| status.get_str("summary").map(str::to_string))
        .unwrap_or_default();
    let port = match port {
        args::DEFAULT_PORT => String::new(),
        port => format!(" -p {port}"),
    };
    println!(
        "{} there is no login page, every sign-in is answered right away.",
        colors::bold("Agent mode:")
    );
    println!("{summary}.");
    println!(
        "Set the answer with mock-sso user|error|cancel|response{port}, see it with mock-sso status{port}"
    );
}

/// `--agent` is never kept with the options of the last start: agent mode
/// runs only when it is given, with the other options of the last start when
/// it is given alone.
fn serve(given: &[String]) {
    let agent = given.iter().any(|arg| arg == "--agent");
    let given: Vec<String> = given
        .iter()
        .filter(|arg| *arg != "--agent")
        .cloned()
        .collect();
    let reused = given.is_empty().then(last_command::read).flatten();
    let mut options =
        args::parse(reused.as_deref().unwrap_or(&given)).unwrap_or_else(|message| fail(&message));
    options.agent = agent;
    let seed_users = seed_users(&options).unwrap_or_else(|message| fail(&message));
    if options.agent {
        agent::init(
            agent_default_user(&options, &seed_users).unwrap_or_else(|message| fail(&message)),
        );
    }
    println!("{}", colors::bold(&format!("mock-sso v{VERSION}")));
    if let Some(last) = &reused {
        println!(
            "With the options of the last start: {}",
            colors::bold(&last_command::display(last))
        );
        println!("Start with other options to replace them, or with --tunnel \"\" for none");
    }
    let listener = TcpListener::bind(("127.0.0.1", options.port)).unwrap_or_else(|err| {
        fail(&format!(
            "Failed to listen on port {}: {err}\nStart it on another port with -p <port>",
            options.port
        ))
    });
    last_command::save(&options);
    let (keys, generated) = keys::Keys::load_or_generate().unwrap_or_else(|message| fail(&message));
    if generated {
        println!(
            "Made a new signing key in {}",
            settings::data_dir().unwrap_or_default().display()
        );
    }
    let local_url = format!("http://localhost:{}", options.port);
    let base_url = options.tunnel.clone().unwrap_or_else(|| local_url.clone());
    context::init(Context {
        base_url: base_url.clone(),
        port: options.port,
        tunnel: options.tunnel.is_some(),
        keys,
        seed_users,
        saved_users: (options.users_files.is_empty() && !options.agent)
            .then(|| saved_users::SavedUsers::for_port(options.port))
            .flatten(),
    });

    println!();
    if options.agent {
        print_agent_mode(options.port);
    } else {
        println!(
            "Open {} to see how to connect your app",
            colors::bold(&local_url)
        );
    }
    println!();
    println!("  OIDC issuer     {base_url}");
    println!("  SAML metadata   {base_url}/saml/metadata");
    let seeded = context::get().seed_users.len();
    if seeded > 0 {
        println!("  Seeded users    {seeded}");
    }
    match &context::get().saved_users {
        Some(saved) => println!("  Users file      {}", saved.path().display()),
        None if options.agent => {
            println!("  Users file      none: agent mode keeps the answer in memory")
        }
        None => println!("  Users file      none: the users live in the browser (--users)"),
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
    http::serve(listener, app::handle);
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
        Some(command) if agent_commands::COMMANDS.contains(&command) => {
            if let Err(message) = agent_commands::execute(command, &args[1..]) {
                fail(&message);
            }
        }
        Some("-v" | "-V" | "--version" | "version") => println!("mock-sso {VERSION}"),
        Some("-h" | "--help" | "help") => print!("{HELP_TEXT}"),
        _ => serve(&args),
    }
}
