# ADR: rights by company role, project membership and team

## Summary

Decision: Three layers and one hook. The company role says what kind of user you are: an Owner holds every right, a Manager the three core rights (Plan, Approve, Equipment), a Member only what they are given, a Viewer none. A right is given to a team or to one person, by an Owner only, as a plain row with no deny; a person's team is the team their worker record sits in. A Member's rights reach only the projects they are a member of; the project role is a label and gives nothing. A pack lists its own rights, and a host may take a right away from a person but is never asked about one they do not hold.
Slices: (1) the new types, behaviour unchanged; (2) the two tables, the Owner's give and take, pack rights; (3) the host's hook; (4) every planning and equipment action moves to its right; (5) approvals follow their kind's right and their project.
Open questions: two, each with my default. (a) Is the team that carries rights the same team a worker sits in on the crew screen, one per person? Default: yes. (b) After the upgrade a Member can no longer plan or book equipment on their projects until an Owner gives them the right, and nothing is given automatically. Default: yes.

## The question

Today a role grants five words (`crates/openworks-core/src/who.rs`), and Approve is one of them. One Approve cannot tell a report's approval from a pack's, and planning or equipment cannot be given to a Member without making them a Manager. The issue fixes the model: company role, project role, a few named rights by team or by person, no deny, Owner-only, host narrows only. What is left to decide is where each piece lives so that one person's answer on one project can be read off four facts and nothing else.

Two things in the code as it stands shape the answer:

- A Member already writes everything on their own projects: `Word::Write` covers a report's hours and a job's whole plan alike. The core's first design (`docs/architecture/core/shapes.md`, the role table) kept those apart, as Report and Plan. Plan as a right puts that line back.
- The scope helper `reaching` answers "every project" for a word the caller does not hold. It is safe today only because the router refuses first. With rights checked inside handlers it must refuse by itself.

## Options

### 1. What a team is

| | Option | For | Against |
|---|---|---|---|
| A | **The team a worker sits in** (`works.teams` through `works.workers.team_id`); a person's team is their worker's | One meaning of "team", one act to put someone in it, no new membership table; one team per person is exactly "a preset, plus extras" | Moving a user's worker between teams can now give or take rights, so that save needs a gate; a user with no worker record has no team |
| B | A team column on the member, or a table of users per team | No gate in the worker save; sign-in reads members only | Two ways to be in a team (as a worker, as a user) that drift apart; the crew screen cannot say what a team's people hold |
| C | Rights on the project role | "What you do on this job" would carry the right | A third holder beside team and person, and rights that differ per project: the per-record grants the issue rules out |

**A.** The gate is one rule, stated once: a save that changes the rights a person holds is the Owner's.

### 2. How a right is typed

| | Option | For | Against |
|---|---|---|---|
| A | Grow `Word` to hold Plan, Equipment and a pack's key | Smallest diff | A role word and a grantable right are one type, so "give Read to a team" can be written |
| B | **`Word` for the role, `Right` for what is given, `Needs` over both** | The type says which layer answers; a pack can build only `Right::Pack` | Every `needs()` reader takes the new type once |
| C | Strings everywhere | Nothing to change in the core for a pack | A typo is a right nobody holds, found in production |

**B.**

### 3. How a host narrows

| | Option | For | Against |
|---|---|---|---|
| A | The host returns the caller's rights | Simple to call | It can return more than the core resolved |
| B | **The core asks `keeps(caller, right)` for each right it resolved** | Widening is not expressible: the answer is only ever used to drop | One call per held right per request |
| C | A scope on `Caller` | No trait change | Says nothing about a single right |

**B.** Per operation the host already has `Reach::Off`.

### 4. How a grant is logged

Every write already leaves an audit row (who, operation, when) and an event (operation, body). Give and take are two writes whose body is the grant itself, so the trail is the log of grants and removals alike. A `given_by` column would cover grants only and say the same thing twice; a "replace the whole set" operation would log the new set and hide what changed. Neither is added.

## The decision

1. **Company role.** The role table keeps Read, Write, Members and Settings as today. Approve leaves it. An Owner holds every declared right; a Manager the core's three; a Member none by role; a Viewer none at all, whatever they are given.
2. **Project membership is the scope.** A right a Member holds reaches the projects they are a member of, by the same clause that scopes their reads today. A Manager's and an Owner's reach every project. The project role is not read.
3. **Rights are rows.** `works.team_rights` and `works.member_rights`: a key and a right, nothing else. A row means "holds"; there is no column that could say "does not". A person's given rights are their team's plus their own.
4. **Only an Owner gives.** `/rights/give` and `/rights/take` need Members, which only an Owner holds and which is never offered to an assistant. A worker save that changes what a person holds (ties or unties a user, or moves a user's worker, where either team holds a right) needs Members too.
5. **A pack declares rights** in `Pack.rights`, under its own key. The core's three are fixed. An operation or an approval kind may need any declared right; `build()` refuses one that needs an undeclared right.
6. **A host narrows** through `Host::keeps`, asked only about held rights.
7. **Fail closed.** The router checks the declared need before the body runs, as today. A handler that scopes a record by a need the caller does not hold gets a refusal, not "every project". A stored right no pack declares resolves to nothing.
8. **What scopes.** A project's records (project, job, task, plan, seat, report, job order, an approval on a project) are scoped by membership. A company's records (client, site, worker, team, the equipment list with its bookings, templates, setup lists) are not: holding the right is enough. So Equipment reaches every booking, and a store keeper need not join every project.

The shapes, the role table, the statechart and the operation table are in [`shapes.md`](shapes.md).

## Consequences

- **A Member loses planning and equipment writes** on their projects when slice 4 lands, until an Owner gives Plan or Equipment. No migration gives anything: a wrong guess would be a grant nobody made. A Manager, an Owner and a Viewer do what they did. The demo's seed gives its teams rights.
- **A Manager does not hold a pack's right** until given it. Money rights are pack rights, so a Manager sees no margin by being a Manager.
- **A Member can approve**, once given Approve, and only on their projects. That needs approvals to know their project (slice 5); one with no project is decided only by someone who reaches every project.
- **The public surface changes**: `Word::Approve` goes, `Declaration::needs()` and `Fail::Needs` carry `Needs`, `Approval.needs` is a `Right`, `Who` and `Pack` gain a field. No release is tagged yet; the surface gate decides whether the version moves.
- **One more query per request** at sign-in. Nothing is cached, so a removal holds from the caller's next request.
- **One team per person.** Someone who needs their team's rights and one more gets an extra. Someone who must lose one right of their team moves team or the team loses it; there is no per-person removal.
- **Rights do not differ per project.** A person who plans on one of their projects plans on all of them.
- **Not decided here:** the screens; whether a Member who adds a project is put on it (today they are not, and do not reach it afterwards); a company's own approval kind naming a right other than Approve.

## `.drover/arch.toml`

No line changes. This converts no hot file: every new file lands in a folder that is already collected (the migrations, the database crate's queries, the core's source, the app's areas and tests), and the one frozen file it touches, the router's tests, only loses lines.
