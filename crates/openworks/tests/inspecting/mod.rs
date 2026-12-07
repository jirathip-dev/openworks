use openworks_core::{Fail, Row, Tx, Value};
use openworks_db::{attachments, deliveries, inspections as sql, jobs, orgs, photos, projects, series, sites};

use crate::table::{Trail, change, select, text};

/// An org's inspection tables in memory, each row led by its `org_id`; `s1` is a site, `j1` a job on project `p1` at `s1`.
#[derive(Clone, Default)]
pub struct Store {
    pub templates: Vec<Row>,
    pub inspections: Vec<Row>,
    pub items: Vec<Row>,
    pub photos: Vec<Row>,
    pub marks: Vec<Row>,
    pub files: Vec<Row>,
    pub numbers: i64,
    pub trail: Trail,
}

fn int(value: &Value) -> i64 {
    match value {
        Value::Int(int) => *int,
        _ => 0,
    }
}

fn plain(value: &Value) -> String {
    match value {
        Value::Text(text) => text.clone(),
        _ => String::new(),
    }
}

fn started(store: &Store, p: &[Value]) -> bool {
    store
        .inspections
        .iter()
        .any(|i| i[..2] == p[..2] && i[9] == text("started"))
}

impl Tx for Store {
    fn run(&mut self, query: &'static str, p: &[Value]) -> Result<Vec<Row>, Fail> {
        if let Some(rows) = self.trail.run(query, p) {
            return Ok(rows);
        }
        let known = |id: &str| p[0] == text("o1") && p[1] == text(id);
        Ok(match query {
            sites::GET if known("s1") => vec![vec![text("s1"), text("c1"), text("North yard"), text("1 Quay Road")]],
            jobs::GET if known("j1") => vec![vec![text("j1"), text("p1"), text("J-1"), text("open")]],
            projects::GET if known("p1") => vec![vec![text("p1"), text("Plant"), text("c1"), text("s1")]],
            orgs::UTC_OFFSET => Vec::new(),
            orgs::LETTERHEAD => vec![vec![text("First org"), Value::Null, Value::Null, Value::Null]],
            series::NEXT => {
                self.numbers += 1;
                vec![vec![Value::Int(self.numbers)]]
            }
            sql::TEMPLATES => select(&self.templates, |t| t[0] == p[0]),
            sql::TEMPLATE => select(&self.templates, |t| t[..2] == p[..2]),
            _ => match self.read(query, p) {
                Some(rows) => rows,
                None => self.added(query, p).unwrap_or_else(|| self.written(query, p)),
            },
        })
    }
}

impl Store {
    fn read(&self, query: &str, p: &[Value]) -> Option<Vec<Row>> {
        Some(match query {
            sql::GET => select(&self.inspections, |i| {
                i[..2] == p[..2] && (p[2] == Value::Null || i[8] == p[2])
            }),
            sql::LIST => select(&self.inspections, |i| {
                i[0] == p[0] && i[3] == p[1] && i[4] == p[2] && (p[3] == Value::Null || i[8] == p[3])
            }),
            sql::MINE => select(&self.inspections, |i| {
                i[0] == p[0] && i[8] == p[1] && i[9] == text("started")
            })
            .into_iter()
            .map(|i| vec![i[0].clone(), i[5].clone()])
            .collect(),
            sql::ITEMS => {
                let mut rows = select(&self.items, |i| i[..2] == p[..2]);
                rows.sort_by_key(|i| int(&i[2]));
                rows.into_iter()
                    .map(|i| {
                        let photos = self.photos.iter().filter(|f| f[0] == p[0] && f[2..4] == i[..2]).count();
                        [&i[1..9], &[Value::Int(i64::try_from(photos).unwrap())][..]].concat()
                    })
                    .collect()
            }
            sql::ITEM => select(&self.items, |i| i[..3] == p[..3])
                .into_iter()
                .map(|i| vec![i[3].clone()])
                .collect(),
            sql::PHOTOS => {
                let mut rows: Vec<Row> = select(&self.photos, |f| f[..1] == p[..1] && f[2] == p[1])
                    .into_iter()
                    .map(|f| {
                        let file = self
                            .files
                            .iter()
                            .find(|file| file[0] == p[0] && file[1] == f[0])
                            .unwrap();
                        vec![f[0].clone(), f[2].clone(), file[3].clone(), file[4].clone()]
                    })
                    .collect();
                rows.sort_by_key(|f| plain(&f[1]));
                rows
            }
            deliveries::FILE => select(&self.files, |f| f[..2] == p[..2])
                .into_iter()
                .map(|f| vec![f[0].clone(), f[2].clone(), f[3].clone()])
                .collect(),
            sql::INSPECTOR => vec![vec![text(&format!("{}@o.test", plain(&p[1])))]],
            photos::MARKS => select(&self.marks, |m| m[..2] == p[..2])
                .into_iter()
                .map(|m| m[1..].to_vec())
                .collect(),
            _ => return None,
        })
    }

    fn added(&mut self, query: &str, p: &[Value]) -> Option<Vec<Row>> {
        Some(match query {
            sql::SAVE_TEMPLATE => {
                if let Some(kept) = self.templates.iter_mut().find(|t| t[..2] == p[..2]) {
                    kept[2] = p[2].clone();
                    kept[3] = Value::Int(int(&kept[3]) + 1);
                    kept[4] = p[3].clone();
                } else {
                    self.templates.push(vec![
                        p[0].clone(),
                        p[1].clone(),
                        p[2].clone(),
                        Value::Int(1),
                        p[3].clone(),
                    ]);
                }
                vec![vec![p[1].clone()]]
            }
            sql::START => {
                let rest = [text("started"), p[9].clone(), Value::Null, Value::Null, Value::Int(1)];
                self.inspections.push([&p[..9], &rest].concat());
                vec![vec![p[1].clone()]]
            }
            sql::ADD_ITEM => {
                let rest = [text(""), text(""), text(""), Value::Null];
                self.items.push([p, &rest].concat());
                Vec::new()
            }
            sql::ADD_PHOTO => {
                self.photos.push(p.to_vec());
                Vec::new()
            }
            attachments::ADD => {
                self.files.push(p.to_vec());
                Vec::new()
            }
            _ => return None,
        })
    }

    fn written(&mut self, query: &str, p: &[Value]) -> Vec<Row> {
        match query {
            sql::ANSWER => change(
                &mut self.items,
                |i| i[..3] == p[..3],
                |i| {
                    i[7] = p[3].clone();
                    i[8] = p[4].clone();
                    i[9] = p[5].clone();
                    i[10] = p[6].clone();
                },
            ),
            sql::TOUCH => change(
                &mut self.inspections,
                |i| i[..2] == p[..2] && i[9] == text("started"),
                |i| i[13] = Value::Int(int(&i[13]) + 1),
            ),
            sql::FINISH => change(
                &mut self.inspections,
                |i| i[..2] == p[..2] && i[9] == text("started"),
                |i| {
                    i[9] = text("finished");
                    i[12] = p[2].clone();
                    i[11] = p[3].clone();
                    i[13] = Value::Int(int(&i[13]) + 1);
                },
            ),
            sql::CLEAR_PHOTOS if started(self, p) => {
                self.photos.retain(|f| !(f[0] == p[0] && f[2] == p[1]));
                Vec::new()
            }
            sql::CLEAR_ITEMS if started(self, p) => {
                self.items.retain(|i| i[..2] != p[..2]);
                Vec::new()
            }
            sql::DISCARD if started(self, p) => {
                self.inspections.retain(|i| i[..2] != p[..2]);
                vec![vec![p[1].clone()]]
            }
            _ => Vec::new(),
        }
    }
}
