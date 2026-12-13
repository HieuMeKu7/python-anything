use serde::Serialize;

use super::{Reason, Report, Status, UnitReport};
use crate::report::count;
use crate::risks::Severity;

#[derive(Clone, Debug, Serialize)]
pub struct Next {
    pub about: String,
    pub why: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub undecided: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub look_at: Vec<String>,
}

const CLOSE: u32 = 2;
const MAX_REFUSED: usize = 5;
const MAX_LOOK_AT: usize = 5;

fn names(ids: &[String]) -> String {
    ids.iter()
        .map(|id| format!("`{id}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn settled_by(a: &UnitReport, b: &UnitReport) -> &'static str {
    if a.readiness != b.readiness {
        "its higher readiness"
    } else if a.wave != b.wave {
        "its earlier wave"
    } else {
        "name order alone"
    }
}

fn pick(r: &Report, i: usize, u: &UnitReport, next: Option<&UnitReport>) -> Next {
    let mut why = format!(
        "Pick {} of {}: priority {}, readiness {}, {}, status {}",
        i + 1,
        r.start_here.len(),
        u.priority,
        u.readiness,
        count(u.loc, "line"),
        u.status.label()
    );
    if u.seam > 0 {
        why.push_str(&format!(
            ", defines {} of `{}` that can cross the bridge",
            count(u.seam, "public export"),
            u.package
        ));
    }
    if !u.merged.is_empty() {
        why.push_str(&format!(
            ", and takes in {} that it imports in a cycle",
            names(&u.merged)
        ));
    }
    why.push('.');
    let mut undecided = Vec::new();
    let mut look_at = Vec::new();
    if let Some(next) = next
        && super::start_group(u) == super::start_group(next)
    {
        let gap = u.priority.abs_diff(next.priority);
        if gap == 0 {
            undecided.push(format!(
                "Ties with `{}` on priority; it comes first by {}. If the user needs `{}` sooner, \
                 take that one first.",
                next.id,
                settled_by(u, next),
                next.id
            ));
        } else if gap <= CLOSE {
            undecided.push(format!(
                "Within {gap} priority points of `{}`: the scores do not tell them apart. Ask \
                 which the user needs first.",
                next.id
            ));
        }
    }
    if u.status == Status::Caution {
        undecided.push("Status caution: read its risks before you pick it.".into());
    }
    if !u.unresolved_imports.is_empty() {
        undecided.push(format!(
            "Imports it could not follow (aliases or virtual modules), so its dependencies may be \
             incomplete: {}.",
            u.unresolved_imports
                .iter()
                .map(|(file, spec)| format!("`{spec}` in `{file}`"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
        look_at.extend(u.unresolved_imports.iter().map(|(file, _)| file.clone()));
    }
    let unknown: Vec<String> = u
        .external_deps
        .iter()
        .filter(|d| super::crate_for(r.language, d).is_none())
        .cloned()
        .collect();
    if !unknown.is_empty() {
        undecided.push(format!(
            "No {} equivalent is known for {}: find one, or port {} first.",
            super::target(r.language),
            names(&unknown),
            if unknown.len() == 1 { "it" } else { "them" }
        ));
    }
    if u.exports > u.bridgeable {
        undecided.push(format!(
            "{} of {} cannot cross the bridge as declared: `bridge` keeps {} in the original and \
             says why.",
            u.exports - u.bridgeable,
            count(u.exports, "export"),
            if u.exports - u.bridgeable == 1 {
                "it"
            } else {
                "them"
            }
        ));
    }
    if !u.parse_error_files.is_empty() {
        undecided.push(format!(
            "Parse errors in {}: its export list may be incomplete.",
            names(&u.parse_error_files)
        ));
        look_at.extend(u.parse_error_files.iter().cloned());
    }
    look_at.extend(
        u.risks
            .iter()
            .filter(|risk| risk.severity == Severity::High)
            .flat_map(|risk| risk.samples.iter().cloned()),
    );
    let mut seen = std::collections::BTreeSet::new();
    look_at.retain(|l| seen.insert(l.clone()));
    look_at.truncate(MAX_LOOK_AT);
    Next {
        about: u.id.clone(),
        why,
        undecided,
        look_at,
    }
}

pub(super) fn steps(r: &Report) -> Vec<Next> {
    let picks: Vec<&UnitReport> = r
        .start_here
        .iter()
        .filter_map(|id| r.units.iter().find(|u| &u.id == id))
        .collect();
    let mut out: Vec<Next> = picks
        .iter()
        .enumerate()
        .map(|(i, u)| pick(r, i, u, picks.get(i + 1).copied()))
        .collect();
    let mut refused: Vec<_> = r.seam.iter().filter(|item| !item.bridgeable).collect();
    refused.sort_by_key(|item| item.kind != "function");
    for item in refused.iter().take(MAX_REFUSED) {
        out.push(Next {
            about: "seam".into(),
            why: format!(
                "`{}` is public API of `{}` but cannot cross the bridge as declared: {}.",
                item.name,
                item.package,
                item.reason.as_deref().unwrap_or("its signature")
            ),
            undecided: vec![
                "Which data-only function to bridge in its place: one that takes plain values \
                 (strings, numbers, plain objects) and calls it. Agree on its signature with the \
                 user."
                    .into(),
            ],
            look_at: vec![item.at.clone()],
        });
    }
    if refused.len() > MAX_REFUSED {
        out.push(Next {
            about: "seam".into(),
            why: format!(
                "{} more public functions or classes cannot cross the bridge as declared: `seam` \
                 in `--json` lists each with its reason.",
                refused.len() - MAX_REFUSED
            ),
            undecided: Vec::new(),
            look_at: Vec::new(),
        });
    }
    if let Some(scope) = &r.scope {
        for p in &scope.packages {
            if p.planned.starts_with("whole package") {
                out.push(Next {
                    about: "scope".into(),
                    why: format!("`{}` is planned as a {}.", p.name, p.planned),
                    undecided: vec![format!(
                        "Which files of `{}` are its public API: read its package.json and build \
                         config, then narrow the plan with `--include`.",
                        p.name
                    )],
                    look_at: Vec::new(),
                });
            }
        }
        for left in scope
            .left_out
            .iter()
            .filter(|l| l.reason == Reason::NotReached)
        {
            out.push(Next {
                about: "scope".into(),
                why: format!(
                    "{} of `{}` {} left out: its entries do not import {}.",
                    count(left.files, "file"),
                    left.what,
                    if left.files == 1 { "is" } else { "are" },
                    if left.files == 1 { "it" } else { "them" }
                ),
                undecided: vec![
                    "Whether they are loaded at run time (plugins, `require` by a computed name): \
                     if so, plan them with `--include`."
                        .into(),
                ],
                look_at: left.samples.clone(),
            });
        }
    }
    out
}
