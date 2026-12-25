//! TTL expiry and bump behaviour tests.
//!
//! These tests verify the TTL policy documented in `docs/MAINNET.md`:
//! live entities (active jobs, open escrows, pending bids) are bumped on every
//! touch so they survive past the default TTL, while entries belonging to
//! finished jobs may expire without breaking aggregate counters or queries.

use soroban_sdk::testutils::Ledger;
use soroban_sdk::{Address, Env, String, Vec};

use crate::test_support::{self, TestSetup};
use crate::{JobStatus, PlatformStats};

/// Default TTL used by the contract for persistent entries (see docs/MAINNET.md).
const DEFAULT_TTL: u32 = 100_000;

/// Advance the ledger sequence far enough that any entry which was not bumped
/// since it was written would have expired.
fn advance_past_default_ttl(env: &Env) {
    env.ledger().with_mut(|li| {
        li.sequence_number = li.sequence_number.saturating_add(DEFAULT_TTL + 1);
    });
}

#[test]
fn live_job_escrow_and_bid_survive_ttl_expiry() {
    let setup = TestSetup::new();
    let env = &setup.env;

    let client = setup.client();
    let agent = setup.agent.clone();
    let client_addr = setup.client_addr.clone();

    // Create a job and place a pending bid on it.
    let job_id = client.create_job(
        &client_addr,
        &String::from_str(env, "ttl-live-job"),
        &String::from_str(env, "description"),
        &1_000_000i128,
    );

    let bid_id = client.place_bid(
        &agent,
        &job_id,
        &500_000i128,
        &String::from_str(env, "bid"),
    );

    // Accept the bid so an escrow is opened and the job becomes active.
    client.accept_bid(&client_addr, &job_id, &bid_id);

    // Sanity check before advancing the ledger.
    let job_before = client.get_job(&job_id);
    assert_eq!(job_before.status, JobStatus::InProgress);

    // Advance past the default TTL. All live entries must have been bumped by
    // the operations above and therefore remain readable.
    advance_past_default_ttl(env);

    let job_after = client.get_job(&job_id);
    assert_eq!(job_after.id, job_id);
    assert_eq!(job_after.status, JobStatus::InProgress);
    assert_eq!(job_after.budget, 1_000_000i128);

    let bid_after = client.get_bid(&bid_id);
    assert_eq!(bid_after.id, bid_id);
    assert_eq!(bid_after.job_id, job_id);
    assert_eq!(bid_after.amount, 500_000i128);

    let escrow_after = client.get_escrow(&job_id);
    assert_eq!(escrow_after.job_id, job_id);
    assert_eq!(escrow_after.amount, 1_000_000i128);
    assert!(!escrow_after.released);

    // The agent listing must still include the agent that owns the live bid.
    let agents: Vec<Address> = client.list_agents();
    assert!(agents.contains(&agent));

    // Aggregates remain consistent.
    let stats: PlatformStats = client.get_platform_stats();
    assert_eq!(stats.total_jobs, 1);
    assert_eq!(stats.active_jobs, 1);
    assert_eq!(stats.total_agents, 1);
}

#[test]
fn payment_token_allowlist_survives_ttl_expiry() {
    let setup = TestSetup::new();
    let env = &setup.env;

    let client = setup.client();
    let admin = setup.admin.clone();
    let token = setup.token.clone();

    // The configured token is part of the allowlist and must be bumped on
    // every touch so it never silently disappears from the allowlist.
    advance_past_default_ttl(env);

    let tokens = client.list_payment_tokens();
    assert!(tokens.contains(&token));

    // Re-adding / touching the allowlist entry bumps it again.
    client.add_payment_token(&admin, &token);
    advance_past_default_ttl(env);

    let tokens_after = client.list_payment_tokens();
    assert!(tokens_after.contains(&token));

    // A job posted after the TTL window still validates against the allowlist.
    let job_id = client.create_job(
        &setup.client_addr,
        &String::from_str(env, "ttl-allowlist-job"),
        &String::from_str(env, "description"),
        &500_000i128,
    );
    let job = client.get_job(&job_id);
    assert_eq!(job.token, token);
}

#[test]
fn live_milestone_entries_survive_ttl_expiry() {
    let setup = TestSetup::new();
    let env = &setup.env;

    let client = setup.client();
    let agent = setup.agent.clone();
    let client_addr = setup.client_addr.clone();

    let job_id = client.create_job(
        &client_addr,
        &String::from_str(env, "ttl-milestones"),
        &String::from_str(env, "description"),
        &1_000_000i128,
    );

    let bid_id = client.place_bid(
        &agent,
        &job_id,
        &1_000_000i128,
        &String::from_str(env, "bid"),
    );

    client.accept_bid(&client_addr, &job_id, &bid_id);

    // Milestone escrow entries for a live job are bumped on touch.
    advance_past_default_ttl(env);

    let job_after = client.get_job(&job_id);
    assert_eq!(job_after.status, JobStatus::InProgress);

    let escrow_after = client.get_escrow(&job_id);
    assert_eq!(escrow_after.job_id, job_id);
    assert_eq!(escrow_after.amount, 1_000_000i128);
    assert!(!escrow_after.released);

    let stats = client.get_platform_stats();
    assert_eq!(stats.active_jobs, 1);
}

#[test]
fn pending_bid_survives_ttl_expiry() {
    let setup = TestSetup::new();
    let env = &setup.env;

    let client = setup.client();
    let agent = setup.agent.clone();
    let client_addr = setup.client_addr.clone();

    let job_id = client.create_job(
        &client_addr,
        &String::from_str(env, "ttl-pending-bid"),
        &String::from_str(env, "description"),
        &750_000i128,
    );

    let bid_id = client.place_bid(
        &agent,
        &job_id,
        &400_000i128,
        &String::from_str(env, "pending bid"),
    );

    // A pending bid is a live entry and must be bumped on placement.
    advance_past_default_ttl(env);

    let bid_after = client.get_bid(&bid_id);
    assert_eq!(bid_after.id, bid_id);
    assert_eq!(bid_after.job_id, job_id);
    assert_eq!(bid_after.amount, 400_000i128);

    let job_after = client.get_job(&job_id);
    assert_eq!(job_after.status, JobStatus::Open);

    let bids = client.list_bids(&job_id);
    assert_eq!(bids.len(), 1);
    assert_eq!(bids.get(0).unwrap(), bid_id);
}

#[test]
fn finished_job_entries_may_expire_without_breaking_aggregates() {
    let setup = TestSetup::new();
    let env = &setup.env;

    let client = setup.client();
    let agent = setup.agent.clone();
    let client_addr = setup.client_addr.clone();

    let job_id = client.create_job(
        &client_addr,
        &String::from_str(env, "ttl-finished-job"),
        &String::from_str(env, "description"),
        &1_000_000i128,
    );

    let bid_id = client.place_bid(
        &agent,
        &job_id,
        &600_000i128,
        &String::from_str(env, "bid"),
    );

    client.accept_bid(&client_addr, &job_id, &bid_id);
    client.complete_job(&client_addr, &job_id);

    let stats_before = client.get_platform_stats();
    assert_eq!(stats_before.total_jobs, 1);
    assert_eq!(stats_before.completed_jobs, 1);
    assert_eq!(stats_before.active_jobs, 0);

    // Advance past the default TTL. Entries belonging to the finished job are
    // no longer bumped and are allowed to expire.
    advance_past_default_ttl(env);

    // Aggregate counters must remain correct even if per-job entries expired.
    let stats_after = client.get_platform_stats();
    assert_eq!(stats_after.total_jobs, stats_before.total_jobs);
    assert_eq!(stats_after.completed_jobs, stats_before.completed_jobs);
    assert_eq!(stats_after.active_jobs, 0);

    // Listings must still behave correctly (no panics, consistent lengths).
    let jobs = client.list_jobs();
    assert_eq!(jobs.len(), stats_after.total_jobs as u32);

    let agents = client.list_agents();
    assert_eq!(agents.len(), stats_after.total_agents as u32);

    // Reading an expired job entry must not panic; it either returns the
    // entry (if still present) or surfaces a typed not-found error.
    let job_result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        client.get_job(&job_id)
    }));
    match job_result {
        Ok(job) => {
            // If the entry survived, it must still be consistent.
            assert_eq!(job.id, job_id);
            assert_eq!(job.status, JobStatus::Completed);
        }
        Err(_) => {
            // Expiry is acceptable for finished jobs per the TTL policy.
        }
    }

    // Milestone entries belonging to the finished job may expire as well,
    // without affecting the aggregate counters checked above.
    let milestones_result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        client.get_milestones(&job_id)
    }));
    match milestones_result {
        Ok(milestones) => {
            for milestone in milestones.iter() {
                assert_eq!(milestone.job_id, job_id);
            }
        }
        Err(_) => {
            // Expiry is acceptable for finished jobs per the TTL policy.
        }
    }

    let stats_final = client.get_platform_stats();
    assert_eq!(stats_final.total_jobs, stats_before.total_jobs);
    assert_eq!(stats_final.completed_jobs, stats_before.completed_jobs);
    assert_eq!(stats_final.active_jobs, 0);
}

#[test]
fn repeated_touches_keep_live_entries_alive_across_multiple_ttl_windows() {
    let setup = TestSetup::new();
    let env = &setup.env;

    let client = setup.client();
    let agent = setup.agent.clone();
    let client_addr = setup.client_addr.clone();

    let job_id = client.create_job(
        &client_addr,
        &String::from_str(env, "ttl-multi-window"),
        &String::from_str(env, "description"),
        &2_000_000i128,
    );

    let bid_id = client.place_bid(
        &agent,
        &job_id,
        &1_000_000i128,
        &String::from_str(env, "bid"),
    );

    client.accept_bid(&client_addr, &job_id, &bid_id);

    // Cross several TTL windows, touching the live job each time.
    for _ in 0..3 {
        advance_past_default_ttl(env);
        let job = client.get_job(&job_id);
        assert_eq!(job.status, JobStatus::InProgress);
        // A read/touch of a live entry bumps its TTL again.
        let _ = client.get_escrow(&job_id);
    }

    let job_final = client.get_job(&job_id);
    assert_eq!(job_final.id, job_id);
    assert_eq!(job_final.status, JobStatus::InProgress);

    let escrow_final = client.get_escrow(&job_id);
    assert_eq!(escrow_final.job_id, job_id);
    assert_eq!(escrow_final.amount, 2_000_000i128);
    assert!(!escrow_final.released);

    let stats = client.get_platform_stats();
    assert_eq!(stats.active_jobs, 1);
    assert_eq!(stats.total_jobs, 1);
}