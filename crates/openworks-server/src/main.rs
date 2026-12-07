use std::env;
use std::io::Write as _;
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use openworks_server::{Issuer, Mode, Server, Store};

const USAGE: &str =
    "usage: openworks-server migrate | init <org name> <owner email> | serve | demo-seed <owner email> | demo-reset";

fn main() -> ExitCode {
    let words: Vec<String> = env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    match run(&words) {
        Ok(said) => {
            writeln!(std::io::stdout(), "{said}").ok();
            ExitCode::SUCCESS
        }
        Err(why) => {
            writeln!(std::io::stderr(), "{why}").ok();
            ExitCode::FAILURE
        }
    }
}

fn run(words: &[&str]) -> Result<String, String> {
    let store = Store::connect(
        &setting("OPENWORKS_DATABASE_URL")?,
        PathBuf::from(or("OPENWORKS_FILES", "files")),
    )
    .map_err(|fail| fail.to_string())?;
    match words {
        ["migrate"] => store
            .migrate()
            .map(|()| "migrated".to_owned())
            .map_err(|fail| fail.to_string()),
        ["init", name, owner] => server(&store)?
            .init(name, owner)
            .map(|org| org.0)
            .map_err(|fail| fail.to_string()),
        ["demo-seed", owner] => {
            store.mark_demo().map_err(|fail| fail.to_string())?;
            let demo = Server::new(&store, demo()?, web()).map_err(|refused| format!("{refused:?}"))?;
            match demo.sandbox(owner).map_err(|fail| fail.to_string())? {
                Some((org, _)) => Ok(org.0),
                None => Err("the demo is full: it holds DEMO_MAX_ORGS orgs already".to_owned()),
            }
        }
        ["demo-reset"] => store
            .reset_demo()
            .map(|()| "reset".to_owned())
            .map_err(|fail| fail.to_string()),
        ["serve"] => {
            let address = or("OPENWORKS_ADDRESS", "127.0.0.1:8080");
            let listener = TcpListener::bind(&address).map_err(|error| format!("{address}: {error}"))?;
            let every = or("OPENWORKS_DUE_SECONDS", "60")
                .parse()
                .map_err(|_| "OPENWORKS_DUE_SECONDS is a whole number of seconds".to_owned())?;
            let server = server(&store)?;
            let bound = listener.local_addr().map_err(|error| format!("{address}: {error}"))?;
            writeln!(std::io::stdout(), "serving on {bound}").ok();
            server.serve(listener, Duration::from_secs(every));
            Ok("stopped".to_owned())
        }
        _ => Err(USAGE.to_owned()),
    }
}

fn server(store: &Store) -> Result<Server<'_>, String> {
    let mode = match env::var("DEMO_MODE").as_deref() {
        Err(env::VarError::NotPresent) => Mode::Issuer(Issuer::discover(
            &setting("OPENWORKS_ISSUER")?,
            &setting("OPENWORKS_CLIENT_ID")?,
        )?),
        Ok("1") if store.demo_seeded().map_err(|fail| fail.to_string())? => demo()?,
        Ok("1") => {
            return Err(
                "DEMO_MODE is set but this database holds no demo seed; refusing to start the public demo on it"
                    .to_owned(),
            );
        }
        _ => return Err("DEMO_MODE is 1 or unset".to_owned()),
    };
    Server::new(store, mode, web()).map_err(|refused| format!("{refused:?}"))
}

fn demo() -> Result<Mode, String> {
    or("DEMO_MAX_ORGS", "200")
        .parse()
        .ok()
        .filter(|most: &i64| *most > 0)
        .map(|sandboxes| Mode::Demo { sandboxes })
        .ok_or_else(|| "DEMO_MAX_ORGS is a whole number of orgs, at least 1".to_owned())
}

fn web() -> PathBuf {
    PathBuf::from(or("OPENWORKS_WEB", "web"))
}

fn setting(name: &str) -> Result<String, String> {
    env::var(name).map_err(|_| format!("set {name}"))
}

fn or(name: &str, default: &str) -> String {
    env::var(name).unwrap_or_else(|_| default.to_owned())
}
