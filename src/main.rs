mod agent;
mod agent_commands;
mod app;
mod args;
mod auth;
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
mod settings;
mod skill;
mod store;
mod time;
mod ui_assets;
mod update;
mod user_list;
mod users;
mod xml;

use context::Context;
use std::net::TcpListener;
use user_list::UserList;
use users::User;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const HELP_TEXT: &str = include_str!("help.txt");

fn fail(message: &str) -> ! {
    eprintln!("{}", colors::red(message));
    std::process::exit(1);
}

fn user_list(options: &args::Options) -> Result<UserList, String> {
    let list = match &options.users_file {
        Some(file) => UserList::new(file.into(), options.lock),
        None => UserList::for_port(options.port, options.lock)?,
    };
    list.read()?;
    Ok(list)
}

/// The user of agent mode until an agent sets another: the first of the list.
fn agent_default_user(list: &UserList) -> Result<User, String> {
    list.users()?.into_iter().next().ok_or_else(|| {
        format!(
            "Agent mode needs a user: {} has none",
            list.path().display()
        )
    })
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
    let users = user_list(&options).unwrap_or_else(|message| fail(&message));
    if options.agent {
        agent::init(agent_default_user(&users).unwrap_or_else(|message| fail(&message)));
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
    let secret = options
        .auth
        .then(auth::load_or_generate)
        .transpose()
        .unwrap_or_else(|message| fail(&message));
    let secret_path = secret
        .as_ref()
        .map(|secret| format!("/{secret}"))
        .unwrap_or_default();
    let local_url = format!("http://localhost:{}{secret_path}", options.port);
    let base_url = match &options.tunnel {
        Some(tunnel) => format!("{tunnel}{secret_path}"),
        None => local_url.clone(),
    };
    context::init(Context {
        base_url: base_url.clone(),
        port: options.port,
        tunnel: options.tunnel.is_some(),
        auth: secret,
        keys,
        users,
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
    let users = &context::get().users;
    let locked = if users.locked() { " (locked)" } else { "" };
    println!("  Users file      {}{locked}", users.path().display());
    println!();
    let who = match options.auth {
        true => {
            "Requests without the secret are dropped; anyone with this URL can sign in as any user."
        }
        false => {
            "Anyone who reaches it can sign in as any user: --auth answers only URLs with a secret."
        }
    };
    if options.tunnel.is_some() {
        println!(
            "{}",
            colors::yellow(&format!("Tunnel: every URL uses {base_url}. {who}"))
        );
    } else {
        println!("Use -p <port> to change the port, --tunnel <url> behind a public tunnel");
    }
    if options.auth {
        println!(
            "Auth: the secret is kept in {}, delete it for a new one",
            settings::data_dir()
                .unwrap_or_default()
                .join("auth-secret")
                .display()
        );
    }

    update::check_in_background();
    http::serve(listener, app::serve);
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
