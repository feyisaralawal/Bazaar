#![cfg(test)]
use super::{test_support, Error};
use soroban_sdk::{testutils::Address as _, Address, Env, String, Vec};

#[test]
fn post_job_insufficient_budget() {
    let e = Env::default();
    let admin = Address::generate(&e);
    let client = Address::generate(&e);
    let usdc = test_support::token(&e);
    let m = test_support::init_client(&e, &admin, &usdc);
    let r = m.try_post_job(
        &client,
        &String::from_str(&e, "t"),
        &String::from_str(&e, "d"),
        &Vec::from_array(&e, [String::from_str(&e, "nlp")]),
        &1,
        &7,
        &usdc,
        &Vec::new(&e),
    );
    assert_eq!(r, Err(Ok(Error::InsufficientBudget)));
}

#[test]
fn post_job_invalid_deadline() {
    let e = Env::default();
    let admin = Address::generate(&e);
    let client = Address::generate(&e);
    let usdc = test_support::token(&e);
    let m = test_support::init_client(&e, &admin, &usdc);
    let r = m.try_post_job(
        &client,
        &String::from_str(&e, "t"),
        &String::from_str(&e, "d"),
        &Vec::from_array(&e, [String::from_str(&e, "nlp")]),
        &10_000_000,
        &0,
        &usdc,
        &Vec::new(&e),
    );
    assert_eq!(r, Err(Ok(Error::InvalidDeadline)));
}

#[test]
fn post_job_zero_budget_rejected() {
    let e = Env::default();
    let admin = Address::generate(&e);
    let client = Address::generate(&e);
    let usdc = test_support::token(&e);
    let m = test_support::init_client(&e, &admin, &usdc);
    let r = m.try_post_job(
        &client,
        &String::from_str(&e, "t"),
        &String::from_str(&e, "d"),
        &Vec::from_array(&e, [String::from_str(&e, "nlp")]),
        &0,
        &7,
        &usdc,
        &Vec::new(&e),
    );
    assert_eq!(r, Err(Ok(Error::InsufficientBudget)));
}

#[test]
fn post_job_fails_without_client_auth() {
    let e = Env::default();
    let admin = Address::generate(&e);
    let client = Address::generate(&e);
    let usdc = test_support::token(&e);
    let m = test_support::init_client(&e, &admin, &usdc);
    let r = m.try_post_job(
        &client,
        &String::from_str(&e, "t"),
        &String::from_str(&e, "d"),
        &Vec::from_array(&e, [String::from_str(&e, "nlp")]),
        &10_000_000,
        &7,
        &usdc,
        &Vec::new(&e),
    );
    assert!(r.is_err());
}

#[test]
fn post_job_fails_with_wrong_signer() {
    let e = Env::default();
    let admin = Address::generate(&e);
    let client = Address::generate(&e);
    let other = Address::generate(&e);
    let usdc = test_support::token(&e);
    let m = test_support::init_client(&e, &admin, &usdc);
    test_support::auth_as(&e, &other);
    let r = m.try_post_job(
        &client,
        &String::from_str(&e, "t"),
        &String::from_str(&e, "d"),
        &Vec::from_array(&e, [String::from_str(&e, "nlp")]),
        &10_000_000,
        &7,
        &usdc,
        &Vec::new(&e),
    );
    assert!(r.is_err());
}

#[test]
fn post_job_rejects_non_canonical_skill_when_taxonomy_enforced() {
    let e = Env::default();
    e.mock_all_auths();
    let admin = Address::generate(&e);
    let client = Address::generate(&e);
    let usdc = test_support::token(&e);
    let m = test_support::init_client(&e, &admin, &usdc);
    test_support::enable_skill_taxonomy(&e, &m, &admin);
    m.add_skill(
        &admin,
        &String::from_str(&e, "rust"),
        &Vec::from_array(&e, [String::from_str(&e, "rustlang")]),
    );
    let r = m.try_post_job(
        &client,
        &String::from_str(&e, "t"),
        &String::from_str(&e, "d"),
        &Vec::from_array(&e, [String::from_str(&e, "not-a-skill")]),
        &10_000_000,
        &7,
        &usdc,
        &Vec::new(&e),
    );
    assert_eq!(r, Err(Ok(Error::InvalidSkill)));
}

#[test]
fn post_job_accepts_canonical_skill_when_taxonomy_enforced() {
    let e = Env::default();
    e.mock_all_auths();
    let admin = Address::generate(&e);
    let client = Address::generate(&e);
    let usdc = test_support::token(&e);
    let m = test_support::init_client(&e, &admin, &usdc);
    test_support::enable_skill_taxonomy(&e, &m, &admin);
    m.add_skill(
        &admin,
        &String::from_str(&e, "rust"),
        &Vec::from_array(&e, [String::from_str(&e, "rustlang")]),
    );
    let r = m.try_post_job(
        &client,
        &String::from_str(&e, "t"),
        &String::from_str(&e, "d"),
        &Vec::from_array(&e, [String::from_str(&e, "rust")]),
        &10_000_000,
        &7,
        &usdc,
        &Vec::new(&e),
    );
    assert!(r.is_ok());
}

#[test]
fn post_job_accepts_alias_skill_when_taxonomy_enforced() {
    let e = Env::default();
    e.mock_all_auths();
    let admin = Address::generate(&e);
    let client = Address::generate(&e);
    let usdc = test_support::token(&e);
    let m = test_support::init_client(&e, &admin, &usdc);
    test_support::enable_skill_taxonomy(&e, &m, &admin);
    m.add_skill(
        &admin,
        &String::from_str(&e, "rust"),
        &Vec::from_array(&e, [String::from_str(&e, "rustlang")]),
    );
    let r = m.try_post_job(
        &client,
        &String::from_str(&e, "t"),
        &String::from_str(&e, "d"),
        &Vec::from_array(&e, [String::from_str(&e, "rustlang")]),
        &10_000_000,
        &7,
        &usdc,
        &Vec::new(&e),
    );
    assert!(r.is_ok());
}

#[test]
fn post_job_rejects_token_not_on_allowlist() {
    let e = Env::default();
    e.mock_all_auths();
    let admin = Address::generate(&e);
    let client = Address::generate(&e);
    let usdc = test_support::token(&e);
    let other_token = test_support::token(&e);
    let m = test_support::init_client(&e, &admin, &usdc);
    let r = m.try_post_job(
        &client,
        &String::from_str(&e, "t"),
        &String::from_str(&e, "d"),
        &Vec::from_array(&e, [String::from_str(&e, "nlp")]),
        &10_000_000,
        &7,
        &other_token,
        &Vec::new(&e),
    );
    assert_eq!(r, Err(Ok(Error::InvalidToken)));
}

#[test]
fn post_job_rejects_milestones_not_summing_to_budget() {
    let e = Env::default();
    e.mock_all_auths();
    let admin = Address::generate(&e);
    let client = Address::generate(&e);
    let usdc = test_support::token(&e);
    let m = test_support::init_client(&e, &admin, &usdc);
    let milestones = Vec::from_array(&e, [3_000_000i128, 3_000_000i128]);
    let r = m.try_post_job(
        &client,
        &String::from_str(&e, "t"),
        &String::from_str(&e, "d"),
        &Vec::from_array(&e, [String::from_str(&e, "nlp")]),
        &10_000_000,
        &7,
        &usdc,
        &milestones,
    );
    assert!(r.is_err());
}
