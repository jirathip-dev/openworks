# Rights: company role, project membership, named rights by team

## Summary

Decision: Three layers and one hook. The company role says what kind of user you are: an Owner holds every right, a Manager the three core rights (Plan, Approve, Equipment), a Member only what they are given, a Viewer none. A right is given to a team or to one person, by an Owner only, as a plain row with no deny; a person's team is the team their worker record sits in. A Member's rights reach only the projects they are a member of; the project role is a label and gives nothing. A pack lists its own rights, and a host may take a right away from a person but is never asked about one they do not hold.
Slices: (1) the new types, behaviour unchanged; (2) the two tables, the Owner's give and take, pack rights; (3) the host's hook; (4) every planning and equipment action moves to its right; (5) approvals follow their kind's right and their project.
Open questions: two, each with my default. (a) Is the team that carries rights the same team a worker sits in on the crew screen, one per person? Default: yes. (b) After the upgrade a Member can no longer plan or book equipment on their projects until an Owner gives them the right, and nothing is given automatically. Default: yes.

## Files here

- [`adr.md`](adr.md): the question, the options, the decision, its consequences.
- [`shapes.md`](shapes.md): the schema, the types, how a right resolves, the statechart, which operation needs what, which module may call which.

Read at `5ed9170`. No product code was written or run; every sketch below is the shape, not the final spelling.

## How the code reads afterwards

An operation names a word of the role (`needs:`, as today) or a right (`right:`), and scopes its record with the same value:

```rust
/// Issues the draft job order with the body's id and asks for its approval.
pub const ISSUE: Declaration = openworks_core::write!("issue", right: Right::Plan, queries: [GET_SQL, ISSUE_SQL, REQUEST], issue);

fn issue(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let row = order(call.who, tx, call.body.trim(), Right::Plan)?;
    …
}
```

The router refuses a caller who does not hold Plan with `403 needs plan` before the body runs; `order` answers 404 for a Member who holds Plan but is not on that job's project.

A pack declares a right, lists it, and requires it from an operation or an approval kind:

```rust
/// Who may hand a finished job over.
pub const HANDOVER: Right = Right::Pack("example.handover");

/// Hands over the job with the body's id.
pub const HAND_OVER: Declaration = openworks_core::write!("hand-over", right: HANDOVER, queries: [MARK], hand_over);

pub fn pack() -> Pack {
    Pack {
        rights: vec![HANDOVER],
        approvals: vec![Approval { key: "example.handover", needs: HANDOVER, signature: true }],
        mounts: vec![Mount::new("/example", "example").operation(&HAND_OVER, Reach::Org)],
        ..Pack::default()
    }
}
```

`build()` refuses a pack that requires a right no pack listed, or lists one twice.

An Owner gives and takes, one right a call; anyone else gets `403 needs members`:

```
POST /rights/give    team 0193-planning plan
POST /rights/give    person somchai@o.test example.handover
POST /rights/take    team 0193-planning plan
POST /rights/held    →  team 0193-planning plan
                        person somchai@o.test example.handover
```

A screen shows a control when the caller holds the right behind it, so it asks once:

```
POST /rights/mine    →  member
                        plan
                        example.handover
```

A host with a larger permission model of its own narrows, per person and right:

```rust
impl Host for MyHost {
    fn keeps(&self, caller: &Caller, right: Right) -> bool {
        right != Right::Approve || self.may_sign(&caller.person)
    }
}
```

`keeps` is asked only about rights the core already resolved for the caller, so answering `true` to everything gives nothing.

Inside the core the whole rule is one pure function and one lookup:

```rust
let rights = Rights::resolve(role, &declared, &given, &|right| host.keeps(&caller, right));
let who = Who { person, org, role, rights, via };

who.holds(Right::Plan)      // Some(Scope::Own) for a Member given Plan, None for one who was not
who.holds(Word::Settings)   // the role table, as today
```

## The tests, one per layer

All in the new crates/openworks/tests/rights.rs, each through the real router:

| Test | Layer |
|---|---|
| a company role holds its words and rights | company role: the whole table of [`shapes.md`](shapes.md) |
| a member holds a right only on their projects | project membership |
| a project role gives no right | project role: two roles on one project, same answers |
| a team gives its rights to the people in it | team preset |
| an extra gives one person a right | personal extra |
| a viewer holds no right whatever their team | company role over the grants |
| a pack right goes by team and by person and gates an operation | pack rights |
| only an owner gives or takes and the trail says who and when | give and take |
| moving a user into a team with rights is the owner's | the worker's team |
| the schema holds no deny | the two tables have only key columns |
| a host takes a right away and cannot give one | narrowing |

## Slices

One PR per slice, or one PR of five commits; each is green by itself.

1. **Types, behaviour unchanged.** `Right`, `Needs`, `Rights`, `Who.rights`, the `right:` form of the declaration macros, `Approval.needs` as a right, `Fail::Needs` over both. Nothing is given yet, so only the role layer answers: a Manager still approves, a Member still writes on their projects. The scope helper fails closed. The two role-table tests leave the frozen `crates/openworks/tests/router.rs` (lines are only removed there) for the new rights test file.
2. **Give and take.** The migration, the queries, the `/rights` area, sign-in reads what a person was given, `Pack.rights` with the two build refusals, the example pack's right.
3. **The host's hook.** `Host::keeps` and its test.
4. **Planning and equipment move to their rights.** The table of [`shapes.md`](shapes.md); the Owner gate on a worker's team; Today offers an item only to someone who holds what deciding it needs. This is the slice that changes what a Member may do.
5. **Approvals by right and project.** An approval carries its project; deciding needs the kind's right there; pending and recent show a Member only their projects'.

Screens are not here: W29 to W33 read `/rights/mine` and `/rights/held` once their specs are amended.
