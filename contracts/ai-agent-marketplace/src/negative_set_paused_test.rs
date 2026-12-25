//! Negative-path tests for `set_paused`, `pause`, and `unpause`.
//!
//! Pause is a safety control and must be hard to misuse:
//! 1. Only the admin may toggle the paused flag.
//! 2. Pausing/unpausing is idempotent.
//! 3. Every mutating entrypoint is rejected while the contract is paused.

#![cfg(test)]

use soroban_sdk::{testutils::Address as _, Address, Env, String, Vec};

use crate::test_support::{self, TestContext};
use crate::{Error, JobStatus};

/// Helper: build a fresh contract context with an initialized admin.
fn setup(env: &Env) -> TestContext {
    test_support::setup_contract(env)
}

/// Helper: assert that a call result is `Err(Error::Unauthorized)`.
fn assert_unauthorized<T: core::fmt::Debug>(res: Result<T, Error>) {
    match res {
        Err(Error::Unauthorized) => {}
        other => panic!("expected Unauthorized, got {:?}", other),
    }
}

/// Helper: assert that a call result is `Err(Error::ContractPaused)`.
fn assert_paused<T: core::fmt::Debug>(res: Result<T, Error>) {
    match res {
        Err(Error::ContractPaused) => {}
        other => panic!("expected ContractPaused, got {:?}", other),
    }
}

// ---------------------------------------------------------------------------
// (1) Non-admin callers are rejected and the paused flag is unchanged.
// ---------------------------------------------------------------------------

#[test]
fn set_paused_rejects_non_admin() {
    let env = Env::default();
    env.mock_all_auths();
    let ctx = setup(&env);

    let attacker = Address::generate(&env);
    let before = ctx.client.is_paused();

    assert_unauthorized(ctx.client.try_set_paused(&attacker, &true));
    assert_eq!(ctx.client.is_paused(), before);

    assert_unauthorized(ctx.client.try_set_paused(&attacker, &false));
    assert_eq!(ctx.client.is_paused(), before);
}

#[test]
fn pause_rejects_non_admin() {
    let env = Env::default();
    env.mock_all_auths();
    let ctx = setup(&env);

    let attacker = Address::generate(&env);
    let before = ctx.client.is_paused();

    assert_unauthorized(ctx.client.try_pause(&attacker));
    assert_eq!(ctx.client.is_paused(), before);
}

#[test]
fn unpause_rejects_non_admin() {
    let env = Env::default();
    env.mock_all_auths();
    let ctx = setup(&env);

    // Pause as admin first so unpause has something to undo.
    ctx.client.pause(&ctx.admin);
    assert!(ctx.client.is_paused());

    let attacker = Address::generate(&env);
    assert_unauthorized(ctx.client.try_unpause(&attacker));
    assert!(ctx.client.is_paused());
}

// ---------------------------------------------------------------------------
// (2) Idempotent pause and unpause.
// ---------------------------------------------------------------------------

#[test]
fn pause_is_idempotent() {
    let env = Env::default();
    env.mock_all_auths();
    let ctx = setup(&env);

    assert!(!ctx.client.is_paused());

    ctx.client.pause(&ctx.admin);
    assert!(ctx.client.is_paused());

    // Second pause must succeed and keep the contract paused.
    ctx.client.pause(&ctx.admin);
    assert!(ctx.client.is_paused());
}

#[test]
fn unpause_is_idempotent() {
    let env = Env::default();
    env.mock_all_auths();
    let ctx = setup(&env);

    ctx.client.pause(&ctx.admin);
    assert!(ctx.client.is_paused());

    ctx.client.unpause(&ctx.admin);
    assert!(!ctx.client.is_paused());

    // Second unpause must succeed and keep the contract unpaused.
    ctx.client.unpause(&ctx.admin);
    assert!(!ctx.client.is_paused());
}

#[test]
fn set_paused_is_idempotent() {
    let env = Env::default();
    env.mock_all_auths();
    let ctx = setup(&env);

    ctx.client.set_paused(&ctx.admin, &true);
    ctx.client.set_paused(&ctx.admin, &true);
    assert!(ctx.client.is_paused());

    ctx.client.set_paused(&ctx.admin, &false);
    ctx.client.set_paused(&ctx.admin, &false);
    assert!(!ctx.client.is_paused());
}

// ---------------------------------------------------------------------------
// (3) Every mutating entrypoint is rejected while paused.
// ---------------------------------------------------------------------------

/// A mutating entrypoint under test, expressed as a closure that performs the
/// call and returns its result.
type Mutation<'a> = (&'static str, Box<dyn Fn(&TestContext) -> Result<(), Error> + 'a>);

#[test]
fn mutating_entrypoints_rejected_while_paused() {
    let env = Env::default();
    env.mock_all_auths();
    let ctx = setup(&env);

    // Prepare fixtures that must exist before pausing so that the only
    // reason for rejection is the pause flag.
    let client = Address::generate(&env);
    let freelancer = Address::generate(&env);
    let agent = Address::generate(&env);
    let verifier = Address::generate(&env);

    let job_id = ctx.client.post_job(
        &client,
        &String::from_str(&env, "job"),
        &String::from_str(&env, "desc"),
        &100,
    );
    let bid_id = ctx.client.place_bid(
        &freelancer,
        &job_id,
        &90,
        &String::from_str(&env, "bid"),
    );

    let dispute_job_id = ctx.client.post_job(
        &client,
        &String::from_str(&env, "dispute job"),
        &String::from_str(&env, "desc"),
        &100,
    );
    let dispute_id = ctx.client.raise_dispute(
        &client,
        &dispute_job_id,
        &String::from_str(&env, "reason"),
    );

    let skill = String::from_str(&env, "rust");

    // Pause the contract.
    ctx.client.pause(&ctx.admin);
    assert!(ctx.client.is_paused());

    let mutations: Vec<Mutation> = vec![
        (
            "post_job",
            Box::new(|c: &TestContext| {
                c.client
                    .try_post_job(
                        &Address::generate(&c.env),
                        &String::from_str(&c.env, "j"),
                        &String::from_str(&c.env, "d"),
                        &10,
                    )
                    .map(|_| ())
            }),
        ),
        (
            "place_bid",
            Box::new(move |c: &TestContext| {
                c.client
                    .try_place_bid(
                        &Address::generate(&c.env),
                        &job_id,
                        &80,
                        &String::from_str(&c.env, "b"),
                    )
                    .map(|_| ())
            }),
        ),
        (
            "accept_bid",
            Box::new(move |c: &TestContext| {
                c.client.try_accept_bid(&client, &job_id, &bid_id).map(|_| ())
            }),
        ),
        (
            "submit_deliverable",
            Box::new(move |c: &TestContext| {
                c.client
                    .try_submit_deliverable(
                        &freelancer,
                        &job_id,
                        &String::from_str(&c.env, "deliverable"),
                    )
                    .map(|_| ())
            }),
        ),
        (
            "approve_deliverable",
            Box::new(move |c: &TestContext| {
                c.client
                    .try_approve_deliverable(&client, &job_id)
                    .map(|_| ())
            }),
        ),
        (
            "cancel_job",
            Box::new(move |c: &TestContext| {
                c.client.try_cancel_job(&client, &job_id).map(|_| ())
            }),
        ),
        (
            "withdraw_bid",
            Box::new(move |c: &TestContext| {
                c.client
                    .try_withdraw_bid(&freelancer, &job_id, &bid_id)
                    .map(|_| ())
            }),
        ),
        (
            "register_agent",
            Box::new(move |c: &TestContext| {
                c.client
                    .try_register_agent(
                        &agent,
                        &String::from_str(&c.env, "agent"),
                        &String::from_str(&c.env, "bio"),
                    )
                    .map(|_| ())
            }),
        ),
        (
            "update_agent",
            Box::new(move |c: &TestContext| {
                c.client
                    .try_update_agent(
                        &agent,
                        &String::from_str(&c.env, "agent2"),
                        &String::from_str(&c.env, "bio2"),
                    )
                    .map(|_| ())
            }),
        ),
        (
            "verify_skill",
            Box::new(move |c: &TestContext| {
                c.client
                    .try_verify_skill(
                        &verifier,
                        &agent,
                        &skill,
                        &String::from_str(&c.env, "verified"),
                    )
                    .map(|_| ())
            }),
        ),
        (
            "raise_dispute",
            Box::new(move |c: &TestContext| {
                c.client
                    .try_raise_dispute(
                        &client,
                        &dispute_job_id,
                        &String::from_str(&c.env, "reason"),
                    )
                    .map(|_| ())
            }),
        ),
        (
            "resolve_dispute",
            Box::new(move |c: &TestContext| {
                c.client
                    .try_resolve_dispute(&c.admin, &dispute_id, &50, &50)
                    .map(|_| ())
            }),
        ),
        (
            "claim_after_resolver_timeout",
            Box::new(move |c: &TestContext| {
                c.client
                    .try_claim_after_resolver_timeout(&client, &dispute_id)
                    .map(|_| ())
            }),
        ),
        (
            "add_skill_verifier",
            Box::new(move |c: &TestContext| {
                c.client
                    .try_add_skill_verifier(&c.admin, &skill, &verifier)
                    .map(|_| ())
            }),
        ),
        (
            "remove_skill_verifier",
            Box::new(move |c: &TestContext| {
                c.client
                    .try_remove_skill_verifier(&c.admin, &skill, &verifier)
                    .map(|_| ())
            }),
        ),
        (
            "update_config",
            Box::new(move |c: &TestContext| {
                c.client
                    .try_update_config(&c.admin, &crate::Config::default())
                    .map(|_| ())
            }),
        ),
    ];

    for (name, call) in mutations.iter() {
        let res = call(&ctx);
        match res {
            Err(Error::ContractPaused) => {}
            other => panic!("{}: expected ContractPaused, got {:?}", name, other),
        }
    }

    // Unpause and confirm the pause check no longer blocks the entrypoints.
    ctx.client.unpause(&ctx.admin);
    assert!(!ctx.client.is_paused());

    // A representative mutating call should now succeed.
    let new_job = ctx.client.try_post_job(
        &client,
        &String::from_str(&env, "after unpause"),
        &String::from_str(&env, "desc"),
        &100,
    );
    assert!(new_job.is_ok(), "post_job should succeed after unpause");

    // And a previously-blocked agent registration should now succeed too.
    let reg = ctx.client.try_register_agent(
        &agent,
        &String::from_str(&env, "agent"),
        &String::from_str(&env, "bio"),
    );
    assert!(reg.is_ok(), "register_agent should succeed after unpause");

    // Admin config updates should also be unblocked after unpause.
    let cfg = ctx.client.try_update_config(&ctx.admin, &crate::Config::default());
    assert!(cfg.is_ok(), "update_config should succeed after unpause");
}

// ---------------------------------------------------------------------------
// (4) Admin-only config and verifier entrypoints reject non-admins.
// ---------------------------------------------------------------------------

#[test]
fn update_config_rejects_non_admin() {
    let env = Env::default();
    env.mock_all_auths();
    let ctx = setup(&env);

    let attacker = Address::generate(&env);
    assert_unauthorized(
        ctx.client
            .try_update_config(&attacker, &crate::Config::default()),
    );
}

#[test]
fn add_skill_verifier_rejects_non_admin() {
    let env = Env::default();
    env.mock_all_auths();
    let ctx = setup(&env);

    let attacker = Address::generate(&env);
    let verifier = Address::generate(&env);
    let skill = String::from_str(&env, "rust");

    assert_unauthorized(
        ctx.client
            .try_add_skill_verifier(&attacker, &skill, &verifier),
    );
}

#[test]
fn remove_skill_verifier_rejects_non_admin() {
    let env = Env::default();
    env.mock_all_auths();
    let ctx = setup(&env);

    let verifier = Address::generate(&env);
    let skill = String::from_str(&env, "rust");
    ctx.client
        .add_skill_verifier(&ctx.admin, &skill, &verifier);

    let attacker = Address::generate(&env);
    assert_unauthorized(
        ctx.client
            .try_remove_skill_verifier(&attacker, &skill, &verifier),
    );
}

// ---------------------------------------------------------------------------
// Sanity: paused flag defaults to false and set_paused toggles it.
// ---------------------------------------------------------------------------

#[test]
fn set_paused_toggles_flag() {
    let env = Env::default();
    env.mock_all_auths();
    let ctx = setup(&env);

    assert!(!ctx.client.is_paused());

    ctx.client.set_paused(&ctx.admin, &true);
    assert!(ctx.client.is_paused());

    ctx.client.set_paused(&ctx.admin, &false);
    assert!(!ctx.client.is_paused());
}

// Keep unused imports referenced so the file compiles cleanly if helpers change.
#[allow(dead_code)]
fn _unused(_: JobStatus, _: Vec<u8>) {}