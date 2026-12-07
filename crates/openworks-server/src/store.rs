use std::cell::{Cell, RefCell};
use std::fmt::Write as _;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use openworks::{Caller, Files, Host, Via};
use openworks_core::{Fail, Id, Row, Tx, Value};
use postgres::config::SslMode;
use postgres::types::{ToSql, Type};
use postgres::{Client, Config, NoTls, Transaction};
use tokio_postgres_rustls::MakeRustlsConnect;

use crate::tokens;

const SCHEMA: &str = include_str!("server.sql");

const DEMO_SEED: &str = "select count(*) from server.demo_seed";

const MARK_DEMO: &str =
    "insert into server.demo_seed (seeded_at) select $1 where not exists (select 1 from server.demo_seed)";

const WIPE: [&str; 2] = [
    "drop schema if exists server cascade",
    "drop schema if exists works cascade",
];

/// A host over one Postgres database and a folder of files, one transaction at a time.
pub struct Store {
    client: RefCell<Client>,
    files: Folder,
    prefix: String,
    issued: Cell<u64>,
}

struct Folder {
    root: PathBuf,
    open: Cell<bool>,
}

struct Pg<'a, 'b>(&'a mut Transaction<'b>);

impl Store {
    /// Connects to the database at `url`, keeping files under `files`.
    pub fn connect(url: &str, files: PathBuf) -> Result<Self, Fail> {
        let config: Config = url.parse().map_err(stored)?;
        let client = if config.get_ssl_mode() == SslMode::Require {
            config.connect(tls()?)
        } else {
            config.connect(NoTls)
        }
        .map_err(stored)?;
        Ok(Self {
            client: RefCell::new(client),
            files: Folder {
                root: files,
                open: Cell::new(true),
            },
            prefix: hex(&random::<8>()?),
            issued: Cell::new(0),
        })
    }

    /// Runs the server's own migrations, after the core's.
    pub fn migrate(&self) -> Result<(), Fail> {
        self.transact(&mut |tx| {
            tx.run(
                "select 1 from pg_advisory_xact_lock(hashtext('openworks.migrate'))",
                &[],
            )?;
            schema(tx)
        })
    }

    /// Migrates and marks this database as the public demo's seed; running it again changes nothing.
    pub fn mark_demo(&self) -> Result<(), Fail> {
        self.migrate()?;
        let at = Value::Int(self.now());
        self.transact(&mut |tx| tx.run(MARK_DEMO, std::slice::from_ref(&at)).map(drop))
    }

    /// Wipes every org, member and sign-in of the public demo and marks the database as its seed again, in one transaction; refuses a database the demo seed never marked.
    pub fn reset_demo(&self) -> Result<(), Fail> {
        let at = Value::Int(self.now());
        self.transact(&mut |tx| {
            if !marked(&tx.run(DEMO_SEED, &[])?) {
                return Err(Fail::Invalid(
                    "this database holds no demo seed; refusing to wipe it".to_owned(),
                ));
            }
            for statement in WIPE {
                tx.run(statement, &[])?;
            }
            schema(tx)?;
            tx.run(MARK_DEMO, std::slice::from_ref(&at)).map(drop)
        })
    }

    /// Whether the demo seed marked this database as the public demo's.
    pub fn demo_seeded(&self) -> Result<bool, Fail> {
        let mut rows = Vec::new();
        self.transact(&mut |tx| {
            rows = tx.run(DEMO_SEED, &[])?;
            Ok(())
        })?;
        Ok(marked(&rows))
    }

    pub(crate) fn refuse_files(&self) {
        self.files.open.set(false);
    }
}

impl Host for &Store {
    fn who(&self, credential: &str) -> Option<Caller> {
        let mut found = None;
        self.transact(&mut |tx| {
            found = tokens::find(tx, credential, self.now())?;
            Ok(())
        })
        .ok()?;
        found
    }

    fn transact(&self, work: &mut dyn FnMut(&mut dyn Tx) -> Result<(), Fail>) -> Result<(), Fail> {
        let mut client = self
            .client
            .try_borrow_mut()
            .map_err(|_| Fail::Store("a transaction is open already".to_owned()))?;
        let mut transaction = client.transaction().map_err(stored)?;
        work(&mut Pg(&mut transaction))?;
        transaction.commit().map_err(stored)
    }

    fn id(&self) -> Id {
        let issued = self.issued.get() + 1;
        self.issued.set(issued);
        Id(format!("{}{issued:x}", self.prefix))
    }

    fn now(&self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(i64::MAX))
    }

    fn files(&self) -> &dyn Files {
        &self.files
    }

    fn name(&self, _: &str) -> Option<String> {
        None
    }
}

impl Tx for Pg<'_, '_> {
    fn run(&mut self, sql: &'static str, params: &[Value]) -> Result<Vec<Row>, Fail> {
        let statement = self.0.prepare(sql).map_err(stored)?;
        if statement.params().len() != params.len() {
            return Err(Fail::Store(format!("{sql} takes {} values", statement.params().len())));
        }
        let bound: Vec<Box<dyn ToSql + Sync>> = params
            .iter()
            .zip(statement.params())
            .map(|(value, kind)| bound(value, kind))
            .collect();
        let refs: Vec<&(dyn ToSql + Sync)> = bound.iter().map(AsRef::as_ref).collect();
        let rows = self.0.query(&statement, &refs).map_err(stored)?;
        rows.iter().map(read).collect()
    }
}

impl Files for Folder {
    fn put(&self, key: &str, bytes: &[u8]) -> Result<(), Fail> {
        if !self.open.get() {
            return Err(Fail::Invalid("storing files is off on the public demo".to_owned()));
        }
        std::fs::create_dir_all(&self.root).map_err(stored)?;
        std::fs::write(self.root.join(hex(key.as_bytes())), bytes).map_err(stored)
    }

    fn get(&self, key: &str) -> Result<Option<Vec<u8>>, Fail> {
        match std::fs::read(self.root.join(hex(key.as_bytes()))) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(stored(error)),
        }
    }
}

fn marked(rows: &[Row]) -> bool {
    matches!(rows.first().map(Vec::as_slice), Some([Value::Int(count)]) if *count > 0)
}

fn schema(tx: &mut dyn Tx) -> Result<(), Fail> {
    openworks_db::migrate(tx)?;
    for statement in SCHEMA.split(';').map(str::trim) {
        if !statement.is_empty() {
            tx.run(statement, &[])?;
        }
    }
    Ok(())
}

fn bound(value: &Value, kind: &Type) -> Box<dyn ToSql + Sync> {
    match value {
        Value::Int(number) if *kind == Type::INT4 => match i32::try_from(*number) {
            Ok(small) => Box::new(small),
            Err(_) => Box::new(*number),
        },
        Value::Int(number) => Box::new(*number),
        Value::Text(text) => Box::new(text.clone()),
        Value::Null if *kind == Type::INT8 => Box::new(None::<i64>),
        Value::Null if *kind == Type::INT4 => Box::new(None::<i32>),
        Value::Null => Box::new(None::<String>),
    }
}

fn read(row: &postgres::Row) -> Result<Row, Fail> {
    row.columns()
        .iter()
        .enumerate()
        .map(|(at, column)| {
            let kind = column.type_();
            let value = if *kind == Type::INT8 {
                row.try_get::<_, Option<i64>>(at).map(|number| number.map(Value::Int))
            } else if *kind == Type::INT4 {
                row.try_get::<_, Option<i32>>(at)
                    .map(|number| number.map(|number| Value::Int(i64::from(number))))
            } else if *kind == Type::BOOL {
                row.try_get::<_, Option<bool>>(at)
                    .map(|yes| yes.map(|yes| Value::Int(i64::from(yes))))
            } else {
                row.try_get::<_, Option<String>>(at).map(|text| text.map(Value::Text))
            };
            value.map(|value| value.unwrap_or(Value::Null)).map_err(stored)
        })
        .collect()
}

pub(crate) fn random<const N: usize>() -> Result<[u8; N], Fail> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(|error| Fail::Store(error.to_string()))?;
    Ok(bytes)
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        if write!(text, "{byte:02x}").is_err() {
            text.clear();
        }
        text
    })
}

fn tls() -> Result<MakeRustlsConnect, Fail> {
    let roots = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    let config = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(stored)?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(MakeRustlsConnect::new(config))
}

fn stored(error: impl std::fmt::Display) -> Fail {
    Fail::Store(error.to_string())
}

pub(crate) fn via(caller: &Caller) -> &'static str {
    match caller.via {
        Via::Person => "person",
        Via::Assistant => "assistant",
    }
}
