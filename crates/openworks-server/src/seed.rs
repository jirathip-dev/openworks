use std::collections::HashMap;
use std::fmt::Write as _;

use openworks_core::Fail;

/// The fictional company every sandbox org of the public demo starts as.
pub const COMPANY: &str = "Sample Builders Co., Ltd.";

const DAY_MS: i64 = 24 * 60 * 60 * 1000;

const STAGES: [&str; 5] = [
    "lead\nLead\nopen\n1",
    "quoted\nQuoted\nopen\n2",
    "won\nWon\nwon\n3",
    "done\nDone\ndone\n4",
    "lost\nLost\nlost\n5",
];

const HOUR_KINDS: [&str; 2] = ["regular\nRegular\n1", "overtime\nOvertime\n2"];

const CREWS: [(&str, [(&str, &str); 3]); 2] = [
    (
        "Structure crew",
        [
            ("Somchai S.", "Foreman"),
            ("Niran B.", "Mason"),
            ("Anan K.", "Steel fixer"),
        ],
    ),
    (
        "Finishing crew",
        [
            ("Malee T.", "Foreman"),
            ("Wanida P.", "Painter"),
            ("Prasert C.", "Electrician"),
        ],
    ),
];

const SPINE: &str = "client\triverbend\tRiverbend Housing
client\tcentral\tCentral Office Park
client\teastside\tEastside Clinic
site\triverbend-site\triverbend\tRiverbend plot 4\t12 River Road, Nonthaburi\t
site\tcentral-site\tcentral\tTower B, floor 7\t88 Central Avenue, Bangkok\t
site\teastside-site\teastside\tClinic east wing\t5 Market Street, Pathum Thani\t
project\ttownhouses\tRiverbend townhouses, phase 1\triverbend\triverbend-site\twon
project\tfit-out\tCentral office fit-out\tcentral\tcentral-site\twon
project\textension\tEastside clinic extension\teastside\teastside-site\tdone
project\tclubhouse\tRiverbend clubhouse\triverbend\triverbend-site\tquoted
project\treroof\tWarehouse re-roofing\tcentral\t\tlead";

struct Job {
    key: &'static str,
    project: &'static str,
    status: &'static str,
    number: &'static str,
    from: i64,
    days: i64,
    crew: usize,
    tasks: &'static [(&'static str, &'static str, i64, i64, u32)],
}

const JOBS: [Job; 4] = [
    Job {
        key: "townhouses-build",
        project: "townhouses",
        status: "open",
        number: "J-0001",
        from: -84,
        days: 112,
        crew: 0,
        tasks: &[
            ("SP", "Site preparation", 0, 10, 240),
            ("FD", "Foundations", 10, 20, 960),
            ("ST", "Structure", 30, 40, 1920),
            ("RF", "Roofing", 70, 15, 480),
            ("FN", "Finishing", 85, 27, 1080),
        ],
    },
    Job {
        key: "fit-out-works",
        project: "fit-out",
        status: "open",
        number: "J-0002",
        from: -49,
        days: 70,
        crew: 1,
        tasks: &[
            ("DM", "Demolition", 0, 7, 168),
            ("PT", "Partitions", 7, 21, 504),
            ("EL", "Electrical", 14, 28, 672),
            ("CL", "Ceilings", 35, 14, 336),
            ("PN", "Painting", 49, 21, 504),
        ],
    },
    Job {
        key: "extension-build",
        project: "extension",
        status: "finished",
        number: "J-0003",
        from: -91,
        days: 56,
        crew: 0,
        tasks: &[
            ("FD", "Foundations", 0, 14, 672),
            ("ST", "Structure", 14, 28, 1344),
            ("FN", "Finishing", 42, 14, 672),
        ],
    },
    Job {
        key: "clubhouse-build",
        project: "clubhouse",
        status: "proposed",
        number: "",
        from: 35,
        days: 60,
        crew: 0,
        tasks: &[
            ("FD", "Foundations", 0, 15, 720),
            ("ST", "Structure", 15, 30, 1440),
            ("FN", "Finishing", 45, 15, 720),
        ],
    },
];

const HOURS_A_DAY: i64 = 800;

const APPROVED_AFTER: i64 = 7;

/// Writes the demo's sample company through `ask` (an operation's path and body to its answer), its three months of work ending on the day of `now`.
pub fn company(now: i64, ask: &dyn Fn(&str, &str) -> Result<String, Fail>) -> Result<(), Fail> {
    let today = now.div_euclid(DAY_MS);
    for stage in STAGES {
        ask("/projects/stage-save", stage)?;
    }
    for kind in HOUR_KINDS {
        ask("/projects/hour-kind-save", kind)?;
    }
    let mut crews = Vec::new();
    for (team, workers) in CREWS {
        let team = ask("/teams/save", &format!("\n{team}"))?;
        let mut ids = Vec::new();
        for (name, title) in workers {
            ids.push(ask("/workers/save", &format!("\n{name}\n{title}\n{team}\n\n"))?);
        }
        crews.push(ids);
    }
    let ids = import(today, ask)?;
    for job in JOBS.iter().filter(|job| job.status == "open") {
        let id = found(&ids, "job", job.key)?;
        let tasks = job
            .tasks
            .iter()
            .map(|task| found(&ids, "task", &format!("{}-{}", job.key, task.0)))
            .collect::<Result<Vec<_>, _>>()?;
        let crew = crews.get(job.crew).map_or(&[][..], Vec::as_slice);
        for day in (today + job.from..today).filter(|day| matches!(weekday(*day), 0 | 3)) {
            report(job, day, today, &id, &tasks, crew, ask)?;
        }
    }
    Ok(())
}

fn import(today: i64, ask: &dyn Fn(&str, &str) -> Result<String, Fail>) -> Result<HashMap<String, String>, Fail> {
    let mut lines = SPINE.to_owned();
    for job in &JOBS {
        let (starts, ends) = (date(today + job.from), date(today + job.from + job.days - 1));
        let (key, project, status, number) = (job.key, job.project, job.status, job.number);
        write!(lines, "\njob\t{key}\t{project}\t{status}\t{number}\t{starts}\t{ends}").ok();
        for (code, name, offset, days, hours) in job.tasks {
            let planned = i64::from(*hours) * 100;
            write!(
                lines,
                "\ntask\t{key}-{code}\t{key}\t{code}\t{name}\t{offset}\t{days}\t{planned}"
            )
            .ok();
        }
    }
    let answer = ask("/projects/import", &lines)?;
    Ok(answer
        .lines()
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let (kind, reference, id) = (fields.next()?, fields.next()?, fields.next()?);
            Some((format!("{kind} {reference}"), id.to_owned()))
        })
        .collect())
}

fn report(
    job: &Job,
    day: i64,
    today: i64,
    job_id: &str,
    tasks: &[String],
    crew: &[String],
    ask: &dyn Fn(&str, &str) -> Result<String, Fail>,
) -> Result<(), Fail> {
    let into = day - (today + job.from);
    let report = ask("/daily-reports/save", &format!("{job_id}\n{}", date(day)))?;
    let mut progress = report.clone();
    let mut current = None;
    for (task, (_, _, offset, days, _)) in tasks.iter().zip(job.tasks) {
        if into >= *offset {
            let percent = ((into - offset) * 100 / days).min(100);
            write!(progress, "\n{task}\t{percent}").ok();
            current = Some(task);
        }
    }
    ask("/daily-reports/set-progress", &progress)?;
    if let Some(task) = current {
        let mut hours = report.clone();
        for worker in crew {
            write!(hours, "\n{worker}\t{task}\tregular\t{HOURS_A_DAY}").ok();
        }
        ask("/daily-reports/set-hours", &hours)?;
    }
    ask("/daily-reports/submit", &report)?;
    if today - day > APPROVED_AFTER {
        ask("/daily-reports/approve", &report)?;
    }
    Ok(())
}

fn found(ids: &HashMap<String, String>, kind: &str, reference: &str) -> Result<String, Fail> {
    ids.get(&format!("{kind} {reference}"))
        .cloned()
        .ok_or_else(|| Fail::Store(format!("the seed's import answered no {kind} {reference}")))
}

fn weekday(day: i64) -> i64 {
    (day + 3).rem_euclid(7)
}

fn date(day: i64) -> String {
    let shifted = day + 719_468;
    let era = shifted.div_euclid(146_097);
    let of_era = shifted.rem_euclid(146_097);
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * of_year + 2) / 153;
    let day_of_month = of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day_of_month:02}")
}

#[cfg(test)]
mod tests {
    use super::{date, weekday};

    #[test]
    fn days_since_the_epoch_read_as_their_calendar_day_and_weekday() {
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(date(11_016), "2000-02-29");
        assert_eq!(date(20_794), "2026-12-07");
        assert_eq!(weekday(20_794), 0);
        assert_eq!(weekday(0), 3);
    }
}
