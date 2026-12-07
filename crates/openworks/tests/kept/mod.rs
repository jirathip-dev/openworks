use openworks_core::{Row, Value};
use openworks_db::versions;

/// The kept versions of every record, a row each as `versions::KEEP` writes it.
#[derive(Clone, Default)]
pub struct Versions(pub Vec<Row>);

fn number(row: &Row) -> i64 {
    match row[3] {
        Value::Int(number) => number,
        _ => 0,
    }
}

impl Versions {
    /// Answers the query if it is one of the versions table's, else none; a number kept twice panics as the key refuses it.
    pub fn run(&mut self, sql: &str, p: &[Value]) -> Option<Vec<Row>> {
        if ![
            versions::LIST,
            versions::GET,
            versions::LATEST,
            versions::KEEP,
            versions::FORGET,
        ]
        .contains(&sql)
        {
            return None;
        }
        let mut of: Vec<Row> = self.0.iter().filter(|row| row[..3] == p[..3]).cloned().collect();
        of.sort_by_key(number);
        Some(match sql {
            versions::LIST => of
                .iter()
                .map(|row| {
                    let key = Value::Text(number(row).to_string());
                    vec![
                        key,
                        row[3].clone(),
                        row[4].clone(),
                        row[6].clone(),
                        row[5].clone(),
                        row[7].clone(),
                    ]
                })
                .collect(),
            versions::GET => of
                .iter()
                .filter(|row| row[3] == p[3])
                .map(|row| vec![row[8].clone()])
                .collect(),
            versions::LATEST => of
                .last()
                .map(|row| vec![row[3].clone(), row[8].clone()])
                .into_iter()
                .collect(),
            versions::KEEP => {
                assert!(!of.iter().any(|row| row[3] == p[3]), "version {:?} kept twice", p[3]);
                self.0.push(p.to_vec());
                Vec::new()
            }
            versions::FORGET => {
                self.0.retain(|row| row[..3] != p[..3]);
                Vec::new()
            }
            _ => Vec::new(),
        })
    }
}

/// Moves the version in a row's column `at` one on and answers it as `BUMP` does.
pub fn bump(row: &mut Row, at: usize) -> Vec<Row> {
    if let Value::Int(version) = row[at] {
        row[at] = Value::Int(version + 1);
    }
    vec![vec![row[at].clone()]]
}

/// A job's fields as `jobs::SNAPSHOT` reads them, from its row of every column with `org_id` first.
pub fn job_snapshot(job: &Row) -> Vec<Row> {
    const NAMED: [(&str, usize); 11] = [
        ("status", 4),
        ("number", 3),
        ("at_site", 5),
        ("base_date", 6),
        ("work_days", 7),
        ("planned_start", 8),
        ("planned_end", 9),
        ("actual_start", 10),
        ("actual_end", 11),
        ("remark", 12),
        ("finished_at", 13),
    ];
    NAMED
        .iter()
        .filter_map(|(name, at)| {
            let value = match &job[*at] {
                Value::Null => return None,
                Value::Int(int) => Value::Text(int.to_string()),
                value @ Value::Text(_) => value.clone(),
            };
            let name = Value::Text((*name).to_owned());
            Some(vec![name, Value::Null, Value::Null, Value::Null, value])
        })
        .collect()
}
