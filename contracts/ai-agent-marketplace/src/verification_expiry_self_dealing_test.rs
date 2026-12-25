#![cfg(test)]
//! #50: skill-verification expiry is enforced in `place_bid` and renewable.
//! #49: self-dealing is rejected in `place_bid` and `leave_review`.

use super::{AiAgentMarketplace, AiAgentMarketplaceClient, DataKey, Error, Job};
use soroban_sdk::{
    testutils::{Address as _, Ledger},
    token::StellarAssetClient,
    Address, BytesN, Env, String, Vec,
};

const BUDGET: i128 = 100_000_000;
const DAY: u64 = 86_400;

struct Fixture<'a> {
    e: Env,
    m: AiAgentMarketplaceClient<'a>,
    usdc: Address,
    verifier: Address,
    client: Address,
    agent: Address,
    agent_id: u64,
}

fn setup(require_skill_verification: bool) -> Fixture<'static> {
    let e = Env::default();
    e.mock_all_auths();
    e.ledger().with_mut(|li| li.timestamp = 1_000_000);

    let admin = Address::generate(&e);
    let verifier = Address::generate(&e);
    let client = Address::generate(&e);
    let agent = Address::generate(&e);
    let usdc = e
        .register_stellar_asset_contract_v2(Address::generate(&e))
        .address();

    let id = e.register_contract(None, AiAgentMarketplace);
    let m = AiAgentMarketplaceClient::new(&e, &id);
    m.initialize(
        &admin,
        &usdc,
        &100,
        &10_000_000,
        &30,
        &7,
        &admin,
        &admin,
        &0,
        &200,
        &30,
        &Vec::from_array(&e, [verifier.clone()]),
        &require_skill_verification,
    );

    let agent_id = m.register_agent(
        &agent,
        &String::from_str(&e, "A"),
        &String::from_str(&e, "d"),
        &skills(&e),
        &50_000_000,
        &String::from_str(&e, "ipfs://a"),
    );

    Fixture { e, m, usdc, verifier, client, agent, agent_id }
}

fn skills(e: &Env) -> Vec<String> {
    Vec::from_array(e, [String::from_str(e, "nlp")])
}

fn post_job(f: &Fixture) -> u64 {
    f.m.post_job(
        &f.client,
        &String::from_str(&f.e, "t"),
        &String::from_str(&f.e, "d"),
        &skills(&f.e),
        &BUDGET,
        &30,
        &Vec::new(&f.e),
        &0,
    )
}

fn try_bid(f: &Fixture, bidder: &Address, job_id: u64) -> Result<u64, Error> {
    match f.m.try_place_bid(bidder, &job_id, &BUDGET, &5, &String::from_str(&f.e, "p"), &0) {
        Ok(Ok(bid_id)) => Ok(bid_id),
        Err(Ok(err)) => Err(err),
        other => panic!("unexpected place_bid result: {:?}", other),
    }
}

fn verify(f: &Fixture, expires_at: u64) {
    f.m.verify_skill(
        &f.verifier,
        &f.agent_id,
        &String::from_str(&f.e, "nlp"),
        &String::from_str(&f.e, "ipfs://proof"),
        &expires_at,
    );
}

fn advance_to(e: &Env, timestamp: u64) {
    e.ledger().with_mut(|li| {
        li.timestamp = timestamp;
        li.sequence_number = li.sequence_number.saturating_add(1);
    });
}

/// Drives a job from posting to `Completed` with `f.agent` assigned.
fn completed_job(f: &Fixture) -> u64 {
    let job_id = post_job(f);
    let bid_id = try_bid(f, &f.agent, job_id).expect("place_bid");
    StellarAssetClient::new(&f.e, &f.usdc).mint(&f.client, &(BUDGET * 2));
    f.m.accept_bid(&f.client, &job_id, &bid_id);
    f.m.submit_deliverable(
        &f.agent,
        &job_id,
        &BytesN::from_array(&f.e, &[1u8; 32]),
        &String::from_str(&f.e, "ipfs://deliverable"),
    );
    f.m.approve_deliverable(&f.client, &job_id);
    job_id
}

// ==================== #50: verification expiry ====================

#[test]
fn place_bid_succeeds_with_unexpired_verification() {
    let f = setup(true);
    let now = f.e.ledger().timestamp();
    verify(&f, now + DAY);

    let job_id = post_job(&f);
    assert!(try_bid(&f, &f.agent, job_id).is_ok());
}

#[test]
fn place_bid_without_verification_requires_verification() {
    let f = setup(true);
    let job_id = post_job(&f);
    assert_eq!(try_bid(&f, &f.agent, job_id), Err(Error::SkillVerificationRequired));
}

#[test]
fn place_bid_fails_once_verification_expires() {
    let f = setup(true);
    let now = f.e.ledger().timestamp();
    let expires_at = now + DAY;
    verify(&f, expires_at);
    let job_id = post_job(&f);

    // Expiry is exclusive: at exactly `expires_at` the attestation is stale.
    advance_to(&f.e, expires_at);
    assert_eq!(try_bid(&f, &f.agent, job_id), Err(Error::VerificationExpired));

    advance_to(&f.e, expires_at + 1);
    assert_eq!(try_bid(&f, &f.agent, job_id), Err(Error::VerificationExpired));
}

#[test]
fn expired_verification_is_reported_false_at_read_time() {
    let f = setup(true);
    let nlp = String::from_str(&f.e, "nlp");
    let now = f.e.ledger().timestamp();
    let expires_at = now + DAY;
    verify(&f, expires_at);

    assert!(f.m.is_skill_verified(&f.agent_id, &nlp));
    assert_eq!(f.m.get_agent(&f.agent_id).skills_verified.get(nlp.clone()), Some(true));

    advance_to(&f.e, expires_at + 1);

    // The stored flag is stale, but every read path reflects the expiry.
    assert!(!f.m.is_skill_verified(&f.agent_id, &nlp));
    assert_eq!(f.m.get_agent(&f.agent_id).skills_verified.get(nlp.clone()), Some(false));
    assert_eq!(f.m.get_skill_verification_expiry(&f.agent_id, &nlp), Some(expires_at));
}

#[test]
fn renewing_expired_verification_restores_bidding() {
    let f = setup(true);
    let nlp = String::from_str(&f.e, "nlp");
    let now = f.e.ledger().timestamp();
    let first_expiry = now + DAY;
    verify(&f, first_expiry);
    let job_id = post_job(&f);

    advance_to(&f.e, first_expiry + 1);
    assert_eq!(try_bid(&f, &f.agent, job_id), Err(Error::VerificationExpired));

    let renewed_expiry = first_expiry + 30 * DAY;
    verify(&f, renewed_expiry);
    assert_eq!(f.m.get_skill_verification_expiry(&f.agent_id, &nlp), Some(renewed_expiry));
    assert!(try_bid(&f, &f.agent, job_id).is_ok());
}

#[test]
fn verification_can_be_extended_before_it_expires() {
    let f = setup(true);
    let nlp = String::from_str(&f.e, "nlp");
    let now = f.e.ledger().timestamp();
    verify(&f, now + DAY);

    // Re-verifying without extending the expiry is rejected...
    let r = f.m.try_verify_skill(
        &f.verifier,
        &f.agent_id,
        &nlp,
        &String::from_str(&f.e, "ipfs://proof"),
        &(now + DAY),
    );
    assert_eq!(r, Err(Ok(Error::SkillAlreadyVerified)));

    // ...but pushing it further out renews the attestation.
    verify(&f, now + 10 * DAY);
    assert_eq!(f.m.get_skill_verification_expiry(&f.agent_id, &nlp), Some(now + 10 * DAY));

    let job_id = post_job(&f);
    advance_to(&f.e, now + 2 * DAY);
    assert!(try_bid(&f, &f.agent, job_id).is_ok());
}

#[test]
fn expired_verification_does_not_block_when_verification_not_required() {
    let f = setup(false);
    let now = f.e.ledger().timestamp();
    verify(&f, now + DAY);
    let job_id = post_job(&f);

    // Without hard verification mode skills are self-attested, so an expired
    // attestation is no worse than none at all.
    advance_to(&f.e, now + 2 * DAY);
    assert!(try_bid(&f, &f.agent, job_id).is_ok());
}

// ==================== #49: self-dealing ====================

#[test]
fn client_cannot_bid_on_own_job() {
    let f = setup(false);
    // The client is also a registered agent with the required skill.
    f.m.register_agent(
        &f.client,
        &String::from_str(&f.e, "C"),
        &String::from_str(&f.e, "d"),
        &skills(&f.e),
        &50_000_000,
        &String::from_str(&f.e, "ipfs://c"),
    );
    let job_id = post_job(&f);

    assert_eq!(try_bid(&f, &f.client, job_id), Err(Error::CannotBidOnOwnJob));
    // A distinct agent can still bid on the same job.
    assert!(try_bid(&f, &f.agent, job_id).is_ok());
}

#[test]
fn distinct_client_and_agent_can_review_each_other() {
    let f = setup(false);
    let job_id = completed_job(&f);

    assert_eq!(
        f.m.try_leave_review(&f.client, &job_id, &5, &String::from_str(&f.e, "great")),
        Ok(Ok(()))
    );
    assert_eq!(
        f.m.try_leave_review(&f.agent, &job_id, &4, &String::from_str(&f.e, "good client")),
        Ok(Ok(()))
    );
}

#[test]
fn reviewer_cannot_review_themselves() {
    let f = setup(false);
    let job_id = completed_job(&f);

    // `place_bid` makes this state unreachable through the public API, so
    // write it directly to exercise the `leave_review` guard on its own.
    f.e.as_contract(&f.m.address, || {
        let mut job: Job = f.e.storage().instance().get(&DataKey::Job(job_id)).expect("job");
        job.assigned_agent = Some(job.client.clone());
        f.e.storage().instance().set(&DataKey::Job(job_id), &job);
    });

    let r = f.m.try_leave_review(&f.client, &job_id, &5, &String::from_str(&f.e, "me"));
    assert_eq!(r, Err(Ok(Error::SelfDealing)));
}
