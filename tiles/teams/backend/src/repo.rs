//! The queries of the `teams` module. Its tables are in the schema `teams`.

use std::collections::{HashMap, HashSet};

use skali_module_api::serde::Serialize;
use skali_module_api::sqlx::{self, PgConnection, PgPool, Row};
use skali_module_api::{ListedUser, UserId};

use crate::changes::{Changes, Linked};
use crate::coaches::{Coach, Reading};
use crate::links::{name_key, Names, Why};
use crate::list::Listed;
use crate::practices::Practice;
use crate::source::Source;

/// What is stored of a team that the list is compared with.
pub struct Stored {
    pub name: String,
    pub group: String,
    /// An admin removed it: a sync leaves it out.
    pub removed: bool,
    /// An earlier sync did not find it on the list.
    pub delisted: bool,
    /// Its place in the list it was last on.
    pub position: i32,
}

/// A team as everyone with access to it sees it: nothing says where an entry
/// comes from.
#[derive(Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Team {
    pub name: String,
    /// The heading it is listed under; empty when there is none.
    pub group: String,
    pub coaches: Vec<Coach>,
    /// From Monday to Sunday.
    pub practices: Vec<Practice>,
}

/// A team as an admin sees it: with its `id`, and whether it is shown.
#[derive(Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct AdminTeam {
    pub id: i64,
    /// `active`, `delisted` or `removed`.
    pub status: String,
    /// Added by hand, not read from the source.
    pub manual: bool,
    /// The heading it is listed under; empty when there is none.
    pub group: String,
    pub name: String,
    pub coaches: Vec<AdminEntry<LinkedCoach>>,
    /// From Monday to Sunday.
    pub practices: Vec<AdminEntry<Practice>>,
    /// The path of its page; none for a manual team.
    #[serde(skip)]
    pub path: Option<String>,
    /// Its place in the list it was last on.
    #[serde(skip)]
    pub position: i32,
}

/// A coach as an admin sees them: with the user they are linked to.
#[derive(Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct LinkedCoach {
    #[serde(flatten)]
    pub coach: Coach,
    /// It has no name of its own: `coach.name` is the user's, once
    /// [`crate::api::all_teams`] has looked it up.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub from_user: bool,
    #[serde(skip)]
    pub user_id: Option<UserId>,
    /// The link was taken away by hand.
    #[serde(skip)]
    pub unlinked: bool,
    /// The account behind `user_id`, once it is looked up.
    pub user: Option<ListedUser>,
}

/// A coach or practice as an admin sees it: with its `id`, which a sync
/// changes for a crawled one, and where it comes from.
#[derive(Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct AdminEntry<T> {
    pub id: i64,
    /// Added by hand, not read from the source.
    pub manual: bool,
    #[serde(flatten)]
    pub entry: T,
}

impl AdminTeam {
    /// What everyone with access sees of it.
    pub fn shown(self) -> Team {
        Team {
            name: self.name,
            group: self.group,
            coaches: self
                .coaches
                .into_iter()
                .map(|coach| coach.entry.coach)
                .collect(),
            practices: self.practices.into_iter().map(|one| one.entry).collect(),
        }
    }
}

/// Every team, the crawled ones in the order of the team list. A manual team
/// follows the last listed team of its group; then come the manual teams of a
/// group of their own, and last every team under no heading.
pub async fn all(db: &PgPool) -> Result<Vec<AdminTeam>, sqlx::Error> {
    // One snapshot, so that a sync that stores meanwhile is not half seen
    let mut transaction = db.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .execute(&mut *transaction)
        .await?;
    let teams = sqlx::query(
        "SELECT t.id, t.name, group_heading, t.status, t.origin = 'manual' AS manual,
             t.source_ref, t.position
         FROM teams.team t
         LEFT JOIN (
             SELECT group_heading, max(position) AS last FROM teams.team
             WHERE origin = 'svenskalag' AND status = 'active'
             GROUP BY group_heading
         ) listed USING (group_heading)
         ORDER BY group_heading = '',
             CASE t.origin WHEN 'manual' THEN listed.last ELSE t.position END,
             t.origin = 'manual', group_heading, t.position, t.name, t.id",
    )
    .fetch_all(&mut *transaction)
    .await?;
    // Those added by hand after those of the page
    let mut coaches: HashMap<i64, Vec<AdminEntry<LinkedCoach>>> = HashMap::new();
    for row in sqlx::query(
        "SELECT id, team_id, name, role, user_id, unlinked, origin = 'manual' AS manual
         FROM teams.coach ORDER BY manual, position, id",
    )
    .fetch_all(&mut *transaction)
    .await?
    {
        let name: Option<String> = row.try_get("name")?;
        coaches
            .entry(row.try_get("team_id")?)
            .or_default()
            .push(AdminEntry {
                id: row.try_get("id")?,
                manual: row.try_get("manual")?,
                entry: LinkedCoach {
                    from_user: name.is_none(),
                    coach: Coach {
                        name: name.unwrap_or_default(),
                        role: row.try_get("role")?,
                    },
                    user_id: row.try_get("user_id")?,
                    unlinked: row.try_get("unlinked")?,
                    user: None,
                },
            });
    }
    let mut practices: HashMap<i64, Vec<AdminEntry<Practice>>> = HashMap::new();
    for row in sqlx::query(
        "SELECT id, team_id, weekday, to_char(starts_at, 'HH24:MI') AS starts_at,
                to_char(ends_at, 'HH24:MI') AS ends_at, venue, note,
                origin = 'manual' AS manual
         FROM teams.practice p ORDER BY weekday, p.starts_at, manual, position, id",
    )
    .fetch_all(&mut *transaction)
    .await?
    {
        practices
            .entry(row.try_get("team_id")?)
            .or_default()
            .push(AdminEntry {
                id: row.try_get("id")?,
                manual: row.try_get("manual")?,
                entry: Practice {
                    weekday: u8::try_from(row.try_get::<i16, _>("weekday")?)
                        .map_err(|error| sqlx::Error::Decode(Box::new(error)))?,
                    starts_at: row.try_get("starts_at")?,
                    ends_at: row.try_get("ends_at")?,
                    venue: row.try_get("venue")?,
                    note: row.try_get("note")?,
                },
            });
    }
    transaction.commit().await?;
    teams
        .into_iter()
        .map(|row| {
            let id: i64 = row.try_get("id")?;
            Ok(AdminTeam {
                id,
                status: row.try_get("status")?,
                manual: row.try_get("manual")?,
                name: row.try_get("name")?,
                group: row.try_get("group_heading")?,
                coaches: coaches.remove(&id).unwrap_or_default(),
                practices: practices.remove(&id).unwrap_or_default(),
                path: row.try_get("source_ref")?,
                position: row.try_get("position")?,
            })
        })
        .collect()
}

/// Adds a manual team and gives its `id`.
pub async fn add(db: &PgPool, name: &str, group: &str) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO teams.team (name, origin, group_heading)
         VALUES ($1, 'manual', $2) RETURNING id",
    )
    .bind(name)
    .bind(group)
    .fetch_one(db)
    .await
}

/// How a change of a team went.
pub enum Change {
    Done,
    /// It is read from the source, and is corrected there.
    Crawled,
    Unknown,
}

/// Gives a manual team this name and group.
pub async fn change(db: &PgPool, id: i64, name: &str, group: &str) -> Result<Change, sqlx::Error> {
    let done = sqlx::query(
        "UPDATE teams.team SET name = $2, group_heading = $3
         WHERE id = $1 AND origin = 'manual'",
    )
    .bind(id)
    .bind(name)
    .bind(group)
    .execute(db)
    .await?;
    if done.rows_affected() > 0 {
        return Ok(Change::Done);
    }
    Ok(match exists(db, id).await? {
        true => Change::Crawled,
        false => Change::Unknown,
    })
}

async fn exists(db: &PgPool, id: i64) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM teams.team WHERE id = $1)")
        .bind(id)
        .fetch_one(db)
        .await
}

/// What taking a team away did.
pub enum Removal {
    /// A crawled team: it keeps what it has, and is shown to nobody but admins.
    Removed,
    /// A manual team: it is gone for good.
    Deleted,
    Unknown,
}

/// Takes away a team. No sync brings a manual one back, so it is deleted.
pub async fn remove(db: &PgPool, id: i64) -> Result<Removal, sqlx::Error> {
    let deleted = sqlx::query("DELETE FROM teams.team WHERE id = $1 AND origin = 'manual'")
        .bind(id)
        .execute(db)
        .await?;
    if deleted.rows_affected() > 0 {
        return Ok(Removal::Deleted);
    }
    let removed = sqlx::query("UPDATE teams.team SET status = 'removed' WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(match removed.rows_affected() {
        0 => Removal::Unknown,
        _ => Removal::Removed,
    })
}

/// How keeping a delisted team went.
pub enum Keep {
    Done,
    NotDelisted,
    Unknown,
}

/// Makes a delisted team a manual one with its coaches and practices, and
/// active. It loses its tie to the page, so a team with the same path is
/// imported anew.
pub async fn keep(db: &PgPool, id: i64) -> Result<Keep, sqlx::Error> {
    let mut transaction = db.begin().await?;
    let kept = sqlx::query(
        "UPDATE teams.team SET origin = 'manual', status = 'active', source_ref = NULL,
             position = 0, last_read = NULL
         WHERE id = $1 AND origin = 'svenskalag' AND status = 'delisted'",
    )
    .bind(id)
    .execute(&mut *transaction)
    .await?;
    if kept.rows_affected() == 0 {
        return Ok(match exists(db, id).await? {
            true => Keep::NotDelisted,
            false => Keep::Unknown,
        });
    }
    // Those of the page stay before those added by hand, in their order
    sqlx::query(
        "UPDATE teams.coach SET origin = 'manual', position = position -
             (SELECT count(*)::integer FROM teams.coach WHERE team_id = $1)
         WHERE team_id = $1 AND origin = 'svenskalag'",
    )
    .bind(id)
    .execute(&mut *transaction)
    .await?;
    sqlx::query("UPDATE teams.practice SET origin = 'manual' WHERE team_id = $1")
        .bind(id)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(Keep::Done)
}

/// How a restore went.
pub enum Restore {
    Done,
    NotRemoved,
    Unknown,
}

/// Makes a removed team active again, with what it has.
pub async fn restore(db: &PgPool, id: i64) -> Result<Restore, sqlx::Error> {
    let done =
        sqlx::query("UPDATE teams.team SET status = 'active' WHERE id = $1 AND status = 'removed'")
            .bind(id)
            .execute(db)
            .await?;
    if done.rows_affected() > 0 {
        return Ok(Restore::Done);
    }
    Ok(match exists(db, id).await? {
        true => Restore::NotRemoved,
        false => Restore::Unknown,
    })
}

/// The source, if one is saved.
pub async fn load(db: &PgPool) -> Result<Option<Source>, sqlx::Error> {
    let Some(row) = sqlx::query("SELECT * FROM teams.source")
        .fetch_optional(db)
        .await?
    else {
        return Ok(None);
    };
    Ok(Some(Source {
        address: row.try_get("address")?,
        coach_headings: row.try_get("coach_headings")?,
        other_headings: row.try_get("other_headings")?,
        pause_ms: u32::try_from(row.try_get::<i64, _>("pause_ms")?)
            .map_err(|error| sqlx::Error::Decode(Box::new(error)))?,
    }))
}

/// How many active teams are read from the source: those a sync of another
/// website would delist.
pub async fn crawled_count(db: &PgPool) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT count(*) FROM teams.team WHERE origin = 'svenskalag' AND status = 'active'",
    )
    .fetch_one(db)
    .await
}

/// Saves the source, or replaces the one there was.
pub async fn save(db: &PgPool, source: &Source) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO teams.source (kind, address, coach_headings, other_headings, pause_ms)
         VALUES ('svenskalag', $1, $2, $3, $4)
         ON CONFLICT (only_one) DO UPDATE SET
             (address, coach_headings, other_headings, pause_ms, updated_at) =
             (EXCLUDED.address, EXCLUDED.coach_headings, EXCLUDED.other_headings,
              EXCLUDED.pause_ms, now())",
    )
    .bind(&source.address)
    .bind(&source.coach_headings)
    .bind(&source.other_headings)
    .bind(i64::from(source.pause_ms))
    .execute(db)
    .await?;
    Ok(())
}

/// Each team read from the source, by the path of its page.
pub async fn crawled(db: &PgPool) -> Result<HashMap<String, Stored>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT source_ref, name, group_heading, status, position FROM teams.team
         WHERE origin = 'svenskalag'",
    )
    .fetch_all(db)
    .await?;
    rows.into_iter()
        .map(|row| {
            let status: String = row.try_get("status")?;
            let stored = Stored {
                name: row.try_get("name")?,
                group: row.try_get("group_heading")?,
                removed: status == "removed",
                delisted: status == "delisted",
                position: row.try_get("position")?,
            };
            Ok((row.try_get("source_ref")?, stored))
        })
        .collect()
}

/// The names of the coaches from their page, of the teams that have any, by
/// the team's path.
pub async fn coached(db: &PgPool) -> Result<HashMap<String, Vec<String>>, sqlx::Error> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT t.source_ref, c.name FROM teams.coach c JOIN teams.team t ON t.id = c.team_id
         WHERE t.source_ref IS NOT NULL AND c.origin = 'svenskalag'",
    )
    .fetch_all(db)
    .await?;
    let mut coached: HashMap<String, Vec<String>> = HashMap::new();
    for (path, name) in rows {
        coached.entry(path).or_default().push(name);
    }
    Ok(coached)
}

/// The paths of the teams that have practices from their page.
pub async fn practised(db: &PgPool) -> Result<HashSet<String>, sqlx::Error> {
    let paths: Vec<String> = sqlx::query_scalar(
        "SELECT t.source_ref FROM teams.team t
         WHERE t.source_ref IS NOT NULL AND EXISTS (
             SELECT 1 FROM teams.practice p
             WHERE p.team_id = t.id AND p.origin = 'svenskalag')",
    )
    .fetch_all(db)
    .await?;
    Ok(paths.into_iter().collect())
}

/// Stores the teams of the list, in its order, with what was read of each
/// one's page and what the run changes, and links the coaches it can to the
/// users of `names`. Gives those it linked. A team that is there keeps its `id`,
/// and a delisted one is active again. Those the run delists keep what they
/// have, and so do the coaches and practices of one whose page was not read,
/// and of one that was removed, also while the sync was going.
pub async fn store(
    db: &PgPool,
    run: i64,
    teams: &[Listed],
    pages: &[Option<Reading>],
    changes: &mut Changes,
    names: &Names,
) -> Result<Vec<Linked>, sqlx::Error> {
    let mut transaction = db.begin().await?;
    let mut ids = HashMap::new();
    for ((position, team), page) in (0_i32..).zip(teams).zip(pages) {
        let row = sqlx::query(
            "INSERT INTO teams.team (name, origin, source_ref, group_heading, position)
             VALUES ($1, 'svenskalag', $2, $3, $4)
             ON CONFLICT (source_ref) DO UPDATE SET
                 (name, group_heading, position) =
                 (EXCLUDED.name, EXCLUDED.group_heading, EXCLUDED.position),
                 status = CASE teams.team.status
                     WHEN 'delisted' THEN 'active' ELSE teams.team.status END
             RETURNING id, status",
        )
        .bind(&team.name)
        .bind(&team.path)
        .bind(&team.group)
        .bind(position)
        .fetch_one(&mut *transaction)
        .await?;
        // Looked at now, with the row locked: it may have been removed since
        // the sync read which teams are
        if row.try_get::<String, _>("status")? == "removed" {
            continue;
        }
        let id: i64 = row.try_get("id")?;
        ids.insert(team.path.as_str(), id);
        if let Some(read) = page {
            store_coaches(&mut transaction, id, &read.coaches).await?;
            store_practices(&mut transaction, id, &read.practices).await?;
            store_unread(&mut transaction, run, id, &read.unread).await?;
        }
    }
    // Only one that is still active: an admin may have removed it meanwhile
    for team in &changes.delisted {
        let id: Option<i64> = sqlx::query_scalar(
            "UPDATE teams.team SET status = 'delisted'
             WHERE source_ref = $1 AND status = 'active' RETURNING id",
        )
        .bind(&team.path)
        .fetch_optional(&mut *transaction)
        .await?;
        if let Some(id) = id {
            ids.insert(team.path.as_str(), id);
        }
    }
    for (kind, path) in changes.by_kind() {
        // Nothing is said of a team that was removed meanwhile
        let Some(id) = ids.get(path) else { continue };
        sqlx::query("INSERT INTO teams.run_team (run_id, team_id, kind) VALUES ($1, $2, $3)")
            .bind(run)
            .bind(id)
            .bind(kind)
            .execute(&mut *transaction)
            .await?;
    }
    let linked = link(&mut transaction, run, changes, names).await?;
    transaction.commit().await?;
    Ok(linked)
}

/// Links the coaches from the pages of the active teams that have no user and
/// were not unlinked by hand, and keeps with the run the names it could not.
async fn link(
    db: &mut PgConnection,
    run: i64,
    changes: &mut Changes,
    names: &Names,
) -> Result<Vec<Linked>, sqlx::Error> {
    let rows: Vec<(i64, i64, String, String)> = sqlx::query_as(
        "SELECT c.id, t.id, t.name, c.name FROM teams.coach c
         JOIN teams.team t ON t.id = c.team_id
         WHERE c.origin = 'svenskalag' AND t.status = 'active'
             AND c.user_id IS NULL AND NOT c.unlinked
         ORDER BY t.position, t.id, c.position",
    )
    .fetch_all(&mut *db)
    .await?;
    let coaches = rows.into_iter().map(|(id, team_id, team, coach)| Linked {
        id,
        team_id,
        team,
        coach,
        user: None,
        manual: false,
        unlinked: false,
    });
    let mut coaches: Vec<Linked> = coaches.collect();
    changes.link(&mut coaches, names);
    let mut linked = Vec::new();
    for coach in coaches {
        if coach.user.is_none() {
            continue;
        }
        // Not one that was linked or unlinked by hand just now
        let done = sqlx::query(
            "UPDATE teams.coach SET user_id = $2
             WHERE id = $1 AND user_id IS NULL AND NOT unlinked",
        )
        .bind(coach.id)
        .bind(coach.user)
        .execute(&mut *db)
        .await?;
        if done.rows_affected() > 0 {
            linked.push(coach);
        }
    }
    for (position, one) in (0_i32..).zip(&changes.not_linked) {
        sqlx::query(
            "INSERT INTO teams.run_unlinked (run_id, team_id, position, name, several)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(run)
        .bind(one.team_id)
        .bind(position)
        .bind(&one.coach)
        .bind(one.why == Why::SeveralUsers)
        .execute(&mut *db)
        .await?;
    }
    Ok(linked)
}

/// Replaces the coaches that a team's page gave with those it gives now. One
/// whose name is still there keeps their link to a user, or that it was taken
/// away by hand.
async fn store_coaches(
    db: &mut PgConnection,
    team: i64,
    coaches: &[Coach],
) -> Result<(), sqlx::Error> {
    // What is returned is as the rows were when they went, so a link made
    // while the sync was going is kept too
    let before: Vec<(String, Option<UserId>, bool)> = sqlx::query_as(
        "DELETE FROM teams.coach WHERE team_id = $1 AND origin = 'svenskalag'
         RETURNING name, user_id, unlinked",
    )
    .bind(team)
    .fetch_all(&mut *db)
    .await?;
    let links: HashMap<String, (Option<UserId>, bool)> = before
        .into_iter()
        .map(|(name, user, unlinked)| (name_key(&name), (user, unlinked)))
        .collect();
    for (position, coach) in (0_i32..).zip(coaches) {
        let (user, unlinked) = links
            .get(&name_key(&coach.name))
            .copied()
            .unwrap_or_default();
        sqlx::query(
            "INSERT INTO teams.coach
                 (team_id, name, role, origin, position, user_id, unlinked)
             VALUES ($1, $2, $3, 'svenskalag', $4, $5, $6)",
        )
        .bind(team)
        .bind(&coach.name)
        .bind(&coach.role)
        .bind(position)
        .bind(user)
        .bind(unlinked)
        .execute(&mut *db)
        .await?;
    }
    sqlx::query("UPDATE teams.team SET last_read = now() WHERE id = $1")
        .bind(team)
        .execute(&mut *db)
        .await?;
    Ok(())
}

/// Replaces the practices that a team's page gave with those it gives now.
async fn store_practices(
    db: &mut PgConnection,
    team: i64,
    practices: &[Practice],
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM teams.practice WHERE team_id = $1 AND origin = 'svenskalag'")
        .bind(team)
        .execute(&mut *db)
        .await?;
    for (position, practice) in (0_i32..).zip(practices) {
        sqlx::query(
            "INSERT INTO teams.practice
                 (team_id, weekday, starts_at, ends_at, venue, note, origin, position)
             VALUES ($1, $2, $3::time, $4::time, $5, $6, 'svenskalag', $7)",
        )
        .bind(team)
        .bind(i16::from(practice.weekday))
        .bind(&practice.starts_at)
        .bind(&practice.ends_at)
        .bind(&practice.venue)
        .bind(&practice.note)
        .bind(position)
        .execute(&mut *db)
        .await?;
    }
    Ok(())
}

/// Keeps with the run the lines of a team's page that it could not read.
async fn store_unread(
    db: &mut PgConnection,
    run: i64,
    team: i64,
    lines: &[String],
) -> Result<(), sqlx::Error> {
    for (position, line) in (0_i32..).zip(lines) {
        sqlx::query(
            "INSERT INTO teams.unread_line (run_id, team_id, position, line)
             VALUES ($1, $2, $3, $4)",
        )
        .bind(run)
        .bind(team)
        .bind(position)
        .bind(line)
        .execute(&mut *db)
        .await?;
    }
    Ok(())
}
