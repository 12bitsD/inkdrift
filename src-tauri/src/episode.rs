use crate::models::RunRecord;
use uuid::Uuid;

// The long-running episode state machine, extracted from the Runner so the
// round loop and its prompt building are testable without a store.

pub(crate) const ANIMATION_HINT: &str = "Animation is welcome: use SMIL (animate, animateTransform, animateMotion, set) for motion. No scripts, no external resources, no CSS keyframes.";
const EPISODE_REFINE_INSTRUCTION: &str = "You are refining your previous SVG. A copy of it is included below. First critique it honestly and concretely (composition, expressiveness, technical quality, adherence to the original brief), then output one improved self-contained SVG that fixes the weaknesses you found. Keep what already works. Return only the SVG code, without Markdown fences or explanation.";
// The long-running episode state machine. One round = one real model call,
// persisted immediately by the caller before the next round starts. Failure
// stops the episode. Cancel keeps every round completed before the cancel
// was observed — including a paid round that lands between the last cancel
// check and its save — and forbids any further write afterwards; no lock is
// needed because that window only ever keeps real, persisted results. A run
// id is listed only after on_round persisted it, and any on_round error
// aborts the whole episode with Err — no dangling ids, no more paid rounds.
pub(crate) fn episode_loop(
    max_rounds: u32,
    brief: &str,
    is_cancelled: impl Fn() -> bool,
    mut run_round: impl FnMut(&str, u32) -> Result<RunRecord, String>,
    mut on_round: impl FnMut(u32, &RunRecord) -> Result<(), String>,
) -> Result<(String, Vec<Uuid>), String> {
    let mut round_run_ids = Vec::new();
    let mut previous_svg: Option<String> = None;
    for round_index in 1..=max_rounds {
        if is_cancelled() {
            return Ok(("cancelled".to_owned(), round_run_ids));
        }
        let prompt = build_round_prompt(brief, previous_svg.as_deref());
        let record = match run_round(&prompt, round_index) {
            Ok(record) => record,
            Err(error) => {
                eprintln!("episode round failed: {error}");
                return Ok(("failed".to_owned(), round_run_ids));
            }
        };
        if is_cancelled() {
            return Ok(("cancelled".to_owned(), round_run_ids));
        }
        on_round(round_index, &record)?;
        round_run_ids.push(record.meta.id);
        if record.meta.status != "succeeded" {
            let status = if record.meta.status == "cancelled" {
                "cancelled"
            } else {
                "failed"
            };
            return Ok((status.to_owned(), round_run_ids));
        }
        previous_svg = record.svg.clone();
    }
    Ok(("succeeded".to_owned(), round_run_ids))
}

fn build_round_prompt(brief: &str, previous_svg: Option<&str>) -> String {
    match previous_svg {
        None => brief.to_owned(),
        Some(svg) => format!(
            "Original brief: {brief}\n\n{EPISODE_REFINE_INSTRUCTION}\n\n<previous-svg>\n{svg}\n</previous-svg>"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::worker::testutil::record;
    use std::sync::Mutex;

    #[test]
    fn episode_loop_runs_every_round_and_refines() {
        let prompts: Mutex<Vec<String>> = Mutex::new(Vec::new());
        let rounds: Mutex<Vec<u32>> = Mutex::new(Vec::new());
        let (status, ids) = episode_loop(
            3,
            "brief",
            || false,
            |prompt, index| {
                prompts.lock().unwrap().push(prompt.to_owned());
                rounds.lock().unwrap().push(index);
                Ok(record(Uuid::new_v4(), "succeeded"))
            },
            |_, _| Ok(()),
        )
        .unwrap();
        assert_eq!(status, "succeeded");
        assert_eq!(ids.len(), 3);
        assert_eq!(*rounds.lock().unwrap(), vec![1, 2, 3]);
        let prompts = prompts.lock().unwrap();
        assert_eq!(prompts[0], "brief");
        assert!(prompts[1].contains("<previous-svg>"));
        assert!(prompts[1].contains("Original brief: brief"));
        assert!(prompts[2].contains("</previous-svg>"));
    }

    #[test]
    fn episode_loop_cancel_keeps_completed_rounds() {
        let saved = std::cell::Cell::new(0_u32);
        let (status, ids) = episode_loop(
            5,
            "brief",
            || saved.get() >= 2,
            |_, _| Ok(record(Uuid::new_v4(), "succeeded")),
            |_, _| {
                saved.set(saved.get() + 1);
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(status, "cancelled");
        assert_eq!(ids.len(), 2);
    }

    #[test]
    fn episode_loop_persistence_failure_aborts_with_err() {
        let ran = std::cell::Cell::new(0_u32);
        let saved = std::cell::Cell::new(0_u32);
        let error = episode_loop(
            5,
            "brief",
            || false,
            |_, _| {
                ran.set(ran.get() + 1);
                Ok(record(Uuid::new_v4(), "succeeded"))
            },
            |index, _| {
                saved.set(saved.get() + 1);
                if index == 2 {
                    Err("disk full".to_owned())
                } else {
                    Ok(())
                }
            },
        )
        .unwrap_err();
        assert_eq!(error, "disk full");
        // Round 2's id is not published (its save failed) and no further
        // paid round runs.
        assert_eq!(ran.get(), 2);
        assert_eq!(saved.get(), 2);
    }

    #[test]
    fn episode_loop_cancel_after_save_keeps_exactly_persisted_ids() {
        // Cancel lands while on_round (the save step) runs: the round that
        // was persisted stays listed, the next round never starts, and no
        // write happens after the cancel is observed.
        let cancelled = std::cell::Cell::new(false);
        let saves = std::cell::Cell::new(0_u32);
        let (status, ids) = episode_loop(
            5,
            "brief",
            || cancelled.get(),
            |_, _| Ok(record(Uuid::new_v4(), "succeeded")),
            |_, _| {
                saves.set(saves.get() + 1);
                cancelled.set(true);
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(status, "cancelled");
        assert_eq!(ids.len(), 1);
        assert_eq!(saves.get(), 1);
    }

    #[test]
    fn episode_loop_failure_stops() {
        let (status, ids) = episode_loop(
            5,
            "brief",
            || false,
            |_, index| {
                if index == 2 {
                    Ok(record(Uuid::new_v4(), "failed"))
                } else {
                    Ok(record(Uuid::new_v4(), "succeeded"))
                }
            },
            |_, _| Ok(()),
        )
        .unwrap();
        assert_eq!(status, "failed");
        assert_eq!(ids.len(), 2);
    }

    #[test]
    fn episode_loop_cancelled_before_round_stops() {
        let (status, ids) = episode_loop(
            5,
            "brief",
            || true,
            |_, _| Ok(record(Uuid::new_v4(), "succeeded")),
            |_, _| Ok(()),
        )
        .unwrap();
        assert_eq!(status, "cancelled");
        assert!(ids.is_empty());
    }
}
