use super::millis;
use crate::assessment::Assessment;
use crate::json::Json;

pub fn assessment_lines(assessment: Option<&Assessment>) -> Vec<String> {
    let Some(assessment) = assessment else {
        return vec![
            "Assessment: none, because only TCP without --rate and --buffer fills the line".to_owned(),
        ];
    };
    let grade = match (assessment.grade(), assessment.added_latency) {
        (Some(grade), Some(added)) => {
            format!("Grade {grade}: the load adds {:.1} ms of latency", millis(added))
        }
        _ => "No grade: too few pings were answered under load".to_owned(),
    };
    let verdicts = assessment.verdicts.iter().map(|(need, verdict)| format!("  {:<13} {verdict}", need.name));
    [grade].into_iter().chain(verdicts).collect()
}

pub fn assessment_json(assessment: Option<&Assessment>) -> Json {
    let Some(assessment) = assessment else {
        return Json::Null;
    };
    let mut members = vec![
        ("grade", assessment.grade().map_or(Json::Null, Json::text)),
        (
            "added_latency_ms",
            assessment.added_latency.map_or(Json::Null, |added| Json::rounded(millis(added))),
        ),
    ];
    members.extend(assessment.verdicts.iter().map(|(need, verdict)| (need.key, Json::text(verdict))));
    Json::Object(members)
}
